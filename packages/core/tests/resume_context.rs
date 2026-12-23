//! Resume with Context through the session protocol: a seeded temporary Library, a
//! downloaded file with pauses in its speech and the muted engine. Each pause here
//! really lasts, so only the ten second step is used. The others are unit tests.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use podlist_core::domain::types::{
    AudioSettings, Entry, Episode, PlaybackSettings, Playlist, State, Subscription, TrimSilence,
};
use podlist_core::session::{
    Command, Event, OpenedRustSession, Player, RustSession, SessionBackend, SessionConfig,
};
use podlist_core::storage::{DownloadFiles, LocalDatabase};
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

const RATE: u32 = 8_000;
/// Speech starts again here after a second of silence, as in every ten seconds.
const ONSET: f64 = 36.0;

/// A minute of tone in 16-bit mono WAV, silent for the second before 6, 16 and so on.
fn wav() -> Vec<u8> {
    let data = RATE * 60 * 2;
    let mut out = b"RIFF".to_vec();
    out.extend((36 + data).to_le_bytes());
    out.extend(b"WAVEfmt ");
    for word in [16, 1 | 1 << 16, RATE, RATE * 2, 2 | 16 << 16] {
        out.extend(word.to_le_bytes());
    }
    out.extend(b"data");
    out.extend(data.to_le_bytes());
    for i in 0..RATE * 60 {
        let speaks = (i / RATE) % 10 != 5;
        let level: i16 = if i % 8 < 4 { 6_000 } else { -6_000 };
        out.extend(if speaks { level } else { 0 }.to_le_bytes());
    }
    out
}

struct Library {
    dir: PathBuf,
}

impl Drop for Library {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Library {
    fn new(trim_silence: TrimSilence) -> Self {
        let dir = std::env::temp_dir().join(format!("podlist-context-{}", uuid::Uuid::new_v4()));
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
        db.upsert_episodes(&[Episode {
            id: "a".into(),
            subscription_id: "pod".into(),
            guid: "a".into(),
            title: "a".into(),
            description: String::new(),
            published: 0,
            duration: Some(60.0),
            audio_url: "http://127.0.0.1:9/a.wav".into(),
            website_url: None,
            artwork: None,
            chapters: Vec::new(),
            audio_updated_at: None,
        }])
        .unwrap();
        let mut state = State::initial(PlaybackSettings::default());
        let mut audio = AudioSettings::default();
        audio.defaults.trim_silence = Some(trim_silence);
        state.audio_settings = Some(audio);
        state.playlists.push(Playlist {
            id: "q".into(),
            name: "Commute".into(),
            is_default: false,
            clear_on_played: false,
            entries: vec![Entry {
                episode_id: "a".into(),
                position: 34.0,
                position_at: 1,
            }],
            cursor: Some("a".into()),
            history: Vec::new(),
            timeline: Vec::new(),
            edits: None,
        });
        db.save_state(&state).unwrap();
        let files = DownloadFiles::new(base.join("downloads")).unwrap();
        files.write("a", &wav()).unwrap();
        Self { dir }
    }

    fn saved(&self) -> f64 {
        let db = LocalDatabase::open(self.dir.join("standalone/library.sqlite")).unwrap();
        let state = db.load_state().unwrap();
        let q = state.playlists.iter().find(|p| p.id == "q").unwrap();
        q.entries[0].position
    }
}

fn send(s: &OpenedRustSession, action: &str, id: &str, value: &str, number: f64) {
    s.backend.send(Command::new(action, id, value, number));
}

fn player(s: &OpenedRustSession, what: &str, pred: impl Fn(&Player) -> bool) -> Player {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        match s.events.try_recv() {
            Ok(Event::Player(p)) if pred(&p) => return p,
            Ok(_) => {}
            Err(_) => thread::sleep(Duration::from_millis(5)),
        }
        assert!(Instant::now() < deadline, "waiting for {what}");
    }
}

/// Paused at 37.5, two seconds back is 35.5. Speech began again at 36.
fn resumes_at_speech(trim: TrimSilence) {
    let library = Library::new(trim);
    let s = RustSession::open_with_config(SessionConfig {
        data_dir: Some(library.dir.clone()),
        muted: true,
        mcp_enabled: Some(false),
        cli_enabled: Some(false),
        use_memory_secrets: true,
    });
    send(&s, "start", "", "", 0.0);
    send(&s, "standalone", "", "", 0.0);
    send(&s, "resumeContext", "", "", 1.0);
    send(&s, "play", "a", "q", 0.0);
    player(&s, "the speech", |p| p.playing && p.position >= 37.5);
    send(&s, "toggle", "", "", 0.0);
    let paused = player(&s, "the pause", |p| !p.playing && !p.buffering);
    thread::sleep(Duration::from_millis(10_300));
    let saved = library.saved();
    send(&s, "toggle", "", "", 0.0);
    let from = player(&s, "the replay", |p| p.position < paused.position - 0.5).position;
    assert!(
        (ONSET - 0.1..ONSET).contains(&from),
        "{trim:?}: {from} after {}",
        paused.position
    );
    player(&s, "playback", |p| p.playing && p.position > ONSET + 0.5);
    assert_eq!(library.saved(), saved);
    send(&s, "quit", "", "", 0.0);
    s.closed.recv_blocking().unwrap();
}

#[test]
fn it_starts_at_speech_without_trimming() {
    resumes_at_speech(TrimSilence::Off);
}

#[test]
fn it_starts_at_speech_with_gentle_trimming() {
    resumes_at_speech(TrimSilence::Gentle);
}

#[test]
fn it_starts_at_speech_with_aggressive_trimming() {
    resumes_at_speech(TrimSilence::Aggressive);
}
