//! Browsing, searching and playing from the server while this Device's replica is
//! still being built, and the handover to it, against an in-process server over HTTP.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "support/profile.rs"]
mod profile;
#[path = "support/session.rs"]
mod session;

use podlist_core::domain::reducer::apply_operations;
use podlist_core::domain::types::{
    Change, Entry, Episode, HistoryItem, Operation, PlaybackSettings, Playlist, State, Subscription,
};
use podlist_core::session::{
    Command, Episode as Row, Event, Library, OpenedRustSession, Player, SessionBackend,
};
use podlist_core::storage::LocalDatabase;
use profile::profile_dir;
use serde_json::{Value, json};
use session::open_session;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tungstenite::handshake::derive_accept_key;
use tungstenite::protocol::{Role, WebSocket};

const PAGE: usize = 200;

struct Server {
    episodes: usize,
    /// Catalogue pages that may be answered. The rest wait.
    open_pages: usize,
    /// Predates `offset`: ignores it and pages with continuations.
    old: bool,
    lists_fail: bool,
    list_delay: Duration,
    /// Text whose search never comes back in time.
    stuck: String,
    /// Lists are counted when they arrive, then wait for this to be cleared.
    hold_lists: bool,
    /// Signalled when a list arrives and when `hold_lists` is cleared.
    turn: Arc<Condvar>,
    /// Text found in this Episode's notes and nowhere else.
    noted: Option<(String, usize)>,
    /// Every tenth Episode is of another Podcast, which may be unsubscribed by now.
    second: Option<Subscription>,
    /// Episodes that came later than the rest, from [`LATER`] on.
    later: usize,
    /// Tells of new edits on `/api/live`, which older servers don't have.
    live: bool,
    state: State,
    operations: Vec<Operation>,
    requests: HashMap<String, usize>,
    largest: usize,
}

type Shared = Arc<Mutex<Server>>;

const LATER: usize = 500_000;

fn id(i: usize) -> String {
    format!("ep-{i:06}")
}

fn title(i: usize) -> String {
    if i % 100 == 7 {
        format!("Rare comet {i}")
    } else {
        format!("Episode {i}")
    }
}

/// Newest first, so the list's index is the Episode's number. Those that came later are above them.
fn published(i: usize) -> i64 {
    2_000_000_000_000
        + match i.checked_sub(LATER) {
            Some(later) => (later as i64 + 1) * 1000,
            None => -(i as i64) * 1000,
        }
}

fn episode(i: usize) -> Episode {
    Episode {
        id: id(i),
        subscription_id: "pod-1".into(),
        guid: format!("g-{i}"),
        title: title(i),
        description: format!("Notes for {i}"),
        published: published(i),
        duration: Some(1800.0),
        audio_url: format!("http://127.0.0.1:9/{i}.mp3"),
        website_url: None,
        artwork: None,
        chapters: Vec::new(),
        audio_updated_at: None,
    }
}

fn podcast() -> Subscription {
    Subscription {
        id: "pod-1".into(),
        feed_url: "https://example.test/feed".into(),
        website_url: None,
        title: "Test Podcast".into(),
        author: None,
        description: None,
        artwork: None,
        subscribed_at: 1,
        unsubscribed_at: None,
        played_threshold: None,
        playback_settings: Default::default(),
    }
}

fn state(entries: &[usize]) -> State {
    State {
        playlists: vec![Playlist {
            id: "default".into(),
            name: "Up Next".into(),
            is_default: true,
            entries: entries
                .iter()
                .map(|&i| Entry {
                    episode_id: id(i),
                    position: 0.0,
                    position_at: Default::default(),
                })
                .collect(),
            cursor: None,
            clear_on_played: false,
            rewind_history: false,
            history: Vec::new(),
            timeline: Vec::new(),
            edits: None,
        }],
        active_playlist_id: "default".into(),
        playback_settings: PlaybackSettings {
            speed: 1.0,
            ..Default::default()
        },
        ..Default::default()
    }
}

impl Server {
    fn podcast_of(&self, i: usize) -> &str {
        match &self.second {
            Some(podcast) if i % 10 == 3 => &podcast.id,
            _ => "pod-1",
        }
    }

    /// The Episodes of every list, in its order.
    fn all(&self) -> impl Iterator<Item = usize> {
        let gone = |p: &Subscription| p.unsubscribed_at.is_some();
        let gone = self.second.as_ref().is_some_and(gone);
        let later = (LATER..LATER + self.later).rev();
        later
            .chain(0..self.episodes)
            .filter(move |&i| !gone || self.podcast_of(i) == "pod-1")
    }

    /// Changes in the log: the Episodes from the beginning, later ones, and an Unsubscribe.
    fn log(&self) -> usize {
        let gone = |p: &Subscription| p.unsubscribed_at.is_some();
        self.episodes + self.later + usize::from(self.second.as_ref().is_some_and(gone))
    }

    fn changes(&self, start: usize) -> Value {
        let end = self.log().min(start + PAGE);
        let numbers = (start..end).filter_map(|n| match n.checked_sub(self.episodes) {
            None => Some(n),
            Some(later) => (later < self.later).then_some(LATER + later),
        });
        let episodes: Vec<_> = numbers
            .map(|i| Episode {
                subscription_id: self.podcast_of(i).into(),
                ..episode(i)
            })
            .collect();
        let podcasts = [Some(podcast()), self.second.clone()];
        let sent = start == 0 || end == self.log();
        let podcasts: Vec<_> = podcasts.into_iter().flatten().filter(|_| sent).collect();
        json!({ "cursor": end, "subscriptions": podcasts, "episodes": episodes,
            "more": end < self.log() })
    }

    fn row(&self, i: usize) -> Value {
        let s = self.state.episode_states.get(&id(i));
        json!({ "id": id(i), "subscriptionId": self.podcast_of(i), "title": title(i),
            "podcast": "Test Podcast", "published": published(i), "duration": 1800,
            "artworkUrl": null, "websiteUrl": null,
            "played": s.is_some_and(|s| s.played.is_some()),
            "starred": s.is_some_and(|s| s.starred) })
    }

    fn list(&mut self, body: &Value) -> (u16, Value) {
        if self.lists_fail {
            return (503, json!({}));
        }
        let text = body["filter"]["text"].as_str().unwrap_or("").to_lowercase();
        let unplayed = body["filter"]["played"].as_str().is_some();
        let all: Vec<usize> = self
            .all()
            .filter(|&i| match &self.noted {
                Some((noted, found)) if *noted == text => i == *found,
                _ => title(i).to_lowercase().contains(&text),
            })
            .filter(|&i| {
                !unplayed
                    || self
                        .state
                        .episode_states
                        .get(&id(i))
                        .is_none_or(|s| s.played.is_none())
            })
            .collect();
        let size = body["pageSize"].as_u64().unwrap() as usize;
        self.largest = self.largest.max(size);
        let token = body["continuation"].as_str().map(|t| t.parse().unwrap());
        let offset = body["offset"].as_u64().map(|n| n as usize);
        let start: usize = token.or(offset.filter(|_| !self.old)).unwrap_or(0);
        let end = all.len().min(start + size);
        let items: Vec<_> = all
            .get(start..end)
            .unwrap_or_default()
            .iter()
            .map(|&i| self.row(i))
            .collect();
        let mut page = json!({ "items": items, "total": all.len(),
            "cursors": { "state": self.operations.len() + 1, "library": self.log() },
            "continuation": (self.old && end < all.len()).then(|| end.to_string()) });
        if !self.old && offset.is_some() {
            page["offset"] = json!(start);
        }
        (200, page)
    }

    fn handle(&mut self, method: &str, path: &str, body: &str) -> (u16, Value) {
        let (route, query) = path.split_once('?').unwrap_or((path, ""));
        let since = || {
            query
                .strip_prefix("since=")
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(0)
        };
        let body: Value = serde_json::from_str(body).unwrap_or_default();
        match (method, route) {
            ("POST", "/api/devices") => (200, body),
            ("POST", "/api/sync/push") => {
                let ops: Vec<Operation> =
                    serde_json::from_value(body["operations"].clone()).unwrap();
                for op in ops {
                    if !self.operations.iter().any(|o| o.id == op.id) {
                        self.state =
                            apply_operations(&self.state, std::slice::from_ref(&op), None).state;
                        self.operations.push(op);
                    }
                }
                (
                    200,
                    json!({ "cursor": self.operations.len() + 1, "accepted": 1 }),
                )
            }
            ("GET", "/api/sync/pull") => (
                200,
                json!({ "cursor": self.operations.len() + 1, "snapshot": self.state,
                    "operations": [] }),
            ),
            ("GET", "/api/library/changes") => (200, self.changes(since())),
            ("POST", "/api/reads/filter") => self.list(&body),
            ("POST", "/api/reads/episodes") => {
                let rows: Vec<_> = body["ids"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(|v| v.as_str()?.strip_prefix("ep-")?.parse().ok())
                    .map(|i| self.row(i))
                    .collect();
                (200, json!(rows))
            }
            ("GET", "/api/reads/subscriptions") => (
                200,
                json!({ "items": [{ "id": "pod-1", "title": "Test Podcast",
                        "unplayed": self.episodes }],
                    "total": 1, "continuation": null, "cursors": { "state": 1, "library": 1 } }),
            ),
            ("GET", _) if route.starts_with("/api/reads/episodes/ep-") => {
                let i: usize = route.rsplit('-').next().unwrap().parse().unwrap();
                let e = episode(i);
                (
                    200,
                    json!({ "id": e.id, "title": e.title, "subscriptionId": "pod-1",
                        "podcast": "Test Podcast", "artworkUrl": null, "audioUrl": e.audio_url,
                        "description": e.description, "duration": 1800, "chapters": [],
                        "threshold": null, "override": {} }),
                )
            }
            _ => (404, json!({})),
        }
    }
}

fn respond(stream: TcpStream, server: &Shared) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut out = stream;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            return Ok(());
        }
        let mut parts = line.split_whitespace();
        let method = parts.next().unwrap_or("").to_string();
        let path = parts.next().unwrap_or("").to_string();
        let (mut length, mut upgrade, mut key) = (0, false, String::new());
        loop {
            let mut header = String::new();
            if reader.read_line(&mut header)? == 0 || header == "\r\n" {
                break;
            }
            let (name, value) = header.split_once(':').unwrap_or((&header, ""));
            match name.to_ascii_lowercase().as_str() {
                "content-length" => length = value.trim().parse().unwrap_or(0),
                "upgrade" => upgrade = true,
                "sec-websocket-key" => key = value.trim().into(),
                _ => {}
            }
        }
        if upgrade && server.lock().unwrap().live {
            return announce(out, &key, server);
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body)?;
        let route = path.split('?').next().unwrap().to_string();
        let delay = {
            let mut s = server.lock().unwrap();
            *s.requests.entry(route.clone()).or_default() += 1;
            let text = String::from_utf8_lossy(&body);
            if !s.stuck.is_empty() && text.contains(&s.stuck) {
                Duration::from_secs(8)
            } else {
                s.list_delay
            }
        };
        if route == "/api/reads/filter" {
            let s = server.lock().unwrap();
            let turn = s.turn.clone();
            turn.notify_all();
            drop(turn.wait_while(s, |s| s.hold_lists).unwrap());
            thread::sleep(delay);
        }
        if route == "/api/library/changes" {
            let since: usize = path.rsplit('=').next().unwrap().parse().unwrap();
            while server.lock().unwrap().open_pages <= since / PAGE {
                thread::sleep(Duration::from_millis(5));
            }
        }
        let (status, value) = if upgrade {
            (404, json!({}))
        } else {
            let body = String::from_utf8_lossy(&body);
            server.lock().unwrap().handle(&method, &path, &body)
        };
        let text = value.to_string();
        write!(
            out,
            "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nX-PodList-Pairing: paired\r\n\r\n{text}",
            text.len()
        )?;
        out.flush()?;
    }
}

/// The cursor of edits, now and whenever there is another.
fn announce(mut out: TcpStream, key: &str, server: &Shared) -> std::io::Result<()> {
    write!(
        out,
        "HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Accept: {}\r\n\r\n",
        derive_accept_key(key.as_bytes())
    )?;
    let mut socket = WebSocket::from_raw_socket(out, Role::Server, None);
    let mut told = 0;
    loop {
        let edits = server.lock().unwrap().operations.len() + 1;
        if edits != told {
            let notice = json!({ "state": edits, "library": 1, "reset": false }).to_string();
            if socket.send(tungstenite::Message::text(notice)).is_err() {
                return Ok(());
            }
            told = edits;
            let mut server = server.lock().unwrap();
            *server.requests.entry("/api/live".into()).or_default() += 1;
        }
        thread::sleep(Duration::from_millis(2));
    }
}

fn serve(episodes: usize) -> (String, Shared) {
    let shared = Arc::new(Mutex::new(Server {
        episodes,
        open_pages: 0,
        old: false,
        lists_fail: false,
        list_delay: Duration::ZERO,
        stuck: String::new(),
        hold_lists: false,
        turn: Arc::default(),
        noted: None,
        second: None,
        later: 0,
        live: false,
        state: state(&[]),
        operations: Vec::new(),
        requests: HashMap::new(),
        largest: 0,
    }));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let server = shared.clone();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let server = server.clone();
            thread::spawn(move || {
                let _ = respond(stream, &server);
            });
        }
    });
    (origin, shared)
}

struct Session {
    opened: OpenedRustSession,
    dir: PathBuf,
    library: Library,
    /// Library events seen, and rows by index for the current generation.
    libraries: usize,
    rows: HashMap<usize, Row>,
    player: Player,
    errors: Vec<String>,
    /// Episodes asked about only to hear from the server.
    asides: usize,
}

impl Session {
    fn open(dir: PathBuf) -> Self {
        let opened = open_session(&dir);
        Self {
            opened,
            dir,
            library: Library::default(),
            libraries: 0,
            rows: HashMap::new(),
            player: Player::default(),
            errors: Vec::new(),
            asides: 0,
        }
    }

    fn connect(origin: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("podlist-browse-{}", uuid::Uuid::new_v4()));
        let s = Self::open(dir);
        s.send("connect", "", origin, 0.0);
        s
    }

    fn send(&self, action: &str, id: &str, value: &str, number: f64) {
        self.opened
            .backend
            .send(Command::new(action, id, value, number));
    }

    fn absorb(&mut self, event: &Event) {
        match event {
            Event::Library(l) => {
                if l.generation != self.library.generation {
                    self.rows.clear();
                }
                for (i, row) in l.rows.iter().enumerate() {
                    self.rows.insert(l.offset + i, row.clone());
                }
                self.library = l.clone();
                self.libraries += 1;
            }
            Event::Rows {
                generation,
                offset,
                rows,
                ..
            } if *generation == self.library.generation => {
                for (i, row) in rows.iter().enumerate() {
                    self.rows.insert(offset + i, row.clone());
                }
            }
            Event::Player(p) => self.player = p.clone(),
            Event::Error { message } => self.errors.push(message.clone()),
            _ => {}
        }
    }

    fn until(&mut self, what: &str, done: impl FnMut(&Self, &Event) -> bool) -> Event {
        match self.within(Duration::from_secs(20), done) {
            Some(event) => event,
            None => panic!(
                "timed out waiting for {what}: total {} busy {} errors {:?}",
                self.library.total, self.library.busy, self.errors
            ),
        }
    }

    fn within(
        &mut self,
        limit: Duration,
        mut done: impl FnMut(&Self, &Event) -> bool,
    ) -> Option<Event> {
        let deadline = Instant::now() + limit;
        loop {
            if let Ok(event) = self.opened.events.try_recv() {
                self.absorb(&event);
                if done(self, &event) {
                    return Some(event);
                }
                continue;
            }
            if Instant::now() >= deadline {
                return None;
            }
            thread::sleep(Duration::from_millis(2));
        }
    }

    /// The server's State and Podcasts have arrived, and the list has its last generation
    /// until more of the catalogue does. Rows can show the merged State before the sync
    /// thread announces it, which replaces them. The catalogue is asked for after that.
    fn settled(&mut self, server: &Shared) {
        self.until("State and Podcasts", |s, _| {
            let has = |name: &str| s.library.items.iter().any(|i| i.name == name);
            has("Up Next") && has("Test Podcast")
        });
        let deadline = Instant::now() + Duration::from_secs(20);
        while count(server, "/api/library/changes") == 0 {
            assert!(
                Instant::now() < deadline,
                "the catalogue was never asked for"
            );
            thread::sleep(Duration::from_millis(2));
        }
        self.server_answers_applied();
    }

    fn list(&mut self, what: &str, mut done: impl FnMut(&Library) -> bool) {
        self.until(what, |s, e| {
            matches!(e, Event::Library(_)) && done(&s.library)
        });
    }

    /// Ask for the block holding `index`, as the scrolled list does.
    fn row(&mut self, index: usize) -> Row {
        // Like the shell, ask again when a new Library replaces the rows.
        let mut asked = None;
        let deadline = Instant::now() + Duration::from_secs(20);
        while !self.rows.contains_key(&index) {
            let generation = self.library.generation;
            if asked != Some(generation) {
                asked = Some(generation);
                let block = index / 64 * 64;
                self.send("range", &generation.to_string(), "", block as f64);
            }
            match self.opened.events.try_recv() {
                Ok(event) => self.absorb(&event),
                Err(_) => thread::sleep(Duration::from_millis(2)),
            }
            assert!(
                Instant::now() < deadline,
                "timed out waiting for row {index}"
            );
        }
        self.rows[&index].clone()
    }

    /// Synced, with an open connection for lists to use. Opening one, even to this
    /// machine, can take longer than a sync allows when the machine is busy. The server
    /// isn't asked to help with a search after a failed sync.
    fn online(&mut self) {
        for _ in 0..6 {
            if !self.library.busy && self.library.error.is_empty() {
                return self.server_answers_applied();
            }
            if !self.library.busy {
                self.send("sync", "", "", 0.0);
            }
            self.within(Duration::from_secs(20), |s, e| {
                matches!(e, Event::Library(_)) && !s.library.busy
            });
        }
        panic!("never synced: {}", self.library.error);
    }

    /// Whatever the server answered before this has been applied. Notes of an Episode
    /// that isn't here are read by the same thread as lists, after them.
    fn server_answers_applied(&mut self) {
        self.asides += 1;
        let elsewhere = id(900_000 + self.asides);
        for _ in 0..6 {
            self.send("select", &elsewhere, "", 0.0);
            let notes = self.within(
                Duration::from_secs(20),
                |_, e| matches!(e, Event::Notes { id, notes } if *id == elsewhere && !notes.is_empty()),
            );
            if notes.is_some() {
                return;
            }
        }
        panic!("the server never answered");
    }

    fn quit(self) {
        self.send("quit", "", "", 0.0);
        let _ = self.opened.closed.recv_blocking();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn count(server: &Shared, route: &str) -> usize {
    server
        .lock()
        .unwrap()
        .requests
        .get(route)
        .copied()
        .unwrap_or(0)
}

fn release(server: &Shared) {
    server.lock().unwrap().open_pages = usize::MAX;
}

/// The search still being asked about reaches the server on another thread, and can
/// get there after the local answer is on screen.
fn lists_asked(server: &Shared, expected: usize) {
    let s = server.lock().unwrap();
    let turn = s.turn.clone();
    let lists = |s: &Server| s.requests.get("/api/reads/filter").copied().unwrap_or(0);
    let (s, _) = turn
        .wait_timeout_while(s, Duration::from_secs(20), |s| lists(s) < expected)
        .unwrap();
    assert_eq!(lists(&s), expected, "lists the server was asked for");
}

fn answer_lists(server: &Shared) {
    let mut s = server.lock().unwrap();
    s.hold_lists = false;
    s.turn.notify_all();
}

/// Search is indexed on a background thread, as fast as the machine allows. Fail its
/// first batch, so every Episode is still waiting however long the test takes.
fn pause_indexing(db: &LocalDatabase) {
    db.connection()
        .execute_batch(
            "CREATE TRIGGER pause_indexing BEFORE DELETE ON episode_search_pending
             BEGIN SELECT RAISE(ABORT, 'paused by the test'); END;",
        )
        .unwrap();
}

/// No complete search ends before [`let_searches_end`], however fast the replica compares
/// text. Every Episode is waiting for indexing, and until then the list of them never gets
/// past the first one. It does for connections that can write: the session keeps
/// `query_only` for those that read lists. As in [`pause_indexing`], nothing is indexed.
/// Returns the Library's file.
fn hold_searches(db: &LocalDatabase) -> PathBuf {
    db.connection()
        .execute_batch(
            "CREATE TABLE search_held AS SELECT 1 AS held;
             DROP TABLE episode_search_pending;
             CREATE VIEW episode_search_pending AS
             WITH RECURSIVE
                hold(held) AS MATERIALIZED (
                    SELECT query_only AND EXISTS (SELECT 1 FROM search_held) FROM pragma_query_only),
                n(i, again) AS (
                    SELECT 1, 0 UNION ALL SELECT i + NOT held, held FROM n, hold
                    WHERE i < (SELECT max(rowid) FROM episode))
             SELECT i AS episode_rowid FROM n WHERE NOT again;
             CREATE TRIGGER pause_indexing INSTEAD OF DELETE ON episode_search_pending
             BEGIN SELECT RAISE(ABORT, 'paused by the test'); END;",
        )
        .unwrap();
    db.connection().path().unwrap().into()
}

/// For searches from now on. Those under way still see the Library as it was, and would never
/// end by themselves.
fn let_searches_end(library: &rusqlite::Connection) {
    library.execute("DELETE FROM search_held", []).unwrap();
}

/// Waits until nothing reads the Library as it was before the last change. While something
/// does, SQLite can't empty its log.
fn older_reads_ended(library: &rusqlite::Connection) {
    let deadline = Instant::now() + Duration::from_secs(20);
    let held_up = || {
        library.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| {
            r.get::<_, bool>(0)
        })
    };
    while held_up().unwrap() {
        assert!(Instant::now() < deadline, "a search is still running");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn whole_library_is_usable_before_the_replica_exists_and_hands_over_in_place() {
    let (origin, server) = serve(5_000);
    let mut s = Session::connect(&origin);
    s.list("server list", |l| l.total == 5_000);
    assert!(s.library.busy);
    assert_eq!(s.library.rows[0].id, id(0));
    s.settled(&server);

    // Far past any page the replica has, straight there.
    let before = count(&server, "/api/reads/filter");
    assert_eq!(s.row(4_321).id, id(4_321));
    assert_eq!(s.row(230).id, id(230));
    assert_eq!(count(&server, "/api/reads/filter") - before, 2);
    assert!(server.lock().unwrap().largest <= 200);

    assert!(s.library.items.iter().any(|i| i.key == "pod-1"));

    // Search reaches Episodes the replica hasn't seen.
    s.send("search", "", "rare comet", 0.0);
    s.list("search", |l| l.query == "rare comet" && l.total == 50);
    assert!(s.library.busy);
    assert_eq!(s.library.rows[3].id, id(307));
    s.send("search", "", "", 0.0);
    s.list("all again", |l| l.query.is_empty() && l.total == 5_000);

    // Notes and playback of an Episode that is no Entry and isn't here.
    let generation = s.library.generation.to_string();
    s.row(4_000);
    s.send("select", &id(4_000), &generation, 4_000.0);
    s.until(
        "notes",
        |_, e| matches!(e, Event::Notes { id: i, notes } if *i == id(4_000) && notes == "Notes for 4000"),
    );
    s.send("play", &id(4_000), "", 0.0);
    s.until("player", |s, _| s.player.id == id(4_000));
    assert_eq!(s.player.title, title(4_000));

    // The edit reaches the server while the import is still held up.
    s.send("star", &id(4_000), "", 1.0);
    s.list("star shown", |l| l.undo_title.as_deref() == Some("Star"));
    assert!(s.row(4_000).starred);
    let revision = s.library.revision;

    release(&server);
    s.list("handover", |l| !l.busy);
    assert_eq!(s.library.total, 5_000);
    assert_eq!(s.library.selection, 4_000);
    assert_eq!(s.library.revision, revision);
    assert_eq!(s.player.id, id(4_000));
    let asked = count(&server, "/api/reads/filter");
    assert_eq!(s.row(2_500).id, id(2_500));
    assert!(s.row(4_000).starred);
    assert_eq!(count(&server, "/api/reads/filter"), asked, "now local");
    assert!(server.lock().unwrap().state.episode_states[&id(4_000)].starred);
    s.quit();
}

#[test]
fn an_undisturbed_handover_keeps_the_generation_and_every_loaded_row() {
    let (origin, server) = serve(1_000);
    let mut s = Session::connect(&origin);
    s.list("server list", |l| l.total == 1_000);
    s.settled(&server);
    s.row(700);
    s.send("select", &id(700), &s.library.generation.to_string(), 700.0);
    let (generation, revision) = (s.library.generation, s.library.revision);
    release(&server);
    s.list("handover", |l| !l.busy);
    assert_eq!(s.library.generation, generation);
    assert_eq!(s.library.revision, revision);
    assert_eq!(s.library.selection, 700);
    assert_eq!(s.rows[&700].id, id(700));
    assert_eq!(s.row(900).id, id(900));
    s.quit();
}

/// New Episodes come to the top and a Podcast is unsubscribed while the import runs.
#[test]
fn a_list_never_mixes_up_its_rows_while_the_server_changes() {
    let (origin, server) = serve(2_000);
    server.lock().unwrap().second = Some(Subscription {
        id: "pod-2".into(),
        feed_url: "https://example.test/other".into(),
        ..podcast()
    });
    let mut s = Session::connect(&origin);
    s.list("server list", |l| l.total == 2_000);
    s.settled(&server);
    s.row(1_234);
    let generation = s.library.generation.to_string();
    s.send("select", &id(1_234), &generation, 1_234.0);

    // Within a generation, no row becomes another and none is there twice.
    let mut seen: HashMap<(u64, usize), String> = HashMap::new();
    let mut check = |s: &Session| {
        let mut ids: Vec<_> = s.rows.values().map(|row| &row.id).collect();
        ids.sort();
        assert!(ids.windows(2).all(|two| two[0] != two[1]), "a row twice");
        for (index, row) in &s.rows {
            let place = (s.library.generation, *index);
            assert_eq!(seen.entry(place).or_insert(row.id.clone()), &row.id);
        }
    };
    for (pages, row) in [(2, 700), (5, 1_500), (8, 64)] {
        {
            let mut server = server.lock().unwrap();
            server.later += 3;
            if pages == 5 {
                server.second.as_mut().unwrap().unsubscribed_at = Some(9);
            }
            server.open_pages = pages;
        }
        // Rows that were not loaded before, from the server's list as it is now.
        s.row(row);
        check(&s);
        s.within(Duration::from_millis(100), |s, _| {
            check(s);
            false
        });
    }
    release(&server);
    s.until("handover", |s, e| {
        check(s);
        matches!(e, Event::Library(_)) && !s.library.busy
    });
    let expected: Vec<_> = server.lock().unwrap().all().map(id).collect();
    assert_eq!(expected.len(), 1_808);
    s.until("the last list", |s, _| {
        check(s);
        s.library.total == expected.len()
    });
    for (index, expected) in expected.iter().enumerate() {
        assert_eq!(&s.row(index).id, expected);
        check(&s);
    }
    assert_eq!(expected[s.library.selection], id(1_234), "still selected");
    s.quit();
}

#[test]
fn a_stale_bulk_edit_reports_the_refresh_and_leaves_current_rows_untouched() {
    let (origin, server) = serve(1_000);
    let mut s = Session::connect(&origin);
    s.list("server list", |l| l.total == 1_000);
    s.settled(&server);
    for local in [false, true] {
        if local {
            release(&server);
            s.list("handover", |l| !l.busy);
        }
        let stale =
            json!({ "generation": s.library.generation.wrapping_sub(1), "ranges": [[0, 2]] });
        s.send("batch", "star", &stale.to_string(), 0.0);
        s.until(
            "stale selection warning",
            |_, e| matches!(e, Event::Error { message } if message.contains("list changed")),
        );
        assert!(!s.row(0).starred);
        assert!(!s.row(1).starred);
        assert!(s.library.undo_title.is_none());
    }
    s.quit();
}

#[test]
fn edits_and_bulk_edits_during_the_import_reach_the_server_between_pages() {
    let (origin, server) = serve(2_000);
    let mut s = Session::connect(&origin);
    s.list("server list", |l| l.total == 2_000);
    s.settled(&server);
    let selection = json!({ "generation": s.library.generation, "ranges": [[1_000, 1_300]] });
    s.send("batch", "star", &selection.to_string(), 0.0);
    s.until("batch", |s, _| s.library.undo_title.is_some());
    assert_eq!(s.library.total, 2_000);
    assert!(s.row(1_299).starred);
    assert!(!s.row(1_300).starred);

    // One more page is enough to send them. The import is far from done.
    server.lock().unwrap().open_pages = 2;
    let deadline = Instant::now() + Duration::from_secs(10);
    while server.lock().unwrap().operations.len() < 300 {
        assert!(Instant::now() < deadline, "edits were held until the end");
        thread::sleep(Duration::from_millis(5));
    }
    assert!(count(&server, "/api/library/changes") < 10);

    // Undo them all, still ahead of the replica.
    s.send("undo", "", "", 0.0);
    s.until("undone", |s, _| s.library.undo_title.is_none());
    assert!(!s.row(1_299).starred);
    release(&server);
    s.list("done", |l| !l.busy);
    assert!(!s.row(1_100).starred);
    s.quit();
}

/// The server says so, and the import asks for them after the page it is at.
#[test]
fn edits_from_elsewhere_show_before_the_import_ends() {
    let (origin, server) = serve(2_000);
    server.lock().unwrap().live = true;
    let mut s = Session::connect(&origin);
    s.list("server list", |l| l.total == 2_000);
    s.settled(&server);
    assert!(!s.row(5).starred);
    let told = |times| {
        let deadline = Instant::now() + Duration::from_secs(20);
        while count(&server, "/api/live") < times {
            assert!(Instant::now() < deadline, "nobody listens");
            thread::sleep(Duration::from_millis(2));
        }
    };
    told(1);
    {
        let mut server = server.lock().unwrap();
        let star = json!({ "id": "other-1", "deviceId": "other", "sequence": 1, "recordedAt": 1,
            "change": { "_tag": "SetStar", "episodeId": id(5), "starred": true } });
        let star: Operation = serde_json::from_value(star).unwrap();
        server.state = apply_operations(&server.state, std::slice::from_ref(&star), None).state;
        server.operations.push(star);
    }
    told(2);
    // The session has heard of it as well once it has answered this.
    s.server_answers_applied();
    server.lock().unwrap().open_pages = 2;
    let deadline = Instant::now() + Duration::from_secs(20);
    while !s.row(5).starred {
        assert!(Instant::now() < deadline, "only after the import");
        s.within(Duration::from_millis(5), |_, _| false);
    }
    assert!(s.library.busy, "still importing");
    release(&server);
    s.list("done", |l| !l.busy);
    assert!(s.row(5).starred);
    s.quit();
}

#[test]
fn playlists_show_and_play_entries_ahead_of_their_catalogue() {
    let (origin, server) = serve(3_000);
    server.lock().unwrap().state = state(&(2_000..2_200).collect::<Vec<_>>());
    let mut s = Session::connect(&origin);
    s.list("state", |l| {
        l.items.iter().any(|i| i.key == "default" && i.count == 200)
    });
    s.send("browse", "playlist", "default", 0.0);
    s.list("entries", |l| l.key == "default" && l.total == 200);
    assert_eq!(s.row(0).title, title(2_000));
    assert_eq!(s.row(199).title, title(2_199));
    s.send("play", &id(2_150), "default", 0.0);
    s.until("player", |s, _| s.player.id == id(2_150));
    release(&server);
    s.list("handover", |l| !l.busy);
    assert_eq!((s.library.total, s.library.key.as_str()), (200, "default"));
    assert_eq!(s.row(199).title, title(2_199));
    s.quit();
}

#[test]
fn history_keeps_the_same_500_rows_through_catalogue_handover() {
    let (origin, server) = serve(1_000);
    let mut initial = state(&[]);
    initial.playlists[0].rewind_history = true;
    initial.playlists[0].history = (0..502)
        .rev()
        .map(|i| HistoryItem {
            episode_id: id(i),
            finished_at: i as i64,
            followed_by: None,
        })
        .collect();
    server.lock().unwrap().state = initial;
    let mut s = Session::connect(&origin);
    s.settled(&server);
    s.send("browse", "history", "default", 0.0);
    s.list("history", |l| l.scope == "history" && l.total > 0);
    assert_eq!(s.library.total, 500);
    assert_eq!(s.row(0).id, id(501));
    assert_eq!(s.row(499).id, id(2));
    release(&server);
    s.list("handover", |l| !l.busy);
    assert_eq!(s.library.total, 500);
    assert_eq!(s.row(499).id, id(2));
    s.quit();
}

#[test]
fn an_older_server_pages_forward_and_answers_the_top_of_every_list() {
    let (origin, server) = serve(3_000);
    server.lock().unwrap().old = true;
    let mut s = Session::connect(&origin);
    s.list("server list", |l| l.total == 3_000);
    assert_eq!(s.row(250).id, id(250));
    assert_eq!(s.row(1_000).id, id(1_000));
    assert_eq!(s.row(10).id, id(10));
    s.send("search", "", "rare", 0.0);
    s.list("search", |l| l.query == "rare" && l.total == 30);
    release(&server);
    s.list("done", |l| !l.busy);
    assert_eq!(s.library.total, 30);
    s.quit();
}

#[test]
fn a_failing_list_falls_back_to_the_replica_and_failed_blocks_can_be_retried() {
    let (origin, server) = serve(2_000);
    server.lock().unwrap().lists_fail = true;
    server.lock().unwrap().open_pages = 1;
    let mut s = Session::connect(&origin);
    s.list("partial replica", |l| l.total == PAGE);
    assert!(s.library.busy);
    assert_eq!(s.row(150).id, id(150));
    release(&server);
    s.list("whole replica", |l| !l.busy && l.total == 2_000);
    s.quit();

    let (origin, server) = serve(2_000);
    let mut s = Session::connect(&origin);
    s.list("server list", |l| l.total == 2_000);
    s.settled(&server);
    server.lock().unwrap().lists_fail = true;
    let generation = s.library.generation;
    s.send("range", &generation.to_string(), "", 1_024.0);
    s.until(
        "error",
        |_, e| matches!(e, Event::Rows { offset: 1_024, rows, error, .. } if rows.is_empty() && !error.is_empty()),
    );
    server.lock().unwrap().lists_fail = false;
    assert_eq!(s.row(1_030).id, id(1_030));
    s.quit();
}

#[test]
fn a_slow_server_shows_the_partial_replica_of_a_saved_profile_meanwhile() {
    let (origin, server) = serve(1_000);
    server.lock().unwrap().open_pages = 1;
    let mut s = Session::connect(&origin);
    s.list("server list", |l| l.total == 1_000);
    s.row(100);
    s.send("play", &id(900), "", 0.0);
    s.until("player", |s, _| s.player.id == id(900));
    let deadline = Instant::now() + Duration::from_secs(10);
    while count(&server, "/api/library/changes") < 2 {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(5));
    }
    let dir = s.dir.clone();
    s.send("quit", "", "", 0.0);
    let _ = s.opened.closed.recv_blocking();

    // Interrupted import, same profile, and now the server takes three seconds.
    server.lock().unwrap().list_delay = Duration::from_secs(3);
    let mut s = Session::open(dir);
    let launched = Instant::now();
    s.send("start", "", "", 0.0);
    s.list("partial", |l| l.total == PAGE);
    assert!(launched.elapsed() < Duration::from_millis(2_900));
    s.until("resumable player", |s, _| s.player.title == title(900));
    s.list("whole list", |l| l.total == 1_000);
    assert!(s.library.busy);
    release(&server);
    s.list("done", |l| !l.busy && l.total == 1_000);
    s.quit();
}

fn populated_replica(total: usize, pending: bool) -> (Session, Shared) {
    seeded_replica(total, pending, |_| {}, |_| {})
}

fn seeded_replica(
    total: usize,
    pending: bool,
    before: impl FnOnce(&LocalDatabase),
    after: impl FnOnce(&mut LocalDatabase),
) -> (Session, Shared) {
    let (origin, server) = serve(total);
    let dir = std::env::temp_dir().join(format!("podlist-browse-{}", uuid::Uuid::new_v4()));
    let base = profile_dir(&dir, &origin);
    std::fs::create_dir_all(&base).unwrap();
    let mut db = LocalDatabase::open(base.join("library.sqlite")).unwrap();
    db.upsert_subscriptions(&[podcast()]).unwrap();
    if pending {
        db.set_meta("deferSearch", "1").unwrap();
    }
    before(&db);
    // The same rows `episode` makes, without thousands of separate upserts.
    db.connection()
        .execute(
            "WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i + 1 < ?1),
                r AS (SELECT i, CASE WHEN i % 100 = 7 THEN 'Rare comet ' ELSE 'Episode ' END || i AS t
                      FROM n)
             INSERT INTO episode (id, subscription_id, guid, title, title_folded, description,
                description_folded, published, duration, audio_url)
             SELECT printf('ep-%06d', i), 'pod-1', 'g-' || i, t, lower(t), 'Notes for ' || i,
                'notes for ' || i, 2000000000000 - i * 1000, 1800,
                'http://127.0.0.1:9/' || i || '.mp3' FROM r",
            [total as i64],
        )
        .unwrap();
    db.delete_meta("deferSearch").unwrap();
    after(&mut db);
    db.save_state(&state(&[])).unwrap();
    db.set_meta("libraryCursor", &total.to_string()).unwrap();
    db.set_meta("userCursor", "1").unwrap();
    db.set_meta("librarySyncCompleted", "true").unwrap();
    drop(db);
    release(&server);

    let mut s = Session::open(dir);
    s.send("connect", "", &origin, 0.0);
    s.list("first block", |l| l.total == total);
    (s, server)
}

#[test]
fn a_large_search_shows_matches_before_the_complete_count() {
    let (mut s, server) = seeded_replica(120_000, true, |_| {}, |db| pause_indexing(db));
    server.lock().unwrap().stuck = "episode".into();
    s.send("search", "", "episode", 0.0);
    s.list("initial matches", |l| {
        l.query == "episode" && !l.rows.is_empty()
    });
    assert_eq!(s.library.rows[0].id, id(0));
    assert!(s.library.search_preview);
    let generation = s.library.generation;
    assert!(
        s.library.total < 118_800,
        "waited for all {} matches",
        s.library.total
    );
    s.list("all matches", |l| {
        l.query == "episode" && l.total == 118_800
    });
    assert!(!s.library.search_preview);
    assert_eq!(s.library.generation, generation);
    assert_eq!(s.row(118_799).id, id(119_999));
    assert_eq!(count(&server, "/api/reads/filter"), 0);
    // First match is outside the initial 2,048. Do not wait for the count.
    s.send("search", "", "3100", 0.0);
    s.list("older prefix", |l| l.query == "3100" && l.total > 0);
    assert_eq!(s.library.rows[0].id, id(3100));
    assert!(
        s.library.search_preview,
        "waited for the complete older result"
    );
    let older = s.library.generation;
    s.list("older count", |l| l.query == "3100" && !l.search_preview);
    assert_eq!(s.library.generation, older);
    assert_eq!(
        s.library.total,
        (0..120_000)
            .filter(|n| n.to_string().contains("3100"))
            .count()
    );
    assert_eq!(count(&server, "/api/reads/filter"), 0);
    // Older than any prefix, so the server is asked too. Here the replica answers first.
    s.online();
    server.lock().unwrap().hold_lists = true;
    s.send("search", "", "119999", 0.0);
    s.list("old hit outside recent results", |l| {
        l.query == "119999" && l.total > 0
    });
    assert_eq!(s.library.rows[0].id, id(119_999));
    assert!(!s.library.search_preview, "the server hasn't answered");
    assert_eq!(s.library.total, 1);
    lists_asked(&server, 1);
    // The server's answer is too late to turn the complete result into a preview.
    let complete = s.library.generation;
    answer_lists(&server);
    s.server_answers_applied();
    assert!(!s.library.search_preview);
    assert_eq!(s.library.generation, complete);
    assert_eq!(s.library.total, 1);
    // A failed assist must leave the local query running.
    server.lock().unwrap().lists_fail = true;
    s.send("search", "", "119998", 0.0);
    s.list("local fallback", |l| l.query == "119998" && l.total > 0);
    assert_eq!(s.library.rows[0].id, id(119_998));
    assert!(!s.library.search_preview);
    lists_asked(&server, 2);
    s.server_answers_applied();
    assert_eq!(s.library.rows[0].id, id(119_998));
    assert_eq!(s.library.total, 1);
    assert!(!s.library.search_preview);
    assert!(s.errors.is_empty());
    s.quit();
}

#[test]
fn an_older_match_from_the_server_shows_while_the_replica_is_still_looking() {
    let (text, missing) = ("harbour", "lighthouse");
    let mut file = PathBuf::new();
    let (mut s, server) = seeded_replica(
        30_000,
        true,
        |_| {},
        |db| {
            // Past the newest Episodes, which are looked through before asking.
            db.connection()
                .execute(
                    "UPDATE episode SET description_folded = 'a harbour' WHERE id = ?1",
                    [id(29_000)],
                )
                .unwrap();
            file = hold_searches(db);
        },
    );
    s.online();
    server.lock().unwrap().noted = Some((text.into(), 29_000));
    s.send("search", "", text, 0.0);
    s.list("the server's match", |l| l.query == text && l.total > 0);
    assert_eq!(s.library.rows[0].id, id(29_000));
    assert_eq!(s.library.total, 1);
    assert!(s.library.search_preview, "the replica can't have finished");
    lists_asked(&server, 1);

    // A failure isn't an answer: the list keeps waiting for the replica.
    server.lock().unwrap().lists_fail = true;
    s.send("search", "", missing, 0.0);
    s.list("still looking", |l| l.query == missing && l.busy);
    lists_asked(&server, 2);
    s.server_answers_applied();
    assert!(s.library.query == missing && s.library.busy);
    assert_eq!(s.library.total, 0);
    assert!(s.errors.is_empty());

    // Leaving stops looking, and the next search is answered as usual.
    let library = rusqlite::Connection::open(file).unwrap();
    let_searches_end(&library);
    s.send("search", "", "episode", 0.0);
    s.list("next search", |l| l.query == "episode" && l.total == 29_700);
    lists_asked(&server, 2);
    older_reads_ended(&library);
    s.quit();
}

#[test]
fn a_large_replica_opens_at_once_and_keeps_its_place_as_the_order_arrives() {
    let total = 30_000;
    let (mut s, server) = populated_replica(total, false);
    assert_eq!(s.library.rows[0].id, id(0));
    assert_eq!(s.row(29_999).id, id(29_999));
    // Reading the row may have taken the news of that already.
    if s.library.busy {
        s.list("synced", |l| !l.busy);
    }
    assert_eq!(count(&server, "/api/reads/filter"), 0, "all local");

    // The whole order answers ranges, type to select and bulk edits.
    s.row(20_000);
    let key = json!([s.library.generation, 1, 0]).to_string();
    s.send("titleJump", &key, "episode 299", 25_000.0);
    s.until("title", |_, e| matches!(e, Event::TitleMatch { .. }));
    let selection = json!({ "generation": s.library.generation, "ranges": [[29_000, 29_010]] });
    s.send("batch", "star", &selection.to_string(), 0.0);
    s.until("batch", |s, _| s.library.undo_title.is_some());
    assert!(s.row(29_009).starred);
    assert!(!s.row(29_010).starred);

    // Counts follow in the background.
    s.until("counts", |s, _| {
        s.library
            .items
            .iter()
            .any(|i| i.key == "pod-1" && i.count == total)
    });

    s.send("search", "", "rare", 0.0);
    s.list("recent hits", |l| l.query == "rare" && l.search_preview);
    assert_eq!(s.library.rows[0].id, id(7));
    let all = json!({"generation": s.library.generation, "ranges": [[0, s.library.total]], "allMatches": true});
    s.send("batch", "star", &all.to_string(), 0.);
    s.list("search", |l| l.query == "rare" && l.total == 300);
    assert!(!s.library.search_preview);
    s.list("star all", |l| {
        l.query == "rare" && l.rows.first().is_some_and(|r| r.starred)
    });
    assert!(s.row(299).starred, "only the preview was starred");
    s.quit();
}

#[test]
fn a_state_filtered_view_drops_an_episode_once_the_server_knows_it_was_played() {
    let (origin, server) = serve(1_000);
    let mut s = Session::connect(&origin);
    s.list("server list", |l| l.total == 1_000);
    s.send(
        "saveView",
        "",
        &json!({ "id": "unplayed", "name": "Unplayed", "filter": { "played": "unplayed" },
            "sort": "publishedDesc" })
        .to_string(),
        0.0,
    );
    let view = {
        s.until("view", |s, _| {
            s.library.items.iter().any(|i| i.scope == "view")
        });
        let item = s.library.items.iter().find(|i| i.scope == "view");
        item.unwrap().key.clone()
    };
    s.send("browse", "view", &view, 0.0);
    s.list("view list", |l| l.key == view && l.total == 1_000);
    s.send("played", &id(5), "", 1.0);
    s.until("shown played", |s, _| {
        s.library.total == 1_000 && s.rows.get(&5).is_some_and(|r| r.played)
    });
    server.lock().unwrap().open_pages = 1;
    s.list("dropped", |l| l.total == 999);
    assert!(s.library.busy);
    assert_eq!(s.row(5).id, id(6));
    assert!(
        server
            .lock()
            .unwrap()
            .operations
            .iter()
            .any(|o| matches!(o.change, Change::MarkPlayed { .. }))
    );
    s.quit();
}

#[test]
fn a_view_edited_while_its_list_is_on_the_way_never_shows_the_old_filter() {
    let (origin, server) = serve(1_000);
    let mut s = Session::connect(&origin);
    s.list("server list", |l| l.total == 1_000);
    let save = |text: &str| {
        json!({ "id": "words", "name": "Words", "filter": { "text": text },
            "sort": "publishedDesc" })
        .to_string()
    };
    s.send("saveView", "", &save("rare"), 0.0);
    s.until("view", |s, _| {
        s.library.items.iter().any(|i| i.scope == "view")
    });
    let item = s.library.items.iter().find(|i| i.scope == "view");
    let view = item.unwrap().key.clone();
    server.lock().unwrap().list_delay = Duration::from_millis(600);
    let asked = count(&server, "/api/reads/filter");
    s.send("browse", "view", &view, 0.0);
    let deadline = Instant::now() + Duration::from_secs(10);
    while count(&server, "/api/reads/filter") == asked {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(5));
    }
    let edited = save("episode").replace("words", &view);
    s.send("saveView", &view, &edited, 0.0);
    s.list("edited view", |l| {
        assert_ne!(l.total, 10, "the old filter's answer was shown");
        l.key == view && l.total == 990
    });
    assert!(s.library.busy);
    assert_eq!(s.row(7).id, id(8));
    s.quit();
}

#[test]
fn a_slow_search_never_holds_up_the_next_list() {
    let (origin, server) = serve(3_000);
    server.lock().unwrap().stuck = "xy".into();
    let mut s = Session::connect(&origin);
    s.list("server list", |l| l.total == 3_000);
    s.settled(&server);
    for query in ["xy", "xyz"] {
        s.send("search", "", query, 0.0);
        s.until("a search under way", |s, _| s.library.query == query);
    }
    let left = Instant::now();
    s.send("search", "", "rare", 0.0);
    s.list("next search", |l| l.query == "rare" && l.total == 30);
    s.send("search", "", "", 0.0);
    s.list("whole list", |l| l.query.is_empty() && l.total == 3_000);
    assert_eq!(s.row(2_900).id, id(2_900));
    assert!(left.elapsed() < Duration::from_secs(4));
    s.quit();
}

#[cfg(feature = "title-preview")]
#[test]
fn offline_title_matches_follow_ids_when_notes_insert_newer_hits() {
    let (mut s, server) = seeded_replica(
        120_000,
        true,
        |db| {
            podlist_core::storage::schema::enable_title_preview(db.connection()).unwrap();
        },
        |db| {
            db.connection()
                .execute_batch(
                    "UPDATE episode SET title='Needle', title_folded='needle'
                    WHERE id IN ('ep-020000','ep-040000');
                 UPDATE episode SET description='Needle', description_folded='needle'
                    WHERE id IN ('ep-010000','ep-030000');
                 UPDATE episode SET description='Footnote', description_folded='footnote'
                    WHERE id='ep-060000';
                 BEGIN;
                 DELETE FROM episode WHERE id='ep-020000';
                 ROLLBACK;",
                )
                .unwrap();
            assert_eq!(
                db.title_search_ids("Needle podcast", 5).unwrap(),
                [id(20_000), id(40_000)]
            );

            assert!(db.title_search_ids("20000", 5).unwrap().is_empty());
            pause_indexing(db);
        },
    );
    server.lock().unwrap().lists_fail = true;
    // A selection only counts in the list it was made in. If the complete result comes first,
    // search again.
    for attempt in 1.. {
        s.send("search", "", "needle", 0.);
        s.list("titles", |l| l.query == "needle" && l.title_preview);
        assert_eq!(s.library.total, 2);
        assert_eq!(s.row(0).id, id(20_000));
        assert_eq!(s.row(1).id, id(40_000));
        let generation = s.library.generation;
        s.send("select", &id(40_000), &generation.to_string(), 1.);
        let selection = json!({"generation": generation, "ranges": [[0,1]]});
        s.send("batch", "star", &selection.to_string(), 0.);
        s.list("complete", |l| l.query == "needle" && !l.search_preview);
        assert_eq!(s.library.total, 4);
        if s.library.selection == 3 || attempt == 10 {
            break;
        }
        s.send("search", "", "", 0.);
        s.list("no search", |l| l.query.is_empty() && !l.rows.is_empty());
    }
    assert_eq!(s.library.selection, 3);
    assert_eq!(s.library.title_positions, [1, 3]);
    if !s.library.rows.iter().any(|r| r.starred) {
        s.list("star", |l| l.rows.iter().any(|r| r.starred));
    }
    assert!(!s.row(0).starred);
    assert!(s.row(1).starred);
    assert!(!s.row(2).starred);
    assert!(!s.row(3).starred);
    assert_eq!(count(&server, "/api/reads/filter"), 0);
    s.send("search", "", "footnote", 0.);
    s.list("notes only", |l| l.query == "footnote" && l.total == 1);
    assert_eq!(s.row(0).id, id(60_000));
    assert!(!s.library.search_preview);

    s.send("search", "", "needle", 0.);
    s.list("titles again", |l| l.query == "needle" && l.title_preview);
    let all = json!({"generation": s.library.generation, "ranges": [[0,2]], "allMatches": true});
    s.list("full results again", |l| {
        l.query == "needle" && l.total == 4
    });
    // Simulate an action queued by the shell just before the final result was published.
    s.send("batch", "star", &all.to_string(), 0.);
    s.list("all four starred", |l| {
        l.rows.len() == 4 && l.rows.iter().all(|r| r.starred)
    });
    assert!(s.errors.is_empty());
    s.quit();
}

#[cfg(feature = "title-preview")]
#[test]
fn title_preview_uses_podcast_names_and_skips_populated_libraries() {
    for fresh in [true, false] {
        let mut db = LocalDatabase::open_in_memory().unwrap();
        db.upsert_subscriptions(&[podcast()]).unwrap();
        if fresh {
            podlist_core::storage::schema::enable_title_preview(db.connection()).unwrap();
        }
        db.upsert_episodes(&[episode(0), episode(1)]).unwrap();
        podlist_core::storage::schema::enable_title_preview(db.connection()).unwrap();
        let hits = db.title_search_ids("Podcast", 2).unwrap();
        if fresh {
            assert_eq!(hits, [id(0), id(1)]);
            db.connection()
                .execute("DELETE FROM episode WHERE id=?1", [id(0)])
                .unwrap();
            assert_eq!(db.title_search_ids("Episode", 2).unwrap(), [id(1)]);
        } else {
            assert!(hits.is_empty());
        }
    }
}

#[test]
fn a_sync_retry_preserves_a_provisional_search_generation() {
    let (mut s, _server) = populated_replica(120_000, true);
    if s.library.busy {
        s.list("initial sync", |l| !l.busy);
    }
    s.send("search", "", "episode", 0.);
    s.list("preview", |l| l.query == "episode" && l.search_preview);
    let generation = s.library.generation;
    // A retry can land after Select All and before the full order arrives.
    s.send("sync", "", "", 0.);
    s.list("sync status", |l| l.busy);
    assert_eq!(s.library.generation, generation);
    if s.library.search_preview {
        s.list("final matches", |l| {
            l.query == "episode" && !l.search_preview
        });
    }
    assert_eq!(s.library.total, 118_800);
    assert_eq!(s.library.generation, generation);
    s.quit();
}
