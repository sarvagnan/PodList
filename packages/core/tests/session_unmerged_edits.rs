//! Played and Starred in the desktop session's list while the server's State hasn't been
//! merged yet, against an in-process server over HTTP that holds back its State.
//!
//! Nothing may reach the server before that merge, and what is undone must leave the whole
//! State as it was, not only what a row shows.
//!
//! Every list the session sends is checked, not only the last: rows may only ever go from
//! what was shown before to what is expected next.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use podlist_core::automation::{Endpoint, PROTOCOL_VERSION, bridge_endpoint};
use podlist_core::domain::reducer::apply_operations;
use podlist_core::domain::types::{
    Change, Entry, EpisodeState, HistoryItem, Operation, Placement, PlaybackSettings, Played,
    PlayedSource, State,
};
use podlist_core::session::{
    Command, Episode, Event, Library as Listed, OpenedRustSession, RustSession, SessionBackend,
    SessionConfig,
};
use podlist_core::storage::order::{BLOCK_SIZE, PAGE_SIZE};
use podlist_core::storage::{EpisodeListQuery, LocalDatabase};
use podlist_core::sync::{SyncClient, SyncError, SyncTransport};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// For a failure only. A busy computer can take many seconds over one new connection,
/// and a sync makes one each time.
const PATIENCE: Duration = Duration::from_secs(60);

/// Played and Starred.
type Facts = (bool, bool);
const NONE: Facts = (false, false);
const PLAYED: Facts = (true, false);
const STARRED: Facts = (false, true);
const BOTH: Facts = (true, true);

/// What a request for the State gets.
#[derive(Default, Clone, Copy, PartialEq)]
enum Gate {
    #[default]
    Held,
    Failing,
    Open,
}

#[derive(Default)]
struct Library {
    episodes: usize,
    state: State,
    operations: Vec<Operation>,
    gate: Gate,
    /// The State was sent at least once.
    sent: bool,
    /// Edits that came before that.
    early: usize,
    push_fails: bool,
    /// Whether the catalogue can be read too.
    catalogue: bool,
    lists_fail: bool,
    /// Nothing is answered at all.
    down: bool,
    /// Lists wait this long for an answer.
    lists_take: Duration,
    lists: usize,
    /// Most Episodes asked about by ID at once, and how many times.
    named: (usize, usize),
}

#[derive(Default)]
struct Server {
    library: Mutex<Library>,
    opened: Condvar,
}

fn id(i: usize) -> String {
    format!("ep-{i:05}")
}

fn title(i: usize) -> String {
    format!("Episode {i}")
}

fn row(state: &State, i: usize) -> Value {
    let (played, starred) = facts_in(state, i);
    json!({ "id": id(i), "subscriptionId": "pod", "podcast": "Podcast", "title": title(i),
        "published": 1_000_000 - i, "duration": null, "artworkUrl": null,
        "played": played, "starred": starred })
}

fn state_of(i: usize, (played, starred): Facts) -> EpisodeState {
    EpisodeState {
        episode_id: id(i),
        played: played.then_some(Played {
            at: 1,
            source: PlayedSource::User {},
        }),
        starred,
    }
}

fn facts_in(state: &State, i: usize) -> Facts {
    state
        .episode_states
        .get(&id(i))
        .map_or(NONE, |f| (f.played.is_some(), f.starred))
}

impl Server {
    fn answer(&self, route: &str, body: &Value, hold: bool) -> (u16, Value) {
        let mut library = self.library.lock().unwrap();
        let value = match route {
            "/api/devices" => body.clone(),
            "/api/sync/push" => {
                let sent: Vec<Operation> =
                    serde_json::from_value(body["operations"].clone()).unwrap();
                if library.push_fails {
                    return (503, json!({}));
                }
                if !library.sent {
                    library.early += sent.len();
                }
                let known: Vec<_> = library.operations.iter().map(|o| o.id.clone()).collect();
                let new = sent.into_iter().filter(|o| !known.contains(&o.id));
                let new: Vec<_> = new.collect();
                library.state = apply_operations(&library.state, &new, None).state;
                library.operations.extend(new);
                json!({ "cursor": library.operations.len() + 1, "accepted": 1 })
            }
            "/api/sync/pull" => {
                if hold {
                    let held = |l: &mut Library| l.gate == Gate::Held;
                    library = self.opened.wait_while(library, held).unwrap();
                    if library.gate == Gate::Failing {
                        return (503, json!({}));
                    }
                }
                library.sent = true;
                json!({ "cursor": library.operations.len() + 1, "snapshot": library.state,
                    "operations": [] })
            }
            "/api/reads/filter" => {
                library.lists += 1;
                let wait = library.lists_take;
                if !wait.is_zero() {
                    drop(library);
                    thread::sleep(wait);
                    library = self.library.lock().unwrap();
                }
                if library.lists_fail {
                    return (503, json!({}));
                }
                let text = body["filter"]["text"].as_str().unwrap_or("").to_lowercase();
                let unplayed = body["filter"]["played"].is_string();
                let found: Vec<usize> = (0..library.episodes)
                    .filter(|&i| title(i).to_lowercase().contains(&text))
                    .filter(|&i| !unplayed || !facts_in(&library.state, i).0)
                    .collect();
                let (total, offset) = (found.len(), body["offset"].as_u64().unwrap_or(0));
                let offset = usize::try_from(offset).unwrap();
                let shown = found.iter().skip(offset).take(PAGE_SIZE);
                let rows: Vec<_> = shown.map(|&i| row(&library.state, i)).collect();
                json!({ "items": rows, "total": total, "offset": offset, "continuation": null,
                    "cursors": { "state": library.operations.len() + 1, "library": total } })
            }
            "/api/reads/episodes" => {
                let ids: Vec<String> = serde_json::from_value(body["ids"].clone()).unwrap();
                library.named = (library.named.0.max(ids.len()), library.named.1 + 1);
                let rows = ids.iter().map(|id| id[3..].parse().unwrap());
                json!(rows.map(|i| row(&library.state, i)).collect::<Vec<_>>())
            }
            "/api/library/changes" if library.catalogue => {
                let rows = 0..library.episodes;
                json!({ "cursor": library.episodes, "more": false,
                    "subscriptions": [{ "id": "pod", "feedUrl": "http://127.0.0.1:9/feed",
                        "title": "Podcast", "subscribedAt": 0 }],
                    "episodes": rows.map(|i| json!({ "id": id(i), "subscriptionId": "pod",
                        "guid": id(i), "title": title(i), "description": "",
                        "published": 1_000_000 - i, "audioUrl": "http://127.0.0.1:9/a.mp3",
                        "chapters": [] })).collect::<Vec<_>>() })
            }
            // Without the catalogue, the server's list stays on screen.
            _ => return (503, json!({})),
        };
        (200, value)
    }

    fn respond(&self, stream: TcpStream) -> std::io::Result<()> {
        let mut reader = BufReader::new(stream.try_clone()?);
        let mut out = stream;
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line)? == 0 {
                return Ok(());
            }
            let path = line.split_whitespace().nth(1).unwrap_or("").to_owned();
            let mut length = 0;
            loop {
                let mut header = String::new();
                if reader.read_line(&mut header)? == 0 || header == "\r\n" {
                    break;
                }
                if let Some((name, value)) = header.split_once(':')
                    && name.eq_ignore_ascii_case("content-length")
                {
                    length = value.trim().parse().unwrap_or(0);
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body)?;
            let body = serde_json::from_slice(&body).unwrap_or_default();
            let route = path.split('?').next().unwrap();
            if self.library.lock().unwrap().down {
                return Ok(());
            }
            let (status, value) = self.answer(route, &body, true);
            let text = value.to_string();
            write!(
                out,
                "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nX-PodList-Pairing: paired\r\n\r\n{text}",
                text.len()
            )?;
            out.flush()?;
        }
    }
}

/// The same server, without the hold on its State.
struct Unheld(Arc<Server>);

impl SyncTransport for Unheld {
    fn request(&self, _: &str, path: &str, body: Option<&str>) -> Result<String, SyncError> {
        let body = body.map_or(Value::Null, |b| serde_json::from_str(b).unwrap());
        let route = path.split('?').next().unwrap();
        match self.0.answer(route, &body, false) {
            (200, value) => Ok(value.to_string()),
            (status, _) => Err(SyncError::HttpStatus(status)),
        }
    }
}

/// A busy computer or a firewall can hold up a new program's first connections. The
/// session would take that for a lost server, so get them out of the way.
fn wait_until_reachable(address: SocketAddr) {
    let deadline = Instant::now() + PATIENCE;
    let ask = || -> std::io::Result<usize> {
        let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(2))?;
        stream.set_read_timeout(Some(Duration::from_secs(2)))?;
        stream.write_all(b"GET /ready HTTP/1.1\r\n\r\n")?;
        stream.read(&mut [0; 64])
    };
    while !ask().is_ok_and(|n| n > 0) {
        assert!(
            Instant::now() < deadline,
            "the test's server can't be reached"
        );
    }
}

/// A connected session whose first merge is held, and what its list last showed.
struct Shell {
    server: Arc<Server>,
    session: OpenedRustSession,
    dir: PathBuf,
    /// The first Episodes' facts.
    shown: Vec<Facts>,
    generation: u64,
    busy: bool,
    undo: Option<String>,
    redo: Option<String>,
    /// The first Episodes of the last list, and what that list said about itself.
    rows: Vec<Episode>,
    total: usize,
    unverified: bool,
}

impl Drop for Shell {
    fn drop(&mut self) {
        // A failed test must not leave the sync thread waiting.
        self.gate(Gate::Open);
        self.send("quit", "", "", 0.0);
        if !thread::panicking() {
            let _ = self.session.closed.recv_blocking();
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn open_session(dir: &std::path::Path) -> OpenedRustSession {
    RustSession::open_with_config(SessionConfig {
        data_dir: Some(dir.to_owned()),
        muted: true,
        mcp_enabled: Some(false),
        cli_enabled: Some(true),
        use_memory_secrets: true,
    })
}

impl Shell {
    /// Quit, and start again on the same data.
    fn restart(&mut self) {
        self.send("quit", "", "", 0.0);
        self.session.closed.recv_blocking().unwrap();
        self.session = open_session(&self.dir);
        (self.generation, self.busy) = (0, false);
        self.rows.clear();
        self.send("start", "", "", 0.0);
    }

    /// Wait for a list like this one.
    fn lists(&mut self, what: &str, expected: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + PATIENCE;
        while !expected(self) {
            assert!(Instant::now() < deadline, "{what}: {:?}", self.rows);
            let Ok(event) = self.session.events.try_recv() else {
                thread::sleep(Duration::from_millis(1));
                continue;
            };
            if let Event::Library(library) = event {
                self.generation = library.generation;
                self.busy = library.busy;
                (self.undo, self.redo) = (library.undo_title, library.redo_title);
                (self.total, self.unverified) = (library.total, library.unverified);
                self.rows = library.rows;
            }
        }
    }

    /// Connected and showing `facts`, which only the server has.
    fn open(episodes: usize, facts: &[Facts]) -> Self {
        Self::open_with(episodes, facts, |_| {})
    }

    fn open_with(episodes: usize, facts: &[Facts], change: impl FnOnce(&mut Library)) -> Self {
        let server = Arc::new(Server::default());
        {
            let mut library = server.library.lock().unwrap();
            library.episodes = episodes;
            library.state = State::initial(PlaybackSettings::default());
            let known = facts.iter().enumerate().filter(|(_, f)| **f != NONE);
            library.state.episode_states = known.map(|(i, f)| (id(i), state_of(i, *f))).collect();
            change(&mut library);
        }
        let origin = Self::serve(&server, |_| {});
        // Short, because the path of a socket has a limit.
        let name = uuid::Uuid::new_v4().simple().to_string();
        let dir = std::env::temp_dir().join(format!("podlist-u-{}", &name[..8]));
        let session = open_session(&dir);
        let mut shell = Self {
            server,
            session,
            dir,
            shown: facts[..4].to_vec(),
            generation: 0,
            busy: false,
            undo: None,
            redo: None,
            rows: Vec::new(),
            total: 0,
            unverified: false,
        };
        shell.send("start", "", "", 0.0);
        shell.send("connect", "", &origin, 0.0);
        shell.shows("server rows", &facts[..4]);
        shell
    }

    /// The origin it can then be reached at.
    fn serve(server: &Arc<Server>, change: impl FnOnce(&mut Library)) -> String {
        change(&mut server.library.lock().unwrap());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let serving = server.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let server = serving.clone();
                thread::spawn(move || {
                    let _ = server.respond(stream);
                });
            }
        });
        wait_until_reachable(address);
        format!("http://127.0.0.1:{}", address.port())
    }

    fn gate(&self, gate: Gate) {
        if let Ok(mut library) = self.server.library.lock() {
            library.gate = gate;
        }
        self.server.opened.notify_all();
    }

    /// A tool of the `podlist` command, as another program calls it.
    fn automate(&self, tool: &str, arguments: Value) -> Value {
        let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
            "name": tool, "arguments": arguments, "_meta": {
                "io.modelcontextprotocol/protocolVersion": PROTOCOL_VERSION,
                "io.modelcontextprotocol/clientCapabilities": {} } } });
        let (input, mut output) = (format!("{line}\n"), Vec::new());
        bridge_endpoint(&self.dir, Endpoint::Cli, input.as_bytes(), &mut output).unwrap();
        let reply: Value = serde_json::from_slice(&output).unwrap();
        assert_eq!(reply["result"]["isError"], false, "{tool}: {reply}");
        reply["result"]["structuredContent"].clone()
    }

    /// The server's whole State.
    fn on_server(&self) -> State {
        self.server.library.lock().unwrap().state.clone()
    }

    /// Wait for a sync to end, however it does.
    fn idle(&mut self, what: &str) {
        let deadline = Instant::now() + PATIENCE;
        while self.busy {
            self.next_rows(what, deadline);
        }
    }

    fn send(&self, action: &str, id: &str, value: &str, number: f64) {
        let command = Command::new(action, id, value, number);
        self.session.backend.send(command);
    }

    fn batch(&self, op: &str, ranges: &[[usize; 2]]) {
        let selection = json!({ "generation": self.generation, "ranges": ranges });
        self.send("batch", op, &selection.to_string(), 0.0);
    }

    /// The next block of rows the session sends.
    fn next_rows(&mut self, what: &str, deadline: Instant) -> (usize, Vec<Facts>) {
        loop {
            assert!(
                Instant::now() < deadline,
                "{what}: last saw {:?}",
                self.shown
            );
            let (offset, rows) = match self.session.events.try_recv() {
                Ok(Event::Library(library)) => {
                    self.generation = library.generation;
                    self.busy = library.busy;
                    (self.undo, self.redo) = (library.undo_title, library.redo_title);
                    (self.total, self.unverified) = (library.total, library.unverified);
                    if library.offset == 0 {
                        self.rows = library.rows.clone();
                    }
                    (library.offset, library.rows)
                }
                Ok(Event::Rows {
                    offset,
                    rows,
                    error,
                    ..
                }) => {
                    assert_eq!(error, "", "{what}");
                    (offset, rows)
                }
                Ok(Event::Error { message }) => panic!("{what}: {message}"),
                Ok(_) => continue,
                Err(_) => {
                    thread::sleep(Duration::from_millis(1));
                    continue;
                }
            };
            if rows.len() > 3 {
                let facts = rows.iter().map(|r| (r.played, r.starred)).collect();
                return (offset, facts);
            }
        }
    }

    /// Wait for the list to show `expected`. Nothing else may be shown on the way, apart
    /// from what was there before.
    fn shows(&mut self, what: &str, expected: &[Facts]) {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let (offset, rows) = self.next_rows(what, deadline);
            if offset != 0 {
                continue;
            }
            if rows[..4] == *expected {
                self.shown = expected.to_vec();
                return;
            }
            assert_eq!(rows[..4], self.shown, "{what}: flickered");
        }
    }

    /// As [`Self::shows`], after several edits whose lists haven't been looked at.
    fn reaches(&mut self, what: &str, expected: &[Facts]) {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let (offset, rows) = self.next_rows(what, deadline);
            if offset == 0 && rows[..4] == *expected {
                self.shown = expected.to_vec();
                return;
            }
        }
    }

    /// Ask for one block of the list on screen, as scrolling does.
    fn block(&mut self, what: &str, offset: usize) -> Vec<Facts> {
        let rows = self.block_rows(what, offset);
        rows.iter().map(|r| (r.played, r.starred)).collect()
    }

    fn block_rows(&mut self, what: &str, offset: usize) -> Vec<Episode> {
        let deadline = Instant::now() + PATIENCE;
        self.send("range", &self.generation.to_string(), "", offset as f64);
        loop {
            assert!(Instant::now() < deadline, "{what}: no block at {offset}");
            match self.session.events.try_recv() {
                Ok(Event::Rows {
                    offset: at,
                    rows,
                    error,
                    ..
                }) if at == offset => {
                    assert_eq!(error, "", "{what}");
                    return rows;
                }
                Ok(Event::Library(library)) if library.generation != self.generation => {
                    self.generation = library.generation;
                    self.send("range", &self.generation.to_string(), "", offset as f64);
                }
                Ok(_) => {}
                Err(_) => thread::sleep(Duration::from_millis(1)),
            }
        }
    }

    fn db(&self) -> LocalDatabase {
        let profile = std::fs::read_dir(&self.dir)
            .unwrap()
            .flatten()
            .find(|f| f.file_name().to_string_lossy().starts_with("server-"));
        LocalDatabase::open(profile.unwrap().path().join("library.sqlite")).unwrap()
    }

    fn assert_unmerged(&self) {
        assert_eq!(self.db().get_meta("userCursor").unwrap(), None);
    }

    /// What the sync thread does with the State, on a connection of the test's own. The
    /// session isn't told, so the time between the commit and its reload doesn't end.
    fn commit_unannounced(&self) {
        SyncClient::new(Unheld(self.server.clone()))
            .merging_first()
            .sync_state(&mut self.db())
            .unwrap();
    }

    /// Let the State through, and wait until the server has every edit.
    fn merge(&mut self, expected: &[Facts]) {
        self.gate(Gate::Open);
        self.shows("merged", expected);
        let db = self.db();
        let deadline = Instant::now() + PATIENCE;
        while !db.load_outbox().unwrap().is_empty() || db.get_meta("userCursor").unwrap().is_none()
        {
            assert!(Instant::now() < deadline, "edits were never sent");
            thread::sleep(Duration::from_millis(2));
        }
        // One more sync from start to end, so everything before it was shown too.
        self.send("sync", "", "", 0.0);
        let mut started = false;
        while !started || self.busy {
            started |= self.busy;
            let (offset, rows) = self.next_rows("synced", deadline);
            assert!(offset != 0 || rows[..4] == *expected, "changed after sync");
        }
        let library = self.server.library.lock().unwrap();
        let synced: Vec<Facts> = (0..4).map(|i| facts_in(&library.state, i)).collect();
        assert_eq!(synced, expected, "on the server");
        assert_eq!(library.early, 0, "edits sent before the State was known");
        let local = db.load_state().unwrap();
        // As JSON: a missing `followedBy` and a null one are read as the same.
        assert_eq!(
            serde_json::to_value(&local).unwrap(),
            serde_json::to_value(&library.state).unwrap(),
            "this Device and the server differ"
        );
        drop(library);
        let local: Vec<Facts> = (0..4).map(|i| facts_in(&local, i)).collect();
        assert_eq!(local, expected, "on this Device");
    }

    /// Another Device changes an Episode. It can only show once the State is merged.
    fn change_elsewhere(&self, i: usize, facts: Facts) {
        let mut library = self.server.library.lock().unwrap();
        library
            .state
            .episode_states
            .insert(id(i), state_of(i, facts));
    }
}

const SERVER: [Facts; 4] = [NONE, PLAYED, STARRED, BOTH];

#[test]
fn an_edit_before_the_first_merge_keeps_the_servers_other_fact() {
    let mut shell = Shell::open(100, &SERVER);
    shell.send("star", &id(1), "", 1.0);
    shell.shows("starred", &[NONE, BOTH, STARRED, BOTH]);
    shell.send("played", &id(2), "", 1.0);
    shell.shows("played", &[NONE, BOTH, BOTH, BOTH]);
    shell.send("star", &id(3), "", 0.0);
    shell.shows("unstarred", &[NONE, BOTH, BOTH, PLAYED]);
    shell.send("played", &id(3), "", 0.0);
    shell.shows("both cleared", &[NONE, BOTH, BOTH, NONE]);
    shell.assert_unmerged();

    shell.change_elsewhere(0, PLAYED);
    shell.merge(&[PLAYED, BOTH, BOTH, NONE]);
}

#[test]
fn undo_before_the_first_merge_puts_back_what_only_the_server_had() {
    let mut shell = Shell::open(100, &SERVER);
    let steps = [
        ("played", 1, [NONE, NONE, STARRED, BOTH]),
        ("star", 2, [NONE, NONE, NONE, BOTH]),
        ("star", 3, [NONE, NONE, NONE, PLAYED]),
        ("played", 3, [NONE; 4]),
    ];
    let mut lists = vec![SERVER];
    for (action, i, expected) in steps {
        shell.send(action, &id(i), "", 0.0);
        shell.shows("cleared", &expected);
        lists.push(expected);
    }
    for round in 0..2 {
        for expected in lists[..4].iter().rev() {
            shell.send("undo", "", "", 0.0);
            shell.shows("undone", expected);
        }
        assert!(shell.undo.is_none() && shell.redo.is_some());
        // The last round stays undone, for the merge.
        for expected in lists[1..].iter().filter(|_| round == 0) {
            shell.send("redo", "", "", 0.0);
            shell.shows("redone", expected);
        }
    }
    // Setting what the server already has, or what it hasn't, undoes to the same.
    shell.send("star", &id(2), "", 1.0);
    shell.shows("already starred", &SERVER);
    shell.send("undo", "", "", 0.0);
    shell.shows("still starred", &SERVER);
    shell.send("star", &id(0), "", 1.0);
    shell.shows("newly starred", &[STARRED, PLAYED, STARRED, BOTH]);
    shell.send("undo", "", "", 0.0);
    shell.shows("not starred", &SERVER);
    shell.assert_unmerged();
    shell.merge(&SERVER);
}

#[test]
fn an_undo_after_the_first_merge_restores_a_flag_cleared_before_it() {
    let mut shell = Shell::open(100, &SERVER);
    shell.send("played", &id(3), "", 0.0);
    shell.shows("unplayed", &[NONE, PLAYED, STARRED, STARRED]);
    shell.send("star", &id(3), "", 0.0);
    let cleared = [NONE, PLAYED, STARRED, NONE];
    shell.shows("unstarred", &cleared);
    shell.merge(&cleared);
    shell.send("undo", "", "", 0.0);
    shell.shows("starred again", &[NONE, PLAYED, STARRED, STARRED]);
    shell.send("undo", "", "", 0.0);
    shell.shows("played again", &SERVER);
    shell.send("redo", "", "", 0.0);
    let redone = [NONE, PLAYED, STARRED, STARRED];
    shell.shows("redone", &redone);
    shell.merge(&redone);
}

#[test]
fn a_batch_before_the_first_merge_undoes_to_each_episodes_own_facts() {
    let mut shell = Shell::open(100, &SERVER);
    shell.batch("unplayed", &[[0, 4]]);
    let unplayed = [NONE, NONE, STARRED, STARRED];
    shell.shows("unplayed", &unplayed);
    shell.batch("unstar", &[[0, 4]]);
    shell.shows("unstarred", &[NONE; 4]);
    shell.send("undo", "", "", 0.0);
    shell.shows("stars back", &unplayed);
    shell.send("undo", "", "", 0.0);
    shell.shows("plays back", &SERVER);
    shell.send("redo", "", "", 0.0);
    shell.shows("unplayed again", &unplayed);
    shell.send("undo", "", "", 0.0);
    shell.shows("plays back again", &SERVER);
    // Setting them all undoes to the same mixture.
    shell.batch("star", &[[0, 4]]);
    shell.shows("all starred", &[STARRED, BOTH, STARRED, BOTH]);
    shell.batch("played", &[[0, 4]]);
    shell.shows("all played", &[BOTH; 4]);
    shell.send("undo", "", "", 0.0);
    shell.shows("plays undone", &[STARRED, BOTH, STARRED, BOTH]);
    shell.send("undo", "", "", 0.0);
    shell.shows("stars undone", &SERVER);
    shell.merge(&SERVER);
}

/// More Episodes than the window keeps, so the fetched pages push out rows of the edit.
#[test]
fn a_batch_remembers_the_facts_of_rows_the_window_let_go() {
    let facts: Vec<Facts> = (0..12_000).map(|i| SERVER[i % 4]).collect();
    let mut shell = Shell::open(facts.len(), &facts);
    for page in 0..12 {
        let offset = 11_904 - page * PAGE_SIZE;
        assert_eq!(
            shell.block("scrolled", offset)[..4],
            facts[offset..offset + 4]
        );
    }
    let last = 4_992;
    shell.batch("unplayed", &[[0, last]]);
    let deadline = Instant::now() + PATIENCE;
    let title = "Mark unplayed";
    while shell.undo.as_deref() != Some(title) {
        shell.next_rows("batch", deadline);
    }
    let far = last - BLOCK_SIZE;
    assert!(shell.block("cleared", 0).iter().all(|f| !f.0));
    assert!(shell.block("cleared", far).iter().all(|f| !f.0));
    shell.send("undo", "", "", 0.0);
    while shell.redo.as_deref() != Some(title) {
        shell.next_rows("undo", deadline);
    }
    for offset in [0, PAGE_SIZE, 2_496, far] {
        assert_eq!(
            shell.block("restored", offset),
            facts[offset..offset + BLOCK_SIZE],
            "at {offset}"
        );
    }
}

#[test]
fn a_block_between_the_commit_and_the_reload_shows_the_merged_facts() {
    let mut shell = Shell::open(100, &SERVER);
    shell.send("star", &id(3), "", 0.0);
    shell.shows("unstarred", &[NONE, PLAYED, STARRED, PLAYED]);
    shell.change_elsewhere(0, PLAYED);
    shell.commit_unannounced();

    let merged = [PLAYED, PLAYED, STARRED, PLAYED];
    assert_eq!(shell.block("committed", 0)[..4], merged);
    shell.merge(&merged);
}

#[test]
fn edits_between_the_commit_and_the_reload_undo_to_the_merged_facts() {
    let mut shell = Shell::open(100, &SERVER);
    shell.commit_unannounced();
    // The first message after the commit is the edit itself.
    shell.send("played", &id(1), "", 0.0);
    shell.shows("unplayed", &[NONE, NONE, STARRED, BOTH]);
    shell.send("undo", "", "", 0.0);
    shell.shows("undone", &SERVER);
    shell.merge(&SERVER);

    let mut shell = Shell::open(100, &SERVER);
    shell.send("star", &id(2), "", 0.0);
    shell.shows("unstarred", &[NONE, PLAYED, NONE, BOTH]);
    shell.commit_unannounced();
    // Here it's the undo, then a batch.
    shell.send("undo", "", "", 0.0);
    shell.shows("undone", &SERVER);
    shell.batch("unstar", &[[0, 4]]);
    shell.shows("batch", &[NONE, PLAYED, NONE, PLAYED]);
    shell.send("undo", "", "", 0.0);
    shell.shows("batch undone", &SERVER);
    shell.merge(&SERVER);

    let mut shell = Shell::open(100, &SERVER);
    shell.commit_unannounced();
    shell.batch("unplayed", &[[0, 4]]);
    shell.shows("first batch", &[NONE, NONE, STARRED, STARRED]);
    shell.send("undo", "", "", 0.0);
    shell.shows("first batch undone", &SERVER);
    shell.merge(&SERVER);
}

// ---------- What only the server knows ----------

const LONG_AGO: i64 = 7;

/// Episodes 0 to 3 in Up next with Positions, 1 current, and marking one Played clears its
/// Entry. 3 was Played long ago by that Playlist. 900 is as 3, but not in the Playlist.
fn with_playlist(library: &mut Library) {
    let playlist = &mut library.state.playlists[0];
    playlist.clear_on_played = true;
    playlist.cursor = Some(id(1));
    playlist.entries = (0..4)
        .map(|i| Entry {
            episode_id: id(i),
            position: 10.0 * i as f64,
            position_at: 5,
        })
        .collect();
    let source = PlayedSource::Playback {
        playlist_id: playlist.id.clone(),
    };
    for (i, starred) in [(3, true), (900, false)] {
        let facts = EpisodeState {
            episode_id: id(i),
            played: Some(Played {
                at: LONG_AGO,
                source: source.clone(),
            }),
            starred,
        };
        library.state.episode_states.insert(id(i), facts);
    }
}

/// All that Undo is to put back. The rest of a State only logs what was edited.
fn substance(state: &State) -> Value {
    let playlists = state.playlists.iter().map(|p| {
        let entries = p.entries.iter().map(|e| json!([e.episode_id, e.position]));
        json!({ "id": p.id, "cursor": p.cursor, "entries": entries.collect::<Vec<_>>(),
            "history": p.history })
    });
    json!({ "episodes": state.episode_states, "playlists": playlists.collect::<Vec<_>>() })
}

#[test]
fn undo_before_the_first_merge_leaves_the_servers_state_untouched() {
    let mut shell = Shell::open_with(1_000, &SERVER, with_playlist);
    let original = shell.on_server();
    // An Entry of the server's, the current one, and one Played by a Playlist.
    for (action, i, value, expected) in [
        ("played", 0, 1.0, [PLAYED, PLAYED, STARRED, BOTH]),
        ("played", 1, 1.0, [PLAYED, PLAYED, STARRED, BOTH]),
        ("played", 3, 0.0, [PLAYED, PLAYED, STARRED, STARRED]),
    ] {
        shell.send(action, &id(i), "", value);
        shell.shows("edited", &expected);
    }
    // One that no list has shown.
    shell.send("played", &id(900), "", 1.0);
    shell.shows("unseen", &[PLAYED, PLAYED, STARRED, STARRED]);
    shell.batch("played", &[[0, 4]]);
    shell.shows("all played", &[PLAYED, PLAYED, BOTH, BOTH]);
    for expected in [
        [PLAYED, PLAYED, STARRED, STARRED],
        [PLAYED, PLAYED, STARRED, STARRED],
        [PLAYED, PLAYED, STARRED, BOTH],
        [PLAYED, PLAYED, STARRED, BOTH],
        SERVER,
    ] {
        shell.send("undo", "", "", 0.0);
        shell.shows("undone", &expected);
    }
    shell.assert_unmerged();
    assert!(shell.db().load_outbox().unwrap().is_empty());
    shell.merge(&SERVER);
    // Not even a trace of it.
    assert_eq!(shell.on_server(), original);
    assert!(shell.server.library.lock().unwrap().operations.is_empty());

    // What was taken back can still be redone, and undone again.
    shell.send("redo", "", "", 0.0);
    shell.shows("redone", &[PLAYED, PLAYED, STARRED, BOTH]);
    shell.merge(&[PLAYED, PLAYED, STARRED, BOTH]);
    assert_eq!(shell.on_server().playlists[0].entries.len(), 3);
    shell.send("undo", "", "", 0.0);
    shell.shows("undone again", &SERVER);
    shell.merge(&SERVER);
    assert_eq!(substance(&shell.on_server()), substance(&original));
}

/// The State arrives, and then the edits that waited for it can't be sent.
#[test]
fn a_failure_between_the_first_merge_and_the_edits_loses_neither() {
    let mut shell = Shell::open_with(1_000, &SERVER, with_playlist);
    let original = shell.on_server();
    shell.send("played", &id(0), "", 1.0);
    shell.shows("played", &[PLAYED, PLAYED, STARRED, BOTH]);
    shell.send("star", &id(1), "", 1.0);
    let edited = [PLAYED, BOTH, STARRED, BOTH];
    shell.shows("starred", &edited);
    shell.change_elsewhere(2, BOTH);
    shell.server.library.lock().unwrap().push_fails = true;
    shell.gate(Gate::Open);
    let merged = [PLAYED, BOTH, BOTH, BOTH];
    shell.shows("merged", &merged);
    shell.idle("failed");
    assert_eq!(shell.db().load_outbox().unwrap().len(), 2);

    shell.send("undo", "", "", 0.0);
    shell.shows("star undone", &[PLAYED, PLAYED, BOTH, BOTH]);
    shell.send("undo", "", "", 0.0);
    let restored = [NONE, PLAYED, BOTH, BOTH];
    shell.shows("played undone", &restored);
    shell.server.library.lock().unwrap().push_fails = false;
    // Each Undo's own sync may have failed by now. The app's live connection asks for
    // another, which this server doesn't have.
    shell.send("sync", "", "", 0.0);
    shell.merge(&restored);
    let mut expected = original;
    expected.episode_states.insert(id(2), state_of(2, BOTH));
    assert_eq!(substance(&shell.on_server()), substance(&expected));
}

#[test]
fn undo_after_the_first_merge_puts_back_entries_and_when_and_how_it_was_played() {
    let mut shell = Shell::open_with(1_000, &SERVER, with_playlist);
    let original = substance(&shell.on_server());
    shell.send("played", &id(3), "", 0.0);
    shell.shows("unplayed", &[NONE, PLAYED, STARRED, STARRED]);
    shell.batch("played", &[[0, 3]]);
    let played = [PLAYED, PLAYED, BOTH, STARRED];
    shell.shows("played", &played);
    shell.send("played", &id(900), "", 0.0);
    shell.shows("unseen", &played);
    shell.merge(&played);
    let merged = shell.on_server();
    assert_eq!(merged.playlists[0].entries.len(), 1);
    assert!(!merged.episode_states.contains_key(&id(900)));

    // Each Undo restores its own step, and the last of them all of it.
    for expected in [played, [NONE, PLAYED, STARRED, STARRED], SERVER] {
        shell.send("undo", "", "", 0.0);
        shell.shows("undone", &expected);
    }
    shell.merge(&SERVER);
    assert_eq!(substance(&shell.on_server()), original);

    // Again, now that everything is known.
    for expected in [[NONE, PLAYED, STARRED, STARRED], played, played] {
        shell.send("redo", "", "", 0.0);
        shell.shows("redone", &expected);
    }
    for expected in [played, [NONE, PLAYED, STARRED, STARRED], SERVER] {
        shell.send("undo", "", "", 0.0);
        shell.shows("undone again", &expected);
    }
    shell.merge(&SERVER);
    assert_eq!(substance(&shell.on_server()), original);
}

#[test]
fn undo_after_an_unnoticed_first_merge_puts_back_entries_too() {
    let mut shell = Shell::open_with(1_000, &SERVER, with_playlist);
    let original = substance(&shell.on_server());
    shell.send("played", &id(0), "", 1.0);
    shell.shows("played", &[PLAYED, PLAYED, STARRED, BOTH]);
    shell.commit_unannounced();
    // The session hears of the merge from this edit, which came after it.
    shell.send("played", &id(3), "", 0.0);
    shell.shows("unplayed", &[PLAYED, PLAYED, STARRED, STARRED]);
    shell.send("undo", "", "", 0.0);
    shell.shows("second undone", &[PLAYED, PLAYED, STARRED, BOTH]);
    shell.send("undo", "", "", 0.0);
    shell.shows("first undone", &SERVER);
    shell.merge(&SERVER);
    assert_eq!(substance(&shell.on_server()), original);
}

/// The catalogue is here, so another program can edit Episodes no list has shown.
#[test]
fn automation_can_undo_edits_of_episodes_that_were_never_loaded() {
    let mut shell = Shell::open_with(1_000, &SERVER, |library| {
        with_playlist(library);
        library.catalogue = true;
        library.gate = Gate::Failing;
    });
    shell.idle("first sync");
    shell.assert_unmerged();
    let original = shell.on_server();
    let far = json!([id(900), id(0)]);
    let undo = |shell: &Shell| shell.automate("undo", json!({}));

    for played in [false, true] {
        shell.automate(
            "set_played",
            json!({ "episode_ids": far, "played": played }),
        );
        undo(&shell);
    }
    shell.automate(
        "set_starred",
        json!({ "episode_ids": far, "starred": true }),
    );
    undo(&shell);
    assert!(shell.db().load_outbox().unwrap().is_empty());

    // These stay until the State has arrived.
    shell.automate("set_played", json!({ "episode_ids": far, "played": true }));
    shell.automate(
        "set_starred",
        json!({ "episode_ids": far, "starred": true }),
    );
    shell.reaches("edited", &[BOTH, PLAYED, STARRED, BOTH]);
    assert_eq!(shell.on_server(), original);
    shell.gate(Gate::Open);
    shell.send("sync", "", "", 0.0);
    shell.merge(&[BOTH, PLAYED, STARRED, BOTH]);
    assert_ne!(substance(&shell.on_server()), substance(&original));
    undo(&shell);
    undo(&shell);
    shell.reaches("undone", &SERVER);
    shell.merge(&SERVER);
    assert_eq!(substance(&shell.on_server()), substance(&original));

    // And as usual from then on.
    let near = json!([id(0), id(1)]);
    shell.automate("set_played", json!({ "episode_ids": near, "played": true }));
    undo(&shell);
    shell.reaches("undone", &SERVER);
    shell.merge(&SERVER);
    assert_eq!(substance(&shell.on_server()), substance(&original));
}

// ---------- A complete catalogue without the State ----------

/// Every fourth Episode has the same facts.
fn repeated(episodes: usize) -> Vec<Facts> {
    (0..episodes).map(|i| SERVER[i % 4]).collect()
}

/// All of the catalogue is here, and asking for the State fails.
fn without_state(episodes: usize) -> Shell {
    without_state_of(&repeated(episodes))
}

fn without_state_of(facts: &[Facts]) -> Shell {
    let mut shell = Shell::open_with(facts.len(), facts, |library| {
        library.catalogue = true;
        library.gate = Gate::Failing;
    });
    shell.idle("first sync");
    shell.assert_unmerged();
    assert!(shell.db().catalogue_complete().unwrap());
    shell
}

#[test]
fn a_complete_catalogue_keeps_the_servers_facts_while_its_state_fails() {
    let mut shell = without_state(1_000);
    let facts = repeated(1_000);
    let block = |at: usize| facts[at..at + BLOCK_SIZE].to_vec();
    assert_eq!(shell.block("paged", PAGE_SIZE), block(PAGE_SIZE));
    shell.send("star", &id(1), "", 1.0);
    shell.shows("starred", &[NONE, BOTH, STARRED, BOTH]);
    shell.send("played", &id(3), "", 0.0);
    let edited = [NONE, BOTH, STARRED, STARRED];
    shell.shows("unplayed", &edited);
    shell.idle("failed again");

    // The same while the State is only slow.
    shell.gate(Gate::Held);
    shell.send("sync", "", "", 0.0);
    shell.shows("held", &edited);
    let far = PAGE_SIZE * 2;
    assert_eq!(shell.block("paged while held", far), block(far));
    shell.send("star", &id(2), "", 0.0);
    shell.shows("unstarred", &[NONE, BOTH, NONE, STARRED]);
    shell.send("undo", "", "", 0.0);
    shell.shows("undone", &edited);
    shell.assert_unmerged();

    shell.merge(&edited);
    assert_eq!(shell.block("merged", far), block(far));
}

/// It would mark Episodes the server has as Played already, and lose when that was.
#[test]
fn a_whole_podcast_is_not_marked_played_before_the_first_merge() {
    let mut shell = without_state(1_000);
    let refused = |shell: &Shell| {
        shell.send("markPodcastPlayed", "pod", "", 0.0);
        let deadline = Instant::now() + PATIENCE;
        loop {
            assert!(Instant::now() < deadline, "no answer");
            match shell.session.events.try_recv() {
                Ok(Event::Error { message }) => return message.contains("still syncing"),
                Ok(_) => {}
                Err(_) => thread::sleep(Duration::from_millis(1)),
            }
        }
    };
    assert!(refused(&shell));
    assert!(shell.db().load_outbox().unwrap().is_empty());

    shell.gate(Gate::Open);
    shell.send("sync", "", "", 0.0);
    shell.merge(&SERVER);
    let before = shell.on_server();
    shell.send("markPodcastPlayed", "pod", "", 0.0);
    let all = [PLAYED, PLAYED, BOTH, BOTH];
    shell.shows("all played", &all);
    shell.merge(&all);
    let after = shell.on_server();
    assert_eq!(after.episode_states[&id(3)], before.episode_states[&id(3)]);
}

#[test]
fn a_slow_or_lost_server_leaves_the_local_list_usable_with_the_facts_it_sent() {
    let mut shell = without_state(1_000);
    // Search doesn't wait for a server that takes its time.
    shell.server.library.lock().unwrap().lists_take = Duration::from_secs(8);
    let started = Instant::now();
    shell.send("search", "", "episode", 0.0);
    shell.reaches("search", &SERVER);
    assert!(
        started.elapsed() < Duration::from_secs(6),
        "waited for the server"
    );
    shell.send("star", &id(0), "", 1.0);
    shell.shows("starred", &[STARRED, PLAYED, STARRED, BOTH]);
    shell.send("undo", "", "", 0.0);
    shell.shows("undone", &SERVER);

    // And a list that the server can't send at all.
    {
        let mut library = shell.server.library.lock().unwrap();
        library.lists_take = Duration::ZERO;
        library.lists_fail = true;
    }
    shell.send("search", "", "", 0.0);
    shell.shows("the replica's list", &SERVER);
    shell.send("played", &id(0), "", 1.0);
    let edited = [PLAYED, PLAYED, STARRED, BOTH];
    shell.shows("played", &edited);
    shell.gate(Gate::Open);
    shell.send("sync", "", "", 0.0);
    shell.merge(&edited);
}

/// Rows of the replica's that the server hasn't described are asked about by the block.
#[test]
fn a_list_from_the_replica_learns_facts_only_for_the_blocks_it_shows() {
    let mut shell = without_state(4_000);
    let facts = repeated(4_000);
    shell.server.library.lock().unwrap().lists_take = Duration::from_secs(3);
    shell.send("search", "", "episode", 0.0);
    let deadline = Instant::now() + PATIENCE;
    shell.reaches("search", &SERVER);
    let far = BLOCK_SIZE * 40;
    let expected = &facts[far..far + BLOCK_SIZE];
    while shell.block("far", far) != expected {
        assert!(Instant::now() < deadline, "the facts never came");
        thread::sleep(Duration::from_millis(5));
    }
    let (most, times) = shell.server.library.lock().unwrap().named;
    assert!(
        (1..=BLOCK_SIZE).contains(&most) && times <= 3,
        "{most} {times}"
    );
}

// ---------- Rows a list turns out not to have ----------

/// Shows the replica's Unplayed Episodes, because the server is slow with its own list. The
/// first page of the Library was described before. Of the rest nothing is known, except what
/// is marked Unplayed here first.
fn unplayed_from_the_replica(
    facts: &[Facts],
    by_hand: Option<usize>,
    limit: Option<usize>,
) -> Shell {
    let mut shell = without_state_of(facts);
    if let Some(i) = by_hand {
        shell.send("played", &id(i), "", 0.0);
        shell.lists("edited", |s| s.undo.is_some() && s.busy);
        shell.idle("edited");
    }
    shell.server.library.lock().unwrap().lists_take = Duration::from_secs(30);
    let view = json!({ "id": "unplayed", "name": "Unplayed", "filter": { "played": "unplayed" },
        "sort": "publishedDesc", "limit": limit });
    shell.send("saveView", "", &view.to_string(), 0.0);
    let deadline = Instant::now() + PATIENCE;
    let view = loop {
        assert!(Instant::now() < deadline, "the View wasn't saved");
        if let Some(view) = shell.db().load_state().unwrap().views.first() {
            break view.id.clone();
        }
        thread::sleep(Duration::from_millis(5));
    };
    shell.server.library.lock().unwrap().named = (0, 0);
    shell.send("browse", "view", &view, 0.0);
    shell.lists("the replica's Unplayed", |s| {
        s.unverified && !s.rows.is_empty()
    });
    shell
}

/// What the replica lists before it learns more: Unplayed as far as the server's first page
/// goes, then everything.
fn first_guess(facts: &[Facts]) -> Vec<usize> {
    (0..facts.len())
        .filter(|&i| i >= PAGE_SIZE || !facts[i].0)
        .collect()
}

/// Reads lists as the app does until `done`: rows only leave by `taken_out`, and every new
/// generation is asked for the block at `offset` again. Counts the lists that lost rows.
fn follow(
    shell: &mut Shell,
    listed: &mut Vec<usize>,
    offset: usize,
    mut done: impl FnMut(&Listed, &[usize]) -> bool,
) -> usize {
    let deadline = Instant::now() + PATIENCE;
    let mut losses = 0;
    loop {
        assert!(Instant::now() < deadline, "stuck at {} rows", listed.len());
        let Ok(event) = shell.session.events.try_recv() else {
            thread::sleep(Duration::from_millis(1));
            continue;
        };
        let Event::Library(library) = event else {
            continue;
        };
        if library.generation != shell.generation {
            if !library.taken_out.is_empty() {
                assert_eq!(library.generation, shell.generation + 1);
                losses += 1;
                for &row in library.taken_out.iter().rev() {
                    listed.remove(row);
                }
            }
            shell.generation = library.generation;
            let generation = shell.generation.to_string();
            shell.send("range", &generation, "", offset as f64);
        }
        if done(&library, listed) {
            return losses;
        }
    }
}

fn numbers(rows: &[Episode]) -> Vec<usize> {
    rows.iter().map(|r| r.id[3..].parse().unwrap()).collect()
}

#[test]
fn an_episode_the_server_says_is_played_leaves_a_local_unplayed_list() {
    let facts = repeated(1_000);
    // An edit made here decides, whatever the server says about the same Episode.
    let by_hand = PAGE_SIZE + 1;
    let mut shell = unplayed_from_the_replica(&facts, Some(by_hand), None);
    let mut listed = first_guess(&facts);
    assert_eq!(shell.total, listed.len());
    let chosen = PAGE_SIZE + 4;
    let at = listed.iter().position(|&i| i == chosen).unwrap();
    let generation = shell.generation.to_string();
    shell.send("select", &id(chosen), &generation, at as f64);

    shell.send("range", &generation, "", BLOCK_SIZE as f64);
    let mut first = None;
    follow(&mut shell, &mut listed, BLOCK_SIZE, |library, listed| {
        // The selection stays on its Episode, wherever that goes.
        assert_eq!(listed[library.selection], chosen);
        let shown = &listed[library.offset..][..library.rows.len()];
        assert_eq!(numbers(&library.rows), shown);
        assert_eq!(library.total, listed.len());
        if first.is_none() && !library.taken_out.is_empty() {
            first = Some(library.taken_out.clone());
        }
        let belongs = |i: &usize| !facts[*i].0 || *i == by_hand;
        let block = &listed[BLOCK_SIZE..BLOCK_SIZE * 2];
        first.is_some() && block.iter().all(belongs)
    });
    // The first to go are the Played ones of the block that was asked for.
    let guess = first_guess(&facts);
    let played = |i: &usize| facts[guess[*i]].0 && guess[*i] != by_hand;
    let expected: Vec<usize> = (BLOCK_SIZE..BLOCK_SIZE * 2).filter(played).collect();
    assert_eq!(first, Some(expected));
    assert!(listed.contains(&by_hand));

    // Every read of the list from now on agrees with it.
    let db = shell.db();
    let kept = db.load_state().unwrap().views[0].clone();
    let query = EpisodeListQuery::View {
        view: kept,
        now: 0,
        search: None,
    };
    let read = db.list_episode_ids(&query).unwrap();
    let listed: Vec<String> = listed.into_iter().map(id).collect();
    assert_eq!(read, listed);
}

/// Every row that leaves moves up one nobody described, which has to be asked about too.
/// Without a bound that would go on to the end of the Library.
#[test]
fn a_mostly_played_library_is_not_read_to_its_end_for_one_screen() {
    let facts: Vec<Facts> = (0..4_000)
        .map(|i| if i % 100 == 0 { NONE } else { PLAYED })
        .collect();
    let mut shell = unplayed_from_the_replica(&facts, None, None);
    let mut listed = first_guess(&facts);
    let asked = |shell: &Shell| shell.server.library.lock().unwrap().named;
    // The rows left once it stops are shown as what they are.
    let stopped = |library: &Listed, _: &[usize]| {
        let said = library.rows.iter().all(|r| !r.played_unknown);
        said && library.rows.iter().filter(|r| r.played).count() > 3 && library.taken_out.is_empty()
    };
    let generation = shell.generation.to_string();
    shell.send("range", &generation, "", 0.0);
    let mut losses = 0;
    let deadline = Instant::now() + PATIENCE;
    while losses < 8 {
        assert!(Instant::now() < deadline);
        losses += follow(&mut shell, &mut listed, 0, |l, _| !l.taken_out.is_empty());
    }
    follow(&mut shell, &mut listed, 0, stopped);
    // Long enough for another round, if there was one.
    thread::sleep(Duration::from_millis(500));
    while let Ok(event) = shell.session.events.try_recv() {
        if let Event::Library(library) = event {
            assert!(library.taken_out.is_empty() && library.unverified);
            shell.generation = library.generation;
        }
    }
    let (most, times) = asked(&shell);
    assert!(most <= BLOCK_SIZE && times <= 10, "{most} {times}");
    assert!(listed.len() > 3_000, "{} left", listed.len());

    // Scrolling on earns one more, which also takes what had to stay.
    let generation = shell.generation.to_string();
    shell.send("range", &generation, "", BLOCK_SIZE as f64);
    let before = listed.len();
    follow(&mut shell, &mut listed, BLOCK_SIZE, |l, _| {
        !l.taken_out.is_empty()
    });
    assert!(
        before - listed.len() > BLOCK_SIZE,
        "{before} {}",
        listed.len()
    );
    thread::sleep(Duration::from_millis(500));
    while let Ok(event) = shell.session.events.try_recv() {
        if let Event::Library(library) = event {
            assert!(library.taken_out.is_empty(), "one block, one round");
        }
    }
    assert!(asked(&shell).1 <= times + 4, "{:?}", asked(&shell));
}

#[test]
fn others_take_the_places_in_a_limited_view() {
    let facts = repeated(1_000);
    let mut shell = unplayed_from_the_replica(&facts, None, Some(100));
    assert_eq!(shell.total, 100);
    let mut listed = first_guess(&facts)[..100].to_vec();
    let generation = shell.generation.to_string();
    shell.send("range", &generation, "", BLOCK_SIZE as f64);
    let mut lost = 0;
    let mut next = listed.last().unwrap() + 1;
    let deadline = Instant::now() + PATIENCE;
    // 193 and 195 go, then 197. Each time the list is filled up again.
    while lost < 3 {
        assert!(Instant::now() < deadline);
        follow(&mut shell, &mut listed, BLOCK_SIZE, |library, _| {
            lost += library.taken_out.len();
            assert_eq!(library.total, 100);
            !library.taken_out.is_empty()
        });
        while listed.len() < 100 {
            listed.push(next);
            next += 1;
        }
    }
    let rows = shell.block_rows("the end", BLOCK_SIZE);
    assert_eq!(numbers(&rows), listed[BLOCK_SIZE..]);
    assert_eq!(listed.last(), Some(&198));
    assert!(listed.iter().all(|&i| !facts[i].0));
}

// ---------- After a restart ----------

/// What a row says about Played and Starred. `None` is unknown.
fn said(row: &Episode) -> (Option<bool>, Option<bool>) {
    (
        (!row.played_unknown).then_some(row.played),
        (!row.starred_unknown).then_some(row.starred),
    )
}

fn known((played, starred): Facts) -> (Option<bool>, Option<bool>) {
    (Some(played), Some(starred))
}

/// The catalogue is here and two pages were seen. Then the server goes away, before its
/// State came, and PodList starts again.
#[test]
fn a_restart_offline_keeps_what_the_server_said_and_says_what_it_does_not_know() {
    let mut shell = without_state(1_000);
    let facts = repeated(1_000);
    assert_eq!(
        shell.block("paged", PAGE_SIZE),
        facts[PAGE_SIZE..PAGE_SIZE + BLOCK_SIZE]
    );
    // One Episode the server described, and two it never did.
    let far = 900;
    shell.send("star", &id(1), "", 1.0);
    shell.shows("starred", &[NONE, BOTH, STARRED, BOTH]);
    shell.send("played", &id(3), "", 0.0);
    let edited = [NONE, BOTH, STARRED, STARRED];
    shell.shows("unplayed", &edited);
    shell.send("star", &id(far), "", 1.0);
    shell.send("played", &id(far + 1), "", 1.0);
    let view = json!({ "id": "unplayed", "name": "Unplayed", "filter": { "played": "unplayed" },
        "sort": "publishedDesc", "limit": null });
    shell.send("saveView", "", &view.to_string(), 0.0);
    shell.idle("edited");
    let deadline = Instant::now() + PATIENCE;
    while shell.db().load_outbox().unwrap().len() < 5 {
        assert!(Instant::now() < deadline, "edits weren't saved");
        thread::sleep(Duration::from_millis(5));
    }
    let outbox = shell.db().load_outbox().unwrap();
    let view = shell.db().load_state().unwrap().views[0].id.clone();
    shell.server.library.lock().unwrap().down = true;
    shell.restart();

    let started = Instant::now();
    shell.lists("offline", |s| s.rows.len() == BLOCK_SIZE);
    assert!(started.elapsed() < Duration::from_secs(10), "waited");
    shell.assert_unmerged();
    assert!(!shell.unverified, "nothing here depends on the facts");
    let expected = edited
        .into_iter()
        .chain(facts[4..BLOCK_SIZE].iter().copied());
    let expected: Vec<_> = expected.map(known).collect();
    let rows: Vec<_> = shell.rows.iter().map(said).collect();
    assert_eq!(rows, expected);
    assert_eq!(shell.db().load_outbox().unwrap(), outbox, "edits changed");

    // Past the pages seen, only an edit made here says anything, and only about its fact.
    shell.idle("offline");
    let block = far / BLOCK_SIZE * BLOCK_SIZE;
    let rows = shell.block_rows("unseen", block);
    assert_eq!(said(&rows[far - block]), (None, Some(true)));
    assert_eq!(said(&rows[far + 1 - block]), (Some(true), None));
    assert_eq!(said(&rows[far + 2 - block]), (None, None));

    // Unplayed leaves out what is known to be Played, and says the rest isn't verified.
    shell.send("browse", "view", &view, 0.0);
    shell.lists("unplayed", |s| s.unverified && s.rows.len() == BLOCK_SIZE);
    assert_eq!(shell.rows[0].id, id(0));
    assert_eq!(shell.rows[1].id, id(2));
    assert_eq!(shell.rows[2].id, id(3), "marked Unplayed here");
    assert!(shell.rows.iter().all(|r| said(r).0 == Some(false)));
    let seen = PAGE_SIZE * 2;
    // Of those seen, 3 is Unplayed by hand. Of the rest, one is Played by hand.
    assert_eq!(shell.total, seen / 2 + 1 + (1_000 - seen) - 1);

    // The State replaces all of it.
    shell.send("browse", "all", "", 0.0);
    shell.lists("all", |s| !s.unverified && s.total == 1_000);
    {
        let mut library = shell.server.library.lock().unwrap();
        (library.down, library.gate) = (false, Gate::Open);
    }
    shell.change_elsewhere(0, PLAYED);
    shell.send("sync", "", "", 0.0);
    shell.shown = edited.to_vec();
    let merged = [PLAYED, BOTH, STARRED, STARRED];
    shell.reaches("merged", &merged);
    shell.merge(&merged);
    assert!(
        shell
            .rows
            .iter()
            .all(|r| !r.played_unknown && !r.starred_unknown)
    );
    let left: i64 = shell
        .db()
        .connection()
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE name = 'first_merge_fact'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(left, 0, "provisional facts outlived the merge");
    shell.send("browse", "view", &view, 0.0);
    shell.lists("verified", |s| {
        s.total < 510 && !s.unverified && !s.rows.is_empty()
    });
    let on_server = shell.on_server();
    let unplayed = (0..1_000).filter(|&i| !facts_in(&on_server, i).0);
    assert_eq!(shell.total, unplayed.count());
}

/// Two servers with the same Episode IDs. Each has its own answers.
#[test]
fn facts_of_one_library_are_not_shown_in_another() {
    let mut shell = without_state(500);
    let other = Shell::serve(&Arc::new(Server::default()), |library| {
        library.episodes = 500;
        library.catalogue = true;
        library.lists_fail = true;
        library.gate = Gate::Failing;
        library.state = State::initial(PlaybackSettings::default());
    });
    shell.server.library.lock().unwrap().down = true;
    shell.send("connect", "", &other, 0.0);
    shell.lists("the other Library", |s| {
        s.total == 500 && s.rows.get(1).is_some_and(|r| said(r) == (None, None))
    });
    shell.restart();
    shell.lists("and again", |s| {
        s.total == 500 && s.rows.get(1).is_some_and(|r| said(r) == (None, None))
    });
}

// ---------- Rewind ----------

/// This Device finished 0 in Up next while the State was on its way. Rewind to before that.
fn listened_here(library: &mut Library) {
    with_playlist(library);
    library.catalogue = true;
    library.gate = Gate::Failing;
}

/// Edits as playback records them, while the session is closed, and `later` by hand.
fn listen(shell: &mut Shell, now: i64, later: Vec<Change>) {
    let default = shell.on_server().playlists[0].id.clone();
    let report = |i: usize, position: f64, at: i64| Change::ReportPosition {
        playlist_id: default.clone(),
        episode_id: id(i),
        position,
        listened_at: at,
        listening: None,
    };
    let add = |i: usize| Change::AddEntry {
        playlist_id: default.clone(),
        episode_id: id(i),
        placement: Placement::Last,
    };
    let finished = Change::MarkPlayed {
        episode_id: id(0),
        source: PlayedSource::Playback {
            playlist_id: default.clone(),
        },
    };
    let edits = [
        (add(0), now - 9 * MINUTE),
        (add(1), now - 9 * MINUTE),
        (report(0, 100.0, now - 8 * MINUTE), now - 8 * MINUTE),
        (finished, now - 5 * MINUTE),
        (report(1, 33.0, now - 4 * MINUTE), now - 4 * MINUTE),
    ];
    let later = later.into_iter().map(|change| (change, now - 3 * MINUTE));
    let edits = edits.into_iter().chain(later);
    let edits = (0..).zip(edits).map(|(i, (change, at))| Operation {
        id: format!("listened-{i}"),
        device_id: "desktop".into(),
        sequence: i,
        recorded_at: at,
        change,
    });
    let edits: Vec<_> = edits.collect();
    let mut db = shell.db();
    for edit in &edits {
        db.append_outbox(edit).unwrap();
    }
    let state = apply_operations(&db.load_state().unwrap(), &edits, None).state;
    db.save_state(&state).unwrap();
}

const MINUTE: i64 = 60_000;

fn now() -> i64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.unwrap().as_millis() as i64
}

/// What this Device has once `listen` is replayed on the server's State.
fn after_listening(shell: &Shell) -> State {
    apply_operations(&shell.on_server(), &shell.db().load_outbox().unwrap(), None).state
}

fn rewound(shell: &mut Shell) -> (State, State) {
    let states = rewound_after(shell, Vec::new());
    let state = shell.db().load_state().unwrap();
    assert!(!state.episode_states.contains_key(&id(0)), "still Played");
    states
}

fn rewound_after(shell: &mut Shell, later: Vec<Change>) -> (State, State) {
    shell.idle("first sync");
    let now = now();
    listen(shell, now, later);
    shell.restart();
    shell.lists("restarted", |s| !s.busy && s.rows.len() == BLOCK_SIZE);
    let local = shell.db().load_state().unwrap();
    let expected = after_listening(shell);
    let playlist = local.playlists[0].id.clone();
    shell.send("rewind", &playlist, "", (now - 7 * MINUTE) as f64);
    shell.lists("rewound", |s| s.undo.is_some());
    let state = shell.db().load_state().unwrap();
    assert_eq!(state.playlists[0].cursor, Some(id(0)));
    (local, expected)
}

fn merged(shell: &mut Shell) {
    shell.gate(Gate::Open);
    shell.send("sync", "", "", 0.0);
    settled(shell);
}

/// Every edit is on the server, and this Device agrees with it.
fn settled(shell: &mut Shell) {
    let deadline = Instant::now() + PATIENCE;
    let db = shell.db();
    let same = |shell: &Shell| {
        db.load_outbox().unwrap().is_empty()
            && db.get_meta("userCursor").unwrap().is_some()
            && substance(&db.load_state().unwrap()) == substance(&shell.on_server())
    };
    while !same(shell) {
        assert!(Instant::now() < deadline, "never settled");
        thread::sleep(Duration::from_millis(5));
    }
    shell.idle("settled");
}

#[test]
fn a_rewind_is_taken_back_before_the_first_merge() {
    let mut shell = Shell::open_with(1_000, &SERVER, listened_here);
    let (local, expected) = rewound(&mut shell);
    shell.send("undo", "", "", 0.0);
    shell.lists("undone", |s| s.undo.is_none() && s.redo.is_some());
    assert_eq!(shell.db().load_state().unwrap(), local);
    assert_eq!(shell.db().load_outbox().unwrap().len(), 5);
    merged(&mut shell);
    assert_eq!(substance(&shell.on_server()), substance(&expected));
    assert_eq!(shell.server.library.lock().unwrap().early, 0);
}

#[test]
fn a_rewind_across_the_first_merge_undoes_to_the_merged_state() {
    let mut shell = Shell::open_with(1_000, &[NONE, PLAYED, BOTH, BOTH], |library| {
        listened_here(library);
        // Another Device finished 2 in the same Playlist moments ago. No preview made here
        // could say so, but the Rewind takes it back too.
        let finished = now() - MINUTE;
        let default = library.state.playlists[0].id.clone();
        library.state.playlists[0].history.push(HistoryItem {
            episode_id: id(2),
            finished_at: finished,
            followed_by: Some(Some(id(3))),
        });
        library.state.playlists[0]
            .entries
            .retain(|e| e.episode_id != id(2));
        let known = library.state.episode_states.get_mut(&id(2)).unwrap();
        known.played = Some(Played {
            at: finished,
            source: PlayedSource::Playback {
                playlist_id: default,
            },
        });
    });
    let (_, expected) = rewound(&mut shell);
    let title = shell.undo.clone().unwrap();
    assert!(title.starts_with("Rewind "));
    merged(&mut shell);
    assert_eq!(shell.undo.as_deref(), Some(&*title), "the step was lost");
    let rewound = shell.on_server();
    assert!(rewound.playlists[0].history.is_empty());
    assert!(!facts_in(&rewound, 0).0 && !facts_in(&rewound, 2).0);

    for round in 0..2 {
        shell.send("undo", "", "", 0.0);
        shell.lists("undone", |s| s.undo.is_none() && s.redo.is_some());
        settled(&mut shell);
        let undone = shell.on_server();
        assert_eq!(undone.episode_states, expected.episode_states, "{round}");
        assert_eq!(by_finish(&undone), by_finish(&expected), "{round}");
        assert_eq!(
            substance_of_entries(&undone),
            substance_of_entries(&expected)
        );
        shell.send("redo", "", "", 0.0);
        shell.lists("redone", |s| s.undo.is_some() && s.redo.is_none());
        settled(&mut shell);
        let redone = shell.on_server();
        assert_eq!(redone.episode_states, rewound.episode_states, "{round}");
        assert!(redone.playlists[0].history.is_empty());
    }
}

/// 0 finished with 1 next. Then it was marked Played by hand, and 1 moved after another.
fn by_hand(shell: &Shell) -> Vec<Change> {
    let playlist_id = shell.on_server().playlists[0].id.clone();
    vec![
        Change::MarkPlayed {
            episode_id: id(0),
            source: PlayedSource::User {},
        },
        Change::AddEntry {
            playlist_id: playlist_id.clone(),
            episode_id: id(5),
            placement: Placement::Last,
        },
        Change::MoveEntry {
            playlist_id,
            episode_id: id(1),
            after: Some(id(5)),
        },
    ]
}

#[test]
fn a_rewind_after_edits_by_hand_is_taken_back_before_the_first_merge() {
    let mut shell = Shell::open_with(1_000, &SERVER, listened_here);
    let later = by_hand(&shell);
    let (local, expected) = rewound_after(&mut shell, later);
    assert_eq!(local.playlists[0].history[0].followed_by, Some(Some(id(1))));
    shell.send("undo", "", "", 0.0);
    shell.lists("undone", |s| s.undo.is_none() && s.redo.is_some());
    assert_eq!(shell.db().load_state().unwrap(), local);
    merged(&mut shell);
    assert_eq!(substance(&shell.on_server()), substance(&expected));
}

#[test]
fn a_rewind_after_edits_by_hand_undoes_exactly_once_merged() {
    let mut shell = Shell::open_with(1_000, &SERVER, listened_here);
    let later = by_hand(&shell);
    let (_, expected) = rewound_after(&mut shell, later);
    let source = PlayedSource::User {};
    let played = expected.episode_states[&id(0)].played.as_ref().unwrap();
    assert_eq!(played.source, source);
    assert!(played.at > expected.playlists[0].history[0].finished_at);
    merged(&mut shell);
    // The first time the merge says what undoes it, and after that the session does.
    for round in 0..2 {
        assert!(shell.on_server().playlists[0].history.is_empty());
        shell.send("undo", "", "", 0.0);
        shell.lists("undone", |s| s.undo.is_none() && s.redo.is_some());
        settled(&mut shell);
        assert_eq!(
            substance(&shell.on_server()),
            substance(&expected),
            "{round}"
        );
        shell.send("redo", "", "", 0.0);
        shell.lists("redone", |s| s.undo.is_some() && s.redo.is_none());
        settled(&mut shell);
    }
}

/// After the Rewind another Device listened to 0 to its end again. Its earlier finish has no
/// Entry left to come back from.
#[test]
fn a_rewind_is_not_partly_undone_once_an_episode_finished_again() {
    let mut shell = Shell::open_with(1_000, &SERVER, listened_here);
    rewound(&mut shell);
    merged(&mut shell);
    {
        let mut library = shell.server.library.lock().unwrap();
        let again = Change::MarkPlayed {
            episode_id: id(0),
            source: PlayedSource::Playback {
                playlist_id: library.state.playlists[0].id.clone(),
            },
        };
        let again = Operation {
            id: "again".into(),
            device_id: "phone".into(),
            sequence: 0,
            recorded_at: now(),
            change: again,
        };
        library.state = apply_operations(&library.state, &[again], None).state;
    }
    shell.send("sync", "", "", 0.0);
    settled(&mut shell);
    let before = shell.on_server();
    assert_eq!(before.playlists[0].history.len(), 1);

    shell.send("undo", "", "", 0.0);
    let deadline = Instant::now() + PATIENCE;
    loop {
        assert!(Instant::now() < deadline, "no answer");
        match shell.session.events.try_recv() {
            Ok(Event::Error { message }) => {
                assert!(message.contains("Rewind can't be undone"), "{message}");
                break;
            }
            Ok(_) => {}
            Err(_) => thread::sleep(Duration::from_millis(1)),
        }
    }
    shell.lists("refused", |s| s.undo.is_none() && s.redo.is_none());
    assert!(shell.db().load_outbox().unwrap().is_empty());
    assert_eq!(shell.db().load_state().unwrap(), before);
}

/// History, newest first. The server's own order depends on which Device it heard first.
fn by_finish(state: &State) -> Vec<HistoryItem> {
    let mut history = state.playlists[0].history.clone();
    history.sort_by_key(|h| std::cmp::Reverse(h.finished_at));
    history
}

fn substance_of_entries(state: &State) -> Value {
    let playlist = &state.playlists[0];
    let entries = playlist.entries.iter();
    json!([
        playlist.cursor,
        entries
            .map(|e| json!([e.episode_id, e.position]))
            .collect::<Vec<_>>()
    ])
}
