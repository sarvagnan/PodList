//! Numbered commands: loads of the same Episode and seeks to the same Position
//! are told apart, whatever order commands and events cross in.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use podlist_core::domain::playback_session::{
    AudioEnd, PlaybackObservation, PlaybackSession, SessionReport::MarkPlayed,
};
use podlist_core::domain::types::ResolvedAudioSettings;
use podlist_core::playback::{
    AudioInput, AudioTrack, PlaybackCommand, PlaybackEngine, PlaybackEvent,
};
use proptest::prelude::*;
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

const SEEN: PlaybackObservation = PlaybackObservation {
    episode_id: "a",
    playlist_id: "q",
    position: 0.0,
    duration: Some(1000.0),
    approximate: false,
    playing: true,
    buffering: false,
    failed: false,
};

fn at(position: f64) -> PlaybackObservation<'static> {
    PlaybackObservation { position, ..SEEN }
}

fn paused(position: f64) -> PlaybackObservation<'static> {
    PlaybackObservation {
        playing: false,
        ..at(position)
    }
}

fn opening(position: f64) -> PlaybackObservation<'static> {
    PlaybackObservation {
        buffering: true,
        ..paused(position)
    }
}

fn failed(position: f64) -> PlaybackObservation<'static> {
    PlaybackObservation {
        failed: true,
        ..paused(position)
    }
}

fn requested(load: u64, position: f64) -> PlaybackSession {
    let mut s = PlaybackSession::new("a", "q", position, 1.0, Some(1000.0), None);
    s.play(0);
    s.load_sent(load);
    s
}

fn playing(load: u64, position: f64) -> PlaybackSession {
    let mut s = requested(load, position);
    s.observe_after(0, load, &opening(position)).unwrap();
    s.observe_after(0, load, &at(position)).unwrap();
    s
}

#[test]
fn nothing_from_an_earlier_load_of_the_same_episode_counts() {
    // All that load 1 can say, before load 5 and between each of its events.
    let stale = |s: &mut PlaybackSession| {
        for seen in [opening(20.0), at(990.0), paused(1000.0), failed(990.0)] {
            assert_eq!(s.observe_after(60_000, 4, &seen), None);
        }
        assert_eq!(s.audio_ended_after(60_000, 4, "a", "q"), AudioEnd::Stale);
        assert_eq!((s.position(), s.is_finished()), (20.0, false));
        assert_eq!(s.take_listening(), 0.0);
    };
    let mut s = requested(5, 20.0);
    stale(&mut s);
    s.observe_after(0, 5, &opening(20.0)).unwrap();
    stale(&mut s);
    s.observe_after(0, 5, &at(20.0)).unwrap();
    stale(&mut s);
    assert!(s.is_playing());

    // An old success doesn't clear a new failure.
    let mut s = requested(5, 20.0);
    s.observe_after(0, 5, &opening(20.0)).unwrap();
    s.observe_after(0, 5, &failed(20.0)).unwrap();
    stale(&mut s);
    assert!(s.load_failed() && !s.is_playing());
}

#[test]
fn a_repeated_seek_waits_for_its_own_landing() {
    let mut s = playing(1, 100.0);
    s.seek(0, 500.0);
    s.seek_sent(2);
    s.observe_after(0, 2, &at(500.0)).unwrap();
    s.seek(0, 500.0);
    s.seek_sent(3);
    // Heard from the first seek: as close as can be, for as long as it likes.
    for _ in 0..100 {
        assert_eq!(s.observe_after(0, 2, &at(500.1)), None);
    }
    assert_eq!(s.observe_after(0, 2, &failed(500.1)), None);
    assert_eq!(s.position(), 500.0);
    // The engine took this one, wherever it landed.
    s.observe_after(0, 3, &at(100.5)).unwrap();
    assert_eq!(s.position(), 100.5);
}

#[test]
fn an_acknowledged_seek_still_rejects_older_callbacks() {
    let mut s = playing(1, 100.0);
    for command in [2, 3] {
        s.seek(0, 500.0);
        s.seek_sent(command);
        s.observe_after(0, command, &at(500.0)).unwrap();
    }
    // A native callback can arrive out of order, even after the new landing.
    for seen in [at(999.0), paused(999.0), failed(500.0), opening(500.0)] {
        assert_eq!(s.observe_after(10_000, 2, &seen), None);
    }
    assert_eq!(s.audio_ended_after(10_000, 2, "a", "q"), AudioEnd::Stale);
    assert_eq!(s.position(), 500.0);
    assert!(s.is_playing() && !s.is_finished());
    s.observe_after(1_000, 3, &at(501.0)).unwrap();
    assert_eq!(s.position(), 501.0);
}

#[test]
fn an_end_between_identical_seeks_resumes_and_the_next_one_completes() {
    let mut s = playing(1, 100.0);
    for (seek, resume) in [(2, 3), (4, 5)] {
        s.seek(0, 999.0);
        s.seek_sent(seek);
        let end = s.audio_ended_after(0, seek - 1, "a", "q");
        assert_eq!(end, AudioEnd::ResumeAfterSeek);
        s.playing_sent(resume);
        // The engine stopped by itself, before it was told to play on.
        s.observe_after(0, seek, &paused(999.0)).unwrap();
        assert!(s.is_playing());
        s.observe_after(0, resume, &at(999.0)).unwrap();
        assert!(s.is_playing());
    }
    let end = s.audio_ended_after(0, 5, "a", "q");
    assert!(matches!(end, AudioEnd::Completed { advance: true, .. }));
    assert_eq!(s.audio_ended_after(0, 5, "a", "q"), AudioEnd::Stale);
}

#[test]
fn an_end_while_a_seek_waited_for_the_load_resumes() {
    let mut s = requested(1, 995.0);
    s.seek(0, 400.0);
    s.seek_sent(2);
    s.observe_after(0, 1, &opening(995.0)).unwrap();
    assert_eq!(s.observe_after(0, 1, &at(995.0)), None);
    assert_eq!(s.observe_after(0, 1, &paused(1000.0)), None);
    let end = s.audio_ended_after(0, 1, "a", "q");
    assert_eq!(end, AudioEnd::ResumeAfterSeek);
}

#[test]
fn a_refused_seek_after_opening_is_not_a_failed_load() {
    let mut s = requested(1, 20.0);
    s.seek(0, 400.0);
    s.seek_sent(2);
    s.observe_after(0, 1, &opening(20.0)).unwrap();
    assert_eq!(s.observe_after(0, 1, &at(20.0)), None);
    s.observe_after(0, 2, &failed(20.0)).unwrap();
    assert!(!s.load_failed());
    assert_eq!(s.position(), 20.0);
}

#[test]
fn stopping_before_a_seek_is_believed_once_the_engine_took_the_play() {
    // A sleep timer or an error stopped it, unheard because of the seek.
    for stop in [paused(150.0), failed(150.0)] {
        let mut s = requested(1, 100.0);
        s.seek(0, 500.0);
        s.seek_sent(2);
        s.observe_after(0, 1, &opening(100.0)).unwrap();
        assert_eq!(s.observe_after(0, 1, &at(100.0)), None);
        assert_eq!(s.observe_after(0, 1, &stop), None);
        s.observe_after(0, 2, &paused(500.0)).unwrap();
        assert_eq!((s.position(), s.is_playing()), (500.0, false));
    }
}

#[test]
fn stale_repeats_record_no_listening() {
    let mut s = playing(1, 100.0);
    s.observe_after(5_000, 1, &at(105.0)).unwrap();
    s.seek(5_000, 100.0);
    s.seek_sent(2);
    assert_eq!(s.take_listening(), 5.0);
    for second in 6..60 {
        let seen = at(100.0 + second as f64);
        assert_eq!(s.observe_after(second * 1000, 1, &seen), None);
    }
    s.observe_after(60_000, 2, &at(100.0)).unwrap();
    s.observe_after(63_000, 2, &at(103.0)).unwrap();
    s.pause(63_000);
    assert_eq!(s.take_listening(), 3.0);
}

// The real worker, muted and on its virtual clock.

/// Silent 16-bit mono WAV.
fn wav(millis: u32) -> Vec<u8> {
    let rate = 8_000u32;
    let data = rate * millis / 1000 * 2;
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

fn load(bytes: Vec<u8>) -> PlaybackCommand {
    PlaybackCommand::Load(Box::new(AudioTrack {
        episode_id: "a".into(),
        playlist_id: "q".into(),
        title: String::new(),
        podcast: String::new(),
        artwork_url: String::new(),
        input: AudioInput::Memory {
            bytes,
            hint: Some("wav".into()),
        },
        start_position: 0.0,
        duration_hint: None,
        speed: 1.0,
        skip_outro: 0.0,
        audio_settings: ResolvedAudioSettings::default(),
        chapters: Vec::new(),
        autoplay: true,
    }))
}

fn number(event: &PlaybackEvent) -> u64 {
    match event {
        PlaybackEvent::Snapshot(s) => s.command,
        PlaybackEvent::TrackEnded { command, .. } => *command,
    }
}

/// Events up to and including the first that is `last`.
fn until(
    events: &async_channel::Receiver<PlaybackEvent>,
    last: impl Fn(&PlaybackEvent) -> bool,
) -> Vec<PlaybackEvent> {
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut heard = Vec::new();
    loop {
        match events.try_recv() {
            Ok(event) => {
                heard.push(event);
                if last(heard.last().unwrap()) {
                    return heard;
                }
            }
            Err(_) => std::thread::sleep(Duration::from_millis(2)),
        }
        assert!(Instant::now() < deadline, "{heard:?}");
    }
}

#[test]
fn every_event_names_the_last_command_the_worker_took() {
    let ended = |e: &PlaybackEvent| matches!(e, PlaybackEvent::TrackEnded { .. });
    let (engine, events) = PlaybackEngine::spawn_headless(true);
    assert_eq!(engine.send(load(wav(300))), 1);
    let first = until(&events, ended);
    assert!(first.iter().all(|e| number(e) == 1), "{first:?}");

    // The same load, then the same seek twice.
    assert_eq!(engine.send(load(wav(600))), 2);
    assert_eq!(engine.send(PlaybackCommand::Seek(0.4)), 3);
    assert_eq!(engine.send(PlaybackCommand::Seek(0.4)), 4);
    let second = until(&events, ended);
    assert!(second.is_sorted_by_key(number), "{second:?}");
    for command in 2..=4 {
        assert!(second.iter().any(|e| number(e) == command), "{command}");
    }
    for event in &second {
        if let PlaybackEvent::Snapshot(s) = event {
            assert!(s.command == 2 || s.position >= 0.2, "{s:?}");
            assert!(!s.buffering || s.command == 2, "{s:?}");
        }
    }
    assert_eq!(number(second.last().unwrap()), 4);

    // A failed load, and then nothing of it in the next.
    assert_eq!(engine.send(load(b"not audio".to_vec())), 5);
    assert_eq!(engine.send(load(wav(300))), 6);
    let third = until(&events, ended);
    let errors: Vec<u64> = third
        .iter()
        .filter(|e| matches!(e, PlaybackEvent::Snapshot(s) if !s.error.is_empty()))
        .map(number)
        .collect();
    assert_eq!(errors, [5]);
    assert_eq!(engine.send(PlaybackCommand::Stop), 7);
    let stopped = until(
        &events,
        |e| matches!(e, PlaybackEvent::Snapshot(s) if s.episode_id.is_empty()),
    );
    assert_eq!(number(stopped.last().unwrap()), 7);
    engine.send(PlaybackCommand::Shutdown);
}

#[test]
fn handles_on_several_threads_share_one_numbering() {
    let (engine, events) = PlaybackEngine::spawn_headless(true);
    let threads: Vec<_> = (0..4)
        .map(|thread| {
            let engine = engine.clone();
            std::thread::spawn(move || {
                (0..50)
                    .map(|i| {
                        let speed = 0.5 + f64::from(thread * 50 + i) / 100.0;
                        (engine.send(PlaybackCommand::SetSpeed(speed)), speed)
                    })
                    .collect::<Vec<_>>()
            })
        })
        .collect();
    let sent: HashMap<u64, f64> = threads
        .into_iter()
        .flat_map(|t| t.join().unwrap())
        .collect();
    assert_eq!(sent.len(), 200);
    let heard = until(&events, |e| number(e) == 200);
    assert_eq!(heard.len(), 200);
    assert!(heard.is_sorted_by_key(number));
    for event in heard {
        let PlaybackEvent::Snapshot(s) = event else {
            panic!("{event:?}");
        };
        assert_eq!(sent[&s.command], s.speed);
    }
    engine.send(PlaybackCommand::Shutdown);
}

// Every interleaving, with any number of events still to be heard.

const LENGTH: f64 = 100.0;

#[derive(Clone, Copy)]
enum Cmd {
    Load { position: f64, fails: bool },
    Seek(f64),
    Play,
    Pause,
}

enum Evt {
    Seen(PlaybackObservation<'static>),
    Ended,
}

/// Behaves as the worker does. Always the same Episode and Playlist.
#[derive(Default)]
struct Engine {
    taken: u64,
    open: bool,
    position: f64,
    playing: bool,
    failed: bool,
    commands: VecDeque<(u64, Cmd)>,
    events: VecDeque<(u64, Evt)>,
}

impl Engine {
    fn say(&mut self) {
        let seen = PlaybackObservation {
            playing: self.playing,
            failed: self.failed,
            duration: Some(LENGTH),
            ..at(self.position)
        };
        self.events.push_back((self.taken, Evt::Seen(seen)));
    }

    fn stop(&mut self, failed: bool) {
        if self.playing {
            self.playing = false;
            self.failed = failed;
            self.say();
        }
    }

    fn step(&mut self) {
        if let Some((number, command)) = self.commands.pop_front() {
            self.taken = number;
            match command {
                Cmd::Load { position, fails } => {
                    self.events
                        .push_back((number, Evt::Seen(opening(position))));
                    self.position = position;
                    self.open = !fails;
                    self.failed = fails;
                    self.playing = !fails;
                }
                Cmd::Pause => self.playing = false,
                Cmd::Seek(_) | Cmd::Play if !self.open => return,
                Cmd::Seek(to) => {
                    self.position = to;
                    self.failed = false;
                }
                Cmd::Play => {
                    self.playing = true;
                    self.failed = false;
                }
            }
            self.say();
        } else if self.playing && self.position >= LENGTH {
            self.stop(false);
            self.events.push_back((self.taken, Evt::Ended));
        } else if self.playing {
            self.position += 5.0;
            self.say();
        }
    }
}

/// Uses a session as the actor does, and knows what may count.
struct Listener {
    session: PlaybackSession,
    engine: Engine,
    now: i64,
    sent: u64,
    load: u64,
    seek: u64,
    played: usize,
    may_complete: bool,
}

impl Listener {
    fn new() -> Self {
        let mut listener = Self {
            session: requested(0, 0.0),
            engine: Engine::default(),
            now: 0,
            sent: 0,
            load: 0,
            seek: 0,
            played: 0,
            may_complete: true,
        };
        listener.load(0.0, false);
        listener
    }

    fn send(&mut self, command: Cmd) -> u64 {
        self.sent += 1;
        self.engine.commands.push_back((self.sent, command));
        self.sent
    }

    fn load(&mut self, position: f64, fails: bool) {
        self.session = PlaybackSession::new("a", "q", position, 1.0, Some(40.0), None);
        self.session.play(self.now);
        self.load = self.send(Cmd::Load { position, fails });
        self.session.load_sent(self.load);
        (self.seek, self.played, self.may_complete) = (0, 0, true);
    }

    fn seek(&mut self, to: f64) {
        let reports = self.session.seek(self.now, to);
        self.played += reports.iter().filter(|r| **r == MarkPlayed).count();
        self.seek = self.send(Cmd::Seek(to));
        self.session.seek_sent(self.seek);
        self.may_complete = true;
    }

    fn toggle(&mut self) {
        if self.session.load_failed() {
            self.load(self.session.position(), false);
        } else if self.session.is_playing() {
            self.session.pause(self.now);
            let command = self.send(Cmd::Pause);
            self.session.playing_sent(command);
        } else {
            self.session.play(self.now);
            let command = self.send(Cmd::Play);
            self.session.playing_sent(command);
            self.may_complete = true;
        }
    }

    fn hear(&mut self) -> Result<(), TestCaseError> {
        let Some((number, event)) = self.engine.events.pop_front() else {
            return Ok(());
        };
        let state = |s: &PlaybackSession| (s.position(), s.is_playing(), s.is_finished());
        let before = state(&self.session);
        let reports = match event {
            Evt::Seen(seen) => {
                let reports = self.session.observe_after(self.now, number, &seen);
                if reports.is_none() {
                    prop_assert_eq!(before, state(&self.session));
                } else if !seen.buffering && !self.session.load_failed() {
                    prop_assert!(number >= self.load.max(self.seek), "stale event counted");
                }
                prop_assert!(reports.is_some() || number < self.load.max(self.seek));
                reports.unwrap_or_default()
            }
            Evt::Ended => match self.session.audio_ended_after(self.now, number, "a", "q") {
                AudioEnd::Completed { reports, .. } => {
                    prop_assert!(number >= self.load.max(self.seek), "stale end completed");
                    prop_assert!(self.may_complete, "completed twice");
                    self.may_complete = false;
                    reports
                }
                AudioEnd::ResumeAfterSeek => {
                    prop_assert!(self.load <= number && number < self.seek);
                    let command = self.send(Cmd::Play);
                    self.session.playing_sent(command);
                    Vec::new()
                }
                AudioEnd::Stale => Vec::new(),
            },
        };
        self.played += reports.iter().filter(|r| **r == MarkPlayed).count();
        prop_assert!(self.played <= 1, "Played twice");
        Ok(())
    }

    fn agrees(&self) -> Result<(), TestCaseError> {
        let (s, e) = (&self.session, &self.engine);
        prop_assert_eq!(s.load_failed(), !e.open);
        prop_assert_eq!(s.is_playing(), e.playing);
        // After a failed load the session keeps where the listener wants to start.
        prop_assert!(!e.open || s.position() == e.position);
        Ok(())
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2_000))]

    #[test]
    fn repeated_loads_seeks_ends_and_failures_never_cross(
        steps in prop::collection::vec((0u8..16, 0u8..11), 0..150)
    ) {
        let mut l = Listener::new();
        for (step, tenth) in steps {
            l.now += 200;
            match step {
                0..=6 => l.engine.step(),
                7..=9 => l.hear()?,
                // Few targets, so many repeat.
                10 | 11 => l.seek(f64::from(tenth / 4) * 50.0),
                12 => l.toggle(),
                13 => l.load(f64::from(tenth / 4) * 50.0, tenth % 4 == 3),
                // A sleep timer or a decoding error.
                14 => l.engine.stop(false),
                _ => l.engine.stop(true),
            }
        }
        // Both sides agree once everything sent and said has arrived.
        while !l.engine.commands.is_empty() || !l.engine.events.is_empty() {
            l.now += 200;
            if l.engine.commands.is_empty() { l.hear()?; } else { l.engine.step(); }
        }
        l.agrees()?;
        // And after playing to the end.
        while l.engine.playing || !l.engine.events.is_empty() || !l.engine.commands.is_empty() {
            l.now += 200;
            l.engine.step();
            l.hear()?;
        }
        l.agrees()?;
    }
}
