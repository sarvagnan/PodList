//! The buttons, menus and tools of the desktop session while another Device plays, with the
//! session's own library, player and connection against a small server that answers as told.
#![cfg(feature = "desktop")]
#![allow(clippy::unwrap_used, clippy::panic)]

#[path = "support/cli.rs"]
mod cli;
#[path = "support/profile.rs"]
mod profile;
#[path = "support/silence.rs"]
mod silence;

use podlist_core::domain::edit_history::PlayPlacement;
use podlist_core::domain::play_choices::PlayChoices;
use podlist_core::domain::playing::wire::{
    PlayingAction, PlayingAnswer, PlayingButton, PlayingDevice, PlayingItem, PlayingRequest,
    PlayingState, PlayingStatus,
};
use podlist_core::domain::reducer::{apply, apply_operations};
use podlist_core::domain::types::{
    Change, Chapter, DeviceKind, Entry, Episode, Operation, PlaybackSettings, PlayedSource,
    Playlist, State, Subscription,
};
use podlist_core::session::{Command, Event, Player, RustSession, SessionBackend, SessionConfig};
use podlist_core::storage::{DownloadFiles, LocalDatabase};
use profile::profile_dir;
use serde_json::{Value, json};
use silence::wav;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const SOON: Duration = Duration::from_secs(10);
/// Long enough for what must not happen.
const A_WHILE: Duration = Duration::from_millis(300);

struct World {
    status: PlayingStatus,
    /// What this Device said, in order.
    said: Vec<PlayingAction>,
    state: State,
    podcast: Subscription,
    cursor: i64,
    /// Every request fails.
    down: bool,
    /// The other Device takes its time to stop.
    slow_to_stop: bool,
}

struct Server {
    origin: String,
    world: Arc<Mutex<World>>,
}

fn answer(world: &Mutex<World>, path: &str, body: &[u8]) -> Option<String> {
    if world.lock().unwrap().down {
        return None;
    }
    if path == "/api/playing" {
        let request: PlayingRequest = serde_json::from_slice(body).unwrap();
        let slow = {
            let mut world = world.lock().unwrap();
            world.said.push(request.action.clone());
            world.slow_to_stop && matches!(request.action, PlayingAction::Take { .. })
        };
        if slow {
            thread::sleep(Duration::from_millis(700));
        }
        let mut world = world.lock().unwrap();
        world.status.revision += 1;
        if let PlayingAction::Take { item, from, .. } = &request.action {
            // A press that didn't see the other Device's came before it, however late it arrives.
            if let Some(other) = world.status.device.as_ref().filter(|d| !d.here)
                && *from != Some(other.press)
            {
                return serde_json::to_string(&PlayingAnswer::Superseded {
                    takeover: other.takeover,
                    status: world.status.clone(),
                })
                .ok();
            }
            world.status.device = Some(device("me", item.clone()));
        }
        if let PlayingAction::Command { id, button, .. } = &request.action
            && let Some(device) = &mut world.status.device
        {
            // The other Device does what it is asked.
            match button {
                PlayingButton::Pause {} => device.state = PlayingState::Paused,
                PlayingButton::Play {} => device.state = PlayingState::Playing,
                _ => {}
            }
            device.handled.push(id.clone());
        }
        let status = world.status.clone();
        return serde_json::to_string(&match request.action {
            PlayingAction::Command { .. } => PlayingAnswer::Accepted { status },
            PlayingAction::Take { item, .. } => PlayingAnswer::Taken {
                takeover: 9,
                item,
                exact: true,
                status,
            },
            PlayingAction::Claim {} => PlayingAnswer::Commands {
                commands: Vec::new(),
                status,
            },
            PlayingAction::Yield { .. } => PlayingAnswer::Yielded { status },
            PlayingAction::Announce { .. } => PlayingAnswer::Announced { status },
        })
        .ok();
    }
    let mut world = world.lock().unwrap();
    let reply = if path == "/api/health" {
        json!({"status": "ok", "protocolVersion": 13})
    } else if path.starts_with("/api/sync/push") {
        let pushed: Value = serde_json::from_slice(body).unwrap();
        let operations: Vec<Operation> =
            serde_json::from_value(pushed["operations"].clone()).unwrap();
        world.state = apply_operations(&world.state, &operations, None).state;
        world.cursor += 1;
        let ids: Vec<_> = operations.iter().map(|o| &o.id).collect();
        json!({"accepted": ids.len(), "acknowledged": ids, "cursor": world.cursor})
    } else if path.starts_with("/api/sync/pull") {
        json!({"cursor": world.cursor, "snapshot": world.state, "operations": []})
    } else if path.starts_with("/api/library/changes") {
        json!({
            "cursor": world.cursor,
            "subscriptions": [world.podcast],
            "episodes": [],
            "more": false
        })
    } else {
        serde_json::from_slice(body).unwrap_or(json!({}))
    };
    Some(reply.to_string())
}

fn serve(world: &Mutex<World>, stream: TcpStream) {
    let mut reader = BufReader::new(stream);
    let mut first = String::new();
    let _ = reader.read_line(&mut first);
    let (mut length, mut key) = (0, None);
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
            break;
        }
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        match name.to_ascii_lowercase().as_str() {
            "content-length" => length = value.trim().parse().unwrap(),
            "sec-websocket-key" => key = Some(value.trim().to_owned()),
            _ => {}
        }
    }
    if let Some(key) = key {
        if world.lock().unwrap().down {
            return;
        }
        let accept = tungstenite::handshake::derive_accept_key(key.as_bytes());
        let mut stream = reader.into_inner();
        let hello = format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
        );
        let _ = stream.write_all(hello.as_bytes());
        let role = tungstenite::protocol::Role::Server;
        let mut socket = tungstenite::WebSocket::from_raw_socket(stream, role, None);
        let mut told = 0;
        loop {
            let status = world.lock().unwrap().status.clone();
            let message = if status.revision == told {
                tungstenite::Message::Ping(Vec::new().into())
            } else {
                told = status.revision;
                let mut message = serde_json::to_value(status).unwrap();
                message["_tag"] = json!("Playing");
                tungstenite::Message::Text(message.to_string().into())
            };
            if socket.send(message).is_err() {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
    }
    let mut body = vec![0; length];
    let _ = reader.read_exact(&mut body);
    let path = first.split_whitespace().nth(1).unwrap_or("/");
    let (code, reply) = match answer(world, path, &body) {
        Some(reply) => ("200 OK", reply),
        None => ("503 Service Unavailable", "{}".into()),
    };
    let head = format!(
        "HTTP/1.1 {code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        reply.len()
    );
    let _ = reader.into_inner().write_all((head + &reply).as_bytes());
}

fn device(id: &str, item: PlayingItem) -> PlayingDevice {
    PlayingDevice {
        id: id.into(),
        name: "Pixel".into(),
        kind: DeviceKind::Android,
        takeover: 9,
        press: 109,
        here: id == "me",
        state: PlayingState::Playing,
        reachable: true,
        item,
        item_ago_millis: 0,
        heard_ago_millis: 0,
        problem: None,
        handled: Vec::new(),
    }
}

fn on_pixel(episode: &str) -> PlayingItem {
    PlayingItem {
        episode_id: episode.into(),
        playlist_id: Some("default".into()),
        position: 20.0,
        duration: Some(60.0),
        speed: 1.0,
        sleep: None,
    }
}

impl Server {
    fn start(state: State) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let world = Arc::new(Mutex::new(World {
            status: PlayingStatus {
                revision: 1,
                clock: 10_000,
                device: None,
                offer: None,
                recent: None,
                commands: 0,
            },
            said: Vec::new(),
            state,
            podcast: podcast(None),
            cursor: 1,
            down: false,
            slow_to_stop: false,
        }));
        let shared = world.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let world = shared.clone();
                thread::spawn(move || serve(&world, stream));
            }
        });
        Self { origin, world }
    }

    fn change(&self, change: impl FnOnce(&mut World)) {
        let mut world = self.world.lock().unwrap();
        change(&mut world);
        world.status.revision += 1;
        world.cursor += 1;
    }

    /// The buttons that were pressed for the other Device.
    fn pressed(&self) -> Vec<PlayingButton> {
        let said = self.world.lock().unwrap().said.clone();
        said.into_iter()
            .filter_map(|action| match action {
                PlayingAction::Command { button, .. } => Some(button),
                _ => None,
            })
            .collect()
    }
}

fn podcast(speed: Option<f64>) -> Subscription {
    Subscription {
        id: "pod".into(),
        feed_url: "https://example.test/feed".into(),
        website_url: None,
        title: "Podcast".into(),
        author: None,
        description: None,
        artwork: None,
        subscribed_at: 1,
        unsubscribed_at: None,
        played_threshold: None,
        playback_settings: serde_json::from_value(match speed {
            Some(speed) => json!({"speed": speed}),
            None => json!({}),
        })
        .unwrap(),
    }
}

/// `default` and `other` hold "one" and "two". "one" is loaded here, "two" is the Cursor's.
fn library() -> State {
    let mut state = State::initial(PlaybackSettings::default());
    let entries: Vec<_> = ["one", "two"]
        .map(|id| Entry {
            episode_id: id.into(),
            position: 5.0,
            position_at: 1,
        })
        .into();
    state.playlists[0].entries.clone_from(&entries);
    state.playlists[0].cursor = Some("two".into());
    state.playlists.push(Playlist {
        id: "other".into(),
        name: "Other".into(),
        is_default: false,
        clear_on_played: false,
        entries,
        cursor: Some("two".into()),
        rewind_history: false,
        history: Vec::new(),
        timeline: Vec::new(),
        edits: None,
    });
    state
}

struct Desk {
    server: Server,
    dir: PathBuf,
    session: Option<(RustSession, async_channel::Receiver<()>)>,
    events: async_channel::Receiver<Event>,
    player: Player,
    own_choices: PlayChoices,
    errors: usize,
}

impl Drop for Desk {
    fn drop(&mut self) {
        self.quit();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Desk {
    fn new() -> Self {
        Self::with(|_| {})
    }

    /// `before` changes the server before PodList is opened.
    fn with(before: impl FnOnce(&mut World)) -> Self {
        let server = Server::start(library());
        server.change(before);
        let dir = std::env::temp_dir().join(format!("podlist-across-{}", uuid::Uuid::new_v4()));
        let base = profile_dir(&dir, &server.origin);
        std::fs::create_dir_all(&base).unwrap();
        let mut db = LocalDatabase::open(base.join("library.sqlite")).unwrap();
        db.save_state(&library()).unwrap();
        for (key, value) in [
            // The server was older when this computer last heard of it.
            ("serverProtocolVersion", "12".to_owned()),
            ("registered", "true".into()),
            ("deviceId", "desk".into()),
            ("userCursor", "1".into()),
            ("libraryCursor", "1".into()),
            ("confirmedState", json!(library()).to_string()),
            (
                "last_playback",
                json!({"episode_id": "one", "playlist_id": "default", "position": 5.0, "speed": 1.0})
                    .to_string(),
            ),
        ] {
            db.set_meta(key, &value).unwrap();
        }
        db.upsert_subscriptions(&[podcast(None)]).unwrap();
        let chapters = [("Start", 0.0), ("Middle", 30.0)];
        let episode = |id: &str| Episode {
            id: id.into(),
            subscription_id: "pod".into(),
            guid: id.into(),
            title: format!("Episode {id}"),
            description: String::new(),
            published: 1,
            duration: Some(60.0),
            audio_url: format!("http://127.0.0.1:9/{id}.wav"),
            website_url: None,
            artwork: None,
            chapters: chapters
                .map(|(title, start)| Chapter {
                    title: title.into(),
                    start,
                    artwork: None,
                    url: None,
                })
                .into(),
            audio_updated_at: None,
        };
        db.upsert_episodes(&[episode("one"), episode("two")])
            .unwrap();
        let files = DownloadFiles::new(base.join("downloads")).unwrap();
        files.write("one", &wav(60)).unwrap();
        files.write("two", &wav(60)).unwrap();
        let (_, events) = async_channel::unbounded();
        let mut desk = Self {
            server,
            dir,
            session: None,
            events,
            player: Player::default(),
            own_choices: PlayChoices::default(),
            errors: 0,
        };
        desk.open();
        desk
    }

    fn open(&mut self) {
        let opened = RustSession::open_with_config(SessionConfig {
            data_dir: Some(self.dir.clone()),
            muted: true,
            mcp_enabled: Some(false),
            cli_enabled: Some(true),
            use_memory_secrets: true,
        });
        self.events = opened.events;
        self.session = Some((opened.backend, opened.closed));
        // As the shell does with what it kept.
        let own = serde_json::to_string(&self.own_choices).unwrap();
        self.send("ownPlayChoices", "", &own, 0.0);
        self.send("start", "", "", 0.0);
        let origin = self.server.origin.clone();
        self.send("connect", "", &origin, 0.0);
        self.until("the loaded Episode", |p| p.id == "one");
    }

    fn quit(&mut self) {
        if let Some((session, closed)) = self.session.take() {
            session.send(Command::new("quit", "", "", 0.0));
            let _ = closed.recv_blocking();
        }
    }

    fn send(&self, action: &str, id: &str, value: &str, number: f64) {
        let (session, _) = self.session.as_ref().unwrap();
        session.send(Command::new(action, id, value, number));
    }

    fn hear(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::Player(player) => self.player = player,
                Event::OwnPlayChoices(own) => self.own_choices = own,
                Event::Error { .. } => self.errors += 1,
                _ => {}
            }
        }
    }

    fn until(&mut self, what: &str, test: impl Fn(&Player) -> bool) {
        self.wait(what, |desk| test(&desk.player));
    }

    fn wait(&mut self, what: &str, test: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + SOON;
        loop {
            self.hear();
            if test(self) {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "waited for {what}: {:?}",
                self.player
            );
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn pixel_plays(&mut self, episode: &str) {
        self.server
            .change(|w| w.status.device = Some(device("pixel", on_pixel(episode))));
        let id = episode.to_owned();
        self.until("Pixel", |p| p.elsewhere.name == "Pixel" && p.id == id);
    }

    fn control(&mut self) {
        self.send("choose", "", "control", 0.0);
        self.until("control", |p| p.elsewhere.controlling && p.playing);
    }

    fn position(&self, episode: &str) -> f64 {
        let db = LocalDatabase::open(self.database()).unwrap();
        let state = db.load_state().unwrap();
        let mut entries = state.playlists[0].entries.iter();
        entries.find(|e| e.episode_id == episode).unwrap().position
    }

    fn database(&self) -> PathBuf {
        profile_dir(&self.dir, &self.server.origin).join("library.sqlite")
    }

    /// Runs a tool as `podlist` does. An error is its words.
    fn tool(&self, name: &str, arguments: &Value) -> Result<Value, String> {
        let answer = cli::call(&self.dir, name, arguments);
        let result = &answer["result"];
        match result["isError"].as_bool() {
            Some(true) => Err(result["content"][0]["text"].to_string()),
            Some(false) => Ok(answer),
            None => panic!("{name}: missing or invalid result.isError in {answer}"),
        }
    }
}

#[test]
fn switching_to_local_keeps_pending_listening_in_the_servers_outbox() {
    let mut desk = Desk::new();
    desk.send("play", "one", "default", 0.0);
    desk.until("a little playback", |p| p.playing && p.position > 6.5);
    let heard = desk.player.position;
    desk.server.change(|world| world.down = true);
    desk.send("standalone", "", "", 0.0);
    desk.until("the empty local Library", |p| p.id.is_empty());

    let old = LocalDatabase::open(desk.database()).unwrap();
    assert!(desk.position("one") >= heard - 0.01);
    assert!(old.load_outbox().unwrap().iter().any(|op| matches!(
        &op.change,
        Change::ReportPosition { episode_id, position, listening: Some(amounts), .. }
            if episode_id == "one" && *position >= heard - 0.01
                && amounts.iter().any(|a| a.subscription_id == "pod" && a.seconds > 0.5)
    )));
    let local = LocalDatabase::open(desk.dir.join("standalone/library.sqlite")).unwrap();
    assert!(local.load_state().unwrap().listening_log.is_none());
    assert!(local.get_meta("last_playback").unwrap().is_none());
}

#[test]
fn the_tools_play_and_pause_what_is_controlled_as_they_say() {
    let mut desk = Desk::new();
    desk.pixel_plays("two");
    desk.control();
    desk.tool("play", &json!({})).unwrap();
    thread::sleep(A_WHILE);
    assert_eq!(desk.server.pressed(), []);
    desk.tool("pause", &json!({})).unwrap();
    desk.until("the pause", |p| !p.playing && !p.elsewhere.waiting);
    desk.tool("pause", &json!({})).unwrap();
    thread::sleep(A_WHILE);
    assert_eq!(desk.server.pressed(), [PlayingButton::Pause {}]);
    desk.tool("play", &json!({})).unwrap();
    desk.until("the sound", |p| p.playing && !p.elsewhere.waiting);
    assert_eq!(
        desk.server.pressed(),
        [PlayingButton::Pause {}, PlayingButton::Play {}]
    );
}

#[test]
fn remote_finish_replaces_the_paused_episode_behind_the_mirror() {
    let mut desk = Desk::new();
    desk.pixel_plays("two");
    desk.server.change(|world| {
        let playlist = &mut world.state.playlists[0];
        playlist.clear_on_played = true;
        playlist.cursor = Some("one".into());
        playlist.entries[1].position = 34.0;
        playlist.entries[1].position_at = 100;
        world.state = apply(
            &world.state,
            &Change::MarkPlayed {
                episode_id: "one".into(),
                source: PlayedSource::Playback {
                    playlist_id: "default".into(),
                },
            },
            101,
        );
        assert_eq!(world.state.playlists[0].cursor.as_deref(), Some("two"));
    });
    desk.send("sync", "", "", 0.0);
    desk.wait("synced position", |d| d.position("two") == 34.0);
    desk.server.change(|w| w.status.device = None);
    desk.until("synced episode after Pixel pauses", |p| {
        !p.elsewhere.is_shown() && p.id == "two" && !p.playing && p.position == 34.0
    });
}

#[test]
fn buttons_leave_the_hidden_episode_alone_while_another_device_is_watched() {
    let mut desk = Desk::new();
    desk.send("play", "one", "default", 0.0);
    desk.until("sound", |p| p.playing);
    desk.send("toggle", "", "", 0.0);
    desk.until("the pause", |p| !p.playing);
    desk.pixel_plays("two");
    let before = desk.position("one");
    for (action, value, number) in [
        ("chapter", "", 1.0),
        ("skip", "", 30.0),
        ("seek", "", 50.0),
        ("speed", "", 2.0),
        ("sleep", "", 10.0),
        ("stop", "", 0.0),
    ] {
        desk.send(action, "", value, number);
    }
    for tool in ["skip_forward", "skip_back"] {
        let refused = desk.tool(tool, &json!({})).unwrap_err();
        assert!(refused.contains("on Pixel"), "{refused}");
    }
    for (tool, how) in [
        ("seek", json!({"position": 40})),
        ("set_speed", json!({"speed": 2})),
    ] {
        assert!(desk.tool(tool, &how).is_err());
    }
    assert_eq!(desk.position("one"), before);

    // They work again once nothing is in front of it.
    desk.server.change(|world| world.status.device = None);
    desk.until("the own Episode", |p| p.id == "one");
    let player = &desk.player;
    assert_eq!((player.speed, player.sleep), (1.0, false));
    assert!((player.position - before).abs() < 1.0);
    desk.send("seek", "", "", 50.0);
    desk.until("the seek", |p| p.position == 50.0);
}

#[test]
fn play_for_the_active_playlist_asks_about_the_episode_it_shows() {
    let mut desk = Desk::new();
    desk.pixel_plays("two");
    for (action, id) in [("playPlaylist", "default"), ("toggle", "")] {
        desk.send(action, id, "", 0.0);
        desk.until("the question", |p| p.elsewhere.question.is_some());
        let question = desk.player.elsewhere.question.clone().unwrap();
        assert_eq!(question.title, "Episode two");
        assert!(question.same_episode);
        desk.send("choose", "", "cancel", 0.0);
        desk.until("its end", |p| p.elsewhere.question.is_none());
    }
}

#[test]
fn play_from_where_nothing_can_be_asked_moves_playback_here() {
    let mut desk = Desk::new();
    desk.pixel_plays("two");
    desk.send("toggle", "", "quietly", 0.0);
    desk.until("sound here", |p| p.playing && !p.elsewhere.is_shown());
}

#[test]
fn stop_ends_a_move() {
    let mut desk = Desk::with(|world| world.slow_to_stop = true);
    desk.pixel_plays("two");
    desk.send("choose", "", "moveHere", 0.0);
    desk.wait("the move", |d| {
        let world = d.server.world.lock().unwrap();
        let mut said = world.said.iter();
        d.player.elsewhere.moving && said.any(|a| matches!(a, PlayingAction::Take { .. }))
    });
    desk.send("stop", "", "", 0.0);
    desk.until("its end", |p| !p.elsewhere.moving);
    let until = Instant::now() + Duration::from_secs(1);
    while Instant::now() < until {
        desk.hear();
        assert!(desk.player.elsewhere.is_shown() || !desk.player.playing);
        assert!(!desk.player.buffering);
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn picking_the_same_episode_from_another_playlist_is_no_pause() {
    let mut desk = Desk::new();
    desk.pixel_plays("two");
    desk.control();
    desk.send("play", "two", "other", 0.0);
    desk.wait("the press", |d| !d.server.pressed().is_empty());
    assert!(!desk.server.pressed().contains(&PlayingButton::Pause {}));
    // The row of the Playlist it plays from is its Pause button.
    desk.send("play", "two", "default", 0.0);
    desk.wait("the pause", |d| d.server.pressed().len() == 2);
    assert_eq!(desk.server.pressed()[1], PlayingButton::Pause {});
}

#[test]
fn a_phone_and_a_tablet_are_known_by_their_names() {
    let mut desk = Desk::new();
    for (name, kind, held) in [
        ("Pixel", DeviceKind::Android, (true, false)),
        ("Sam’s iPhone", DeviceKind::Desktop, (true, false)),
        ("iPad", DeviceKind::Desktop, (false, true)),
        ("MacBook Air", DeviceKind::Desktop, (false, false)),
    ] {
        desk.server.change(|world| {
            world.status.device = Some(PlayingDevice {
                name: name.into(),
                kind,
                ..device("pixel", on_pixel("two"))
            });
        });
        desk.until(name, |p| p.elsewhere.name == name);
        let elsewhere = &desk.player.elsewhere;
        assert_eq!((elsewhere.phone, elsewhere.tablet), held, "{name}");
    }
}

#[test]
fn a_speed_saved_on_another_device_counts_for_the_loaded_episode() {
    let mut desk = Desk::new();
    desk.send("play", "one", "default", 0.0);
    desk.until("sound", |p| p.playing);
    desk.server
        .change(|world| world.state.playback_settings.speed = 1.5);
    desk.send("sync", "", "", 0.0);
    desk.until("the speed of all", |p| p.speed == 1.5);
    desk.server
        .change(|world| world.podcast = podcast(Some(1.25)));
    desk.send("sync", "", "", 0.0);
    desk.until("the podcast's speed", |p| {
        p.speed == 1.25 && p.podcast_speed == Some(1.25)
    });
    assert!(desk.player.playing);
    // One that came along with a move isn't saved, and an unrelated sync leaves it.
    desk.tool("pause", &json!({})).unwrap();
    desk.server.change(|world| {
        let item = PlayingItem {
            speed: 2.0,
            ..on_pixel("two")
        };
        world.status.device = Some(device("pixel", item));
    });
    desk.until("Pixel", |p| p.elsewhere.name == "Pixel");
    desk.send("choose", "", "moveHere", 0.0);
    desk.until("sound here", |p| p.playing && !p.elsewhere.is_shown());
    assert_eq!(desk.player.speed, 2.0);
    desk.server.change(|_| {});
    desk.send("sync", "", "", 0.0);
    thread::sleep(A_WHILE);
    desk.hear();
    assert_eq!(desk.player.speed, 2.0);
}

#[test]
fn a_play_choice_made_before_the_server_answers_stays() {
    // Another Device has shared its choice. This computer knew the server as an older one.
    let mut desk = Desk::with(|world| {
        world.down = true;
        world.state.play_choices = Some(PlayChoices {
            play_placement: Some(PlayPlacement::Top),
            resume_context: Some(true),
            ..Default::default()
        });
    });
    desk.send("playAtTop", "", "", 0.0);
    desk.wait("the choice", |d| d.own_choices.play_placement.is_some());
    // Closed before the server could be reached.
    desk.quit();
    desk.server.change(|world| world.down = false);
    desk.open();
    let shared = |desk: &Desk| {
        let choices = desk.server.world.lock().unwrap().state.play_choices.clone();
        choices.unwrap()
    };
    desk.wait("the choice on the server", |d| {
        shared(d).play_placement == Some(PlayPlacement::BeforeCurrent)
    });
    desk.wait("nothing left to carry over", |d| {
        d.own_choices == PlayChoices::default()
    });
    assert_eq!(shared(&desk).resume_context, Some(true));
}

#[test]
fn automation_only_reports_edits_and_undo_after_saving() {
    let desk = Desk::new();
    let db = rusqlite::Connection::open(desk.database()).unwrap();
    db.execute_batch(
        "CREATE TRIGGER full BEFORE INSERT ON outbox BEGIN SELECT RAISE(FAIL, 'full'); END",
    )
    .unwrap();
    for (tool, args) in [
        ("add_episodes", json!({"episode_ids": ["one"]})),
        ("add_current", json!({"playlist_id": "other"})),
        (
            "set_starred",
            json!({"episode_ids": ["one"], "starred": true}),
        ),
        (
            "set_played",
            json!({"episode_ids": ["two"], "played": true}),
        ),
    ] {
        let error = desk.tool(tool, &args).unwrap_err();
        assert!(error.contains("Could not save"), "{tool}: {error}");
    }
    assert!(
        desk.tool("undo", &json!({}))
            .unwrap_err()
            .contains("Nothing to undo")
    );

    db.execute_batch("DROP TRIGGER full").unwrap();
    let saved = desk
        .tool(
            "set_starred",
            &json!({"episode_ids": ["one"], "starred": true}),
        )
        .unwrap();
    assert_eq!(saved["result"]["structuredContent"]["undo"], "set_starred");
    desk.tool("undo", &json!({})).unwrap();
}

#[test]
fn a_pick_that_cannot_be_saved_does_not_play_and_nobody_sees_it_play() {
    let mut desk = Desk::new();
    desk.pixel_plays("one");
    // The disk is full, or the file broke.
    let db = rusqlite::Connection::open(desk.database()).unwrap();
    db.execute_batch(
        "CREATE TRIGGER full BEFORE INSERT ON outbox BEGIN SELECT RAISE(FAIL, 'full'); END",
    )
    .unwrap();
    desk.send("play", "two", "default", 0.0);
    desk.until("the question", |p| p.elsewhere.question.is_some());
    desk.send("choose", "", "playHere", 0.0);
    // The other Device has stopped by now, and this one says that it doesn't play either.
    desk.wait("the last word", |d| {
        let world = d.server.world.lock().unwrap();
        let taken = |said: &PlayingAction| matches!(said, PlayingAction::Take { .. });
        world.said.iter().any(taken)
            && matches!(
                world.said.last(),
                Some(PlayingAction::Announce { playing: false, .. })
            )
    });
    thread::sleep(A_WHILE);
    desk.hear();
    assert_eq!(desk.errors, 1);
    assert!(!desk.player.playing && !desk.player.buffering);
    assert_eq!(desk.player.id, "one");
    let said = desk.server.world.lock().unwrap().said.clone();
    assert!(
        matches!(
            said.last(),
            Some(PlayingAction::Announce { playing: false, .. })
        ),
        "{said:?}"
    );
}
