//! One loaded Episode's transitions, from asynchronous engine events to reports.
//!
//! An engine answers commands later than they are given, so its events can
//! describe the track before a load, the position before a seek, or an end the
//! listener has already seeked away from. [`PlaybackSession`] decides which
//! events still count. Everything here is deterministic: time is an argument.
//!
//! An engine that numbers its commands, and says with each event which one it
//! took last, settles that exactly: report the numbers with `load_sent`,
//! `seek_sent` and `playing_sent`, and its events with `observe_after` and
//! `audio_ended_after`. For any other engine `observe` and `audio_ended` go by
//! IDs and Positions, which can't tell a repeated load or seek from the first.

use super::{PlaybackSessionTracker, SessionReport};

mod replay;

/// A landing this close to the target settles a seek, whatever came before it.
const SEEK_SLACK_SECONDS: f64 = 2.0;
/// Stop waiting for an engine that keeps contradicting a command. Engines emit
/// at most a few events before they take the next command, so this many in a
/// row means it was not carried out.
const MAX_CONTRADICTIONS: u32 = 25;

/// What an engine says about the track it has loaded.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaybackObservation<'a> {
    pub episode_id: &'a str,
    pub playlist_id: &'a str,
    pub position: f64,
    /// The engine's own duration, which corrects the feed's.
    pub duration: Option<f64>,
    /// Position or duration is a guess that leaves open how much is left. Only the end
    /// of the audio makes the Episode Played then.
    pub approximate: bool,
    pub playing: bool,
    /// Opening the audio. An engine must say this once at the start of a load.
    pub buffering: bool,
    pub failed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioEnd {
    /// Another track, a duplicate, or an end that no longer applies.
    Stale,
    /// The audio ended before the engine took a seek. It stopped by itself, so
    /// tell it to play once it gets to the seek.
    ResumeAfterSeek,
    /// Record `reports`, then ask [`super::at_audio_end`] where to go. Do not
    /// advance when `advance` is false: the listener had paused.
    Completed {
        reports: Vec<SessionReport>,
        advance: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// The load was requested. Matching events may belong to an earlier load.
    Requested,
    Opening,
    Ready,
    Failed,
}

#[derive(Debug, Clone)]
struct PendingSeek {
    target: f64,
    command: Option<u64>,
    /// Where the engine was, and the targets it may land on first.
    before: Vec<f64>,
    contradictions: u32,
}

impl PendingSeek {
    fn settled_by(&self, position: f64) -> bool {
        let off = (position - self.target).abs();
        off <= SEEK_SLACK_SECONDS || self.before.iter().all(|p| off <= (position - p).abs())
    }

    /// Whether the engine said this before it took the seek. Without numbers,
    /// whether it seems so.
    fn still_waits(&mut self, command: Option<u64>, position: f64, failed: bool) -> bool {
        if let Some(earlier) = precedes(command, self.command) {
            return earlier;
        }
        let waits =
            !failed && !self.settled_by(position) && self.contradictions < MAX_CONTRADICTIONS;
        self.contradictions += u32::from(waits);
        waits
    }
}

/// A play or pause the engine hasn't confirmed.
#[derive(Debug, Clone)]
struct PendingPlaying {
    wanted: bool,
    command: Option<u64>,
    contradictions: u32,
}

impl PendingPlaying {
    fn new(wanted: bool) -> Self {
        Self {
            wanted,
            command: None,
            contradictions: 0,
        }
    }

    /// As [`PendingSeek::still_waits`].
    fn still_waits(&mut self, command: Option<u64>, playing: bool, failed: bool) -> bool {
        if let Some(earlier) = precedes(command, self.command) {
            return earlier;
        }
        let waits = self.wanted != playing && !failed && self.contradictions < MAX_CONTRADICTIONS;
        self.contradictions += u32::from(waits);
        waits
    }
}

/// Whether an event after `command` is from before `sent`, if both are known.
fn precedes(command: Option<u64>, sent: Option<u64>) -> Option<bool> {
    Some(command? < sent?)
}

#[derive(Debug, Clone)]
pub struct PlaybackSession {
    episode_id: String,
    playlist_id: String,
    tracker: PlaybackSessionTracker,
    /// The load command, then the latest acknowledged command. Native callbacks
    /// can arrive out of order even after a pending seek has been settled.
    command_floor: Option<u64>,
    phase: Phase,
    pending_seek: Option<PendingSeek>,
    pending_playing: Option<PendingPlaying>,
    paused_by_listener: bool,
    ended: bool,
    /// See [`PlaybackObservation::approximate`].
    approximate: bool,
}

impl PlaybackSession {
    pub fn new(
        episode_id: impl Into<String>,
        playlist_id: impl Into<String>,
        position: f64,
        speed: f64,
        duration: Option<f64>,
        threshold: Option<f64>,
    ) -> Self {
        Self {
            episode_id: episode_id.into(),
            playlist_id: playlist_id.into(),
            tracker: PlaybackSessionTracker::new(
                position,
                speed,
                known_duration(duration),
                threshold,
            ),
            command_floor: None,
            phase: Phase::Requested,
            pending_seek: None,
            pending_playing: None,
            paused_by_listener: false,
            ended: false,
            approximate: false,
        }
    }

    /// Where the listener is, or asked to be.
    pub fn position(&self) -> f64 {
        self.tracker.position
    }

    /// Whether audio plays, or will once the engine catches up.
    pub fn is_playing(&self) -> bool {
        self.tracker.playing
    }

    /// Played has been reported, and has reset or removed the Entry. A later
    /// Position would undo that.
    pub fn is_finished(&self) -> bool {
        self.tracker.finished
    }

    pub fn load_failed(&self) -> bool {
        self.phase == Phase::Failed
    }

    /// Listening covered by the reports since the last call, in seconds.
    pub fn take_listening(&mut self) -> f64 {
        std::mem::take(&mut self.tracker.reported_listening_seconds)
    }

    /// The engine was sent this load, which also plays if [`Self::play`] came first.
    pub fn load_sent(&mut self, command: u64) {
        self.command_floor = Some(command);
        self.playing_sent(command);
    }

    /// The engine was sent the last [`Self::seek`] or [`Self::adopt_position`].
    pub fn seek_sent(&mut self, command: u64) {
        if let Some(seek) = self.pending_seek.as_mut() {
            seek.command = Some(command);
        }
    }

    /// The engine was sent the last [`Self::play`] or [`Self::pause`], or the
    /// play that [`AudioEnd::ResumeAfterSeek`] asks for.
    pub fn playing_sent(&mut self, command: u64) {
        if let Some(playing) = self.pending_playing.as_mut() {
            playing.command = Some(command);
        }
    }

    pub fn play(&mut self, at: i64) -> Vec<SessionReport> {
        self.paused_by_listener = false;
        self.ended = false;
        self.pending_playing = Some(PendingPlaying::new(true));
        self.tracker.play(at)
    }

    pub fn pause(&mut self, at: i64) -> Vec<SessionReport> {
        self.prevent_auto_advance();
        self.pending_playing = Some(PendingPlaying::new(false));
        self.tracker.pause(at)
    }

    /// Remember a stop until the listener presses Play, even if the transport
    /// has already stopped and no pause command needs acknowledgement.
    pub(crate) fn prevent_auto_advance(&mut self) {
        self.paused_by_listener = true;
    }

    pub fn set_speed(&mut self, at: i64, speed: f64) -> Vec<SessionReport> {
        self.tracker.set_speed(at, speed)
    }

    /// Report what hasn't been, and change nothing else.
    pub fn report(&mut self, at: i64) -> Vec<SessionReport> {
        self.tracker.report(at)
    }

    /// The Played threshold and the duration to go by. The next event from the
    /// engine decides whether that makes it Played.
    pub fn set_details(&mut self, duration: Option<f64>, threshold: Option<f64>) {
        self.tracker.duration = known_duration(duration).filter(|_| !self.approximate);
        self.tracker.threshold = threshold;
    }

    /// Go where another Device listened to. The engine needs a seek, as after
    /// [`Self::seek`], but the Position isn't this Device's to report.
    pub fn adopt_position(&mut self, position: f64) -> Vec<SessionReport> {
        self.expect_landing(position);
        self.tracker.adopt_position(position)
    }

    /// The listener or another Device took Played back.
    pub fn marked_unplayed(&mut self, at: i64) -> Vec<SessionReport> {
        self.tracker.marked_unplayed(at)
    }

    fn expect_landing(&mut self, position: f64) {
        if self.phase == Phase::Failed {
            return;
        }
        let mut before = self.pending_seek.take().map_or(Vec::new(), |s| s.before);
        before.push(self.tracker.position);
        self.pending_seek = Some(PendingSeek {
            target: position,
            command: None,
            before,
            contradictions: 0,
        });
    }

    pub fn seek(&mut self, at: i64, position: f64) -> Vec<SessionReport> {
        self.ended = false;
        self.expect_landing(position);
        if self.phase == Phase::Ready {
            return self.tracker.seek(at, position);
        }
        // Only the feed's duration is known, too little to call it Played.
        let duration = self.tracker.duration.take();
        let reports = self.tracker.seek(at, position);
        self.tracker.duration = duration;
        reports
    }

    /// Apply an engine event. `None` means it is stale and must change nothing.
    pub fn observe(&mut self, at: i64, seen: &PlaybackObservation) -> Option<Vec<SessionReport>> {
        self.hear(at, None, seen)
    }

    /// [`Self::observe`] for an engine that had last taken `command`.
    pub fn observe_after(
        &mut self,
        at: i64,
        command: u64,
        seen: &PlaybackObservation,
    ) -> Option<Vec<SessionReport>> {
        let reports = self.hear(at, Some(command), seen)?;
        self.command_floor = Some(command);
        Some(reports)
    }

    fn hear(
        &mut self,
        at: i64,
        command: Option<u64>,
        seen: &PlaybackObservation,
    ) -> Option<Vec<SessionReport>> {
        if !self.is_track(seen.episode_id, seen.playlist_id)
            || !seen.position.is_finite()
            || precedes(command, self.command_floor) == Some(true)
        {
            return None;
        }
        if seen.buffering {
            self.phase = Phase::Opening;
            return Some(Vec::new());
        }
        match self.phase {
            Phase::Requested => return None,
            Phase::Opening if seen.failed => {
                // Keep the requested Position; the engine never got there.
                self.phase = Phase::Failed;
                self.pending_seek = None;
                self.pending_playing = None;
                return Some(self.tracker.pause(at));
            }
            Phase::Failed => return Some(Vec::new()),
            Phase::Opening | Phase::Ready => {}
        }

        // The audio is open, even if a seek has made this Position old. An end
        // or a refused seek that follows isn't a failed load.
        self.phase = Phase::Ready;
        self.approximate = seen.approximate;
        if seen.approximate {
            self.tracker.duration = None;
        } else if let Some(duration) = known_duration(seen.duration) {
            self.tracker.duration = Some(duration);
        }
        let position = seen.position.max(0.0);
        if let Some(seek) = self.pending_seek.as_mut() {
            if seek.still_waits(command, position, seen.failed) {
                return None;
            }
            self.pending_seek = None;
        }

        let mut playing = seen.playing;
        if let Some(pending) = self.pending_playing.as_mut() {
            if pending.still_waits(command, seen.playing, seen.failed) {
                playing = pending.wanted;
            } else {
                self.pending_playing = None;
            }
        }
        if playing && !self.tracker.playing {
            self.tracker.play(at);
        }
        let mut reports = self.tracker.position_update(at, position);
        if !playing && self.tracker.playing {
            // A sleep timer, an error or the end stopped the engine by itself.
            reports.extend(self.tracker.pause(at));
        }
        Some(reports)
    }

    /// The audio ran out. Completes at most once until the next play or seek.
    pub fn audio_ended(&mut self, at: i64, episode_id: &str, playlist_id: &str) -> AudioEnd {
        self.end(at, None, episode_id, playlist_id)
    }

    /// [`Self::audio_ended`] for an engine that had last taken `command`.
    pub fn audio_ended_after(
        &mut self,
        at: i64,
        command: u64,
        episode_id: &str,
        playlist_id: &str,
    ) -> AudioEnd {
        let result = self.end(at, Some(command), episode_id, playlist_id);
        if !matches!(result, AudioEnd::Stale) {
            self.command_floor = Some(command);
        }
        result
    }

    fn end(
        &mut self,
        at: i64,
        command: Option<u64>,
        episode_id: &str,
        playlist_id: &str,
    ) -> AudioEnd {
        if !self.is_track(episode_id, playlist_id)
            || precedes(command, self.command_floor) == Some(true)
            || self.ended
            || self.phase != Phase::Ready
        {
            return AudioEnd::Stale;
        }
        if let Some(seek) = self.pending_seek.take()
            && precedes(command, seek.command) != Some(false)
        {
            self.pending_seek = Some(seek);
            if !self.tracker.playing {
                return AudioEnd::Stale;
            }
            self.pending_playing = Some(PendingPlaying::new(true));
            return AudioEnd::ResumeAfterSeek;
        }
        self.ended = true;
        self.pending_playing = None;
        AudioEnd::Completed {
            reports: self.tracker.end(at),
            advance: !self.paused_by_listener,
        }
    }

    fn is_track(&self, episode_id: &str, playlist_id: &str) -> bool {
        self.episode_id == episode_id && self.playlist_id == playlist_id
    }
}

fn known_duration(duration: Option<f64>) -> Option<f64> {
    duration.filter(|d| d.is_finite() && *d > 0.0)
}

/// Where the previous or next Chapter command goes from `position`, if anywhere.
///
/// Going back restarts a Chapter that is more than three seconds in. A Chapter
/// counts as current half a second early, as the players show it.
pub fn chapter_target(starts: &[f64], position: f64, forward: bool) -> Option<f64> {
    let current = starts.iter().rposition(|start| *start <= position + 0.5);
    if forward {
        return starts.get(current.map_or(0, |i| i + 1)).copied();
    }
    let current = current?;
    if position - starts[current] > 3.0 {
        Some(starts[current])
    } else {
        starts.get(current.saturating_sub(1)).copied()
    }
}
