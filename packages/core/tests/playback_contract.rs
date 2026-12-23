//! `fixtures/playback-contract.json`, which every client runs, and the promises
//! that must hold for any order of events.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use podlist_core::domain::playback_contract::{
    FailureReason, LoadRequest, PlaybackContract, PlaybackEffect, PlaybackInput, PrefetchInput,
    SleepRequest, TransportEvent, TransportTime,
};
use podlist_core::domain::stream_policy::{PrefetchDecision, StreamFailure};
use proptest::prelude::*;
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::VecDeque;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Fixture {
    contract_version: u32,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    name: String,
    steps: Vec<Step>,
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Step {
    Apply {
        at: i64,
        input: PlaybackInput,
        effects: Vec<PlaybackEffect>,
        /// Only the fields that matter here. Null when nothing is loaded.
        #[serde(default, deserialize_with = "present")]
        status: Option<Option<Map<String, Value>>>,
    },
    Prefetch {
        at: i64,
        prefetch: PrefetchInput,
        decision: String,
    },
}

/// Tells a null apart from a missing field.
fn present<'de, D: serde::Deserializer<'de>>(
    from: D,
) -> Result<Option<Option<Map<String, Value>>>, D::Error> {
    Option::deserialize(from).map(Some)
}

/// JSON has one kind of number: 500 is 500.0.
fn plain(value: &Value) -> Value {
    match value {
        Value::Number(n) => n.as_f64().unwrap().into(),
        Value::Object(o) => o.iter().map(|(k, v)| (k.clone(), plain(v))).collect(),
        Value::Array(a) => a.iter().map(plain).collect(),
        other => other.clone(),
    }
}

#[test]
fn shared_fixture() {
    let fixture: Fixture =
        serde_json::from_str(include_str!("fixtures/playback-contract.json")).unwrap();
    assert_eq!(fixture.contract_version, 1);
    for case in fixture.cases {
        let mut contract = PlaybackContract::new();
        for (index, step) in case.steps.into_iter().enumerate() {
            let context = format!("{} [{index}]", case.name);
            match step {
                Step::Apply {
                    at,
                    input,
                    effects,
                    status: expected,
                } => {
                    assert_eq!(contract.apply(at, input), effects, "{context}");
                    let status = serde_json::to_value(contract.status()).unwrap();
                    match expected {
                        None => {}
                        Some(None) => assert_eq!(status, Value::Null, "{context}"),
                        Some(Some(fields)) => {
                            for (name, value) in fields {
                                let actual = status.get(&name).map(plain);
                                assert_eq!(actual, Some(plain(&value)), "{context} {name}");
                            }
                        }
                    }
                }
                Step::Prefetch {
                    at,
                    prefetch,
                    decision,
                } => {
                    let expected = match decision.as_str() {
                        "fetch" => PrefetchDecision::Fetch,
                        "wait" => PrefetchDecision::Wait,
                        "cancel" => PrefetchDecision::Cancel,
                        other => panic!("{context}: {other}"),
                    };
                    assert_eq!(contract.prefetch(at, prefetch), expected, "{context}");
                }
            }
        }
    }
}

/// JSON can't carry these, but native bindings can.
#[test]
fn numbers_that_are_not_numbers_change_nothing() {
    let mut contract = PlaybackContract::new();
    contract.apply(0, load(100.0));
    contract.apply(0, state(1, 100.0, true));
    let before = contract.status();
    for bad in [f64::NAN, f64::INFINITY] {
        for input in [
            PlaybackInput::Seek { position: bad },
            PlaybackInput::AdoptPosition { position: bad },
            PlaybackInput::SetSpeed { speed: bad },
            state(1, bad, true),
        ] {
            assert_eq!(contract.apply(1, input), []);
            assert_eq!(contract.status(), before);
        }
    }
    // A failed AVPlayerItem has no time to give. That it failed still counts.
    let failed = TransportEvent::Failed {
        reason: FailureReason::Media,
        position: Some(TransportTime::Source { seconds: f64::NAN }),
    };
    contract.apply(2, said(1, failed));
    let status = contract.status().unwrap();
    assert_eq!(status.failure, Some(FailureReason::Media));
    assert_eq!(status.position, 100.0);
}

fn load(position: f64) -> PlaybackInput {
    PlaybackInput::Load(LoadRequest {
        episode_id: "a".into(),
        playlist_id: "q".into(),
        position,
        speed: 1.0,
        duration: Some(LENGTH),
        played_threshold: None,
        play: true,
    })
}

fn said(command: u64, event: TransportEvent) -> PlaybackInput {
    PlaybackInput::Transport { command, event }
}

fn state(command: u64, seconds: f64, playing: bool) -> PlaybackInput {
    let event = TransportEvent::State {
        position: TransportTime::Source { seconds },
        duration: Some(LENGTH),
        playing,
    };
    said(command, event)
}

const LENGTH: f64 = 100.0;

/// A transport that takes commands late, and whose events arrive in any order.
#[derive(Default)]
struct Transport {
    taken: u64,
    open: bool,
    position: f64,
    playing: bool,
    commands: VecDeque<PlaybackEffect>,
    events: Vec<(u64, TransportEvent)>,
}

impl Transport {
    fn say(&mut self, event: TransportEvent) {
        self.events.push((self.taken, event));
    }

    fn say_state(&mut self) {
        self.say(TransportEvent::State {
            position: TransportTime::Source {
                seconds: self.position,
            },
            duration: Some(LENGTH),
            playing: self.playing,
        });
    }

    fn step(&mut self) {
        match self.commands.pop_front() {
            Some(PlaybackEffect::Load {
                command,
                position,
                play,
                ..
            }) => {
                (self.taken, self.position, self.playing) = (command, position, play);
                self.open = true;
                self.say(TransportEvent::Buffering);
            }
            Some(PlaybackEffect::Seek { command, position }) => {
                (self.taken, self.position) = (command, position);
            }
            Some(PlaybackEffect::Play { command }) => {
                (self.taken, self.playing) = (command, self.open);
            }
            Some(PlaybackEffect::Pause { command }) => {
                (self.taken, self.playing) = (command, false);
            }
            Some(PlaybackEffect::Stop { command }) => {
                (self.taken, self.playing, self.open) = (command, false, false);
            }
            Some(other) => panic!("not a command: {other:?}"),
            None if self.playing && self.position >= LENGTH => {
                self.playing = false;
                self.say_state();
                self.say(TransportEvent::Ended);
                return;
            }
            None if self.playing => self.position += 5.0,
            None => return,
        }
        if self.open {
            self.say_state();
        }
    }

    fn fail(&mut self) {
        if self.open {
            (self.open, self.playing) = (false, false);
            self.say(TransportEvent::Failed {
                reason: FailureReason::Network,
                position: None,
            });
        }
    }
}

struct Run {
    contract: PlaybackContract,
    transport: Transport,
    now: i64,
    /// The newest load or seek: nothing from before it may move the Position.
    placed: u64,
    played: usize,
    may_advance: bool,
}

impl Run {
    fn apply(&mut self, input: PlaybackInput) -> Result<(), TestCaseError> {
        self.now += 200;
        let finished = |run: &Self| run.contract.status().is_some_and(|s| s.finished);
        let (was_finished, quiet) = (
            finished(self),
            matches!(
                input,
                PlaybackInput::Flush
                    | PlaybackInput::SetDetails { .. }
                    | PlaybackInput::MarkedUnplayed
            ),
        );
        let adopts = matches!(input, PlaybackInput::AdoptPosition { .. });
        match input {
            PlaybackInput::Load(_) => (self.played, self.may_advance) = (0, true),
            PlaybackInput::Seek { .. } | PlaybackInput::Play => self.may_advance = true,
            _ => {}
        }
        let effects = self.contract.apply(self.now, input);
        if was_finished && quiet && !finished(self) {
            self.played = 0;
        }
        for effect in effects {
            let reports = matches!(
                effect,
                PlaybackEffect::ReportPosition { .. } | PlaybackEffect::RecordListening { .. }
            );
            prop_assert!(!quiet || reports, "{effect:?}");
            let position = matches!(effect, PlaybackEffect::ReportPosition { .. });
            prop_assert!(!(adopts && position), "reported another Device's Position");
            match effect {
                PlaybackEffect::Load { command, .. } | PlaybackEffect::Seek { command, .. } => {
                    self.placed = command;
                    self.transport.commands.push_back(effect);
                }
                PlaybackEffect::Play { .. }
                | PlaybackEffect::Pause { .. }
                | PlaybackEffect::Stop { .. } => self.transport.commands.push_back(effect),
                PlaybackEffect::MarkPlayed { .. } => self.played += 1,
                PlaybackEffect::Advance { .. } => {
                    prop_assert!(self.may_advance, "advanced twice");
                    self.may_advance = false;
                }
                PlaybackEffect::ReportPosition { position, .. } => {
                    prop_assert!((0.0..=LENGTH).contains(&position));
                }
                _ => {}
            }
        }
        prop_assert!(self.played <= 1, "Played twice");
        Ok(())
    }

    fn hear(&mut self, pick: usize) -> Result<(), TestCaseError> {
        if self.transport.events.is_empty() {
            return Ok(());
        }
        let index = pick % self.transport.events.len();
        let (command, event) = self.transport.events.remove(index);
        let before = self.contract.status();
        let old = command < self.placed;
        self.apply(said(command, event))?;
        if old && let (Some(before), Some(after)) = (before, self.contract.status()) {
            prop_assert_eq!(before.position, after.position, "an old event moved it");
            prop_assert!(before.ended || !after.ended, "an old end counted");
        }
        Ok(())
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2_000))]

    /// However late and in whatever order events arrive.
    #[test]
    fn any_order_plays_reports_and_advances_once(
        steps in prop::collection::vec((0u8..24, 0usize..12), 0..150)
    ) {
        let mut run = Run {
            contract: PlaybackContract::new(),
            transport: Transport::default(),
            now: 0,
            placed: 0,
            played: 0,
            may_advance: true,
        };
        run.apply(load(0.0))?;
        for (step, n) in steps {
            match step {
                0..=7 => run.transport.step(),
                8..=11 => run.hear(n)?,
                12 | 13 => run.apply(PlaybackInput::Seek { position: (n / 4) as f64 * 50.0 })?,
                14 => run.apply(PlaybackInput::Play)?,
                15 => run.apply(PlaybackInput::Pause)?,
                16 => run.apply(load((n / 4) as f64 * 45.0))?,
                17 => run.transport.fail(),
                18 => {
                    let sleep = match n % 3 {
                        0 => None,
                        1 => Some(SleepRequest::EpisodeEnd),
                        _ => Some(SleepRequest::After { seconds: n as f64 }),
                    };
                    run.apply(PlaybackInput::SetSleep { sleep })?;
                }
                19 => run.apply(PlaybackInput::Tick)?,
                20 => run.apply(PlaybackInput::Flush)?,
                21 => run.apply(details(Some((n * 5) as f64)))?,
                22 => run.apply(PlaybackInput::AdoptPosition { position: (n / 4) as f64 * 45.0 })?,
                _ => run.apply(PlaybackInput::MarkedUnplayed)?,
            }
        }
        // Once everything is heard, both sides agree.
        while !run.transport.commands.is_empty() || !run.transport.events.is_empty() {
            if run.transport.commands.is_empty() { run.hear(0)?; } else { run.transport.step(); }
        }
        run.apply(PlaybackInput::Seek { position: 0.0 })?;
        run.apply(PlaybackInput::Play)?;
        run.apply(PlaybackInput::SetSleep { sleep: None })?;
        while !run.transport.commands.is_empty() {
            run.transport.step();
        }
        while !run.transport.events.is_empty() {
            run.hear(0)?;
        }
        let status = run.contract.status().unwrap();
        prop_assert_eq!(status.failure, None);
        prop_assert_eq!(status.position, run.transport.position);
        prop_assert_eq!((status.playing, run.transport.playing), (true, true));
        while !run.contract.status().unwrap().ended {
            run.transport.step();
            run.hear(0)?;
        }
        prop_assert_eq!((run.played, run.may_advance), (1, false));
    }
}

fn details(played_threshold: Option<f64>) -> PlaybackInput {
    PlaybackInput::SetDetails {
        duration: Some(LENGTH),
        played_threshold,
    }
}

/// Commands and Played, then the seconds listened.
fn outcome(inputs: &[(i64, PlaybackInput)]) -> (Vec<PlaybackEffect>, f64) {
    let mut contract = PlaybackContract::new();
    let (mut decided, mut listened) = (Vec::new(), 0.0);
    for (at, input) in inputs {
        for effect in contract.apply(*at, input.clone()) {
            match effect {
                PlaybackEffect::ReportPosition {
                    listened_seconds, ..
                }
                | PlaybackEffect::RecordListening {
                    listened_seconds, ..
                } => listened += listened_seconds,
                other => decided.push(other),
            }
        }
    }
    (decided, listened)
}

proptest! {
    /// Hiding a page or a change to a Subscription can come at any moment, also
    /// between two samples. A repeated speed or load would lose the time since the last.
    #[test]
    fn flushing_and_repeated_details_change_no_decision_and_no_listening(
        steps in prop::collection::vec((0u8..12, 1i64..4_000, 0u8..4), 1..80)
    ) {
        let mut inputs = vec![(0, load(0.0)), (0, state(1, 0.0, true))];
        let (mut at, mut position, mut speed, mut playing, mut command) = (0, 0.0, 1.0, true, 1);
        let mut noisy = inputs.clone();
        for (step, millis, extra) in steps {
            for n in 1..=i64::from(extra) {
                let input = if n % 2 == 0 { details(None) } else { PlaybackInput::Flush };
                noisy.push((at + millis * n / 4, input));
            }
            at += millis;
            if playing {
                position = (position + millis as f64 / 1000.0 * speed).min(LENGTH);
            }
            let input = match step {
                0 => { (command, playing) = (command + 1, !playing);
                    if playing { PlaybackInput::Play } else { PlaybackInput::Pause } }
                1 => { (command, position) = (command + 1, 10.0); PlaybackInput::Seek { position } }
                2 => { (command, speed) = (command + 1, 3.0 - speed); PlaybackInput::SetSpeed { speed } }
                _ => state(command, position, playing),
            };
            inputs.push((at, input.clone()));
            noisy.push((at, input));
        }
        inputs.push((at, PlaybackInput::Stop));
        noisy.push((at, PlaybackInput::Stop));
        let ((quiet, expected), (decided, listened)) = (outcome(&inputs), outcome(&noisy));
        prop_assert_eq!(quiet, decided);
        prop_assert!((expected - listened).abs() < 1e-6, "{} {}", expected, listened);
    }
}

#[test]
fn every_stream_failure_has_a_json_name() {
    for (json, failure) in [
        (r#""connection""#, StreamFailure::Connection),
        (r#""truncated""#, StreamFailure::Truncated),
        (r#"{"status":503}"#, StreamFailure::Status(503)),
    ] {
        let event = format!(r#"{{"_tag":"Interrupted","failure":{json},"retryAfterMillis":null}}"#);
        let parsed: TransportEvent = serde_json::from_str(&event).unwrap();
        let expected = TransportEvent::Interrupted {
            failure,
            retry_after_millis: None,
        };
        assert_eq!(parsed, expected);
        assert_eq!(serde_json::to_string(&expected).unwrap(), event);
    }
}
