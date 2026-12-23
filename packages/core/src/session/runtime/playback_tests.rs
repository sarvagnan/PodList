//! The actor and the muted engine, with the engine's events held back until the
//! test delivers them. Local files in a seeded temporary Library.
#![allow(clippy::unwrap_used, clippy::panic)]

use super::*;
use crate::domain::types::{Entry, Episode, Playlist, Subscription};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Silent 16-bit mono WAV.
fn wav(seconds: u32) -> Vec<u8> {
    let rate = 8_000u32;
    let data = rate * seconds * 2;
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    for word in [16, 1 | 1 << 16, rate, rate * 2, 2 | 16 << 16] {
        out.extend_from_slice(&word.to_le_bytes());
    }
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    out.resize(44 + data as usize, 0);
    out
}

struct Held {
    actor: SessionActor,
    messages: async_channel::Receiver<InternalMsg>,
    said: VecDeque<PlaybackEvent>,
    dir: PathBuf,
}

impl Drop for Held {
    fn drop(&mut self) {
        self.actor.playback.send(PlaybackCommand::Shutdown);
        let _ = fs::remove_dir_all(&self.dir);
    }
}

impl Held {
    /// Playlist "q" holds "a" and "b". `seconds` is the length of "a"'s file, if any.
    fn new(seconds: Option<u32>) -> Self {
        let dir = std::env::temp_dir().join(format!("podlist-held-{}", Uuid::new_v4()));
        let base = dir.join("standalone");
        fs::create_dir_all(&base).unwrap();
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
        let episodes = ["a", "b"].map(|id| Episode {
            id: id.into(),
            subscription_id: "pod".into(),
            guid: id.into(),
            title: id.into(),
            description: String::new(),
            published: 0,
            duration: None,
            audio_url: format!("http://127.0.0.1:9/{id}.wav"),
            website_url: None,
            artwork: None,
            chapters: Vec::new(),
            audio_updated_at: None,
        });
        db.upsert_episodes(&episodes).unwrap();
        let mut state = State::initial(PlaybackSettings::default());
        state.playlists.push(Playlist {
            id: "q".into(),
            name: "Commute".into(),
            is_default: false,
            clear_on_played: false,
            entries: ["a", "b"]
                .map(|id| Entry {
                    episode_id: id.into(),
                    position: 0.0,
                    position_at: 1,
                })
                .into(),
            cursor: Some("a".into()),
            history: Vec::new(),
            timeline: Vec::new(),
            edits: None,
        });
        db.save_state(&state).unwrap();
        drop(db);
        let files = DownloadFiles::new(base.join("downloads")).unwrap();
        if let Some(seconds) = seconds {
            files.write("a", &wav(seconds)).unwrap();
        }
        files.write("b", &wav(60)).unwrap();

        let (msg_tx, messages) = async_channel::unbounded();
        let config = SessionConfig {
            data_dir: Some(dir.clone()),
            muted: true,
            mcp_enabled: Some(false),
            cli_enabled: Some(false),
            use_memory_secrets: true,
        };
        let (events, _) = async_channel::unbounded();
        let (closed, _) = async_channel::bounded(1);
        let mut actor = SessionActor::new(config, msg_tx, events, closed, None);
        actor.open_standalone();
        Self {
            actor,
            messages,
            said: VecDeque::new(),
            dir,
        }
    }

    /// Let the engine run until it has said this. Nothing is delivered.
    fn say(&mut self, what: &str, last: impl Fn(&PlaybackEvent) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            match self.messages.try_recv() {
                Ok(InternalMsg::Playback(event)) => {
                    let done = last(&event);
                    self.said.push_back(event);
                    if done {
                        return;
                    }
                }
                Ok(_) => {}
                Err(_) => thread::sleep(Duration::from_millis(2)),
            }
            assert!(Instant::now() < deadline, "waiting for {what}");
        }
    }

    fn say_playing(&mut self, from: f64) {
        self.say(
            "playing",
            |e| matches!(e, PlaybackEvent::Snapshot(s) if s.playing && s.position >= from),
        );
    }

    fn say_end(&mut self) {
        self.say("the end", |e| matches!(e, PlaybackEvent::TrackEnded { .. }));
    }

    fn deliver(&mut self) {
        while let Some(event) = self.said.pop_front() {
            self.actor.handle_playback_event(event);
        }
    }

    /// Deliver what was said so far, none of which may count.
    fn deliver_stale(&mut self) {
        assert!(!self.said.is_empty());
        let (player, state) = (self.actor.player.clone(), self.actor.state.clone());
        while let Some(event) = self.said.pop_front() {
            let shown = format!("{event:?}");
            self.actor.handle_playback_event(event);
            assert_eq!(self.actor.player, player, "after {shown}");
            assert_eq!(self.actor.state, state, "after {shown}");
        }
    }

    fn history(&self) -> Vec<&str> {
        let playlists = &self.actor.state.playlists;
        let q = playlists.iter().find(|p| p.id == "q").unwrap();
        q.history.iter().map(|h| h.episode_id.as_str()).collect()
    }
}

#[test]
fn batch_removal_restores_order_cursor_and_progress_on_each_undo() {
    let mut h = Held::new(None);
    let actor = &mut h.actor;
    actor.scope = "playlist".into();
    actor.key = "q".into();
    actor.record_changes(vec![Change::ReportPosition {
        playlist_id: "q".into(),
        episode_id: "b".into(),
        position: 17.0,
        listened_at: now_millis(),
        listening: None,
    }]);
    let queue = |s: &SessionActor| {
        let q = s.state.playlists.iter().find(|p| p.id == "q").unwrap();
        let entries: Vec<_> = q
            .entries
            .iter()
            .map(|e| (e.episode_id.clone(), e.position))
            .collect();
        (entries, q.cursor.clone())
    };
    let before = queue(actor);
    assert_eq!(before.0, [("a".into(), 0.0), ("b".into(), 17.0)]);
    let selection = BatchSelection {
        generation: actor.generation,
        ranges: vec![[0, 2]],
        all_matches: false,
        target: String::new(),
        boundary: None,
    };
    actor.apply_batch("remove", &selection, vec!["a".into(), "b".into()]);
    assert!(queue(actor).0.is_empty());
    actor.handle_undo(false);
    assert_eq!(queue(actor), before);
    actor.handle_undo(true);
    assert!(queue(actor).0.is_empty());
    actor.handle_undo(false);
    assert_eq!(queue(actor), before);
}

#[test]
fn an_unheard_end_of_the_same_episode_does_not_finish_the_next_load() {
    let mut h = Held::new(Some(1));
    h.actor.handle_play("a", "q");
    h.say_end();
    h.actor.handle_stop();
    h.actor.handle_play("a", "q");
    h.deliver_stale();
    assert!(h.history().is_empty());

    h.say_end();
    h.deliver();
    assert_eq!(h.history(), ["a"]);
    assert_eq!(h.actor.player.id, "b");
}

#[test]
fn an_unheard_failure_does_not_stop_the_next_load() {
    let mut h = Held::new(None);
    h.actor.handle_play("a", "q");
    h.say(
        "the failure",
        |e| matches!(e, PlaybackEvent::Snapshot(s) if !s.error.is_empty()),
    );
    h.actor.handle_stop();
    let files = h.actor.downloads.as_ref().unwrap();
    files.write("a", &wav(60)).unwrap();
    h.actor.handle_play("a", "q");
    h.deliver_stale();
    h.say_playing(0.0);
    h.deliver();
    assert!(h.actor.player.playing && h.actor.player.error.is_empty());
}

#[test]
fn a_repeated_seek_is_not_answered_by_the_first() {
    let mut h = Held::new(Some(120));
    h.actor.handle_play("a", "q");
    h.say_playing(0.0);
    h.deliver();
    h.actor.handle_seek(70.0);
    h.say_playing(70.3);
    h.actor.handle_seek(70.0);
    h.deliver_stale();
    assert_eq!(h.actor.player.position, 70.0);
    h.say_playing(70.3);
    h.deliver();
    assert!(h.actor.player.playing && h.actor.player.position >= 70.3);
}

#[test]
fn a_seek_that_races_the_end_plays_on_and_then_finishes_once() {
    let mut h = Held::new(Some(120));
    h.actor.handle_play("a", "q");
    h.say_playing(0.0);
    h.deliver();
    h.actor.handle_seek(119.6);
    h.say_end();
    // The same target again. The end was for the first.
    h.actor.handle_seek(119.6);
    h.deliver_stale();
    assert!(h.actor.wants_playback());

    h.say_playing(119.6);
    h.deliver();
    assert!(h.actor.player.playing);
    assert_eq!(h.actor.player.id, "a");
    h.say_end();
    h.deliver();
    assert_eq!(h.actor.player.id, "b");
    assert_eq!(h.history().iter().filter(|id| **id == "a").count(), 1);
}
