//! Transition matrix for `domain::playback_session::PlaybackSession`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use podlist_core::domain::playback_session::{
    AudioEnd, PlaybackObservation, PlaybackSession, SessionReport, SessionReport::*, chapter_target,
};
use proptest::prelude::*;
use std::collections::VecDeque;

const SEEN: PlaybackObservation = PlaybackObservation {
    episode_id: "a",
    playlist_id: "q",
    position: 0.0,
    duration: None,
    approximate: false,
    playing: true,
    buffering: false,
    failed: false,
};

fn at(position: f64) -> PlaybackObservation<'static> {
    PlaybackObservation { position, ..SEEN }
}

fn opening(position: f64) -> PlaybackObservation<'static> {
    PlaybackObservation {
        playing: false,
        buffering: true,
        ..at(position)
    }
}

fn paused(position: f64) -> PlaybackObservation<'static> {
    PlaybackObservation {
        playing: false,
        ..at(position)
    }
}

fn requested(position: f64, duration: Option<f64>) -> PlaybackSession {
    let mut s = PlaybackSession::new("a", "q", position, 1.0, duration, None);
    assert_eq!(s.play(0), []);
    s
}

fn playing(position: f64, duration: Option<f64>) -> PlaybackSession {
    let mut s = requested(position, duration);
    assert_eq!(s.observe(0, &opening(position)), Some(vec![]));
    assert_eq!(s.observe(0, &at(position)), Some(vec![]));
    s
}

fn completed(end: AudioEnd) -> (Vec<SessionReport>, bool) {
    match end {
        AudioEnd::Completed { reports, advance } => (reports, advance),
        other => panic!("expected a completion, got {other:?}"),
    }
}

#[test]
fn events_of_another_track_or_an_earlier_load_change_nothing() {
    let mut s = requested(20.0, Some(1000.0));
    // The same Episode and Playlist, but from before this load.
    assert_eq!(s.observe(1, &at(990.0)), None);
    assert_eq!(s.audio_ended(1, "a", "q"), AudioEnd::Stale);
    s.observe(2, &opening(20.0)).unwrap();
    assert_eq!(s.audio_ended(2, "a", "q"), AudioEnd::Stale);
    s.observe(3, &at(20.0)).unwrap();

    let other = PlaybackObservation {
        episode_id: "b",
        ..at(990.0)
    };
    assert_eq!(s.observe(4, &other), None);
    assert_eq!(s.audio_ended(4, "b", "q"), AudioEnd::Stale);
    assert_eq!(s.audio_ended(4, "a", "other"), AudioEnd::Stale);
    assert_eq!(s.observe(4, &at(f64::NAN)), None);
    assert_eq!((s.position(), s.is_finished()), (20.0, false));
}

/// Reaching the threshold by a guess isn't reaching it.
#[test]
fn a_guess_at_what_is_left_does_not_make_it_played() {
    let guess = |position| PlaybackObservation {
        duration: Some(1000.0),
        approximate: true,
        ..at(position)
    };
    let mut s = playing(20.0, Some(1000.0));
    s.observe(1, &guess(20.2)).unwrap();
    s.seek(2, 995.0);
    s.observe(3, &guess(995.0)).unwrap();
    // The feed's own duration, from a refresh, is no better.
    s.set_details(Some(1000.0), Some(60.0));
    s.observe(4, &guess(1200.0)).unwrap();
    assert!(!s.is_finished());

    // Now the end was counted, a minute further on.
    let known = |position| PlaybackObservation {
        duration: Some(1300.0),
        ..at(position)
    };
    assert_eq!(s.observe(5, &known(1239.0)), Some(vec![]));
    assert_eq!(
        s.observe(6, &known(1240.0)).unwrap().last(),
        Some(&MarkPlayed)
    );

    let mut s = playing(20.0, None);
    s.observe(1, &guess(400.0)).unwrap();
    let (reports, advance) = completed(s.audio_ended(2, "a", "q"));
    assert!(reports.contains(&MarkPlayed) && advance, "It was heard");
}

#[test]
fn a_seek_ignores_positions_from_before_it() {
    let mut s = playing(100.0, Some(1000.0));
    assert_eq!(s.seek(1000, 500.0), [ReportPosition]);
    assert_eq!(s.observe(1100, &at(100.4)), None);
    assert_eq!(s.position(), 500.0);
    // A coarse landing still settles it.
    assert!(s.observe(1200, &at(488.0)).is_some());
    assert_eq!(s.position(), 488.0);
    assert!(s.observe(1400, &at(488.2)).is_some());
}

#[test]
fn repeated_seeks_wait_for_the_last_one() {
    let mut s = playing(100.0, Some(1000.0));
    s.seek(0, 130.0);
    s.seek(0, 160.0);
    assert_eq!(s.observe(10, &at(100.0)), None);
    assert_eq!(s.observe(20, &at(130.0)), None);
    assert!(s.observe(30, &at(160.0)).is_some());
    assert_eq!(s.position(), 160.0);
}

#[test]
fn a_seek_the_engine_refuses_or_forgets_gives_way_to_the_engine() {
    let mut s = playing(100.0, Some(1000.0));
    s.seek(0, 500.0);
    let refused = PlaybackObservation {
        failed: true,
        ..at(100.0)
    };
    assert!(s.observe(10, &refused).is_some());
    assert_eq!(s.position(), 100.0);

    s.seek(20, 500.0);
    let ignored = (0..100)
        .take_while(|i| s.observe(30 + i, &at(100.0)).is_none())
        .count();
    assert_eq!(ignored, 25);
    assert_eq!(s.position(), 100.0);
}

#[test]
fn an_end_from_before_a_seek_resumes_instead_of_completing() {
    let mut s = playing(990.0, None);
    s.seek(1000, 400.0);
    assert_eq!(s.observe(1001, &paused(1000.0)), None);
    assert_eq!(s.audio_ended(1002, "a", "q"), AudioEnd::ResumeAfterSeek);
    assert!(!s.is_finished());
    // The engine had stopped itself; that isn't the listener's pause.
    s.observe(1003, &paused(400.0)).unwrap();
    assert!(s.is_playing());
    s.observe(1004, &at(400.0)).unwrap();
    assert_eq!((s.position(), s.is_playing()), (400.0, true));

    // The real end still completes.
    s.observe(2000, &at(1000.0)).unwrap();
    let (reports, advance) = completed(s.audio_ended(2001, "a", "q"));
    assert_eq!(reports, [ReportPosition, MarkPlayed]);
    assert!(advance);
}

#[test]
fn an_end_completes_once_until_played_or_seeked_again() {
    let mut s = playing(960.0, Some(1000.0));
    // Played comes before the end, and only once.
    let reports = s.observe(12_000, &at(971.0)).unwrap();
    assert_eq!(reports, [ReportPosition, MarkPlayed]);
    s.observe(41_000, &paused(1000.0)).unwrap();
    let (reports, advance) = completed(s.audio_ended(41_000, "a", "q"));
    assert!(!reports.contains(&MarkPlayed));
    assert!(advance);
    assert_eq!(s.audio_ended(41_001, "a", "q"), AudioEnd::Stale);

    // Playing on from the end, as after Sleep, goes on to the next Entry.
    s.play(50_000);
    s.observe(50_001, &at(1000.0)).unwrap();
    assert_eq!(completed(s.audio_ended(50_002, "a", "q")), (vec![], true));

    // So does listening to the last part again. It never becomes Played twice.
    s.seek(60_000, 900.0);
    s.play(60_000);
    s.observe(60_001, &at(900.0)).unwrap();
    assert_eq!(s.observe(120_000, &at(1000.0)), Some(vec![]));
    let (reports, _) = completed(s.audio_ended(120_001, "a", "q"));
    assert!(!reports.contains(&MarkPlayed) && !reports.contains(&ReportPosition));
}

#[test]
fn an_end_that_crosses_a_pause_does_not_advance() {
    let mut s = playing(998.0, Some(5000.0));
    s.pause(1000);
    s.observe(1001, &paused(1000.0)).unwrap();
    let (reports, advance) = completed(s.audio_ended(1002, "a", "q"));
    assert!(reports.contains(&MarkPlayed));
    assert!(!advance);
}

#[test]
fn pause_and_resume_outlast_events_from_before_them() {
    let mut s = playing(100.0, Some(1000.0));
    s.observe(5000, &at(105.0)).unwrap();
    assert_eq!(s.pause(5000), [ReportPosition]);
    s.observe(5100, &at(105.2)).unwrap();
    assert!(!s.is_playing());
    s.observe(5200, &paused(105.2)).unwrap();
    s.play(9000);
    s.observe(9001, &paused(105.2)).unwrap();
    assert!(s.is_playing());
    s.observe(9002, &at(105.2)).unwrap();
    assert!(s.is_playing());
}

#[test]
fn a_sleep_timer_stop_flushes_the_position_and_listening() {
    let mut s = playing(100.0, Some(1000.0));
    s.observe(5000, &at(105.0)).unwrap();
    assert_eq!(s.observe(5000, &paused(105.0)), Some(vec![ReportPosition]));
    assert!(!s.is_playing());
    assert_eq!(s.take_listening(), 5.0);
    assert_eq!(s.take_listening(), 0.0);
}

#[test]
fn checkpoints_keep_the_fifteen_second_cadence() {
    let mut s = playing(100.0, Some(1000.0));
    let mut due = Vec::new();
    for second in 1..=45 {
        if !s
            .observe(second * 1000, &at(100.0 + second as f64))
            .unwrap()
            .is_empty()
        {
            due.push(second);
        }
    }
    assert_eq!(due, [15, 30, 45]);
}

#[test]
fn the_engines_duration_corrects_the_feeds() {
    // The feed is far too short: neither loading nor playing past it is Played.
    let mut s = requested(80.0, Some(100.0));
    assert_eq!(s.observe(0, &opening(80.0)), Some(vec![]));
    let ready = PlaybackObservation {
        duration: Some(3600.0),
        ..at(80.0)
    };
    assert_eq!(s.observe(0, &ready), Some(vec![]));
    s.observe(1000, &at(200.0)).unwrap();
    assert!(!s.is_finished());

    // Too long: the real tail counts.
    let mut s = playing(100.0, Some(3600.0));
    let tail = PlaybackObservation {
        duration: Some(1000.0),
        ..at(975.0)
    };
    assert_eq!(s.observe(1, &tail), Some(vec![ReportPosition, MarkPlayed]));
}

#[test]
fn an_unknown_duration_is_played_only_at_the_end() {
    for unknown in [None, Some(0.0), Some(f64::NAN), Some(-5.0)] {
        let mut s = playing(100.0, unknown);
        let seen = PlaybackObservation {
            duration: unknown,
            ..at(9000.0)
        };
        assert_eq!(s.observe(1, &seen), Some(vec![]));
        assert!(!s.is_finished());
        let (reports, _) = completed(s.audio_ended(2, "a", "q"));
        assert_eq!(reports, [ReportPosition, MarkPlayed]);
    }
}

#[test]
fn a_seek_while_opening_survives_the_load() {
    let mut s = requested(20.0, Some(100.0));
    // Past the feed's duration less the threshold, which isn't trusted yet.
    assert_eq!(s.seek(1, 90.0), [ReportPosition]);
    s.observe(2, &opening(20.0)).unwrap();
    assert_eq!(s.observe(3, &at(20.0)), None);
    assert_eq!((s.position(), s.is_finished()), (90.0, false));
    let landed = PlaybackObservation {
        duration: Some(3600.0),
        ..at(90.0)
    };
    assert_eq!(s.observe(4, &landed), Some(vec![]));
    assert!(!s.is_finished());
}

#[test]
fn a_failed_load_keeps_the_position_and_stops() {
    let mut s = requested(20.0, None);
    s.seek(1, 90.0);
    s.observe(2, &opening(20.0)).unwrap();
    let failed = PlaybackObservation {
        failed: true,
        ..paused(20.0)
    };
    assert_eq!(s.observe(3, &failed), Some(vec![]));
    assert!(s.load_failed() && !s.is_playing());
    assert_eq!(s.position(), 90.0);
    assert_eq!(s.audio_ended(4, "a", "q"), AudioEnd::Stale);
    // Opening it again recovers.
    s.observe(5, &opening(90.0)).unwrap();
    assert!(!s.load_failed());
}

#[test]
fn chapter_commands_never_go_the_wrong_way() {
    let starts = [30.0, 60.0, 120.0];
    let next = |p| chapter_target(&starts, p, true);
    let previous = |p| chapter_target(&starts, p, false);
    assert_eq!(next(5.0), Some(30.0));
    assert_eq!(next(59.6), Some(120.0));
    assert_eq!(next(500.0), None);
    assert_eq!(previous(5.0), None);
    assert_eq!(previous(61.0), Some(30.0));
    assert_eq!(previous(70.0), Some(60.0));
    assert_eq!(previous(31.0), Some(30.0));
    assert_eq!(chapter_target(&[], 5.0, true), None);
}

/// An engine that takes commands and is heard from late.
struct Engine {
    position: f64,
    playing: bool,
    commands: VecDeque<Cmd>,
    events: VecDeque<Evt>,
    seeks: usize,
}

#[derive(Clone, Copy)]
enum Cmd {
    Load,
    Seek(f64),
    Play,
    Pause,
}

/// Each event carries how many seeks the engine had taken.
enum Evt {
    Seen(PlaybackObservation<'static>),
    Ended(usize),
}

const LENGTH: f64 = 100.0;

impl Engine {
    fn step(&mut self) {
        let seen = |e: &Self| PlaybackObservation {
            playing: e.playing,
            duration: Some(LENGTH),
            ..at(e.position)
        };
        match self.commands.pop_front() {
            Some(Cmd::Load) => {
                self.events.push_back(Evt::Seen(opening(self.position)));
                self.playing = true;
            }
            Some(Cmd::Seek(to)) => {
                self.position = to;
                self.seeks += 1;
            }
            Some(Cmd::Play) => self.playing = true,
            Some(Cmd::Pause) => self.playing = false,
            None if self.playing && self.position >= LENGTH => {
                self.playing = false;
                self.events.push_back(Evt::Seen(seen(self)));
                self.events.push_back(Evt::Ended(self.seeks));
                return;
            }
            None if self.playing => self.position += 5.0,
            None => return,
        }
        self.events.push_back(Evt::Seen(seen(self)));
    }
}

proptest! {
    /// However commands and events interleave: Played at most once, no end from
    /// before a seek completes, no two completions without a play or seek
    /// between them, and both sides agree once everything has arrived.
    ///
    /// The engine is heard from within three events. Without a token on them, a
    /// landing can't be told from that of an identical seek given long before.
    #[test]
    fn any_interleaving_completes_once_and_converges(
        steps in prop::collection::vec((0u8..8, 0u8..9), 0..120)
    ) {
        let mut s = requested(0.0, Some(40.0));
        let mut engine = Engine {
            position: 0.0,
            playing: false,
            commands: [Cmd::Load].into(),
            events: VecDeque::new(),
            seeks: 0,
        };
        let (mut now, mut seeks, mut played, mut may_complete) = (0, 0, 0, true);
        for (step, tenth) in steps {
            now += 200;
            let mut reports = Vec::new();
            match step {
                0..=2 if engine.events.len() < 3 => engine.step(),
                0..=2 => {}
                3 | 4 => hear(&mut s, &mut engine, now, seeks, &mut may_complete, &mut reports)?,
                5 => {
                    let to = f64::from(tenth) * 10.0;
                    reports = s.seek(now, to);
                    engine.commands.push_back(Cmd::Seek(to));
                    seeks += 1;
                    may_complete = true;
                }
                6 => {
                    reports = s.play(now);
                    engine.commands.push_back(Cmd::Play);
                    may_complete = true;
                }
                _ => {
                    reports = s.pause(now);
                    engine.commands.push_back(Cmd::Pause);
                }
            }
            played += reports.iter().filter(|r| **r == MarkPlayed).count();
        }
        // Everything already said arrives, and the answers to it.
        s.pause(now);
        engine.commands.push_back(Cmd::Pause);
        while !engine.commands.is_empty() || !engine.events.is_empty() {
            now += 200;
            let mut reports = Vec::new();
            if engine.commands.is_empty() {
                hear(&mut s, &mut engine, now, seeks, &mut may_complete, &mut reports)?;
            } else {
                engine.step();
            }
            played += reports.iter().filter(|r| **r == MarkPlayed).count();
        }
        prop_assert!(played <= 1);
        prop_assert_eq!(s.position(), engine.position);
        prop_assert_eq!(s.is_playing(), engine.playing);
    }
}

fn hear(
    s: &mut PlaybackSession,
    engine: &mut Engine,
    now: i64,
    seeks: usize,
    may_complete: &mut bool,
    reports: &mut Vec<SessionReport>,
) -> Result<(), TestCaseError> {
    match engine.events.pop_front() {
        Some(Evt::Seen(seen)) => reports.extend(s.observe(now, &seen).unwrap_or_default()),
        Some(Evt::Ended(taken)) => match s.audio_ended(now, "a", "q") {
            AudioEnd::Completed { reports: r, .. } => {
                prop_assert_eq!(taken, seeks, "an end from before a seek completed");
                prop_assert!(*may_complete, "completed twice");
                *may_complete = false;
                reports.extend(r);
            }
            AudioEnd::ResumeAfterSeek => engine.commands.push_back(Cmd::Play),
            AudioEnd::Stale => {}
        },
        None => {}
    }
    Ok(())
}
