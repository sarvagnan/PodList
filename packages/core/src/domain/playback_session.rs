//! Playback session reporting cadence and end-of-audio policy (`PlaybackSession.ts`).

use super::listening;
use super::playlist;
use serde::{Deserialize, Serialize};

mod transitions;

pub use transitions::{AudioEnd, PlaybackObservation, PlaybackSession, chapter_target};

pub const REPORT_EVERY_MILLIS: i64 = 15_000;

pub fn should_report(position: f64, last: f64, finished: bool, pending: bool) -> bool {
    pending || (!finished && (position - last).abs() >= 1.0)
}

pub fn hold_loaded(playing: bool, finished: bool, ended: bool) -> bool {
    playing || (finished && !ended)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AudioEndAction {
    Sleep,
    Advance,
    Stop,
}

pub fn at_audio_end(sleep_at_end: bool, has_next: bool) -> AudioEndAction {
    if sleep_at_end {
        AudioEndAction::Sleep
    } else if has_next {
        AudioEndAction::Advance
    } else {
        AudioEndAction::Stop
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceCandidate {
    pub url: String,
    pub boost: bool,
}

pub fn source_candidates(url: &str, proxy: Option<&str>, boost: bool) -> Vec<SourceCandidate> {
    let Some(proxy) = proxy.filter(|p| !p.is_empty() && *p != url) else {
        return vec![SourceCandidate {
            url: url.into(),
            boost,
        }];
    };
    if url.starts_with("blob:") {
        return vec![SourceCandidate {
            url: url.into(),
            boost,
        }];
    }
    if boost {
        vec![
            SourceCandidate {
                url: proxy.into(),
                boost: true,
            },
            SourceCandidate {
                url: url.into(),
                boost: false,
            },
        ]
    } else {
        vec![
            SourceCandidate {
                url: url.into(),
                boost: false,
            },
            SourceCandidate {
                url: proxy.into(),
                boost: false,
            },
        ]
    }
}

/// Pure state machine matching `playback-sessions.json` cadence rules.
#[derive(Debug, Clone)]
pub struct PlaybackSessionTracker {
    pub position: f64,
    pub last_reported: f64,
    pub last_report_at: Option<i64>,
    pub speed: f64,
    pub duration: Option<f64>,
    pub threshold: Option<f64>,
    pub playing: bool,
    pub finished: bool,
    pub sample_anchor: Option<listening::Sample>,
    pub pending_listening_seconds: f64,
    /// Listening the emitted reports cover, until whoever records them takes it.
    pub reported_listening_seconds: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionReport {
    ReportPosition,
    RecordListening,
    MarkPlayed,
}

impl PlaybackSessionTracker {
    pub fn new(position: f64, speed: f64, duration: Option<f64>, threshold: Option<f64>) -> Self {
        Self {
            position,
            last_reported: position,
            last_report_at: None,
            speed,
            duration,
            threshold,
            playing: false,
            finished: false,
            sample_anchor: None,
            pending_listening_seconds: 0.0,
            reported_listening_seconds: 0.0,
        }
    }

    pub fn play(&mut self, at: i64) -> Vec<SessionReport> {
        self.playing = true;
        if self.last_report_at.is_none() {
            self.last_report_at = Some(at);
        }
        self.sample_anchor = Some(listening::Sample {
            at,
            position: self.position,
        });
        Vec::new()
    }

    fn accumulate_listening(&mut self, at: i64, position: f64) {
        if self.playing {
            let chunks = listening::sample(
                self.sample_anchor,
                listening::Sample { at, position },
                self.speed,
                0,
            );
            for chunk in chunks {
                self.pending_listening_seconds += chunk.seconds;
            }
            self.sample_anchor = Some(listening::Sample { at, position });
        }
    }

    fn take_pending_listening(&mut self) {
        self.reported_listening_seconds += std::mem::take(&mut self.pending_listening_seconds);
    }

    fn flush(&mut self, at: i64, reports: &mut Vec<SessionReport>) {
        let has_pending = self.pending_listening_seconds > 0.0;
        if self.finished {
            if has_pending {
                reports.push(SessionReport::RecordListening);
                self.take_pending_listening();
            }
            self.last_report_at = Some(at);
        } else if should_report(self.position, self.last_reported, false, has_pending) {
            reports.push(SessionReport::ReportPosition);
            self.last_reported = self.position;
            self.take_pending_listening();
            self.last_report_at = Some(at);
        }
    }

    /// Report what hasn't been. Counting goes on from the last sample.
    pub fn report(&mut self, at: i64) -> Vec<SessionReport> {
        let mut reports = Vec::new();
        self.flush(at, &mut reports);
        reports
    }

    /// Another Device moved this Entry. Its Position is stored already, so only
    /// listening is left to report.
    pub fn adopt_position(&mut self, position: f64) -> Vec<SessionReport> {
        let mut reports = Vec::new();
        if self.pending_listening_seconds > 0.0 {
            reports.push(SessionReport::RecordListening);
            self.take_pending_listening();
        }
        self.position = position;
        self.last_reported = position;
        self.last_report_at = None;
        reports
    }

    /// Listen for the finish again, unless the next sample would be it.
    pub fn marked_unplayed(&mut self, at: i64) -> Vec<SessionReport> {
        let mut reports = Vec::new();
        if self.finished && !playlist::is_finished(self.position, self.duration, self.threshold) {
            self.flush(at, &mut reports);
            self.finished = false;
            self.last_reported = self.position;
        }
        reports
    }

    pub fn position_update(&mut self, at: i64, position: f64) -> Vec<SessionReport> {
        self.accumulate_listening(at, position);
        self.position = position;
        let mut reports = Vec::new();
        if !self.finished && playlist::is_finished(position, self.duration, self.threshold) {
            self.flush(at, &mut reports);
            self.finished = true;
            reports.push(SessionReport::MarkPlayed);
            return reports;
        }
        let due = self
            .last_report_at
            .is_some_and(|last| at - last >= REPORT_EVERY_MILLIS);
        if due {
            self.flush(at, &mut reports);
        }
        reports
    }

    pub fn pause(&mut self, at: i64) -> Vec<SessionReport> {
        self.playing = false;
        self.sample_anchor = None;
        let mut reports = Vec::new();
        self.flush(at, &mut reports);
        reports
    }

    pub fn seek(&mut self, at: i64, position: f64) -> Vec<SessionReport> {
        let mut reports = Vec::new();
        self.flush(at, &mut reports);
        self.position = position;
        if self.playing {
            self.sample_anchor = Some(listening::Sample { at, position });
        }
        if !self.finished && playlist::is_finished(position, self.duration, self.threshold) {
            self.flush(at, &mut reports);
            self.finished = true;
            reports.push(SessionReport::MarkPlayed);
        } else {
            self.flush(at, &mut reports);
        }
        reports
    }

    pub fn set_speed(&mut self, at: i64, speed: f64) -> Vec<SessionReport> {
        let mut reports = Vec::new();
        self.flush(at, &mut reports);
        self.speed = speed;
        if self.playing {
            self.sample_anchor = Some(listening::Sample {
                at,
                position: self.position,
            });
        }
        reports
    }

    pub fn end(&mut self, at: i64) -> Vec<SessionReport> {
        self.playing = false;
        self.sample_anchor = None;
        let mut reports = Vec::new();
        self.flush(at, &mut reports);
        if !self.finished {
            self.finished = true;
            reports.push(SessionReport::MarkPlayed);
        }
        reports
    }
}
