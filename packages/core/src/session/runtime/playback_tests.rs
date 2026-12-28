//! The actor and the muted engine, with the engine's events held back until the
//! test delivers them. Local files in a seeded temporary Library.
#![allow(clippy::unwrap_used, clippy::panic)]

use super::*;
use crate::domain::playing::device::{PlayingBar, PlayingOther, PlayingView};
use crate::domain::playing::wire::{PlayingButton, PlayingItem};
use crate::domain::types::{DeviceKind, Entry, Episode, Playlist, Subscription};
use crate::playback::engine::PlaybackSnapshot;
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
fn a_failed_profile_switch_keeps_the_pending_edits_with_their_server() {
    let mut h = Held::new(None);
    let actor = &mut h.actor;
    let first = ServerAddress::parse("https://first.example", false).unwrap();
    actor.open_profile_storage(Some(first.clone())).unwrap();
    let pending = SyncClient::<HttpTransport>::record_edit(
        actor.db.as_mut().unwrap(),
        "device",
        Change::SetStar {
            episode_id: "episode".into(),
            starred: true,
        },
        1,
        false,
    )
    .unwrap()
    .unwrap();
    let path = actor.db_path.clone();
    let profile = fs::read(actor.profile_path()).unwrap();
    let epoch = actor.profile_epoch;

    // Fail after the second database has already opened.
    let next = ServerAddress::parse("https://next.example", false).unwrap();
    let hash = format!("{:x}", Sha256::digest(next.origin().as_bytes()));
    let base = h.dir.join(format!("server-{}", &hash[..16]));
    fs::create_dir_all(&base).unwrap();
    fs::write(base.join("downloads"), b"occupied").unwrap();
    let (tx, events) = async_channel::unbounded();
    actor.events = tx;
    actor.handle_connect(next.origin());

    let mut sent = std::iter::from_fn(|| events.try_recv().ok());
    assert!(sent.any(|event| matches!(
        event,
        Event::Error { message } if message.contains("Could not open synced Library")
    )));
    assert_eq!(actor.server, Some(first));
    assert_eq!(actor.db_path, path);
    assert_eq!(actor.db.as_ref().unwrap().load_outbox().unwrap(), [pending]);
    assert_eq!(actor.profile_epoch, epoch);
    assert_eq!(fs::read(actor.profile_path()).unwrap(), profile);
}

#[test]
fn disconnect_still_closes_the_server_when_standalone_cannot_open() {
    let mut h = Held::new(None);
    let actor = &mut h.actor;
    // Windows can keep the original downloads directory open after switching.
    actor.data_dir = h.dir.join("fresh");
    let server = ServerAddress::parse("https://first.example", false).unwrap();
    actor.open_profile_storage(Some(server.clone())).unwrap();
    let standalone = actor.data_dir.join("standalone");
    fs::create_dir(&standalone).unwrap();
    fs::write(standalone.join("downloads"), b"occupied").unwrap();

    actor.open_standalone();
    assert_eq!(actor.server, Some(server));
    actor.handle_command(Command::new("disconnect", "standalone", "", 0.0));
    assert_eq!(actor.profile.mode, ProfileMode::Unconfigured);
    assert!(actor.server.is_none());
    assert!(actor.db.is_none() && actor.db_path.is_none());
    assert!(actor.artwork.is_none() && actor.downloads.is_none());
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

impl Held {
    /// Playlist "q" holds "a", "b" and "c", active and paused at "b", 17 seconds in. "d" is
    /// in the Library only.
    fn at_the_second_of_three() -> Self {
        let mut h = Self::new(None);
        let episodes = ["c", "d"].map(|id| Episode {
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
        let db = h.actor.db.as_mut().unwrap();
        db.upsert_episodes(&episodes).unwrap();
        h.actor.record_changes(vec![
            Change::SetActivePlaylist {
                playlist_id: "q".into(),
            },
            Change::AddEntry {
                playlist_id: "q".into(),
                episode_id: "c".into(),
                placement: Placement::Last,
            },
            Change::SetCursor {
                playlist_id: "q".into(),
                episode_id: Some("b".into()),
            },
            Change::ReportPosition {
                playlist_id: "q".into(),
                episode_id: "b".into(),
                position: 17.0,
                listened_at: now_millis(),
                listening: None,
            },
        ]);
        h
    }

    /// The Entries in order with the Cursor in brackets, and the Position of "b".
    fn order(&self) -> (String, f64) {
        let playlists = &self.actor.state.playlists;
        let q = playlists.iter().find(|p| p.id == "q").unwrap();
        let names: Vec<_> = q
            .entries
            .iter()
            .map(|e| match q.cursor.as_deref() == Some(&e.episode_id) {
                true => format!("[{}]", e.episode_id),
                false => e.episode_id.clone(),
            })
            .collect();
        let b = q.entries.iter().find(|e| e.episode_id == "b").unwrap();
        (names.join(" "), b.position)
    }

    fn press_play(&mut self, episode: &str, playlist: &str) {
        self.actor
            .handle_command(Command::new("play", episode, playlist, 0.0));
    }
}

#[test]
fn play_puts_an_episode_where_this_computer_says_and_undoes_in_one_step() {
    let places = [
        (0.0, "d", "a [d] b c"),
        (1.0, "d", "[d] a b c"),
        // An Entry is moved, not added twice.
        (0.0, "c", "a [c] b"),
        (1.0, "c", "[c] a b"),
        (1.0, "a", "[a] b c"),
    ];
    for (top, episode, after) in places {
        let mut h = Held::at_the_second_of_three();
        let steps = h.actor.history.depth();
        h.actor
            .handle_command(Command::new("playAtTop", "", "", top));
        h.press_play(episode, "");
        assert_eq!(h.order(), (after.into(), 17.0), "{episode} {top}");
        assert_eq!(h.actor.player.id, episode);
        assert_eq!(h.actor.player.key, "q");
        assert_eq!(h.actor.history.depth(), (steps.0 + 1, 0));

        h.actor.handle_undo(false);
        assert_eq!(h.order(), ("a [b] c".into(), 17.0), "{episode} {top}");
        h.actor.handle_undo(true);
        assert_eq!(h.order(), (after.into(), 17.0), "{episode} {top}");
    }
}

#[test]
fn playing_an_entry_where_it_is_only_moves_the_cursor() {
    let mut h = Held::at_the_second_of_three();
    let steps = h.actor.history.depth();
    h.actor
        .handle_command(Command::new("playAtTop", "", "", 1.0));
    h.press_play("c", "q");
    assert_eq!(h.order(), ("a b [c]".into(), 17.0));
    // The current Episode stays where it is from anywhere.
    h.actor.handle_stop();
    h.press_play("c", "");
    assert_eq!(h.order(), ("a b [c]".into(), 17.0));
    assert_eq!(h.actor.history.depth(), steps);
}

#[test]
fn playing_from_a_row_follows_its_own_setting_and_undoes_a_move_in_one_step() {
    let rows = [
        ("keep", "c", "a b [c]", 0),
        ("beforeCurrent", "c", "a [c] b", 1),
        ("top", "c", "[c] a b", 1),
        // Nothing moves, so there is nothing to undo.
        ("beforeCurrent", "a", "[a] b c", 0),
        ("top", "a", "[a] b c", 0),
        ("top", "b", "a [b] c", 0),
        ("sideways", "c", "a b [c]", 0),
    ];
    for (setting, episode, after, steps) in rows {
        let mut h = Held::at_the_second_of_three();
        let depth = h.actor.history.depth().0;
        let mut say = |action, id, value| {
            h.actor.handle_command(Command::new(action, id, value, 0.0));
        };
        say("playlistPlay", "", setting);
        say("playRow", episode, "q");
        assert_eq!(h.order(), (after.into(), 17.0), "{setting} {episode}");
        assert_eq!(h.actor.player.id, episode);
        assert_eq!(h.actor.history.depth(), (depth + steps, 0));
        if steps == 1 {
            h.actor.handle_undo(false);
            assert_eq!(h.order(), ("a [b] c".into(), 17.0), "{setting} {episode}");
            h.actor.handle_undo(true);
            assert_eq!(h.order(), (after.into(), 17.0), "{setting} {episode}");
        }
    }
}

#[test]
fn play_from_here_keeps_the_order_whatever_rows_do() {
    let mut h = Held::at_the_second_of_three();
    h.actor
        .handle_command(Command::new("playlistPlay", "", "top", 0.0));
    h.press_play("c", "q");
    assert_eq!(h.order(), ("a b [c]".into(), 17.0));
}

#[test]
fn a_speed_from_another_device_is_saved_for_what_the_episode_goes_by() {
    let mut held = Held::new(Some(60));
    held.press_play("a", "q");
    let own = |held: &Held| {
        let detail = held.actor.playback_detail("a").unwrap();
        detail.playback_settings.speed
    };
    let speed = |speed| PlayingButton::SetSpeed { speed };
    held.actor.work(speed(1.5));
    assert_eq!(held.actor.state.playback_settings.speed, 1.5);
    assert_eq!(own(&held), None);
    held.actor.save_speed(1.25, across::SpeedFor::ThisPodcast);
    held.actor.work(speed(2.0));
    assert_eq!(held.actor.player.speed, 2.0);
    assert_eq!(own(&held), Some(2.0));
    assert_eq!(held.actor.state.playback_settings.speed, 1.5);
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
fn media_keys_leave_the_hidden_episode_alone_while_another_device_is_watched() {
    let mut h = Held::new(Some(120));
    h.actor.handle_play("a", "q");
    h.say_playing(0.0);
    h.deliver();
    h.actor.handle_seek(70.0);
    h.actor.set_playing(false);
    let watched = |controlling| PlayingView {
        available: true,
        bar: PlayingBar::PlayingOn {
            device: PlayingOther {
                id: "pixel".into(),
                name: "Pixel".into(),
                kind: DeviceKind::Android,
                item: PlayingItem {
                    episode_id: "b".into(),
                    playlist_id: Some("q".into()),
                    position: 20.0,
                    duration: Some(60.0),
                    speed: 1.0,
                    sleep: None,
                },
                as_of: 0,
                heard_at: 0,
            },
            playing: true,
            controlling,
            can_control: true,
            waiting: false,
        },
        question: None,
        moving: false,
        offer: None,
    };
    h.actor.show_across(watched(false));
    for key in [
        MediaControlAction::Next,
        MediaControlAction::Previous,
        MediaControlAction::Seek(10.0),
        MediaControlAction::Skip(30.0),
        MediaControlAction::Stop,
    ] {
        h.actor.handle_media_control(key.clone());
        assert_eq!(h.actor.player.position, 70.0, "{key:?}");
        assert!(h.actor.session.is_some(), "{key:?}");
    }
    // They work again once nothing is in front of it.
    h.actor.show_across(PlayingView {
        bar: PlayingBar::Nothing {},
        ..watched(false)
    });
    h.actor.handle_media_control(MediaControlAction::Next);
    assert_eq!(h.actor.player.position, 100.0);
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

/// Fifteen minutes in milliseconds, which replays ten seconds.
const LONG: i64 = 15 * 60_000;

impl Held {
    /// "a" lasts two minutes and plays from `position`, resuming with context.
    fn in_context(position: f64) -> Self {
        let mut h = Self::new(Some(120));
        h.actor.context.set(true);
        h.actor.handle_play("a", "q");
        h.say_playing(0.0);
        h.deliver();
        h.actor.handle_seek(position);
        h.say_playing(position + 0.3);
        h.deliver();
        h
    }

    /// Pause, and answer where that was once `away` has gone by.
    fn pause_for(&mut self, away: i64) -> f64 {
        self.actor.handle_toggle();
        self.say_stopped();
        self.actor.context.wait(away);
        self.actor.player.position
    }

    fn say_stopped(&mut self) {
        self.say(
            "the pause",
            |e| matches!(e, PlaybackEvent::Snapshot(s) if !s.playing && !s.buffering),
        );
        self.deliver();
    }

    fn saved(&self) -> f64 {
        let q = self.actor.state.playlists.iter().find(|p| p.id == "q");
        let entry = q.unwrap().entries.iter().find(|e| e.episode_id == "a");
        entry.unwrap().position
    }
}

fn save_remote_finish(h: &mut Held, state: State) {
    let remote = reducer::apply(
        &state,
        &Change::MarkPlayed {
            episode_id: "a".into(),
            source: PlayedSource::Playback {
                playlist_id: "q".into(),
            },
        },
        now_millis(),
    );
    h.actor.db.as_mut().unwrap().save_state(&remote).unwrap();
}

#[test]
fn a_synced_finish_waits_for_pause_and_keeps_the_reset_position() {
    let mut h = Held::in_context(12.0);
    let remote = h.actor.state.clone();
    save_remote_finish(&mut h, remote);
    h.actor.state_pulled(true);
    assert!(h.actor.wants_playback());
    assert_eq!(h.actor.player.id, "a");
    h.actor.handle_toggle();
    h.say_stopped();
    assert_eq!(h.actor.player.id, "b");
    assert!(!h.actor.wants_playback());
    assert_eq!(h.saved(), 0.0);
    h.actor.handle_toggle();
    h.say_playing(0.0);
    h.deliver();
    assert_eq!(h.actor.player.id, "b");
}

#[test]
fn sync_repairs_a_restore_point_already_removed_by_a_remote_finish() {
    let mut h = Held::in_context(12.0);
    h.pause_for(0);
    let mut remote = h.actor.state.clone();
    remote
        .playlists
        .iter_mut()
        .find(|p| p.id == "q")
        .unwrap()
        .clear_on_played = true;
    save_remote_finish(&mut h, remote);
    // Reopen with the updated Library and the old last_playback saved by an earlier build.
    h.actor.open_standalone();
    assert_eq!(h.actor.player.id, "a");
    h.actor.state_pulled(true);
    assert_eq!(h.actor.player.id, "b");
    h.actor.open_standalone();
    assert_eq!(h.actor.player.id, "b");
    assert!(!h.actor.wants_playback());
}

#[test]
fn finishing_the_last_entry_elsewhere_clears_the_paused_player_and_its_restore_point() {
    let mut h = Held::in_context(12.0);
    h.pause_for(0);
    let mut remote = h.actor.state.clone();
    let q = remote.playlists.iter_mut().find(|p| p.id == "q").unwrap();
    q.entries.truncate(1);
    q.clear_on_played = true;
    save_remote_finish(&mut h, remote);
    h.actor.state_pulled(true);
    assert!(h.actor.player.id.is_empty());
    assert!(!h.actor.active_track_loaded);
    assert!(
        h.actor
            .db
            .as_ref()
            .unwrap()
            .get_meta("last_playback")
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_replay_leaves_the_saved_position_until_a_report() {
    let mut h = Held::in_context(70.0);
    let paused = h.pause_for(LONG);
    // A move of less than a second isn't worth a report.
    assert!((h.saved() - paused).abs() < 1.0);
    let before = h.actor.state.clone();
    h.actor.handle_toggle();
    let from = paused - 10.0;
    assert_eq!(h.actor.player.position, from);
    h.say_playing(from + 0.5);
    h.deliver();
    let player = &h.actor.player;
    assert!(player.playing && (from + 0.5..paused).contains(&player.position));
    assert_eq!(h.actor.state, before, "Neither saved nor counted yet");

    // Pausing reports where the listener is, and doesn't go back again.
    let again = h.pause_for(LONG);
    assert!((h.saved() - again).abs() < 1.0 && again < paused - 5.0);
    h.actor.handle_toggle();
    assert_eq!(h.actor.player.position, again);
}

#[test]
fn a_replay_that_buffers_is_not_a_stop_to_save() {
    let mut h = Held::in_context(70.0);
    let paused = h.pause_for(LONG);
    let before = h.actor.state.clone();
    h.actor.handle_toggle();
    h.say_playing(paused - 9.9);
    let Some(PlaybackEvent::Snapshot(heard)) = h.said.back().cloned() else {
        panic!("a snapshot");
    };
    h.deliver();
    assert!(h.actor.player.playing);
    let slow = PlaybackEvent::Snapshot(PlaybackSnapshot {
        buffering: true,
        ..heard
    });
    h.actor.handle_playback_event(slow);
    assert!(h.actor.player.buffering && !h.actor.player.playing);
    assert_eq!(h.actor.state, before);
}

#[test]
fn a_short_pause_or_the_choice_turned_off_plays_on_in_place() {
    let mut h = Held::in_context(70.0);
    let paused = h.pause_for(5_000);
    h.actor.handle_toggle();
    assert_eq!(h.actor.player.position, paused);
    h.say_playing(paused + 0.3);
    h.deliver();
    let paused = h.pause_for(LONG);
    h.actor.context.set(false);
    h.actor.handle_toggle();
    assert_eq!(h.actor.player.position, paused);
}

#[test]
fn a_seek_while_paused_is_where_playback_goes_on() {
    let mut h = Held::in_context(70.0);
    h.pause_for(LONG);
    h.actor.handle_seek(40.0);
    h.say_stopped();
    h.actor.context.wait(LONG);
    // The start of its packet.
    let landed = h.actor.player.position;
    assert!((39.5..=40.0).contains(&landed), "{landed}");
    h.actor.handle_toggle();
    assert_eq!(h.actor.player.position, landed);
}

#[test]
fn a_pause_is_forgotten_with_its_entry() {
    let mut h = Held::in_context(70.0);
    h.pause_for(LONG);
    h.actor.handle_play("b", "q");
    assert_eq!(h.actor.player.position, 0.0);
    h.say_playing(0.0);
    h.deliver();
    // Back at its saved Position, as after a relaunch.
    h.actor.handle_play("a", "q");
    assert_eq!(h.actor.player.position, h.saved());
}

#[test]
fn a_replay_stays_in_the_chapter_and_after_the_intro() {
    let mut h = Held::in_context(70.0);
    let paused = h.pause_for(LONG);
    h.actor.player.chapter_list = [0.0, 65.0, 100.0]
        .map(|start| UiChapter {
            start,
            ..Default::default()
        })
        .into();
    h.actor.handle_toggle();
    assert_eq!(h.actor.player.position, 65.0);
    h.say_playing(paused + 0.3);
    h.deliver();
    h.pause_for(LONG);
    h.actor.player.chapter_list.clear();
    h.actor.state.playback_settings.skip_intro = 67.0;
    h.actor.handle_toggle();
    assert_eq!(h.actor.player.position, 67.0);
}

#[test]
fn a_replay_follows_a_stop_by_the_sleep_timer_but_not_the_end() {
    let mut h = Held::in_context(70.0);
    h.actor
        .playback
        .send(PlaybackCommand::SetSleep(Some(SleepMode::AfterSeconds(
            1.0,
        ))));
    h.say_stopped();
    let slept = h.actor.player.position;
    h.actor.context.wait(LONG);
    h.actor.handle_toggle();
    assert_eq!(h.actor.player.position, slept - 10.0);

    h.actor.handle_sleep("", -1.0);
    h.actor.handle_seek(119.5);
    h.say_end();
    h.deliver();
    h.actor.context.wait(LONG);
    let ended = h.actor.player.position;
    h.actor.handle_toggle();
    assert_eq!(h.actor.player.position, ended);
}

/// An engine that can only guess where it is in "a".
fn guessing(h: &Held, position: f64, remaining: bool) -> PlaybackEvent {
    let Some(PlaybackEvent::Snapshot(heard)) = h.said.back().cloned() else {
        panic!("a snapshot");
    };
    PlaybackEvent::Snapshot(PlaybackSnapshot {
        position,
        duration: 120.0,
        position_approximate: true,
        duration_approximate: true,
        remaining_approximate: remaining,
        ..heard
    })
}

#[test]
fn a_guessed_position_is_marked_everywhere_and_never_played() {
    let mut h = Held::new(Some(120));
    h.actor.handle_play("a", "q");
    h.say_playing(0.0);
    let guess = guessing(&h, 119.0, true);
    h.deliver();
    let shown = |h: &Held| {
        let p = &h.actor.player;
        (
            p.position_approximate,
            p.duration_approximate,
            p.remaining_approximate,
        )
    };
    let told = |h: &Held| {
        let value = h.actor.mcp_now_playing();
        assert_eq!(
            h.actor.cli_now_playing()["position_approximate"],
            value["position_approximate"]
        );
        value["position_approximate"].clone()
    };
    assert_eq!((shown(&h), told(&h)), ((false, false, false), json!(false)));

    h.actor.handle_playback_event(guess);
    assert_eq!((shown(&h), told(&h)), ((true, true, true), json!(true)));
    let played = |h: &Held| h.actor.session.as_ref().unwrap().is_finished();
    assert!(!played(&h) && h.history().is_empty());

    // A seek isn't sure to be exact before it lands.
    h.actor.player.position_approximate = false;
    h.actor.handle_seek(30.0);
    assert!(h.actor.player.position_approximate);
    h.say_playing(30.2);
    h.deliver();
    assert_eq!((shown(&h), told(&h)), ((false, false, false), json!(false)));

    // What is left was counted, so this is the end though the clock is a guess.
    h.say_playing(30.4);
    let counted = guessing(&h, 119.0, false);
    h.deliver();
    h.actor.handle_playback_event(counted);
    assert!(played(&h) && told(&h) == json!(true));

    h.actor.handle_play("b", "q");
    assert_eq!((shown(&h), told(&h)), ((false, false, false), json!(false)));
}
