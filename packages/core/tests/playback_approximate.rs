//! What the engine says and does when it can only guess where a seek went, with audio
//! from a host on this machine.
#![cfg(feature = "playback")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod audio_fixtures;

use audio_fixtures::host::{Answer, Dir, Host, until};
use audio_fixtures::*;
use podlist_core::domain::types::ResolvedAudioSettings;
use podlist_core::playback::engine::PlaybackSnapshot;
use podlist_core::playback::{
    AudioInput, AudioTrack, PlaybackCommand, PlaybackEngine, PlaybackEvent,
};
use std::time::{Duration, Instant};

const CHUNK: u64 = 64 * 1024;
/// Of [`ADTS`].
const ONCE: f64 = 8.034;

struct Rig {
    engine: PlaybackEngine,
    events: async_channel::Receiver<PlaybackEvent>,
}

impl Rig {
    fn new() -> Self {
        let (engine, events) = PlaybackEngine::spawn_headless(true);
        Self { engine, events }
    }

    fn load(&self, id: &str, input: AudioInput, start: f64, hint: f64, outro: f64) -> u64 {
        self.engine.send(PlaybackCommand::Load(Box::new(AudioTrack {
            episode_id: id.into(),
            playlist_id: String::new(),
            title: String::new(),
            podcast: String::new(),
            artwork_url: String::new(),
            input,
            start_position: start,
            duration_hint: Some(hint),
            speed: 1.0,
            skip_outro: outro,
            audio_settings: ResolvedAudioSettings::default(),
            chapters: Vec::new(),
            autoplay: true,
        })))
    }

    fn next(&self) -> PlaybackEvent {
        let mut event = None;
        until("an event", || {
            event = self.events.try_recv().ok();
            event.is_some()
        });
        event.unwrap()
    }

    /// The first snapshot after `command` that is like this.
    fn until(&self, command: u64, wanted: impl Fn(&PlaybackSnapshot) -> bool) -> PlaybackSnapshot {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            assert!(Instant::now() < deadline);
            match self.next() {
                PlaybackEvent::Snapshot(now) => {
                    assert_eq!(now.error, "");
                    if now.command >= command && wanted(&now) {
                        return now;
                    }
                }
                PlaybackEvent::TrackEnded { command: at, .. } => {
                    assert!(at < command, "It ended");
                }
            }
        }
    }

    fn playing(&self, command: u64) -> PlaybackSnapshot {
        self.until(command, |s| s.playing && !s.buffering)
    }
}

fn guesses(s: &PlaybackSnapshot) -> (bool, bool, bool) {
    (
        s.position_approximate,
        s.duration_approximate,
        s.remaining_approximate,
    )
}

#[test]
fn the_engine_says_which_times_are_guesses() {
    let bytes = repeated(ADTS, 100);
    let host = Host::new(&bytes, Answer::Ranges, None);
    let rig = Rig::new();
    let now = rig.playing(rig.load("a", host.uncached(), 0.0, 800.0, 0.0));
    assert_eq!(guesses(&now), (false, true, true), "Counted from its start");

    let before = host.sent();
    let seek = rig.engine.send(PlaybackCommand::Seek(600.0));
    let now = rig.until(seek, |s| s.position > 600.5);
    assert_eq!(guesses(&now), (true, true, true));
    let sent = host.sent() - before;
    println!("{sent} of {} bytes for a seek to 600 s", host.size);
    assert!(sent <= 4 * CHUNK, "{sent}");

    let back = rig.engine.send(PlaybackCommand::Seek(1.0));
    let now = rig.until(back, |s| s.position > 1.2);
    assert_eq!(guesses(&now), (false, true, true), "Counted again");

    // Nothing is left of it in the next one, nor after a stop.
    let seek = rig.engine.send(PlaybackCommand::Seek(500.0));
    rig.until(seek, |s| s.position > 500.2 && s.position_approximate);
    let load = rig.load("b", memory(ADTS), 2.0, 8.0, 0.0);
    let now = rig.until(load, |_| true);
    assert_eq!(guesses(&now), (false, false, false), "Not open yet");
    assert_eq!(guesses(&rig.playing(load)), (false, false, false));
    let load = rig.load("a", host.uncached(), 300.0, 800.0, 0.0);
    assert_eq!(guesses(&rig.playing(load)), (true, true, true), "Resumed");
    let stop = rig.engine.send(PlaybackCommand::Stop);
    assert_eq!(guesses(&rig.until(stop, |_| true)), (false, false, false));
}

#[test]
fn many_seeks_in_a_row_stay_small_and_marked() {
    let bytes = repeated(ADTS, 200);
    let host = Host::new(&bytes, Answer::Ranges, None);
    let rig = Rig::new();
    rig.playing(rig.load("a", host.uncached(), 0.0, 1600.0, 0.0));
    let before = host.sent();
    let mut last = 0;
    for target in [1400.0, 300.0, 1200.0, 500.0, 900.0, 900.0, 700.0] {
        last = rig.engine.send(PlaybackCommand::Seek(target));
        let now = rig.until(last, |_| true);
        assert!((now.position - target).abs() < 1.0);
    }
    let now = rig.until(last, |s| s.playing && s.position > 700.3);
    assert!(now.position < 702.0 && now.position_approximate);
    let sent = host.sent() - before;
    println!("{sent} of {} bytes for 7 seeks", host.size);
    assert!(sent <= 7 * 4 * CHUNK, "{sent}");
}

/// Only audio that was heard to its end, or to a counted outro, ends an Episode.
#[test]
fn a_guess_does_not_end_the_audio() {
    let bytes = repeated(ADTS, 40);
    let length = 40.0 * ONCE;
    let ends = |start: f64, hint: f64, outro: f64| {
        let host = Host::new(&bytes, Answer::Ranges, None);
        let dir = Dir::new();
        let (input, _) = host.cached(&dir);
        let rig = Rig::new();
        let load = rig.load("a", input, start, hint, outro);
        // The end that the feed knows is past the one that the file seems to have.
        let command = if start == 0.0 {
            rig.engine.send(PlaybackCommand::Seek(hint))
        } else {
            load
        };
        let first = rig.playing(command);
        let began = Instant::now();
        let mut last = first.clone();
        loop {
            match rig.next() {
                PlaybackEvent::Snapshot(now) => last = now,
                PlaybackEvent::TrackEnded { .. } => return (first, last, began.elapsed()),
            }
        }
    };
    // Not taken for the end, though it was beyond it.
    let (first, last, _) = ends(0.0, length + 60.0, 24.0);
    assert!(first.position < length - 20.0, "{first:?}");
    assert!(first.position_approximate);
    // What is left was counted by then, so the outro is left out.
    assert!(!last.remaining_approximate, "{last:?}");
    let left = last.duration - last.position;
    assert!((23.0..25.0).contains(&left), "{left}");

    let (first, last, took) = ends(length - 3.0, length, 0.0);
    println!("From {} to {} in {took:?}", first.position, last.position);
    assert!((last.duration - last.position).abs() < 0.1, "{last:?}");
    assert!(took > Duration::from_secs(1));
}
