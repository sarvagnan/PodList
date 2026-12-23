//! The contract between shared playback decisions and a platform's transport.
//!
//! A transport is whatever makes the sound: Media3, AVPlayer, an `<audio>`
//! element. It keeps its networking, decoding, audio session and media controls.
//! [`PlaybackContract`] holds one Entry at a time and is told two kinds of thing:
//! what the listener asked for and what the transport says. It answers with
//! effects to carry out in order. It reads no clock and does no I/O.
//!
//! What a transport owes:
//! - Every command it is given has a number. Each event names the newest command
//!   the transport had *taken* when the event happened, not when it is delivered.
//!   Events from older commands can arrive late. Deliver events with the same
//!   command number in source order. A `Load`'s number identifies that load.
//! - Positions are source time: seconds into the Episode as published. A clock
//!   that counts seconds of sound instead sends [`TransportTime::Output`].
//! - `Failed` is final for its load. The next play loads again where it was.
//! - It stops by itself at the end, wherever it puts that (Skip outro included).
//!
//! What an adapter owes: finish storing the reports of one answer before acting
//! on its `Advance`, because Played moves the Cursor that says what is next.
//! Effects are given once and never repeated.

use super::playback_session::{
    AudioEnd, AudioEndAction, PlaybackObservation, PlaybackSession, SessionReport, at_audio_end,
};
use super::stream_policy::{
    PrefetchDecision, PrefetchFacts, Recovery, SleepStop, StreamFailure, prefetch_decision,
};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// A moment in the Episode, by whichever clock the transport has.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all_fields = "camelCase")]
pub enum TransportTime {
    Source {
        seconds: f64,
    },
    /// Seconds of sound played. From `anchor` on, the source moves `rate` seconds
    /// for each of these. A seek, a new speed or a trimmed pause is a new anchor.
    Output {
        seconds: f64,
        anchor: ClockAnchor,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClockAnchor {
    pub output: f64,
    pub source: f64,
    pub rate: f64,
}

impl TransportTime {
    /// Source time, or None when the clock says nothing usable.
    pub fn source(self) -> Option<f64> {
        let seconds = match self {
            Self::Source { seconds } => seconds,
            // Sound from before the anchor hasn't reached it yet.
            Self::Output { seconds, anchor } if anchor.rate >= 0.0 => {
                anchor.source + (seconds - anchor.output).max(0.0) * anchor.rate
            }
            Self::Output { .. } => return None,
        };
        seconds.is_finite().then_some(seconds.max(0.0))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadRequest {
    pub episode_id: String,
    pub playlist_id: String,
    pub position: f64,
    pub speed: f64,
    /// The feed's duration, until the transport knows better.
    pub duration: Option<f64>,
    pub played_threshold: Option<f64>,
    pub play: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all_fields = "camelCase")]
pub enum SleepRequest {
    /// Real time, not time in the Episode. It goes on into the next Episode.
    After {
        seconds: f64,
    },
    /// The end of the Chapter playing now, and after a seek of the one landed in.
    /// The last Chapter ends with the Episode.
    ChapterEnd {
        starts: Vec<f64>,
    },
    EpisodeEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FailureReason {
    Network,
    /// The audio can't be read or decoded.
    Media,
    /// The output device or audio session.
    Output,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "StreamFailure", rename_all = "camelCase")]
enum StreamFailureJson {
    Connection,
    Truncated,
    Status(u16),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all_fields = "camelCase")]
pub enum TransportEvent {
    /// Opening the audio, or waiting for more of it. Lasts until the next `State`.
    Buffering,
    /// Audio is open: sent when that happens, when `playing` changes, after a
    /// seek lands, and regularly while playing.
    State {
        position: TransportTime,
        duration: Option<f64>,
        playing: bool,
    },
    /// A request for audio failed. Answered with `Retry`, or as `Failed`. A
    /// transport that retries by itself doesn't send this.
    Interrupted {
        #[serde(with = "StreamFailureJson")]
        failure: StreamFailure,
        retry_after_millis: Option<u64>,
    },
    /// Bytes arrive again after `Interrupted`.
    Recovered,
    Failed {
        reason: FailureReason,
        position: Option<TransportTime>,
    },
    Ended,
}

/// `at` is given with each input, in milliseconds since the epoch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all_fields = "camelCase")]
pub enum PlaybackInput {
    /// Replaces the loaded Entry. Nothing it says afterwards counts.
    Load(LoadRequest),
    Play,
    Pause,
    Seek {
        position: f64,
    },
    SetSpeed {
        speed: f64,
    },
    SetSleep {
        sleep: Option<SleepRequest>,
    },
    /// Report what hasn't been, for example before the app may go away. Nothing
    /// else changes, and the transport isn't told.
    Flush,
    /// The feed's duration and the Played threshold, when they arrive late or
    /// change. The next `State` decides whether that makes the Entry Played.
    SetDetails {
        duration: Option<f64>,
        played_threshold: Option<f64>,
    },
    /// Another Device listened to this Entry since. Goes there without reporting
    /// that Position. Ignored while playing, which wins, and once Played.
    AdoptPosition {
        position: f64,
    },
    /// Played was taken back: report it again at the next finish. Ignored at the
    /// end and within the threshold, where that would undo it at once.
    MarkedUnplayed,
    /// The time in [`SleepStatus::Until`] has come. Only needed for precision
    /// while no events arrive.
    Tick,
    /// Unloads the Entry and forgets the Sleep timer.
    Stop,
    Transport {
        command: u64,
        event: TransportEvent,
    },
}

/// Commands for the transport carry a number. The others are for the adapter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all_fields = "camelCase")]
pub enum PlaybackEffect {
    Load {
        command: u64,
        episode_id: String,
        playlist_id: String,
        position: f64,
        speed: f64,
        play: bool,
    },
    Play {
        command: u64,
    },
    Pause {
        command: u64,
    },
    Seek {
        command: u64,
        position: f64,
    },
    SetSpeed {
        command: u64,
        speed: f64,
    },
    Stop {
        command: u64,
    },
    /// Repeat the interrupted request, unless a load, seek or stop comes first.
    Retry {
        delay_millis: u64,
    },
    ReportPosition {
        episode_id: String,
        playlist_id: String,
        position: f64,
        listened_seconds: f64,
    },
    RecordListening {
        episode_id: String,
        playlist_id: String,
        listened_seconds: f64,
    },
    MarkPlayed {
        episode_id: String,
        playlist_id: String,
    },
    /// This Entry is over: load the Playlist's next one and play it, if there is one.
    Advance {
        episode_id: String,
        playlist_id: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all_fields = "camelCase")]
pub enum SleepStatus {
    Until { at: i64 },
    ChapterEnd { position: f64 },
    EpisodeEnd,
}

/// What to show. `playing` is what the listener wants, also while buffering.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackStatus {
    pub episode_id: String,
    pub playlist_id: String,
    pub load: u64,
    pub position: f64,
    pub duration: Option<f64>,
    pub speed: f64,
    pub playing: bool,
    pub buffering: bool,
    /// Played was reported.
    pub finished: bool,
    pub ended: bool,
    pub failure: Option<FailureReason>,
    pub sleep: Option<SleepStatus>,
}

/// What only the adapter knows about fetching the next Entry ahead.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrefetchInput {
    pub buffered_to: f64,
    pub skip_outro: f64,
    pub metered: bool,
}

#[derive(Debug, Clone, Default)]
pub struct PlaybackContract {
    last_command: u64,
    loaded: Option<Loaded>,
    sleep: Option<Sleep>,
}

#[derive(Debug, Clone)]
enum Sleep {
    Until(i64),
    /// `end` is None in the last Chapter.
    Chapter {
        starts: Vec<f64>,
        end: Option<f64>,
    },
    Episode,
}

impl Sleep {
    fn is_time(&self) -> bool {
        matches!(self, Self::Until(_))
    }

    fn due(&self, at: i64, position: f64) -> bool {
        match self {
            Self::Until(until) => at >= *until,
            Self::Chapter { end, .. } => end.is_some_and(|end| position >= end),
            Self::Episode => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Advanced,
    /// Sleep or a pause kept the listener here.
    Stayed,
}

#[derive(Debug, Clone, Copy)]
enum Seen {
    Opening,
    State { playing: bool },
    Failed,
}

#[derive(Debug, Clone)]
struct Loaded {
    episode_id: String,
    playlist_id: String,
    session: PlaybackSession,
    load: u64,
    /// The newest command an event has named.
    heard: u64,
    speed: f64,
    feed_duration: Option<f64>,
    duration: Option<f64>,
    /// Audio has opened since the load.
    ready: bool,
    buffering: bool,
    /// Requests that failed since audio last arrived, and when the first did.
    recovery: Option<(Recovery, i64)>,
    failure: Option<FailureReason>,
    end: Option<End>,
}

impl Loaded {
    fn observe(
        &mut self,
        at: i64,
        command: u64,
        position: f64,
        seen: Seen,
    ) -> Option<Vec<SessionReport>> {
        self.session.observe_after(
            at,
            command,
            &PlaybackObservation {
                episode_id: &self.episode_id,
                playlist_id: &self.playlist_id,
                position,
                duration: self.duration,
                approximate: false,
                playing: matches!(seen, Seen::State { playing: true }),
                buffering: matches!(seen, Seen::Opening),
                failed: matches!(seen, Seen::Failed),
            },
        )
    }

    /// Opens the session for a new load at once, since numbers already keep out
    /// the events of an earlier one. A seek given before the transport answers
    /// then waits for its landing. Later buffering isn't an opening, and would
    /// make the session doubt the end that follows.
    fn open(&mut self, at: i64, command: u64) {
        self.session.load_sent(command);
        self.session.seek_sent(command);
        self.observe(at, command, self.session.position(), Seen::Opening);
        (self.load, self.heard) = (command, command);
        (self.ready, self.buffering) = (false, true);
        self.recovery = None;
    }

    /// `before` is the Position before the call that gave `reports`.
    fn effects(&mut self, before: f64, reports: Vec<SessionReport>) -> Vec<PlaybackEffect> {
        let mut listened_seconds = self.session.take_listening();
        let positions = reports
            .iter()
            .filter(|r| **r == SessionReport::ReportPosition);
        // Only a seek reports twice: where it left, then where it went.
        let mut left = (positions.count() > 1).then_some(before);
        reports
            .into_iter()
            .map(|report| {
                let episode_id = self.episode_id.clone();
                let playlist_id = self.playlist_id.clone();
                match report {
                    SessionReport::ReportPosition => PlaybackEffect::ReportPosition {
                        episode_id,
                        playlist_id,
                        position: left.take().unwrap_or(self.session.position()),
                        listened_seconds: std::mem::take(&mut listened_seconds),
                    },
                    SessionReport::RecordListening => PlaybackEffect::RecordListening {
                        episode_id,
                        playlist_id,
                        listened_seconds: std::mem::take(&mut listened_seconds),
                    },
                    SessionReport::MarkPlayed => PlaybackEffect::MarkPlayed {
                        episode_id,
                        playlist_id,
                    },
                }
            })
            .collect()
    }

    fn advance(&mut self) -> PlaybackEffect {
        self.end = Some(End::Advanced);
        PlaybackEffect::Advance {
            episode_id: self.episode_id.clone(),
            playlist_id: self.playlist_id.clone(),
        }
    }

    fn play(&mut self, at: i64, last: &mut u64) -> Vec<PlaybackEffect> {
        match self.end {
            // The adapter is already moving on.
            Some(End::Advanced) => return Vec::new(),
            Some(End::Stayed) => return vec![self.advance()],
            None => {}
        }
        let before = self.session.position();
        let reports = self.session.play(at);
        let mut effects = self.effects(before, reports);
        let command = next(last);
        if self.failure.take().is_none() {
            self.session.playing_sent(command);
            effects.push(PlaybackEffect::Play { command });
            return effects;
        }
        // The same session goes on, so Played isn't reported a second time.
        self.open(at, command);
        effects.push(self.load_effect(true));
        effects
    }

    fn load_effect(&self, play: bool) -> PlaybackEffect {
        PlaybackEffect::Load {
            command: self.load,
            episode_id: self.episode_id.clone(),
            playlist_id: self.playlist_id.clone(),
            position: self.session.position(),
            speed: self.speed,
            play,
        }
    }

    fn pause(&mut self, at: i64, last: &mut u64) -> Vec<PlaybackEffect> {
        let mut effects = self.leave(at);
        if self.failure.is_none() && self.end.is_none() {
            let command = next(last);
            self.session.playing_sent(command);
            effects.push(PlaybackEffect::Pause { command });
        }
        effects
    }

    /// Stop counting, and report what hasn't been.
    fn leave(&mut self, at: i64) -> Vec<PlaybackEffect> {
        let before = self.session.position();
        let reports = self.session.pause(at);
        self.effects(before, reports)
    }

    fn inside(&self, position: f64) -> f64 {
        position.max(0.0).min(self.duration.unwrap_or(f64::MAX))
    }

    fn seek(&mut self, at: i64, position: f64, last: &mut u64) -> Vec<PlaybackEffect> {
        let position = self.inside(position);
        self.end = None;
        self.recovery = None;
        let before = self.session.position();
        let reports = self.session.seek(at, position);
        let mut effects = self.effects(before, reports);
        effects.extend(self.seek_effect(position, last));
        effects
    }

    /// None after a failure: the next load starts there.
    fn seek_effect(&mut self, position: f64, last: &mut u64) -> Option<PlaybackEffect> {
        if self.failure.is_some() {
            return None;
        }
        let command = next(last);
        self.session.seek_sent(command);
        Some(PlaybackEffect::Seek { command, position })
    }

    /// None when it stays where it is.
    fn adopt_position(&mut self, position: f64, last: &mut u64) -> Option<Vec<PlaybackEffect>> {
        if self.session.is_playing() || self.session.is_finished() {
            return None;
        }
        let position = self.inside(position);
        self.recovery = None;
        let before = self.session.position();
        let reports = self.session.adopt_position(position);
        let mut effects = self.effects(before, reports);
        effects.extend(self.seek_effect(position, last));
        Some(effects)
    }

    fn flush(&mut self, at: i64) -> Vec<PlaybackEffect> {
        let before = self.session.position();
        let reports = self.session.report(at);
        self.effects(before, reports)
    }

    fn set_details(&mut self, duration: Option<f64>, played_threshold: Option<f64>) {
        self.feed_duration = known(duration);
        let duration = self.duration.or(self.feed_duration);
        self.session.set_details(duration, played_threshold);
    }

    fn marked_unplayed(&mut self, at: i64) -> Vec<PlaybackEffect> {
        if self.end.is_some() {
            return Vec::new();
        }
        let before = self.session.position();
        let reports = self.session.marked_unplayed(at);
        self.effects(before, reports)
    }

    fn set_speed(&mut self, at: i64, speed: f64, last: &mut u64) -> Vec<PlaybackEffect> {
        self.speed = speed;
        let before = self.session.position();
        let reports = self.session.set_speed(at, speed);
        let mut effects = self.effects(before, reports);
        if self.failure.is_none() {
            let command = next(last);
            effects.push(PlaybackEffect::SetSpeed { command, speed });
        }
        effects
    }

    fn state(
        &mut self,
        at: i64,
        command: u64,
        position: f64,
        playing: bool,
    ) -> Vec<PlaybackEffect> {
        self.ready = true;
        let before = self.session.position();
        let Some(reports) = self.observe(at, command, position, Seen::State { playing }) else {
            return Vec::new();
        };
        self.buffering = false;
        self.effects(before, reports)
    }

    fn interrupted(
        &mut self,
        at: i64,
        command: u64,
        failure: StreamFailure,
        retry_after: Option<Duration>,
    ) -> Vec<PlaybackEffect> {
        let (recovery, since) = self.recovery.get_or_insert((Recovery::default(), at));
        let elapsed = Duration::from_millis(at.saturating_sub(*since).max(0).unsigned_abs());
        match recovery.retry(failure, elapsed, retry_after) {
            Some(delay) => vec![PlaybackEffect::Retry {
                delay_millis: u64::try_from(delay.as_millis()).unwrap_or(u64::MAX),
            }],
            None => self.failed(at, command, FailureReason::Network, None),
        }
    }

    fn failed(
        &mut self,
        at: i64,
        command: u64,
        reason: FailureReason,
        position: Option<f64>,
    ) -> Vec<PlaybackEffect> {
        let before = self.session.position();
        // The session ignores a failure from before a seek, because its engine
        // can seek out of one. A failed load can't, so only the Position is kept.
        let mut reports = self
            .observe(at, command, position.unwrap_or(before), Seen::Failed)
            .unwrap_or_default();
        if self.session.is_playing() {
            reports.extend(self.session.pause(at));
        }
        self.failure = Some(reason);
        self.buffering = false;
        self.effects(before, reports)
    }

    fn ended(
        &mut self,
        at: i64,
        command: u64,
        sleeps: bool,
        last: &mut u64,
    ) -> Vec<PlaybackEffect> {
        let mut effects = Vec::new();
        if !self.ready {
            // It ended before it said anything else.
            let playing = self.session.is_playing();
            effects = self.state(at, command, self.session.position(), playing);
        }
        let before = self.session.position();
        match self
            .session
            .audio_ended_after(at, command, &self.episode_id, &self.playlist_id)
        {
            AudioEnd::Stale => {}
            AudioEnd::ResumeAfterSeek => {
                let command = next(last);
                self.session.playing_sent(command);
                effects.push(PlaybackEffect::Play { command });
            }
            AudioEnd::Completed { reports, advance } => {
                self.end = Some(End::Stayed);
                self.buffering = false;
                effects.extend(self.effects(before, reports));
                // Whether anything is next is only known once Played is stored.
                if advance && at_audio_end(sleeps, true) == AudioEndAction::Advance {
                    effects.push(self.advance());
                }
            }
        }
        effects
    }
}

fn next(last: &mut u64) -> u64 {
    *last += 1;
    *last
}

/// Where the next Chapter starts. The players show one half a second early.
fn chapter_end(starts: &[f64], position: f64) -> Option<f64> {
    starts
        .iter()
        .copied()
        .filter(|&start| start > position + 0.5)
        .min_by(f64::total_cmp)
}

fn usable_speed(speed: f64) -> bool {
    speed.is_finite() && speed > 0.0
}

impl PlaybackContract {
    pub fn new() -> Self {
        Self::default()
    }

    /// Carry out the answer in order. An event that no longer counts, or an
    /// input that makes no sense now, gives none and changes nothing.
    pub fn apply(&mut self, at: i64, input: PlaybackInput) -> Vec<PlaybackEffect> {
        let last = &mut self.last_command;
        match (input, self.loaded.as_mut()) {
            (PlaybackInput::Load(request), _) => self.load(at, request),
            (PlaybackInput::SetSleep { sleep }, _) => {
                self.set_sleep(at, sleep);
                Vec::new()
            }
            (_, None) => Vec::new(),
            (PlaybackInput::Stop, Some(loaded)) => {
                let mut effects = loaded.leave(at);
                effects.push(PlaybackEffect::Stop {
                    command: next(last),
                });
                (self.loaded, self.sleep) = (None, None);
                effects
            }
            (PlaybackInput::Play, Some(loaded)) => loaded.play(at, last),
            (PlaybackInput::Pause, Some(loaded)) => loaded.pause(at, last),
            (PlaybackInput::Seek { position }, Some(loaded)) if position.is_finite() => {
                let effects = loaded.seek(at, position, last);
                self.aim_sleep();
                effects
            }
            (PlaybackInput::AdoptPosition { position }, Some(loaded)) if position.is_finite() => {
                let Some(effects) = loaded.adopt_position(position, last) else {
                    return Vec::new();
                };
                self.aim_sleep();
                effects
            }
            (PlaybackInput::Flush, Some(loaded)) => loaded.flush(at),
            (
                PlaybackInput::SetDetails {
                    duration,
                    played_threshold,
                },
                Some(loaded),
            ) => {
                loaded.set_details(duration, played_threshold);
                Vec::new()
            }
            (PlaybackInput::MarkedUnplayed, Some(loaded)) => loaded.marked_unplayed(at),
            (PlaybackInput::SetSpeed { speed }, Some(loaded)) if usable_speed(speed) => {
                loaded.set_speed(at, speed, last)
            }
            (
                PlaybackInput::Seek { .. }
                | PlaybackInput::AdoptPosition { .. }
                | PlaybackInput::SetSpeed { .. },
                _,
            ) => Vec::new(),
            (PlaybackInput::Tick, _) => self.sleep_if_due(at),
            (PlaybackInput::Transport { command, event }, _) => self.transport(at, command, event),
        }
    }

    fn load(&mut self, at: i64, request: LoadRequest) -> Vec<PlaybackEffect> {
        let mut effects = self.loaded.as_mut().map_or(Vec::new(), |l| l.leave(at));
        self.sleep.take_if(|sleep| !sleep.is_time());
        let position = if request.position.is_finite() {
            request.position.max(0.0)
        } else {
            0.0
        };
        let speed = if usable_speed(request.speed) {
            request.speed
        } else {
            1.0
        };
        let mut session = PlaybackSession::new(
            request.episode_id.as_str(),
            request.playlist_id.as_str(),
            position,
            speed,
            request.duration,
            request.played_threshold,
        );
        if request.play {
            session.play(at);
        }
        let command = next(&mut self.last_command);
        let loaded = self.loaded.insert(Loaded {
            episode_id: request.episode_id,
            playlist_id: request.playlist_id,
            session,
            load: command,
            heard: command,
            speed,
            feed_duration: known(request.duration),
            duration: None,
            ready: false,
            buffering: true,
            recovery: None,
            failure: None,
            end: None,
        });
        loaded.open(at, command);
        effects.push(loaded.load_effect(request.play));
        effects
    }

    fn set_sleep(&mut self, at: i64, request: Option<SleepRequest>) {
        let position = self.loaded.as_ref().map_or(0.0, |l| l.session.position());
        self.sleep = match request {
            Some(SleepRequest::After { seconds }) if seconds > 0.0 => {
                Some(Sleep::Until(at.saturating_add((seconds * 1000.0) as i64)))
            }
            Some(SleepRequest::After { .. }) | None => None,
            Some(SleepRequest::ChapterEnd { starts }) => Some(Sleep::Chapter {
                end: chapter_end(&starts, position),
                starts,
            }),
            Some(SleepRequest::EpisodeEnd) => Some(Sleep::Episode),
        };
    }

    /// Sleep at the end of a Chapter goes by the one moved to.
    fn aim_sleep(&mut self) {
        if let (Some(Sleep::Chapter { starts, end }), Some(loaded)) =
            (self.sleep.as_mut(), self.loaded.as_ref())
        {
            *end = chapter_end(starts, loaded.session.position());
        }
    }

    fn sleep_if_due(&mut self, at: i64) -> Vec<PlaybackEffect> {
        let Some(loaded) = self.loaded.as_mut() else {
            return Vec::new();
        };
        let position = loaded.session.position();
        let due = self.sleep.take_if(|sleep| sleep.due(at, position));
        if due.is_none() {
            return Vec::new();
        }
        if loaded.session.is_playing() {
            loaded.pause(at, &mut self.last_command)
        } else {
            // Some transports report stopped just before Ended. Consuming the
            // timer here must still keep that Ended from starting the next Entry.
            loaded.session.prevent_auto_advance();
            Vec::new()
        }
    }

    fn transport(&mut self, at: i64, command: u64, event: TransportEvent) -> Vec<PlaybackEffect> {
        let last = &mut self.last_command;
        let Some(loaded) = self.loaded.as_mut() else {
            return Vec::new();
        };
        // After an end or a failure only the listener can go on. A failure after
        // the end still means that going back needs a new load.
        let failed = matches!(event, TransportEvent::Failed { .. });
        if command < loaded.heard
            || command > *last
            || loaded.failure.is_some()
            || (loaded.end.is_some() && !failed)
        {
            return Vec::new();
        }
        loaded.heard = command;
        let mut effects = match event {
            TransportEvent::Buffering => {
                loaded.buffering = true;
                Vec::new()
            }
            TransportEvent::State {
                position,
                duration,
                playing,
            } => {
                let Some(position) = position.source() else {
                    return Vec::new();
                };
                loaded.duration = known(duration).or(loaded.duration);
                loaded.state(at, command, position, playing)
            }
            TransportEvent::Interrupted {
                failure,
                retry_after_millis,
            } => {
                let retry_after = retry_after_millis.map(Duration::from_millis);
                loaded.interrupted(at, command, failure, retry_after)
            }
            TransportEvent::Recovered => {
                loaded.recovery = None;
                Vec::new()
            }
            TransportEvent::Failed { reason, position } => loaded.failed(
                at,
                command,
                reason,
                position.and_then(TransportTime::source),
            ),
            TransportEvent::Ended => {
                let position = loaded.session.position();
                let sleeps = self
                    .sleep
                    .as_ref()
                    .is_some_and(|sleep| !sleep.is_time() || sleep.due(at, position));
                let effects = loaded.ended(at, command, sleeps, last);
                if loaded.end.is_some() && sleeps {
                    self.sleep = None;
                }
                return effects;
            }
        };
        effects.extend(self.sleep_if_due(at));
        effects
    }

    /// None when nothing is loaded.
    pub fn status(&self) -> Option<PlaybackStatus> {
        let loaded = self.loaded.as_ref()?;
        Some(PlaybackStatus {
            episode_id: loaded.episode_id.clone(),
            playlist_id: loaded.playlist_id.clone(),
            load: loaded.load,
            position: loaded.session.position(),
            duration: loaded.duration.or(loaded.feed_duration),
            speed: loaded.speed,
            playing: loaded.session.is_playing(),
            buffering: loaded.buffering,
            finished: loaded.session.is_finished(),
            ended: loaded.end.is_some(),
            failure: loaded.failure,
            sleep: self.sleep.as_ref().map(|sleep| match sleep {
                Sleep::Until(at) => SleepStatus::Until { at: *at },
                Sleep::Chapter {
                    end: Some(position),
                    ..
                } => SleepStatus::ChapterEnd {
                    position: *position,
                },
                Sleep::Chapter { end: None, .. } | Sleep::Episode => SleepStatus::EpisodeEnd,
            }),
        })
    }

    /// Whether to fetch the next Entry ahead, by the shared stream policy.
    pub fn prefetch(&self, at: i64, input: PrefetchInput) -> PrefetchDecision {
        let Some(status) = self.status() else {
            return PrefetchDecision::Cancel;
        };
        prefetch_decision(&PrefetchFacts {
            position: status.position,
            duration: status.duration,
            buffered_to: input.buffered_to,
            speed: status.speed,
            skip_outro: input.skip_outro,
            playing: status.playing,
            buffering: status.buffering,
            metered: input.metered,
            sleep: status.sleep.map(|sleep| match sleep {
                SleepStatus::Until { at: until } => {
                    SleepStop::After(until.saturating_sub(at) as f64 / 1000.0)
                }
                SleepStatus::ChapterEnd { .. } | SleepStatus::EpisodeEnd => {
                    SleepStop::BeforeNextEpisode
                }
            }),
        })
    }
}

fn known(duration: Option<f64>) -> Option<f64> {
    duration.filter(|d| d.is_finite() && *d > 0.0)
}
