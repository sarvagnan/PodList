//! Playback state through the session protocol: short local files on the headless
//! engine's virtual clock, in a seeded temporary standalone Library.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "support/cli.rs"]
mod cli;
#[path = "support/commute.rs"]
mod commute;
#[path = "support/events.rs"]
mod events;
#[path = "support/playback.rs"]
mod playback;
#[path = "support/silence.rs"]
mod silence;

use commute::seed_queue;
use playback::{player, quit, send};
use podlist_core::domain::types::{Entry, Episode, State, Subscription};
use podlist_core::session::{Event, OpenedRustSession, PanelState};
use podlist_core::storage::{DownloadFiles, LocalDatabase};
use serde_json::json;
use silence::wav;
use std::path::{Path, PathBuf};
use std::time::Duration;

const PATIENCE: Duration = Duration::from_secs(15);

struct Track {
    id: &'static str,
    /// What the feed says.
    duration: Option<f64>,
    /// The length of the downloaded file, if there is one.
    seconds: Option<u32>,
    position: f64,
}

struct Fixture {
    dir: PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Fixture {
    /// Playlist "q" holds `tracks` and keeps Played Entries.
    fn new(tracks: &[Track]) -> Self {
        let dir = std::env::temp_dir().join(format!("podlist-playback-{}", uuid::Uuid::new_v4()));
        let base = dir.join("standalone");
        std::fs::create_dir_all(&base).unwrap();
        let mut db = LocalDatabase::open(base.join("library.sqlite")).unwrap();
        db.upsert_subscriptions(&[Subscription {
            id: "pod".into(),
            feed_url: "http://127.0.0.1:9/feed".into(),
            website_url: None,
            title: "Test Podcast".into(),
            author: None,
            description: None,
            artwork: None,
            subscribed_at: 0,
            unsubscribed_at: None,
            played_threshold: None,
            playback_settings: Default::default(),
        }])
        .unwrap();
        let episodes: Vec<Episode> = tracks
            .iter()
            .map(|t| Episode {
                id: t.id.into(),
                subscription_id: "pod".into(),
                guid: t.id.into(),
                title: t.id.into(),
                description: String::new(),
                published: 0,
                duration: t.duration,
                audio_url: format!("http://127.0.0.1:9/{}.wav", t.id),
                website_url: None,
                artwork: None,
                chapters: Vec::new(),
                audio_updated_at: None,
            })
            .collect();
        db.upsert_episodes(&episodes).unwrap();
        seed_queue(&mut db, tracks.iter().map(|t| (t.id, t.position)));
        let files = DownloadFiles::new(base.join("downloads")).unwrap();
        for t in tracks {
            if let Some(seconds) = t.seconds {
                files.write(t.id, &wav(seconds)).unwrap();
            }
        }
        Self { dir }
    }

    fn open(&self) -> OpenedRustSession {
        playback::open(&self.dir)
    }

    fn state(&self) -> State {
        load(&self.dir)
    }
}

fn load(dir: &Path) -> State {
    LocalDatabase::open(dir.join("standalone/library.sqlite"))
        .unwrap()
        .load_state()
        .unwrap()
}

fn entry(state: &State, id: &str) -> Entry {
    let q = state.playlists.iter().find(|p| p.id == "q").unwrap();
    q.entries
        .iter()
        .find(|e| e.episode_id == id)
        .unwrap()
        .clone()
}

#[test]
fn reopening_and_disconnecting_save_the_last_seconds_of_playback() {
    let fixture = Fixture::new(&[Track {
        id: "a",
        duration: Some(120.0),
        seconds: Some(120),
        position: 0.0,
    }]);
    let listened = |state: &State| -> f64 {
        state
            .listening_log
            .iter()
            .flat_map(|log| log.values())
            .filter_map(|day| day.get("pod"))
            .sum()
    };
    let s = fixture.open();
    send(&s, "play", "a", "q", 0.0);
    let heard = player(&s, "before the first periodic report", |p| {
        p.playing && p.position > 1.5
    });
    send(&s, "standalone", "", "", 0.0);
    player(&s, "the reopened Library", |p| {
        p.id == "a" && !p.playing && !p.buffering
    });
    let first = fixture.state();
    let saved = entry(&first, "a").position;
    assert!(saved >= heard.position - 0.01 && listened(&first) > 0.5);

    // Picking the row reads the reopened Playlist, independently of last_playback.
    send(&s, "play", "a", "q", 0.0);
    let resumed = player(&s, "play again", |p| p.playing);
    assert!(
        resumed.position >= saved - 0.1,
        "resumed at {} instead of {saved}",
        resumed.position
    );
    let heard = player(&s, "a little more", |p| {
        p.playing && p.position > saved + 1.5
    });
    send(&s, "disconnect", "", "", 0.0);
    player(&s, "the welcome screen", |p| p.id.is_empty());
    let last = fixture.state();
    assert!(entry(&last, "a").position >= heard.position - 0.01);
    assert!(listened(&last) > listened(&first) + 0.5);
    quit(s);
}

#[test]
fn standalone_play_tools_report_failed_playlist_writes() {
    let fixture = Fixture::new(&[Track {
        id: "a",
        duration: Some(60.0),
        seconds: Some(60),
        position: 0.0,
    }]);
    let s = fixture.open();
    send(&s, "settings", "", "", 0.0);
    send(&s, "cliToggle", "", "", 1.0);
    events::wait_for_event(
        &s.events,
        |e| matches!(e, Event::Panel(PanelState::Settings(settings)) if settings.cli_enabled),
    );
    let db = rusqlite::Connection::open(fixture.dir.join("standalone/library.sqlite")).unwrap();
    db.execute_batch(
        "CREATE TRIGGER full BEFORE INSERT ON sync_meta WHEN NEW.key = 'nextSequence'
         BEGIN SELECT RAISE(ABORT, 'full'); END",
    )
    .unwrap();
    for (tool, args) in [
        ("play_episode", json!({"episode_id": "a"})),
        (
            "play_in_playlist",
            json!({"episode_id": "a", "playlist_id": "q"}),
        ),
    ] {
        let reply = cli::call(&fixture.dir, tool, &args);
        let result = &reply["result"];
        assert_eq!(result["isError"], true, "{tool}: {reply}");
        assert_eq!(
            result["content"][0]["text"],
            "Could not save changes to the Library."
        );
        assert!(result.get("structuredContent").is_none());
    }
    db.execute_batch("DROP TRIGGER full").unwrap();
    let state = fixture.state();
    assert_eq!(state.active_playlist_id, "default");
    assert!(state.playlists[0].entries.is_empty());
    let retry = cli::call(&fixture.dir, "play_episode", &json!({"episode_id": "a"}));
    assert_eq!(retry["result"]["isError"], false, "{retry}");
    player(&s, "playback after retry", |p| p.id == "a" && p.playing);
    quit(s);
}

#[test]
fn each_episode_finishes_once_and_the_queue_stops_at_its_end() {
    let track = |id| Track {
        id,
        duration: None,
        seconds: Some(1),
        position: 0.0,
    };
    let fixture = Fixture::new(&[track("a"), track("b")]);
    let s = fixture.open();
    send(&s, "play", "a", "q", 0.0);
    player(&s, "a to play", |p| p.id == "a" && p.playing);
    player(&s, "b to play", |p| p.id == "b" && p.playing);
    player(&s, "b to end", |p| {
        p.id == "b" && !p.playing && !p.buffering
    });
    quit(s);

    let state = fixture.state();
    let q = state.playlists.iter().find(|p| p.id == "q").unwrap();
    let finished: Vec<&str> = q.history.iter().map(|h| h.episode_id.as_str()).collect();
    assert_eq!(finished, ["b", "a"]);
    let db = LocalDatabase::open(fixture.dir.join("standalone/library.sqlite")).unwrap();
    let mut finishes = db
        .connection()
        .prepare(
            "SELECT json_extract(operation, '$.change.episodeId') FROM standalone_playlist_log
             WHERE json_extract(operation, '$.change._tag') = 'FinishEntry'
             AND json_extract(operation, '$.change.playlistId') = 'q' ORDER BY seq",
        )
        .unwrap();
    let ids = finishes
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap();
    assert_eq!(ids.collect::<Result<Vec<_>, _>>().unwrap(), ["a", "b"]);
    assert_eq!(q.cursor, None);
    // Becoming Played reset both; nothing reported a Position after that.
    assert_eq!(entry(&state, "a").position, 0.0);
    assert_eq!(entry(&state, "b").position, 0.0);
    let listened: f64 = state
        .listening_log
        .iter()
        .flat_map(|log| log.values())
        .flat_map(|day| day.values())
        .sum();
    assert!(listened > 0.5 && listened < 4.0, "{listened}");
}

#[test]
fn a_short_feed_duration_neither_finishes_the_episode_nor_loses_the_seek() {
    let fixture = Fixture::new(&[Track {
        id: "a",
        duration: Some(40.0),
        seconds: Some(120),
        position: 20.0,
    }]);
    let s = fixture.open();
    send(&s, "play", "a", "q", 0.0);
    player(&s, "the real duration", |p| p.playing && p.duration > 100.0);
    send(&s, "seek", "", "", 70.0);
    // From the seek on, no Position from before it shows.
    let mut seeked = false;
    let settled = player(&s, "playing on from the seek", |p| {
        seeked |= p.position == 70.0;
        assert!(!seeked || p.position >= 69.0, "went back to {}", p.position);
        seeked && p.position > 70.2
    });
    assert!(settled.playing);
    send(&s, "toggle", "", "", 0.0);
    player(&s, "the pause", |p| !p.playing);
    quit(s);

    let state = fixture.state();
    let saved = entry(&state, "a");
    assert!((69.0..80.0).contains(&saved.position), "{}", saved.position);
    assert!(
        state
            .episode_states
            .get("a")
            .is_none_or(|e| e.played.is_none())
    );

    // Opening and quitting without playing isn't listening: the time stays too,
    // so a newer Position from another device would still win.
    let s = fixture.open();
    player(&s, "the restored Episode", |p| p.id == "a");
    quit(s);
    let again = entry(&fixture.state(), "a");
    assert_eq!(again.position, saved.position);
    assert_eq!(again.position_at, saved.position_at);
}

#[test]
fn a_failed_load_keeps_the_position_and_can_be_tried_again() {
    let fixture = Fixture::new(&[Track {
        id: "a",
        duration: Some(1000.0),
        seconds: None,
        position: 300.0,
    }]);
    let s = fixture.open();
    send(&s, "play", "a", "q", 0.0);
    let failed = player(&s, "the failure", |p| !p.error.is_empty());
    assert_eq!((failed.position, failed.playing), (300.0, false));
    // Seeking still says where to start.
    send(&s, "seek", "", "", 400.0);
    player(&s, "the seek", |p| p.position == 400.0);

    let base = fixture.dir.join("standalone/downloads");
    DownloadFiles::new(base)
        .unwrap()
        .write("a", &wav(500))
        .unwrap();
    send(&s, "toggle", "", "", 0.0);
    let retried = player(&s, "the second try", |p| p.playing);
    assert!(
        (399.0..410.0).contains(&retried.position),
        "{}",
        retried.position
    );
    quit(s);
    assert!(entry(&fixture.state(), "a").position >= 399.0);
}
