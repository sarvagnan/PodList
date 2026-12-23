//! Playback state through the session protocol: short local files on the headless
//! engine's virtual clock, in a seeded temporary standalone Library.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use podlist_core::domain::types::{
    Entry, Episode, PlaybackSettings, Playlist, State, Subscription,
};
use podlist_core::session::{
    Command, Event, OpenedRustSession, Player, RustSession, SessionBackend, SessionConfig,
};
use podlist_core::storage::{DownloadFiles, LocalDatabase};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const RATE: u32 = 8_000;

/// Silent 16-bit mono WAV.
fn wav(seconds: u32) -> Vec<u8> {
    let data = RATE * seconds * 2;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    out.resize(44 + data as usize, 0);
    out
}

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
        let mut state = State::initial(PlaybackSettings::default());
        state.playlists.push(Playlist {
            id: "q".into(),
            name: "Commute".into(),
            is_default: false,
            clear_on_played: false,
            entries: tracks
                .iter()
                .map(|t| Entry {
                    episode_id: t.id.into(),
                    position: t.position,
                    position_at: 1,
                })
                .collect(),
            cursor: Some(tracks[0].id.into()),
            history: Vec::new(),
            timeline: Vec::new(),
            edits: None,
        });
        db.save_state(&state).unwrap();
        let files = DownloadFiles::new(base.join("downloads")).unwrap();
        for t in tracks {
            if let Some(seconds) = t.seconds {
                files.write(t.id, &wav(seconds)).unwrap();
            }
        }
        Self { dir }
    }

    fn open(&self) -> OpenedRustSession {
        let opened = RustSession::open_with_config(SessionConfig {
            data_dir: Some(self.dir.clone()),
            muted: true,
            mcp_enabled: Some(false),
            cli_enabled: Some(false),
            use_memory_secrets: true,
        });
        send(&opened, "start", "", "", 0.0);
        send(&opened, "standalone", "", "", 0.0);
        opened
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

fn send(s: &OpenedRustSession, action: &str, id: &str, value: &str, number: f64) {
    s.backend.send(Command::new(action, id, value, number));
}

fn player(s: &OpenedRustSession, what: &str, mut pred: impl FnMut(&Player) -> bool) -> Player {
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut last = None;
    loop {
        match s.events.try_recv() {
            Ok(Event::Player(p)) if pred(&p) => return p,
            Ok(Event::Player(p)) => last = Some(p),
            Ok(_) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(5)),
        }
        assert!(Instant::now() < deadline, "waiting for {what}: {last:?}");
    }
}

fn quit(s: OpenedRustSession) {
    send(&s, "quit", "", "", 0.0);
    s.closed.recv_blocking().unwrap();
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
