//! Subscribe in the desktop session: paired with an in-process server that announces changes
//! on `/api/live`, and in a standalone Library with a local feed.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use podlist_core::domain::types::{PlaybackSettings, State};
use podlist_core::session::{
    Command, Event, Library, OpenedRustSession, RustSession, SessionBackend, SessionConfig,
};
use podlist_core::storage::LocalDatabase;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tungstenite::handshake::derive_accept_key;
use tungstenite::protocol::{Role, WebSocket};

/// Only a failure takes this long. On a busy machine a local request can take a second.
const PATIENCE: Duration = Duration::from_secs(40);
/// Time for something that should not happen.
const LONG_ENOUGH: Duration = Duration::from_millis(400);

const FEED: &str = r#"<?xml version="1.0"?><rss version="2.0"><channel><title>Local Show</title>
<item><guid>a</guid><title>First</title><enclosure url="http://127.0.0.1:9/a.mp3" type="audio/mpeg"/></item>
</channel></rss>"#;

#[derive(Default)]
struct Catalogue {
    /// Podcasts, each with the cursor of its last change.
    podcasts: Vec<(i64, String, String)>,
    cursor: i64,
    /// Status for Subscribe and for the catalogue, when they fail.
    refuses: Option<u16>,
    unreadable: bool,
    /// The next Subscribe isn't handled until this gets something.
    hold_subscribe: Option<Receiver<()>>,
    /// The next catalogue answer with the added Podcast is made, then waits for this.
    hold_page: Option<Receiver<()>>,
    /// Catalogue requests now being answered, the most at once, and all of them.
    reading: usize,
    most: usize,
    reads: usize,
    listeners: usize,
}

impl Catalogue {
    fn save(&mut self, id: &str, title: &str) {
        self.cursor += 1;
        self.podcasts.retain(|(_, known, _)| known != id);
        self.podcasts.push((self.cursor, id.into(), title.into()));
    }

    fn page(&self, since: i64) -> Value {
        let changed = self.podcasts.iter().filter(|(at, ..)| *at > since);
        let subs = changed.map(|(_, id, title)| {
            json!({ "id": id, "feedUrl": format!("https://example.test/{id}.xml"),
                "title": title, "subscribedAt": 0 })
        });
        json!({ "cursor": self.cursor, "more": false, "episodes": [],
            "subscriptions": subs.collect::<Vec<_>>() })
    }
}

#[derive(Clone)]
struct Server {
    catalogue: Arc<Mutex<Catalogue>>,
    origin: String,
}

impl Server {
    /// Has one Podcast, "Beta".
    fn serve() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = Self {
            catalogue: Arc::default(),
            origin: format!("http://{}", listener.local_addr().unwrap()),
        };
        server.with(|c| c.save("beta", "Beta"));
        let serving = server.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let server = serving.clone();
                thread::spawn(move || {
                    let _ = server.respond(stream);
                });
            }
        });
        server
    }

    fn with<T>(&self, run: impl FnOnce(&mut Catalogue) -> T) -> T {
        run(&mut self.catalogue.lock().unwrap())
    }

    fn respond(&self, mut stream: TcpStream) -> std::io::Result<()> {
        let mut reader = BufReader::new(stream.try_clone()?);
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let path = line.split_whitespace().nth(1).unwrap_or("").to_owned();
        let (mut length, mut key) = (0, String::new());
        loop {
            let mut header = String::new();
            if reader.read_line(&mut header)? == 0 || header == "\r\n" {
                break;
            }
            let Some((name, value)) = header.split_once(':') else {
                continue;
            };
            match name.to_ascii_lowercase().as_str() {
                "content-length" => length = value.trim().parse().unwrap_or(0),
                "sec-websocket-key" => key = value.trim().to_owned(),
                _ => {}
            }
        }
        if path.split('?').next() == Some("/api/live") {
            return self.announce(stream, &key);
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body)?;
        let body: Value = serde_json::from_slice(&body).unwrap_or_default();
        let (status, text) = match self.answer(&path, body) {
            Ok(value) => (200, value.to_string()),
            Err(status) => (status, "{}".into()),
        };
        write!(
            stream,
            "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nX-PodList-Pairing: paired\r\nConnection: close\r\n\r\n{text}",
            text.len()
        )
    }

    fn answer(&self, path: &str, body: Value) -> Result<Value, u16> {
        if let Some(since) = path.strip_prefix("/api/library/changes?since=") {
            return self.read_page(since.parse().unwrap());
        }
        match path {
            "/api/devices" => Ok(body),
            "/api/sync/push" => Ok(json!({ "cursor": 1, "accepted": 0 })),
            "/api/sync/pull?since=0" | "/api/sync/pull?since=1" => {
                Ok(json!({ "cursor": 1, "operations": [],
                    "snapshot": State::initial(PlaybackSettings::default()) }))
            }
            "/api/subscriptions" => {
                let hold = self.with(|c| c.hold_subscribe.take());
                if let Some(hold) = hold {
                    let _ = hold.recv();
                }
                self.with(|c| match c.refuses {
                    Some(status) => Err(status),
                    None => {
                        assert_eq!(body["feedUrl"], "https://example.test/added.xml");
                        c.save("added", "Old");
                        Ok(json!({ "id": "added", "title": "Old" }))
                    }
                })
            }
            _ => Err(503),
        }
    }

    fn read_page(&self, since: i64) -> Result<Value, u16> {
        let (page, hold) = self.with(|c| {
            c.reads += 1;
            c.reading += 1;
            c.most = c.most.max(c.reading);
            let page = c.page(since);
            let added = page.to_string().contains("added");
            let page = if c.unreadable { Err(503) } else { Ok(page) };
            (page, if added { c.hold_page.take() } else { None })
        });
        if let Some(hold) = hold {
            let _ = hold.recv();
        }
        self.with(|c| c.reading -= 1);
        page
    }

    /// `/api/live`: the cursors when a client connects and whenever they change.
    fn announce(&self, mut stream: TcpStream, key: &str) -> std::io::Result<()> {
        write!(
            stream,
            "HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Accept: {}\r\n\r\n",
            derive_accept_key(key.as_bytes())
        )?;
        let mut socket = WebSocket::from_raw_socket(stream, Role::Server, None);
        let mut told = -1;
        loop {
            let cursor = self.with(|c| c.cursor);
            if cursor != told {
                let notice = json!({ "state": 1, "library": cursor, "reset": false });
                let text = tungstenite::Message::text(notice.to_string());
                if socket.send(text).is_err() {
                    return Ok(());
                }
                if told < 0 {
                    self.with(|c| c.listeners += 1);
                }
                told = cursor;
            }
            thread::sleep(Duration::from_millis(2));
        }
    }

    fn hold_subscribe(&self) -> Sender<()> {
        let (release, hold) = channel();
        self.with(|c| c.hold_subscribe = Some(hold));
        release
    }

    fn hold_page(&self) -> Sender<()> {
        let (release, hold) = channel();
        self.with(|c| c.hold_page = Some(hold));
        release
    }
}

fn wait_until(mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !done() {
        assert!(Instant::now() < deadline, "timed out");
        thread::sleep(Duration::from_millis(5));
    }
}

struct Desktop {
    dir: PathBuf,
    opened: OpenedRustSession,
}

impl Desktop {
    fn open(dir: &Path) -> Self {
        std::fs::create_dir_all(dir).unwrap();
        let opened = RustSession::open_with_config(SessionConfig {
            data_dir: Some(dir.to_owned()),
            muted: true,
            mcp_enabled: Some(false),
            cli_enabled: None,
            use_memory_secrets: true,
        });
        let dir = dir.to_owned();
        let desktop = Self { dir, opened };
        desktop.send("start", "");
        desktop
    }

    /// Connected, synced, and listening for changes.
    fn paired(server: &Server) -> Self {
        let name = format!("podlist-subscribe-{}", uuid::Uuid::new_v4());
        let desktop = Self::open(&std::env::temp_dir().join(name));
        desktop.connect(server);
        desktop
    }

    fn connect(&self, server: &Server) {
        let before = server.with(|c| c.listeners);
        self.send("connect", &server.origin);
        self.library(|l| !l.busy && has(l, "Beta"));
        wait_until(|| server.with(|c| c.listeners > before));
    }

    fn send(&self, action: &str, value: &str) {
        let command = Command::new(action, "", value, 0.0);
        self.opened.backend.send(command);
    }

    fn subscribe(&self) {
        self.send("subscribeFeed", "https://example.test/added.xml");
    }

    fn wait(&self, mut pred: impl FnMut(&Event) -> bool) -> Event {
        let deadline = Instant::now() + PATIENCE;
        loop {
            match self.opened.events.try_recv() {
                Ok(event) if pred(&event) => return event,
                Ok(_) => {}
                Err(_) => {
                    assert!(Instant::now() < deadline, "timed out waiting for event");
                    thread::sleep(Duration::from_millis(5));
                }
            }
        }
    }

    fn library(&self, mut pred: impl FnMut(&Library) -> bool) {
        self.wait(|e| matches!(e, Event::Library(l) if pred(l)));
    }

    fn notice(&self, text: &str) {
        self.wait(|e| match e {
            Event::Error { message } => panic!("{message}"),
            Event::Notice { message } => message == text,
            _ => false,
        });
    }

    /// The paired Library's file.
    fn paired_library(&self) -> LocalDatabase {
        let mut folders = std::fs::read_dir(&self.dir).unwrap().flatten();
        let folder = folders.find(|f| f.file_name().to_string_lossy().starts_with("server-"));
        LocalDatabase::open(folder.unwrap().path().join("library.sqlite")).unwrap()
    }

    fn quit(self) -> PathBuf {
        self.send("quit", "");
        let _ = self.opened.closed.recv_blocking();
        self.dir
    }

    fn close(self) {
        let _ = std::fs::remove_dir_all(self.quit());
    }
}

fn has(library: &Library, title: &str) -> bool {
    library.items.iter().any(|i| i.name == title)
}

fn added(db: &LocalDatabase) -> Option<String> {
    let all = db.list_subscriptions(true).unwrap();
    all.into_iter().find(|s| s.id == "added").map(|s| s.title)
}

fn cursor(db: &LocalDatabase) -> i64 {
    let saved = db.get_meta("libraryCursor").unwrap();
    saved.map_or(0, |c| c.parse().unwrap())
}

#[test]
fn paired_subscribe_and_live_updates_read_the_catalogue_one_at_a_time() {
    let server = Server::serve();
    let desktop = Desktop::paired(&server);
    let release = server.hold_page();
    desktop.subscribe();
    // The server has subscribed, which is what this says. The catalogue follows.
    desktop.notice("Subscribed to “Old”");
    wait_until(|| server.with(|c| c.hold_page.is_none()));

    // The Podcast changes twice while its first version is on the way, each announced.
    for title in ["Newer", "New"] {
        server.with(|c| c.save("added", title));
        desktop.send("sync", "");
        thread::sleep(LONG_ENOUGH);
    }
    let db = desktop.paired_library();
    assert_eq!(added(&db), None);
    release.send(()).unwrap();

    desktop.library(|l| !l.busy && has(l, "New"));
    wait_until(|| server.with(|c| c.reading == 0));
    assert_eq!(server.with(|c| c.most), 1);
    assert_eq!((added(&db).as_deref(), cursor(&db)), (Some("New"), 4));
    // Later syncs leave it alone.
    desktop.send("sync", "");
    desktop.library(|l| !l.busy);
    assert_eq!((added(&db).as_deref(), cursor(&db)), (Some("New"), 4));
    desktop.close();
}

#[test]
fn paired_subscribe_says_when_the_server_refuses_and_can_be_repeated() {
    let server = Server::serve();
    let desktop = Desktop::paired(&server);
    server.with(|c| c.refuses = Some(502));
    desktop.subscribe();
    let feed = "didn’t give a podcast feed";
    desktop.wait(|e| matches!(e, Event::Error { message } if message.contains(feed)));
    desktop.library(|l| !l.busy);
    assert_eq!(added(&desktop.paired_library()), None);

    server.with(|c| c.refuses = None);
    desktop.subscribe();
    desktop.notice("Subscribed to “Old”");
    desktop.library(|l| !l.busy && has(l, "Old"));
    desktop.close();
}

#[test]
fn paired_subscribe_stands_when_only_the_sync_after_it_fails() {
    let server = Server::serve();
    let desktop = Desktop::paired(&server);
    server.with(|c| c.unreadable = true);
    desktop.subscribe();
    desktop.notice("Subscribed to “Old”");
    desktop.library(|l| !l.busy && !l.error.is_empty());
    assert_eq!(added(&desktop.paired_library()), None);

    server.with(|c| c.unreadable = false);
    desktop.send("sync", "");
    desktop.library(|l| !l.busy && l.error.is_empty() && has(l, "Old"));
    desktop.close();
}

#[test]
fn quitting_during_a_paired_subscribe_does_not_wait_and_the_next_start_shows_it() {
    let server = Server::serve();
    let desktop = Desktop::paired(&server);
    let release = server.hold_subscribe();
    desktop.subscribe();
    wait_until(|| server.with(|c| c.hold_subscribe.is_none()));
    let db = desktop.paired_library();
    let dir = desktop.quit();

    // The answer comes after the session closed. Nothing reads or writes for it.
    wait_until(|| server.with(|c| c.reading == 0));
    let reads = server.with(|c| c.reads);
    release.send(()).unwrap();
    wait_until(|| server.with(|c| c.cursor == 2));
    thread::sleep(LONG_ENOUGH);
    assert_eq!(server.with(|c| c.reads), reads);
    assert_eq!((added(&db), cursor(&db)), (None, 1));

    let desktop = Desktop::open(&dir);
    desktop.library(|l| !l.busy && has(l, "Old"));
    assert_eq!((added(&db).as_deref(), cursor(&db)), (Some("Old"), 2));
    desktop.close();
}

#[test]
fn a_paired_subscribe_does_not_reach_a_later_profile() {
    let server = Server::serve();
    let desktop = Desktop::paired(&server);
    let release = server.hold_subscribe();
    desktop.subscribe();
    wait_until(|| server.with(|c| c.hold_subscribe.is_none()));
    desktop.send("standalone", "");
    desktop.library(|l| !l.busy && !has(l, "Beta"));
    release.send(()).unwrap();
    wait_until(|| server.with(|c| c.cursor == 2));
    thread::sleep(LONG_ENOUGH);

    desktop.send("create", "Commute");
    desktop.wait(|e| match e {
        Event::Notice { message } => panic!("{message}"),
        Event::Library(l) => {
            assert!(!has(l, "Old"));
            has(l, "Commute")
        }
        _ => false,
    });
    // Back on the server, it shows.
    desktop.connect(&server);
    assert_eq!(added(&desktop.paired_library()).as_deref(), Some("Old"));
    desktop.close();
}

#[test]
fn a_sync_left_behind_by_reconnecting_does_not_bring_back_an_older_page() {
    let server = Server::serve();
    let desktop = Desktop::paired(&server);
    let release = server.hold_page();
    desktop.subscribe();
    wait_until(|| server.with(|c| c.hold_page.is_none()));

    // The sync still waiting belongs to the profile as it was opened before.
    desktop.send("standalone", "");
    server.with(|c| c.save("added", "New"));
    desktop.connect(&server);
    let db = desktop.paired_library();
    assert_eq!((added(&db).as_deref(), cursor(&db)), (Some("New"), 3));
    release.send(()).unwrap();
    // It has its answer now, and ends without asking for more.
    wait_until(|| server.with(|c| c.reading == 0));
    thread::sleep(LONG_ENOUGH);
    assert_eq!((added(&db).as_deref(), cursor(&db)), (Some("New"), 3));
    desktop.close();
}

#[test]
fn standalone_subscribe_saves_the_feed_itself() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let feed = format!("http://{}/feed.xml", listener.local_addr().unwrap());
    let asked = Arc::new(Mutex::new(0));
    let counted = asked.clone();
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
                line.clear();
            }
            *counted.lock().unwrap() += 1;
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/rss+xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{FEED}",
                FEED.len()
            );
        }
    });
    let name = format!("podlist-subscribe-{}", uuid::Uuid::new_v4());
    let desktop = Desktop::open(&std::env::temp_dir().join(name));
    desktop.send("standalone", "");
    desktop.library(|l| !l.busy);
    desktop.send("subscribeFeed", &feed);
    // Saved before it's announced, and nothing follows.
    let mut shown = false;
    desktop.wait(|e| match e {
        Event::Error { message } => panic!("{message}"),
        Event::Library(l) => {
            shown |= !l.busy && has(l, "Local Show");
            false
        }
        Event::Notice { message } => message == "Subscribed to “Local Show”",
        _ => false,
    });
    assert!(shown);
    assert_eq!(*asked.lock().unwrap(), 1);
    desktop.close();
}
