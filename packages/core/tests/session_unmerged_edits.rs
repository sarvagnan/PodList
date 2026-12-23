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
    Entry, EpisodeState, Operation, PlaybackSettings, Played, PlayedSource, State,
};
use podlist_core::session::{
    Command, Event, OpenedRustSession, RustSession, SessionBackend, SessionConfig,
};
use podlist_core::storage::LocalDatabase;
use podlist_core::storage::order::{BLOCK_SIZE, PAGE_SIZE};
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

impl Shell {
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
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let origin = format!("http://127.0.0.1:{}", address.port());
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
        // Short, because the path of a socket has a limit.
        let name = uuid::Uuid::new_v4().simple().to_string();
        let dir = std::env::temp_dir().join(format!("podlist-u-{}", &name[..8]));
        let session = RustSession::open_with_config(SessionConfig {
            data_dir: Some(dir.clone()),
            muted: true,
            mcp_enabled: Some(false),
            cli_enabled: Some(true),
            use_memory_secrets: true,
        });
        let mut shell = Self {
            server,
            session,
            dir,
            shown: facts[..4].to_vec(),
            generation: 0,
            busy: false,
            undo: None,
            redo: None,
        };
        shell.send("start", "", "", 0.0);
        shell.send("connect", "", &origin, 0.0);
        shell.shows("server rows", &facts[..4]);
        shell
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
                    return rows.iter().map(|r| (r.played, r.starred)).collect();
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
    let mut shell = Shell::open_with(episodes, &repeated(episodes), |library| {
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
