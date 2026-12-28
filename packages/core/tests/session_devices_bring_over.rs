//! Devices and Bring Over through the session protocol, against an in-process
//! fake PodList server that speaks `/api/access`, sync, Library changes and the
//! Bring Over catalogue import over real HTTP.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use podlist_core::domain::reducer::apply_operations;
use podlist_core::domain::types::{
    Change, Device, Entry, Episode, EpisodeState, Operation, Placement, PlaybackSettings, Played,
    PlayedSource, Playlist, State, Subscription,
};
use podlist_core::session::{
    BringOverSnapshot, Command, DevicesSnapshot, Event, RustSession, SessionBackend, SessionConfig,
};
use podlist_core::storage::{DownloadFiles, DownloadRecord, LocalDatabase};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const SERVER_ID: &str = "6f1d3c1e-8a55-4f3a-9a52-0c7cbe6a1f00";
const GIF: &str = "R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";
const FEED_A: &str = "https://feeds.example.test/a.xml";
const FEED_B: &str = "https://feeds.example.test/b.xml";

#[derive(Clone)]
struct Dev {
    id: String,
    name: String,
    admin: bool,
    token: String,
}

#[derive(Default)]
struct Server {
    name: String,
    devices: Vec<Dev>,
    invitations: Vec<(String, String, bool)>,
    codes: Vec<String>,
    subs: Vec<Subscription>,
    episodes: Vec<Episode>,
    library: i64,
    state: State,
    log: Vec<Operation>,
    registered: Vec<Device>,
    hits: HashMap<String, usize>,
    /// Bring Over catalogue requests after this many fail with 503.
    fail_after: Option<usize>,
    fail_status: bool,
    unauthorized: usize,
    next: usize,
}

impl Server {
    fn id(&mut self, prefix: &str) -> String {
        self.next += 1;
        format!("{prefix}_{}", self.next)
    }

    fn by_token(&self, token: &str) -> Option<Dev> {
        self.devices.iter().find(|d| d.token == token).cloned()
    }

    fn status(&self, me: Option<&Dev>) -> Value {
        let row = |d: &Dev| json!({ "id": d.id, "name": d.name, "admin": i64::from(d.admin), "seen": 1_766_000_000_000_i64 });
        let mut v = json!({
            "serverId": SERVER_ID, "name": self.name, "claimed": true, "canClaim": false,
            "device": me.map(row),
        });
        if me.is_some_and(|d| d.admin) {
            v["devices"] = self.devices.iter().map(row).collect();
            v["invitations"] = self
                .invitations
                .iter()
                .map(|(id, _, admin)| json!({ "id": id, "admin": i64::from(*admin), "expires": 4_102_444_800_000_i64, "issuer": "x" }))
                .collect();
            v["sharing"] = json!({ "state": "Off", "canChange": false });
        }
        v
    }

    fn access(&mut self, me: Option<Dev>, body: &Value) -> (u16, Value) {
        let action = body["action"].as_str().unwrap_or("");
        let id = body["id"].as_str().unwrap_or("").to_string();
        match action {
            "status" if self.fail_status => return (503, json!({})),
            "status" => return (200, self.status(me.as_ref())),
            "pair" => {
                let code = body["code"].as_str().unwrap_or("");
                if body["serverId"].as_str() != Some(SERVER_ID)
                    || !self.codes.iter().any(|c| c == code)
                {
                    return (401, json!({ "error": "bad code" }));
                }
                let token = format!("secret-token-{}", self.next + 1);
                let dev = Dev {
                    id: self.id("dev"),
                    name: body["name"].as_str().unwrap_or("Device").into(),
                    admin: true,
                    token: token.clone(),
                };
                let device_id = dev.id.clone();
                self.devices.insert(0, dev);
                return (
                    200,
                    json!({ "token": token, "id": device_id, "serverId": SERVER_ID }),
                );
            }
            _ => {}
        }
        let Some(me) = me else {
            return (401, json!({ "error": "Pair this device to continue." }));
        };
        if action == "logout" {
            self.devices.retain(|d| d.id != me.id);
            return (200, json!({ "ok": true }));
        }
        if !me.admin {
            return (403, json!({ "error": "Administrator access required." }));
        }
        let admins_except =
            |devices: &[Dev], id: &str| devices.iter().any(|d| d.admin && d.id != id);
        match action {
            "invite" => {
                let inv = self.id("inv");
                let code = "ABCD-EFGH".to_string();
                self.invitations
                    .push((inv.clone(), code.clone(), body["admin"] == json!(true)));
                (
                    200,
                    json!({
                        "code": code, "id": inv, "expires": 4_102_444_800_000_i64,
                        "link": format!("https://pods.example.test/devices#pair={code}&server={SERVER_ID}"),
                        "qr": format!("data:image/gif;base64,{GIF}"),
                    }),
                )
            }
            "cancel" => {
                self.invitations.retain(|(i, _, _)| *i != id);
                (200, json!({ "ok": true }))
            }
            "revoke" | "role" => {
                let demote = action == "role" && body["admin"] != json!(true);
                let target_admin = self.devices.iter().any(|d| d.id == id && d.admin);
                if (action == "revoke" || demote)
                    && target_admin
                    && !admins_except(&self.devices, &id)
                {
                    return (
                        409,
                        json!({ "error": "Add another administrator before removing the last one." }),
                    );
                }
                if action == "revoke" {
                    self.devices.retain(|d| d.id != id);
                } else if let Some(d) = self.devices.iter_mut().find(|d| d.id == id) {
                    d.admin = !demote;
                }
                (200, json!({ "ok": true }))
            }
            "rename" => {
                self.name = body["name"].as_str().unwrap_or("").into();
                (200, json!({ "ok": true }))
            }
            "recovery" => (200, json!({ "code": "RECO-VERY-CODE" })),
            _ => (400, json!({ "error": "Unknown request." })),
        }
    }

    fn bring_over(&mut self, body: &Value) -> (u16, Value) {
        for s in body["subscriptions"].as_array().into_iter().flatten() {
            let feed = s["feedUrl"].as_str().unwrap().to_string();
            if self.subs.iter().any(|x| x.feed_url == feed) {
                continue;
            }
            let id = self.id("sub");
            let mut v = s.clone();
            v["id"] = json!(id);
            self.subs.push(serde_json::from_value(v).unwrap());
        }
        for e in body["episodes"].as_array().into_iter().flatten() {
            let feed = e["feedUrl"].as_str().unwrap();
            let Some(sub) = self
                .subs
                .iter()
                .find(|s| s.feed_url == feed)
                .map(|s| s.id.clone())
            else {
                return (
                    400,
                    json!({ "_tag": "MissingSubscription", "feedUrl": feed }),
                );
            };
            let guid = e["guid"].as_str().unwrap();
            if self
                .episodes
                .iter()
                .any(|x| x.subscription_id == sub && x.guid == guid)
            {
                continue;
            }
            let mut v = e.clone();
            v.as_object_mut().unwrap().remove("feedUrl");
            v["id"] = json!(self.id("ep"));
            v["subscriptionId"] = json!(sub);
            self.episodes.push(serde_json::from_value(v).unwrap());
        }
        self.library += 1;
        (204, Value::Null)
    }

    fn handle(&mut self, method: &str, path: &str, auth: &str, body: &str) -> (u16, Value) {
        let (route, query) = path.split_once('?').unwrap_or((path, ""));
        let since: i64 = query
            .strip_prefix("since=")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let body: Value = serde_json::from_str(body).unwrap_or(Value::Null);
        let me = auth.strip_prefix("Bearer ").and_then(|t| self.by_token(t));
        *self.hits.entry(route.to_string()).or_default() += 1;
        match (method, route) {
            ("GET", "/api/health") => {
                return (200, json!({ "status": "ok", "protocolVersion": 12 }));
            }
            ("POST", "/api/access") => return self.access(me, &body),
            _ => {}
        }
        if me.is_none() {
            self.unauthorized += 1;
            return (401, json!({ "error": "Pair this device at /devices." }));
        }
        match (method, route) {
            ("POST", "/api/devices") => {
                let device: Device = serde_json::from_value(body.clone()).unwrap();
                self.registered.retain(|d| d.id != device.id);
                self.registered.push(device);
                (200, body)
            }
            ("POST", "/api/sync/push") => {
                let ops: Vec<Operation> =
                    serde_json::from_value(body["operations"].clone()).unwrap();
                let fresh: Vec<Operation> = ops
                    .into_iter()
                    .filter(|op| !self.log.iter().any(|o| o.id == op.id))
                    .collect();
                self.state = apply_operations(&self.state, &fresh, None).state;
                let accepted = fresh.len();
                self.log.extend(fresh);
                (
                    200,
                    json!({ "cursor": self.log.len(), "accepted": accepted }),
                )
            }
            ("GET", "/api/sync/pull") => {
                if since == 0 {
                    (
                        200,
                        json!({ "cursor": self.log.len(), "snapshot": self.state, "operations": [] }),
                    )
                } else {
                    let ops = &self.log[(since as usize).min(self.log.len())..];
                    (
                        200,
                        json!({ "cursor": self.log.len(), "snapshot": null, "operations": ops }),
                    )
                }
            }
            ("GET", "/api/library/changes") => {
                let fresh = since < self.library;
                (
                    200,
                    json!({
                        "cursor": self.library, "more": false,
                        "subscriptions": if fresh { json!(self.subs) } else { json!([]) },
                        "episodes": if fresh { json!(self.episodes) } else { json!([]) },
                    }),
                )
            }
            ("POST", "/api/subscriptions/bring-over") => {
                let n = self.hits[route];
                if self.fail_after.is_some_and(|limit| n > limit) {
                    return (503, json!({ "error": "unavailable" }));
                }
                self.bring_over(&body)
            }
            ("POST", "/api/subscriptions") => {
                let feed = body["feedUrl"].as_str().unwrap();
                let sub = self.subs.iter_mut().find(|s| s.feed_url == feed).unwrap();
                sub.unsubscribed_at = None;
                let v = json!(sub);
                self.library += 1;
                (200, v)
            }
            _ => (404, json!({ "error": "not found" })),
        }
    }
}

fn serve(server: Arc<Mutex<Server>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let server = server.clone();
            thread::spawn(move || {
                let _ = respond(stream, &server);
            });
        }
    });
    origin
}

fn respond(stream: TcpStream, server: &Mutex<Server>) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        // Closed without asking for anything, as a live connection is when the app quits.
        return Ok(());
    }
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("").to_string();
    let mut length = 0;
    let mut auth = String::new();
    let mut upgrade = false;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 || header == "\r\n" {
            break;
        }
        let (name, value) = header.split_once(':').unwrap_or((&header, ""));
        let value = value.trim();
        match name.to_ascii_lowercase().as_str() {
            "content-length" => length = value.parse().unwrap_or(0),
            "authorization" => auth = value.to_string(),
            "upgrade" => upgrade = true,
            _ => {}
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let (status, value) = if upgrade {
        (404, json!({}))
    } else {
        server
            .lock()
            .unwrap()
            .handle(&method, &path, &auth, &String::from_utf8_lossy(&body))
    };
    let text = if status == 204 {
        String::new()
    } else {
        value.to_string()
    };
    let mut out = stream;
    write!(
        out,
        "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nX-PodList-Pairing: paired\r\nConnection: close\r\n\r\n{text}",
        text.len()
    )?;
    out.flush()
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

struct Session {
    opened: podlist_core::session::OpenedRustSession,
    seen: Vec<String>,
}

impl Session {
    fn open(dir: &Path) -> Self {
        let opened = RustSession::open_with_config(SessionConfig {
            data_dir: Some(dir.to_path_buf()),
            muted: true,
            mcp_enabled: Some(false),
            cli_enabled: None,
            use_memory_secrets: true,
        });
        Self {
            opened,
            seen: Vec::new(),
        }
    }

    fn send(&self, action: &str, id: &str, value: &str, number: f64) {
        self.opened
            .backend
            .send(Command::new(action, id, value, number));
    }

    fn wait(&mut self, what: &str, mut pred: impl FnMut(&Event) -> bool) -> Event {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            if let Ok(event) = self.opened.events.try_recv() {
                // Every event the shell ever sees is checked for credentials.
                self.seen.push(serde_json::to_string(&event).unwrap());
                if pred(&event) {
                    return event;
                }
            }
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn devices(
        &mut self,
        what: &str,
        mut pred: impl FnMut(&DevicesSnapshot) -> bool,
    ) -> DevicesSnapshot {
        match self.wait(
            what,
            |e| matches!(e, Event::Devices(d) if !d.busy && pred(d)),
        ) {
            Event::Devices(d) => d,
            _ => unreachable!(),
        }
    }

    fn bring_over(
        &mut self,
        what: &str,
        mut pred: impl FnMut(&BringOverSnapshot) -> bool,
    ) -> BringOverSnapshot {
        match self.wait(what, |e| matches!(e, Event::BringOver(b) if pred(b))) {
            Event::BringOver(b) => b,
            _ => unreachable!(),
        }
    }

    fn quit(mut self) -> Vec<String> {
        self.send("quit", "", "", 0.0);
        let _ = self.opened.closed.recv_blocking();
        while let Ok(event) = self.opened.events.try_recv() {
            self.seen.push(serde_json::to_string(&event).unwrap());
        }
        self.seen
    }
}

fn temp_dir(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("podlist-{name}-{}", uuid::Uuid::new_v4()))
}

fn pairing_link(origin: &str, code: &str) -> String {
    format!("{origin}/devices#pair={code}&server={SERVER_ID}")
}

fn library_dir(dir: &Path, origin: &str) -> PathBuf {
    let hash = format!("{:x}", Sha256::digest(origin.as_bytes()));
    dir.join(format!("server-{}", &hash[..16]))
}

#[test]
fn one_time_codes_survive_a_failed_devices_refresh() {
    let server = Arc::new(Mutex::new(Server {
        codes: vec!["PAIR-0001".into()],
        ..Default::default()
    }));
    let origin = serve(server.clone());
    let dir = temp_dir("devices-refresh");
    let mut s = Session::open(&dir);
    s.send("start", "", "", 0.0);
    s.send("connect", "", &pairing_link(&origin, "PAIR-0001"), 0.0);
    s.wait(
        "connected library",
        |e| matches!(e, Event::Library(l) if l.source.contains("127.0.0.1") && !l.busy),
    );
    s.send("devices", "open", "", 0.0);
    s.devices("device list", |d| d.device.is_some());
    server.lock().unwrap().fail_status = true;

    s.send("devices", "invite", "", 1.0);
    let d = s.devices("invite", |_| true);
    assert!(d.error.contains("refresh"));
    let invite = d.invite.unwrap();
    assert!(invite.admin);
    assert_eq!(invite.code, "ABCD-EFGH");
    s.send("devices", "recovery", "", 0.0);
    let d = s.devices("recovery", |_| true);
    assert!(d.error.contains("refresh"));
    assert_eq!(d.recovery_code, "RECO-VERY-CODE");

    server.lock().unwrap().fail_status = false;
    s.send("devices", "refresh", "", 0.0);
    let d = s.devices("refreshed list", |_| true);
    assert!(d.error.is_empty());
    assert_eq!(d.invite, Some(invite));
    assert_eq!(d.recovery_code, "RECO-VERY-CODE");
    s.quit();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn devices_window_manages_the_server_without_exposing_credentials() {
    let server = Arc::new(Mutex::new(Server {
        name: "Home".into(),
        codes: vec!["PAIR-0001".into()],
        devices: vec![Dev {
            id: "dev-phone".into(),
            name: "Phone".into(),
            admin: false,
            token: "phone-token".into(),
        }],
        ..Default::default()
    }));
    let origin = serve(server.clone());
    let dir = temp_dir("devices");
    let mut s = Session::open(&dir);
    s.send("start", "", "", 0.0);
    s.send("connect", "", &pairing_link(&origin, "PAIR-0001"), 0.0);
    s.wait(
        "connected library",
        |e| matches!(e, Event::Library(l) if l.source.contains("127.0.0.1") && !l.busy),
    );

    s.send("devices", "open", "", 0.0);
    let d = s.devices("device list", |d| d.devices.len() == 2);
    assert!(d.open && d.error.is_empty());
    assert_eq!(d.server_name, "Home");
    assert_eq!(d.server_id, SERVER_ID);
    let me = d.device.clone().unwrap();
    assert!(me.current && me.admin);
    assert!(
        d.devices
            .iter()
            .any(|x| x.id == "dev-phone" && !x.admin && !x.current)
    );

    s.send("devices", "invite", "", 0.0);
    let d = s.devices("invite", |d| d.invite.is_some());
    let invite = d.invite.clone().unwrap();
    assert_eq!(invite.code, "ABCD-EFGH");
    assert!(invite.link.contains("#pair=ABCD-EFGH"));
    assert!(!invite.qr_png.is_empty(), "QR converted to PNG");
    assert_eq!(d.invitations.len(), 1);

    s.send("devices", "cancel", &invite.id, 0.0);
    let d = s.devices("cancelled", |d| d.invitations.is_empty());
    assert!(d.invite.is_none(), "a cancelled link is no longer shown");

    s.send("devices", "role", "dev-phone", 1.0);
    s.devices("promoted", |d| {
        d.devices.iter().any(|x| x.id == "dev-phone" && x.admin)
    });
    s.send("devices", "revoke", "dev-phone", 0.0);
    let d = s.devices("revoked", |d| d.devices.len() == 1);
    assert_eq!(d.devices[0].id, me.id);

    // The last administrator cannot demote itself.
    s.send("devices", "role", &me.id, 0.0);
    let d = s.devices("last admin", |d| !d.error.is_empty());
    assert!(d.error.contains("another administrator"), "{}", d.error);

    s.send("devices", "rename", "  Attic  ", 0.0);
    s.devices("renamed", |d| {
        d.server_name == "Attic" && d.error.is_empty()
    });
    s.send("devices", "recovery", "", 0.0);
    s.devices("recovery", |d| d.recovery_code == "RECO-VERY-CODE");
    s.send("devices", "close", "", 0.0);
    let d = s.devices("closed", |d| !d.open);
    assert!(
        d.recovery_code.is_empty() && d.invite.is_none(),
        "shown-once values are dropped"
    );

    // Removing this computer forgets its credential and returns to Welcome.
    s.send("devices", "open", "", 0.0);
    s.devices("reopened", |d| d.device.is_some());
    s.send("devices", "revoke", &me.id, 0.0);
    s.wait(
        "welcome",
        |e| matches!(e, Event::Library(l) if l.source.is_empty()),
    );
    assert!(server.lock().unwrap().devices.is_empty());

    let seen = s.quit();
    let token = "secret-token-";
    assert!(
        seen.iter().all(|e| !e.contains(token)),
        "no event carries the Bearer token"
    );
    assert_eq!(server.lock().unwrap().unauthorized, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

fn subscription(id: &str, feed: &str, title: &str) -> Subscription {
    Subscription {
        id: id.into(),
        feed_url: feed.into(),
        website_url: None,
        title: title.into(),
        author: None,
        description: None,
        artwork: None,
        subscribed_at: 1_000,
        unsubscribed_at: None,
        played_threshold: None,
        playback_settings: Default::default(),
    }
}

fn episode(id: &str, sub: &str, guid: &str) -> Episode {
    Episode {
        id: id.into(),
        subscription_id: sub.into(),
        guid: guid.into(),
        title: format!("Episode {guid}"),
        description: String::new(),
        published: 1_000_000,
        duration: Some(1800.0),
        audio_url: format!("https://media.example.test/{guid}.mp3"),
        website_url: None,
        artwork: None,
        chapters: Vec::new(),
        audio_updated_at: None,
    }
}

/// A Standalone Library with two Podcasts, Playlists, Positions, Played,
/// Starred and one stored download.
fn seed_standalone(dir: &Path, now: i64) {
    let base = dir.join("standalone");
    let mut db = LocalDatabase::open(base.join("library.sqlite")).unwrap();
    db.set_meta("deviceId", "standalone-device").unwrap();
    db.upsert_subscriptions(&[
        subscription("s-a", FEED_A, "Alpha"),
        subscription("s-b", FEED_B, "Beta"),
    ])
    .unwrap();
    let mut episodes: Vec<Episode> = (0..3)
        .map(|i| episode(&format!("a{i}"), "s-a", &format!("ga{i}")))
        .collect();
    episodes.extend((0..250).map(|i| episode(&format!("b{i}"), "s-b", &format!("gb{i}"))));
    db.upsert_episodes(&episodes).unwrap();
    let mut state = State::initial(PlaybackSettings::default());
    state.playlists[0].entries = vec![
        Entry {
            episode_id: "a0".into(),
            position: 0.0,
            position_at: now - 5_000,
        },
        Entry {
            episode_id: "b7".into(),
            position: 125.0,
            position_at: now - 1_000,
        },
    ];
    state.playlists[0].cursor = Some("b7".into());
    state.playlists.push(Playlist {
        id: "pl-walk".into(),
        name: "Walk".into(),
        is_default: false,
        clear_on_played: false,
        entries: vec![Entry {
            episode_id: "b1".into(),
            position: 0.0,
            position_at: now - 2_000,
        }],
        cursor: Some("b1".into()),
        history: Vec::new(),
        timeline: Vec::new(),
        edits: None,
    });
    state.episode_states.insert(
        "a1".into(),
        EpisodeState {
            episode_id: "a1".into(),
            played: Some(Played {
                at: now - 9_000,
                source: PlayedSource::User {},
            }),
            starred: true,
        },
    );
    db.save_state(&state).unwrap();
    // Start with a legacy snapshot and then listen, finish and remove an Entry.
    // No part of this history can be inferred from the final queue alone.
    use podlist_core::sync::{HttpTransport, SyncClient};
    for (offset, change) in [
        Change::AddEntry {
            playlist_id: "pl-walk".into(),
            episode_id: "b4".into(),
            placement: Placement::Last,
        },
        Change::ReportPosition {
            playlist_id: "pl-walk".into(),
            episode_id: "b4".into(),
            position: 19.,
            listened_at: now - 700,
            listening: None,
        },
        Change::MarkPlayed {
            episode_id: "b4".into(),
            source: PlayedSource::Playback {
                playlist_id: "pl-walk".into(),
            },
        },
        Change::RemoveEntry {
            playlist_id: "pl-walk".into(),
            episode_id: "b4".into(),
        },
    ]
    .into_iter()
    .enumerate()
    {
        SyncClient::<HttpTransport>::record_edit(
            &mut db,
            "standalone-device",
            change,
            now - 800 + 100 * offset as i64,
            true,
        )
        .unwrap();
    }
    assert!(db.load_outbox().unwrap().is_empty());
    DownloadFiles::new(base.join("downloads"))
        .unwrap()
        .write("b7", b"ID3 audio")
        .unwrap();
    db.record_download(&DownloadRecord {
        episode_id: "b7".into(),
        manual: false,
        bytes: 9,
        saved_at: now,
    })
    .unwrap();
}

#[test]
fn bring_over_previews_resumes_after_interruption_and_keeps_the_source() {
    let now = now();
    let dir = temp_dir("bring-over");
    seed_standalone(&dir, now);
    let source_db = dir.join("standalone").join("library.sqlite");

    // Feed A is on the server already, unsubscribed, with one matching Episode.
    let mut a = subscription("sub_old", FEED_A, "Alpha");
    a.unsubscribed_at = Some(5);
    let server = Arc::new(Mutex::new(Server {
        name: "Home".into(),
        codes: vec!["PAIR-0001".into(), "PAIR-0002".into()],
        subs: vec![a],
        episodes: vec![episode("ep_old", "sub_old", "ga0")],
        library: 1,
        state: State::initial(PlaybackSettings::default()),
        fail_after: Some(1),
        next: 100,
        ..Default::default()
    }));
    let origin = serve(server.clone());

    let mut s = Session::open(&dir);
    s.send("start", "", "", 0.0);
    s.send("standalone", "", "", 0.0);
    s.wait(
        "standalone",
        |e| matches!(e, Event::Library(l) if !l.source.is_empty() && !l.busy),
    );
    s.send("connect", "", &pairing_link(&origin, "PAIR-0001"), 0.0);

    // Coming from the Standalone Library opens the preview on its own.
    let offer = s.bring_over("offer", |b| b.status == "offer");
    assert!(offer.open);
    assert_eq!(offer.address, origin);
    // The Standalone Library is closed now; from here on it is only read.
    let source_bytes = std::fs::read(&source_db).unwrap();
    let source_state = LocalDatabase::open_read_only(&source_db)
        .unwrap()
        .load_state()
        .unwrap();
    let p = &offer.preview;
    assert_eq!((p.added_subscriptions, p.merged_subscriptions), (1, 1));
    assert_eq!((p.added_episodes, p.merged_episodes), (252, 1));
    assert_eq!((p.playlists, p.entries, p.positions), (1, 3, 1));
    assert_eq!((p.played, p.starred, p.downloads), (2, 1, 1));

    // Not Now keeps the Libraries apart; Settings can show the preview again.
    s.send("bringOver", "decline", "", 0.0);
    s.bring_over("declined", |b| b.status == "offer" && !b.open);
    s.send("bringOver", "show", "", 0.0);
    s.bring_over("shown", |b| b.open);

    // The server fails after the first Podcast's catalogue: progress is saved.
    s.send("bringOver", "accept", "", 0.0);
    let failed = s.bring_over("interrupted", |b| b.status == "error");
    assert!(
        failed.error.contains("Progress is saved"),
        "{}",
        failed.error
    );
    assert_eq!((failed.feeds, failed.feed_total), (1, 2));
    s.quit();
    let a_requests = server.lock().unwrap().hits["/api/subscriptions/bring-over"];

    // After relaunching and pairing again, the saved transfer resumes by itself.
    server.lock().unwrap().fail_after = None;
    // (Pairing first: the in-memory credential store starts empty on relaunch.)
    let mut s = Session::open(&dir);
    s.send("connect", "", &pairing_link(&origin, "PAIR-0002"), 0.0);
    let done = s.bring_over("complete", |b| b.status == "complete");
    assert_eq!((done.feeds, done.downloads, done.download_total), (2, 1, 1));
    s.wait(
        "notice",
        |e| matches!(e, Event::Notice { message } if message.contains("brought over")),
    );

    {
        let srv = server.lock().unwrap();
        // Feed A was imported once; Feed B took three requests of 100 Episodes.
        assert_eq!(srv.hits["/api/subscriptions/bring-over"], a_requests + 3);
        assert_eq!(srv.subs.len(), 2);
        assert!(
            srv.subs.iter().all(|s| s.unsubscribed_at.is_none()),
            "both Podcasts subscribed"
        );
        assert_eq!(srv.episodes.len(), 253);
        assert!(
            srv.registered
                .iter()
                .any(|d| d.id == "standalone-device" && d.name == "PodList Standalone")
        );
        let ep = |guid: &str| {
            srv.episodes
                .iter()
                .find(|e| e.guid == guid)
                .unwrap()
                .id
                .clone()
        };
        let default = &srv.state.playlists[0];
        let entries: Vec<_> = default
            .entries
            .iter()
            .map(|e| (e.episode_id.clone(), e.position))
            .collect();
        assert_eq!(entries, vec![(ep("ga0"), 0.0), (ep("gb7"), 125.0)]);
        assert_eq!(default.cursor.as_deref(), Some(ep("gb7").as_str()));
        let walk = srv
            .state
            .playlists
            .iter()
            .find(|p| p.name == "Walk")
            .unwrap();
        assert_eq!(walk.entries[0].episode_id, ep("gb1"));
        assert!(!walk.clear_on_played);
        assert_eq!(walk.entries.len(), 1);
        assert_eq!(walk.history[0].episode_id, ep("gb4"));
        assert!(
            walk.timeline
                .iter()
                .any(|t| t.episode_id == ep("gb4") && t.position == 19.)
        );
        assert!(
            walk.edits
                .as_ref()
                .unwrap()
                .iter()
                .any(|e| e.episode_id == ep("gb4") && e.at == now - 500)
        );
        let a1 = &srv.state.episode_states[&ep("ga1")];
        assert!(a1.starred && a1.played.is_some());
        let mut ids: Vec<_> = srv.log.iter().map(|o| o.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), srv.log.len(), "no operation applied twice");
        assert_eq!(srv.unauthorized, 0);
    }

    // The download is copied as a Manual Download of the matched Episode.
    let target = library_dir(&dir, &origin);
    let db = LocalDatabase::open_read_only(target.join("library.sqlite")).unwrap();
    let copied = server
        .lock()
        .unwrap()
        .episodes
        .iter()
        .find(|e| e.guid == "gb7")
        .unwrap()
        .id
        .clone();
    let record = db.get_download(&copied).unwrap().unwrap();
    assert!(record.manual);
    assert_eq!(record.bytes, 9);
    let files = DownloadFiles::new(target.join("downloads")).unwrap();
    assert_eq!(
        std::fs::read(files.path_for(&copied)).unwrap(),
        b"ID3 audio"
    );

    // A finished transfer stays finished; the Standalone Library is untouched.
    s.send("bringOver", "inspect", "", 0.0);
    s.bring_over("still complete", |b| b.status == "complete");
    let seen = s.quit();
    assert!(seen.iter().all(|e| !e.contains("secret-token-")));
    assert_eq!(
        std::fs::read(&source_db).unwrap(),
        source_bytes,
        "source Library unchanged"
    );
    let source = LocalDatabase::open_read_only(&source_db).unwrap();
    assert_eq!(source.load_state().unwrap(), source_state);
    let _ = std::fs::remove_dir_all(&dir);
}
