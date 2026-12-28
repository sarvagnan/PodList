//! Podcast settings and the Library page through the session protocol: unplayed counts,
//! per-Podcast overrides, Unsubscribe with Undo and Redo, and bulk Download Rules as one
//! undoable step, against a seeded temporary standalone Library. Unsubscribe and settings
//! also run connected to an in-process server.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "support/cli.rs"]
mod cli;
#[path = "support/http.rs"]
pub mod http;
#[path = "support/session.rs"]
mod session;
#[path = "support/session_events.rs"]
mod session_events;
#[path = "support/wait.rs"]
mod wait;

use podlist_core::domain::types::{
    Artwork, Episode, EpisodeState, PlaybackSettings, Played, PlayedSource, State, Subscription,
};
use podlist_core::session::{
    Command, Event, Library, OpenedRustSession, PanelState, RustSession, SessionBackend,
    SessionConfig, ToolsSnapshot,
};
use podlist_core::storage::{FeedPollRecord, LocalDatabase};
use serde_json::{Value, json};
use session::open_session;
use session_events::{library, wait_for};
use std::io::BufReader;
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use wait::until;

/// Only a failure takes this long. On a busy machine a local request can take a second.
const PATIENCE: Duration = Duration::from_secs(40);

fn tools(
    rx: &async_channel::Receiver<Event>,
    mut pred: impl FnMut(&ToolsSnapshot) -> bool,
) -> ToolsSnapshot {
    match wait_for(
        rx,
        |e| matches!(e, Event::Panel(PanelState::Tools(t)) if pred(t)),
    ) {
        Event::Panel(PanelState::Tools(t)) => t,
        _ => unreachable!(),
    }
}

fn podcast_count(lib: &Library, id: &str) -> Option<usize> {
    lib.items
        .iter()
        .find(|i| i.scope == "podcast" && i.key == id)
        .map(|i| i.count)
}

fn subscription(id: &str, title: &str) -> Subscription {
    Subscription {
        id: id.into(),
        feed_url: format!("https://example.test/{id}.xml"),
        website_url: None,
        title: title.into(),
        author: Some("Someone".into()),
        description: None,
        artwork: None,
        subscribed_at: 0,
        unsubscribed_at: None,
        played_threshold: None,
        playback_settings: Default::default(),
    }
}

fn seed(dir: &std::path::Path) {
    let base = dir.join("standalone");
    std::fs::create_dir_all(&base).unwrap();
    let mut db = LocalDatabase::open(base.join("library.sqlite")).unwrap();
    db.upsert_subscriptions(&[
        subscription("pod-a", "Alpha"),
        subscription("pod-b", "Beta"),
    ])
    .unwrap();
    let episodes: Vec<Episode> = (0..5)
        .map(|i| Episode {
            id: format!("ep-{i}"),
            subscription_id: if i < 3 { "pod-a" } else { "pod-b" }.into(),
            guid: format!("guid-{i}"),
            title: format!("Episode {i}"),
            description: String::new(),
            published: 1_000_000 - i as i64,
            duration: Some(1800.0),
            audio_url: format!("https://example.test/{i}.mp3"),
            website_url: None,
            artwork: None,
            chapters: Vec::new(),
            audio_updated_at: None,
        })
        .collect();
    db.upsert_episodes(&episodes).unwrap();
    let mut state = State::initial(PlaybackSettings::default());
    state.episode_states.insert(
        "ep-0".into(),
        EpisodeState {
            episode_id: "ep-0".into(),
            played: Some(Played {
                at: 1,
                source: PlayedSource::User {},
            }),
            starred: false,
        },
    );
    db.save_state(&state).unwrap();
}

#[test]
fn shared_audio_edits_merge_before_the_next_settings_snapshot() {
    let dir = std::env::temp_dir().join(format!("podlist-audio-{}", uuid::Uuid::new_v4()));
    let opened = open_session(&dir);
    let send = |action: &str, value: &str| {
        opened.backend.send(Command::new(action, "", value, 0.));
    };
    let defaults = || {
        let Event::Panel(PanelState::Settings(s)) = wait_for(&opened.events, |e| {
            matches!(e, Event::Panel(PanelState::Settings(_)))
        }) else {
            unreachable!()
        };
        json!(s.raw_audio.defaults)
    };
    send("start", "");
    send("standalone", "");
    library(&opened.events, |l| !l.busy && !l.source.is_empty());
    send("setAudioSettings", r#"{"monoAudio":true}"#);
    // Consecutive clicks from a single Settings snapshot.
    send("patchAudioDefaults", r#"{"normalizeVolume":true}"#);
    send("patchAudioDefaults", r#"{"enhanceSpeech":"light"}"#);
    send("patchAudioDefaults", r#"{"trimSilence":"gentle"}"#);
    send("patchAudioDefaults", r#"{"monoAudio":false}"#);
    send("patchAudioDefaults", r#"{"enhanceSpeech":"strong"}"#);
    send("settings", "");
    assert_eq!(
        defaults(),
        json!({
            "monoAudio": false,
            "normalizeVolume": true,
            "enhanceSpeech": "strong",
            "trimSilence": "gentle"
        })
    );
    // A full replacement still clears omitted fields.
    send("setAudioSettings", r#"{"monoAudio":true}"#);
    assert_eq!(defaults(), json!({"monoAudio":true}));
    send("quit", "");
    opened.closed.recv_blocking().unwrap();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn podcast_settings_unsubscribe_undo_and_bulk_rules() {
    let dir = std::env::temp_dir().join(format!("podlist-podcasts-test-{}", uuid::Uuid::new_v4()));
    seed(&dir);
    let opened = open_session(&dir);
    let (s, rx) = (&opened.backend, &opened.events);
    let send = |a: &str, i: &str, v: &str, n: f64| s.send(Command::new(a, i, v, n));

    send("start", "", "", 0.0);
    send("standalone", "", "", 0.0);

    // The sidebar counts each Podcast's unplayed Episodes.
    let lib = library(rx, |l| podcast_count(l, "pod-a").is_some());
    assert_eq!(podcast_count(&lib, "pod-a"), Some(2));
    assert_eq!(podcast_count(&lib, "pod-b"), Some(2));

    send("markPodcastPlayed", "pod-a", "", 0.);
    let marked = library(rx, |l| podcast_count(l, "pod-a") == Some(0));
    assert_eq!(podcast_count(&marked, "pod-b"), Some(2));
    assert!(marked.undo_title.unwrap().contains("Mark all Played"));
    send("undo", "", "", 0.);
    library(rx, |l| podcast_count(l, "pod-a") == Some(2));
    send("redo", "", "", 0.);
    library(rx, |l| podcast_count(l, "pod-a") == Some(0));
    send("undo", "", "", 0.);
    library(rx, |l| podcast_count(l, "pod-a") == Some(2));

    // Marking an Episode Played recounts.
    send("played", "ep-3", "", 1.0);
    library(rx, |l| podcast_count(l, "pod-b") == Some(1));

    // The Library page lists counts, this Device's rule and the defaults.
    send("tools", "podcasts", "", 0.0);
    let t = tools(rx, |t| t.tab == "podcasts" && t.podcasts.len() == 2);
    let a = t.podcasts.iter().find(|p| p.id == "pod-a").unwrap();
    assert_eq!((a.episodes, a.unplayed), (3, 2));
    assert_eq!(a.download_mode, "never");
    assert_eq!(a.download_count, 0);
    assert_eq!(a.played_threshold, None);
    assert_eq!(t.playback_defaults.speed, 1.0);

    // Overrides and the Played threshold replace what the Podcast had.
    send(
        "setSubscriptionOverrides",
        "pod-a",
        r#"{"playbackSettings":{"speed":1.5,"skipIntro":30},"playedThreshold":60}"#,
        0.0,
    );
    let t = tools(rx, |t| {
        t.podcasts
            .iter()
            .any(|p| p.id == "pod-a" && p.played_threshold == Some(60.0))
    });
    let a = t.podcasts.iter().find(|p| p.id == "pod-a").unwrap();
    assert_eq!(a.playback.speed, Some(1.5));
    assert_eq!(a.playback.skip_intro, Some(30.0));
    assert_eq!(a.playback.volume_boost, None);

    // Back to Default for both.
    send(
        "setSubscriptionOverrides",
        "pod-a",
        r#"{"playbackSettings":{},"playedThreshold":null}"#,
        0.0,
    );
    tools(rx, |t| {
        t.podcasts
            .iter()
            .any(|p| p.id == "pod-a" && p.played_threshold.is_none() && p.playback.speed.is_none())
    });

    // Per-Podcast audio choices come back in the row.
    send("setAudioSettings", "pod-b", r#"{"monoAudio":true}"#, 0.0);
    tools(rx, |t| {
        t.podcasts
            .iter()
            .any(|p| p.id == "pod-b" && p.audio.mono_audio == Some(true))
    });

    // Several Podcasts change rule as one step; Undo puts each rule back.
    send("setDownloadRules", "allNew", r#"["pod-a","pod-b"]"#, 0.0);
    tools(rx, |t| {
        t.podcasts.iter().all(|p| p.download_mode == "allNew")
    });
    send("undo", "", "", 0.0);
    tools(rx, |t| {
        t.podcasts.iter().all(|p| p.download_mode == "never")
    });
    send("redo", "", "", 0.0);
    tools(rx, |t| {
        t.podcasts.iter().all(|p| p.download_mode == "allNew")
    });

    // Unsubscribe leaves the Library; Undo subscribes again with the settings kept.
    send(
        "setSubscriptionOverrides",
        "pod-b",
        r#"{"playbackSettings":{"speed":2},"playedThreshold":null}"#,
        0.0,
    );
    tools(rx, |t| {
        t.podcasts
            .iter()
            .any(|p| p.id == "pod-b" && p.playback.speed == Some(2.0))
    });
    send("unsubscribe", "pod-b", "", 0.0);
    let changed = library(rx, |l| podcast_count(l, "pod-b").is_none());
    assert!(
        changed
            .undo_title
            .as_deref()
            .is_some_and(|t| t.contains("Beta"))
    );
    let t = tools(rx, |t| t.podcasts.len() == 1);
    assert_eq!(t.podcasts[0].id, "pod-a");

    send("undo", "", "", 0.0);
    wait_for(
        rx,
        |e| matches!(e, Event::Notice { message } if message == "Subscribed to Beta"),
    );

    let t = tools(rx, |t| t.podcasts.len() == 2);
    let b = t.podcasts.iter().find(|p| p.id == "pod-b").unwrap();
    assert_eq!(b.playback.speed, Some(2.0));
    assert_eq!(b.download_mode, "allNew");
    assert_eq!(b.unplayed, 1);
    send("redo", "", "", 0.0);
    tools(rx, |t| t.podcasts.len() == 1);
    // The next Undo is still the Unsubscribe, then the bulk rule change.
    send("undo", "", "", 0.0);
    tools(rx, |t| t.podcasts.len() == 2);

    send("quit", "", "", 0.0);
    let _ = opened.closed.recv_blocking();
    let _ = std::fs::remove_dir_all(&dir);
}

const FAIL_UNSUBSCRIBE: &str = "CREATE TRIGGER fail_unsubscribe BEFORE UPDATE OF unsubscribed_at
     ON subscription BEGIN SELECT RAISE(ABORT, 'disk trouble'); END;";

const FAIL_SETTINGS: &str = "CREATE TRIGGER fail_settings BEFORE UPDATE OF playback_settings
     ON subscription BEGIN SELECT RAISE(ABORT, 'disk trouble'); END;";

fn stored(db: &LocalDatabase, id: &str) -> Subscription {
    let all = db.list_subscriptions(true).unwrap();
    all.into_iter().find(|s| s.id == id).unwrap()
}

/// What a feed job saves for a Podcast whose publisher changed its details.
fn renamed(sub: Subscription, title: &str) -> Subscription {
    Subscription {
        title: title.into(),
        website_url: Some(Some(format!("https://example.test/{title}"))),
        description: Some(format!("About {title}")),
        artwork: Some(Artwork {
            url: format!("https://example.test/{title}.png"),
        }),
        ..sub
    }
}

/// Podcast details without whether it's subscribed.
fn details(sub: Subscription) -> Subscription {
    Subscription {
        unsubscribed_at: None,
        ..sub
    }
}

#[test]
fn unsubscribe_undo_and_redo_keep_details_a_feed_job_saves_meanwhile() {
    let dir = std::env::temp_dir().join(format!("podlist-podcasts-test-{}", uuid::Uuid::new_v4()));
    seed(&dir);
    let mut job = LocalDatabase::open(dir.join("standalone/library.sqlite")).unwrap();
    // Checked already, so nothing asks a publisher.
    for id in ["pod-a", "pod-b"] {
        job.save_feed_poll(&FeedPollRecord {
            subscription_id: id.into(),
            checked_at: Some(i64::MAX / 2),
            ..Default::default()
        })
        .unwrap();
    }
    let opened = open_session(&dir);
    let rx = &opened.events;
    let send = |a: &str, i: &str| opened.backend.send(Command::new(a, i, "", 0.0));
    send("start", "");
    send("standalone", "");
    library(rx, |l| !l.busy && podcast_count(l, "pod-b").is_some());

    for (action, title, subscribed) in [
        ("unsubscribe", "First", false),
        ("undo", "Second", true),
        ("redo", "Third", false),
    ] {
        // The job has written but not committed. The session still reads the old details,
        // then waits for its turn to write.
        job.connection().execute_batch("BEGIN IMMEDIATE").unwrap();
        let newer = renamed(stored(&job, "pod-b"), title);
        job.upsert_subscriptions(std::slice::from_ref(&newer))
            .unwrap();
        send(action, "pod-b");
        std::thread::sleep(Duration::from_millis(300));
        job.connection().execute_batch("COMMIT").unwrap();

        library(rx, |l| podcast_count(l, "pod-b").is_some() == subscribed);
        let kept = stored(&job, "pod-b");
        assert_eq!(kept.unsubscribed_at.is_none(), subscribed, "{action}");
        assert_eq!(details(kept), details(newer), "{action}");
    }

    send("quit", "");
    let _ = opened.closed.recv_blocking();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_failed_local_unsubscribe_undo_or_redo_says_so_and_can_be_tried_again() {
    let dir = std::env::temp_dir().join(format!("podlist-podcasts-test-{}", uuid::Uuid::new_v4()));
    seed(&dir);
    let db = LocalDatabase::open(dir.join("standalone/library.sqlite")).unwrap();
    let opened = open_session(&dir);
    let rx = &opened.events;
    let send = |a: &str, i: &str| opened.backend.send(Command::new(a, i, "", 0.0));
    send("start", "");
    send("standalone", "");
    library(rx, |l| !l.busy && podcast_count(l, "pod-b").is_some());

    for (action, subscribed) in [("unsubscribe", false), ("undo", true), ("redo", false)] {
        db.connection().execute_batch(FAIL_UNSUBSCRIBE).unwrap();
        send(action, "pod-b");
        // Nothing before the error may claim that it worked.
        let Event::Error { message } = wait_for(rx, |e| match e {
            Event::Error { .. } => true,
            Event::Notice { message } => panic!("{action} claimed: {message}"),
            Event::Library(l) => {
                assert_eq!(podcast_count(l, "pod-b").is_some(), !subscribed, "{action}");
                false
            }
            _ => false,
        }) else {
            unreachable!()
        };
        assert!(message.contains("disk trouble"), "{action}: {message}");
        assert_eq!(
            stored(&db, "pod-b").unsubscribed_at.is_none(),
            !subscribed,
            "{action}"
        );

        db.connection()
            .execute_batch("DROP TRIGGER fail_unsubscribe")
            .unwrap();
        send(action, "pod-b");
        let done = library(rx, |l| podcast_count(l, "pod-b").is_some() == subscribed);
        let titled = |t: &Option<String>| t.as_deref().is_some_and(|t| t.contains("Beta"));
        assert_eq!(titled(&done.undo_title), !subscribed, "{action}");
        assert_eq!(titled(&done.redo_title), subscribed, "{action}");
    }

    send("quit", "");
    let _ = opened.closed.recv_blocking();
    let _ = std::fs::remove_dir_all(&dir);
}

type Meanwhile = Box<dyn FnOnce(&mut Subscription) + Send>;

/// A server with one Podcast. Its catalogue can be held back until it's subscribed to again,
/// so that what a session wrote itself isn't repaired by the next sync.
struct Server {
    podcast: Subscription,
    cursor: i64,
    catalogue: bool,
    refuses: bool,
    /// Run before Unsubscribe is answered.
    meanwhile: Option<Meanwhile>,
    /// The next Subscribe isn't handled until this gets something.
    hold: Option<Receiver<()>>,
    subscribes: usize,
}

impl Server {
    fn answer(&mut self, method: &str, route: &str, body: Value) -> (u16, Value) {
        match (method, route) {
            ("POST", "/api/devices") => (200, body),
            ("POST", "/api/sync/push") => (200, json!({ "cursor": 1, "accepted": 0 })),
            ("GET", "/api/sync/pull") => (
                200,
                json!({ "cursor": 1, "operations": [],
                    "snapshot": State::initial(PlaybackSettings::default()) }),
            ),
            ("GET", "/api/library/changes") if self.catalogue => (
                200,
                json!({ "cursor": self.cursor, "more": false,
                    "subscriptions": [self.podcast], "episodes": [] }),
            ),
            ("DELETE", "/api/subscriptions/pod-b") if !self.refuses => {
                if let Some(meanwhile) = self.meanwhile.take() {
                    meanwhile(&mut self.podcast);
                }
                self.podcast.unsubscribed_at = Some(5);
                self.cursor += 1;
                (200, json!({}))
            }
            ("POST", "/api/subscriptions") if !self.refuses => {
                assert_eq!(body["feedUrl"], json!(self.podcast.feed_url));
                self.subscribes += 1;
                self.catalogue = true;
                self.podcast.unsubscribed_at = None;
                self.cursor += 1;
                (200, json!(self.podcast))
            }
            _ => (503, json!({})),
        }
    }

    fn respond(server: &Mutex<Self>, stream: TcpStream) -> std::io::Result<()> {
        let Some(request) = http::request(&mut BufReader::new(&stream))? else {
            return Ok(());
        };
        let route = request.path.split('?').next().unwrap_or_default();
        if (request.method.as_str(), route) == ("POST", "/api/subscriptions") {
            let hold = server.lock().unwrap().hold.take();
            if let Some(hold) = hold {
                let _ = hold.recv();
            }
        }
        let reply = server
            .lock()
            .unwrap()
            .answer(&request.method, route, request.body);
        http::reply(stream, reply, http::Connection::Close)
    }

    fn serve(podcast: Subscription) -> (Arc<Mutex<Self>>, String) {
        let server = Arc::new(Mutex::new(Self {
            podcast,
            cursor: 1,
            catalogue: true,
            refuses: false,
            meanwhile: None,
            hold: None,
            subscribes: 0,
        }));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let serving = server.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let server = serving.clone();
                std::thread::spawn(move || {
                    let _ = Self::respond(&server, stream);
                });
            }
        });
        (server, origin)
    }
}

fn connected_library(dir: &Path) -> PathBuf {
    let mut folders = std::fs::read_dir(dir).unwrap().flatten();
    let folder = folders.find(|f| f.file_name().to_string_lossy().starts_with("server-"));
    folder.unwrap().path().join("library.sqlite")
}

#[test]
fn disconnect_during_sync_leaves_welcome_ready() {
    let dir = std::env::temp_dir().join(format!("podlist-disconnect-{}", uuid::Uuid::new_v4()));
    // Accept no requests until Disconnect has handed back the welcome screen.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let opened = open_session(&dir);
    let send =
        |action: &str, value: &str| opened.backend.send(Command::new(action, "", value, 0.0));
    send("connect", &origin);
    library(&opened.events, |l| l.busy && !l.source.is_empty());
    send("disconnect", "");
    let welcome = library(&opened.events, |l| l.source.is_empty());
    assert!(!welcome.busy);
    drop(listener);
    send("standalone", "");
    library(&opened.events, |l| !l.source.is_empty() && !l.busy);
    send("quit", "");
    opened.closed.recv_blocking().unwrap();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn connected_unsubscribe_keeps_newer_details_and_reports_a_local_failure() {
    let dir = std::env::temp_dir().join(format!("podlist-podcasts-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let (server, origin) = Server::serve(subscription("pod-b", "Beta"));
    let opened = open_session(&dir);
    let rx = &opened.events;
    let send = |a: &str, v: &str| opened.backend.send(Command::new(a, "pod-b", v, 0.0));
    send("start", "");
    send("connect", &origin);
    library(rx, |l| !l.busy && podcast_count(l, "pod-b").is_some());
    let path = connected_library(&dir);
    let db = LocalDatabase::open(&path).unwrap();

    // The server refuses, so nothing changes here.
    server.lock().unwrap().refuses = true;
    send("unsubscribe", "");
    wait_for(
        rx,
        |e| matches!(e, Event::Error { message } if message.contains("Could not unsubscribe")),
    );
    assert_eq!(stored(&db, "pod-b").unsubscribed_at, None);

    // Newer details are saved here while the server unsubscribes.
    {
        let mut server = server.lock().unwrap();
        (server.refuses, server.catalogue) = (false, false);
        server.meanwhile = Some(Box::new(move |podcast| {
            *podcast = renamed(podcast.clone(), "Newer");
            let mut job = LocalDatabase::open(path).unwrap();
            job.upsert_subscriptions(std::slice::from_ref(podcast))
                .unwrap();
        }));
    }
    send("unsubscribe", "");
    library(rx, |l| {
        !l.busy
            && podcast_count(l, "pod-b").is_none()
            && l.undo_title.as_deref().is_some_and(|t| t.contains("Beta"))
    });
    let kept = stored(&db, "pod-b");
    assert!(kept.unsubscribed_at.is_some());
    let newer = server.lock().unwrap().podcast.clone();
    assert_eq!(details(kept), details(newer));

    send("undo", "");
    wait_for(
        rx,
        |e| matches!(e, Event::Notice { message } if message.contains("Newer")),
    );
    assert_eq!(stored(&db, "pod-b").unsubscribed_at, None);

    // Only this Library fails. The server has unsubscribed, so Undo must still be there.
    server.lock().unwrap().catalogue = false;
    db.connection().execute_batch(FAIL_UNSUBSCRIBE).unwrap();
    send("redo", "");
    wait_for(
        rx,
        |e| matches!(e, Event::Error { message } if message.contains("Unsubscribed on the server") && message.contains("disk trouble")),
    );
    library(rx, |l| {
        !l.busy && l.undo_title.as_deref().is_some_and(|t| t.contains("Beta"))
    });
    assert!(server.lock().unwrap().podcast.unsubscribed_at.is_some());
    db.connection()
        .execute_batch("DROP TRIGGER fail_unsubscribe")
        .unwrap();
    send("undo", "");
    wait_for(
        rx,
        |e| matches!(e, Event::Notice { message } if message.contains("Subscribed to")),
    );
    assert_eq!(server.lock().unwrap().subscribes, 2);
    assert_eq!(stored(&db, "pod-b").unsubscribed_at, None);

    send("quit", "");
    let _ = opened.closed.recv_blocking();
    let _ = std::fs::remove_dir_all(&dir);
}

const FASTER: &str = r#"{"playbackSettings":{"speed":1.5},"playedThreshold":60}"#;

#[test]
fn podcast_settings_keep_details_a_feed_job_saves_meanwhile_and_can_be_retried() {
    let dir = std::env::temp_dir().join(format!("podlist-podcasts-test-{}", uuid::Uuid::new_v4()));
    seed(&dir);
    let mut job = LocalDatabase::open(dir.join("standalone/library.sqlite")).unwrap();
    let opened = open_session(&dir);
    let rx = &opened.events;
    let send = |a: &str, i: &str, v: &str| opened.backend.send(Command::new(a, i, v, 0.0));
    send("start", "", "");
    send("standalone", "", "");
    library(rx, |l| !l.busy && podcast_count(l, "pod-b").is_some());
    send("tools", "podcasts", "");
    tools(rx, |t| t.podcasts.len() == 2);

    // Nothing is saved, so the same choice can be made again.
    let before = stored(&job, "pod-b");
    job.connection().execute_batch(FAIL_SETTINGS).unwrap();
    send("setSubscriptionOverrides", "pod-b", FASTER);
    wait_for(
        rx,
        |e| matches!(e, Event::Error { message } if message.contains("Could not save changes")),
    );
    assert_eq!(stored(&job, "pod-b"), before);
    job.connection()
        .execute_batch("DROP TRIGGER fail_settings")
        .unwrap();

    // The job has written but not committed, so the session reads the old details.
    job.connection().execute_batch("BEGIN IMMEDIATE").unwrap();
    let mut newer = renamed(stored(&job, "pod-b"), "Newer");
    job.upsert_subscriptions(std::slice::from_ref(&newer))
        .unwrap();
    send("setSubscriptionOverrides", "pod-b", FASTER);
    std::thread::sleep(Duration::from_millis(300));
    job.connection().execute_batch("COMMIT").unwrap();
    tools(rx, |t| {
        t.podcasts
            .iter()
            .any(|p| p.id == "pod-b" && p.played_threshold == Some(60.0))
    });
    newer.playback_settings.speed = Some(1.5);
    newer.played_threshold = Some(60.0);
    assert_eq!(stored(&job, "pod-b"), newer);

    send("quit", "", "");
    let _ = opened.closed.recv_blocking();
    let _ = std::fs::remove_dir_all(&dir);
}

/// A session connected to a server with the Podcast "Beta", which it has unsubscribed from.
struct Unsubscribed {
    dir: PathBuf,
    server: Arc<Mutex<Server>>,
    origin: String,
    opened: OpenedRustSession,
    db: LocalDatabase,
}

impl Unsubscribed {
    fn open() -> Self {
        // Short, because the `podlist` command's socket is in it.
        let name = &uuid::Uuid::new_v4().simple().to_string()[..8];
        let dir = std::env::temp_dir().join(format!("podlist-{name}"));
        std::fs::create_dir_all(&dir).unwrap();
        let (server, origin) = Server::serve(subscription("pod-b", "Beta"));
        let opened = RustSession::open_with_config(SessionConfig {
            data_dir: Some(dir.clone()),
            muted: true,
            mcp_enabled: Some(false),
            cli_enabled: Some(true),
            use_memory_secrets: true,
        });
        let send = |a: &str, v: &str| opened.backend.send(Command::new(a, "pod-b", v, 0.0));
        send("start", "");
        send("connect", &origin);
        library(&opened.events, |l| {
            !l.busy && podcast_count(l, "pod-b").is_some()
        });
        send("unsubscribe", "");
        library(&opened.events, |l| !l.busy && undoes(l, "Beta"));
        let db = LocalDatabase::open(connected_library(&dir)).unwrap();
        Self {
            dir,
            server,
            origin,
            opened,
            db,
        }
    }

    fn send(&self, action: &str, value: &str) {
        let command = Command::new(action, "pod-b", value, 0.0);
        self.opened.backend.send(command);
    }

    fn library(&self, pred: impl FnMut(&Library) -> bool) -> Library {
        library(&self.opened.events, pred)
    }

    fn notice(&self, text: &str) {
        wait_for(
            &self.opened.events,
            |e| matches!(e, Event::Notice { message } if message.contains(text)),
        );
    }

    fn error(&self, text: &str) {
        wait_for(
            &self.opened.events,
            |e| matches!(e, Event::Error { message } if message.contains(text)),
        );
    }

    /// The server's answer to the next Subscribe waits for the sender.
    fn hold(&self) -> Sender<()> {
        let (release, hold) = channel();
        self.server.lock().unwrap().hold = Some(hold);
        release
    }

    /// Waits until the server has the Subscribe it holds.
    fn asked(&self) {
        until("a pending subscribe request", || {
            self.server.lock().unwrap().hold.is_none()
        });
    }

    fn star(&self) {
        let command = Command::new("star", "episode", "", 1.0);
        self.opened.backend.send(command);
    }

    fn close(self) {
        self.send("quit", "");
        let _ = self.opened.closed.recv_blocking();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn titled(title: &Option<String>, text: &str) -> bool {
    title.as_deref().is_some_and(|t| t.contains(text))
}

fn undoes(lib: &Library, text: &str) -> bool {
    titled(&lib.undo_title, text)
}

/// Runs a `podlist` command.
fn cli(dir: &Path, tool: &str) -> Value {
    cli::call(dir, tool, &json!({}))["result"].clone()
}

#[test]
fn connected_undo_of_unsubscribe_waits_for_the_server_and_can_be_retried() {
    let s = Unsubscribed::open();
    s.server.lock().unwrap().refuses = true;
    s.send("undo", "");
    s.error("Could not subscribe to “Beta” again. You can retry Undo.");
    let refused = cli(&s.dir, "undo");
    assert_eq!(refused["isError"], true, "{refused}");
    assert!(refused.to_string().contains("retry Undo"), "{refused}");
    s.send("sync", "");
    let lib = s.library(|l| !l.busy);
    assert!(undoes(&lib, "Beta") && lib.redo_title.is_none());
    assert!(stored(&s.db, "pod-b").unsubscribed_at.is_some());

    // Until the server answers, neither the history nor the Library changes, and asking
    // again doesn't send it again.
    s.server.lock().unwrap().refuses = false;
    let release = s.hold();
    let dir = s.dir.clone();
    let command = std::thread::spawn(move || cli(&dir, "undo"));
    s.asked();
    for action in ["undo", "redo"] {
        s.send(action, "");
        s.notice("Still waiting for the server");
    }
    assert!(stored(&s.db, "pod-b").unsubscribed_at.is_some());
    assert!(!command.is_finished());
    s.send("sync", "");
    let lib = s.library(|l| !l.busy);
    assert!(undoes(&lib, "Beta") && lib.redo_title.is_none());
    release.send(()).unwrap();

    s.library(|l| titled(&l.redo_title, "Beta") && l.undo_title.is_none());
    s.notice("Subscribed to “Beta”");
    let done = command.join().unwrap();
    assert_eq!(done["structuredContent"]["reversed"], "undo", "{done}");
    assert_eq!(stored(&s.db, "pod-b").unsubscribed_at, None);
    assert_eq!(s.server.lock().unwrap().subscribes, 1);
    s.close();
}

#[test]
fn connected_undo_of_unsubscribe_stands_when_only_this_library_fails() {
    let s = Unsubscribed::open();
    s.db.connection().execute_batch(FAIL_UNSUBSCRIBE).unwrap();
    s.send("undo", "");
    s.library(|l| titled(&l.redo_title, "Beta") && l.undo_title.is_none());
    s.error("Subscribed on the server, but could not update this Library");
    s.library(|l| !l.busy && !l.error.is_empty());
    assert!(stored(&s.db, "pod-b").unsubscribed_at.is_some());

    s.db.connection()
        .execute_batch("DROP TRIGGER fail_unsubscribe")
        .unwrap();
    s.send("sync", "");
    s.library(|l| !l.busy && podcast_count(l, "pod-b").is_some());
    assert_eq!(s.server.lock().unwrap().subscribes, 1);
    s.close();
}

#[test]
fn connected_undo_of_unsubscribe_leaves_newer_history_alone() {
    // Refused with a newer edit: both steps stay, in order.
    let s = Unsubscribed::open();
    let release = s.hold();
    s.server.lock().unwrap().refuses = true;
    s.send("undo", "");
    s.send("create", "Commute");
    s.library(|l| undoes(l, "Create Playlist"));
    release.send(()).unwrap();
    s.error("You can retry Undo");
    s.send("undo", "");
    s.library(|l| undoes(l, "Beta") && titled(&l.redo_title, "Create Playlist"));

    // Accepted with a newer edit that was undone: its Redo stays.
    s.server.lock().unwrap().refuses = false;
    let release = s.hold();
    s.send("undo", "");
    s.star();
    s.library(|l| undoes(l, "Star"));
    s.send("undo", "");
    s.library(|l| undoes(l, "Beta") && titled(&l.redo_title, "Star"));
    release.send(()).unwrap();
    s.notice("Subscribed to “Beta”");
    s.send("redo", "");
    let lib = s.library(|l| undoes(l, "Star"));
    assert_eq!(lib.redo_title, None);

    // Accepted under a newer edit: only the Unsubscribe goes from below it.
    s.send("unsubscribe", "");
    s.library(|l| undoes(l, "Beta"));
    let release = s.hold();
    s.send("undo", "");
    s.send("create", "Weekend");
    s.library(|l| undoes(l, "Create Playlist"));
    release.send(()).unwrap();
    s.notice("Subscribed to “Beta”");
    s.send("undo", "");
    let lib = s.library(|l| titled(&l.redo_title, "Create Playlist"));
    assert!(undoes(&lib, "Star"), "{:?}", lib.undo_title);
    s.close();
}

#[test]
fn connected_undo_of_unsubscribe_does_not_reach_a_later_profile() {
    let s = Unsubscribed::open();
    let release = s.hold();
    s.send("undo", "");
    s.asked();

    // The other Library has a Podcast with the same id, also unsubscribed here.
    seed(&s.dir);
    s.send("standalone", "");
    s.library(|l| !l.busy && podcast_count(l, "pod-b").is_some());
    s.send("unsubscribe", "");
    s.library(|l| undoes(l, "Beta"));
    release.send(()).unwrap();
    until("subscription", || s.server.lock().unwrap().subscribes == 1);
    std::thread::sleep(Duration::from_millis(200));
    s.send("create", "Commute");
    let lib = s.library(|l| {
        assert!(l.redo_title.is_none());
        undoes(l, "Create Playlist")
    });
    assert_eq!(podcast_count(&lib, "pod-b"), None);
    let other = LocalDatabase::open(s.dir.join("standalone/library.sqlite")).unwrap();
    assert!(stored(&other, "pod-b").unsubscribed_at.is_some());

    // Back on the server, its answer shows.
    s.send("connect", &s.origin.clone());
    let lib = s.library(|l| !l.busy && podcast_count(l, "pod-b").is_some());
    assert_eq!((lib.undo_title, lib.redo_title), (None, None));
    s.close();
}
