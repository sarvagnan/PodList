//! Opt-in, process-local seek measurements. The output callback only moves small values.
//! CPAL's predicted playback instant is not a microphone measurement. In particular a
//! correctly timestamped but mis-indexed frame still needs comparison with the reference.
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub(super) struct Seek {
    pub command: u64,
    pub target: f64,
    pub sent: Instant,
    pub received: Instant,
}

pub(super) struct PendingOutput {
    pub request: Seek,
    pub landed: Instant,
    pub approximate: bool,
    pub first_pcm: Option<Instant>,
}

pub(super) struct Measurement {
    pending: PendingOutput,
    source: f64,
    output: Instant,
    route: &'static str,
    delay: Option<Duration>,
}

pub(super) struct Signal {
    pub command: u64,
    sent: Instant,
    pub predicted: Option<Instant>,
}

impl Signal {
    pub fn log(self) {
        eprintln!(
            "podlist-signal {}",
            serde_json::json!({
                "command": self.command,
                "predicted_signal_ms": self.predicted.map(|at| at.saturating_duration_since(self.sent).as_secs_f64() * 1000.),
            })
        );
    }
}

#[derive(Default)]
pub(super) struct Trace {
    pub pending: Option<PendingOutput>,
    waiting: Option<Seek>,
    pub signal: Option<Signal>,
    pub completed: Option<Measurement>,
}

impl Trace {
    pub fn cancel(&mut self) {
        self.pending = None;
        self.waiting = None;
    }

    /// First frame above -60 dBFS, which can come well after the requested
    /// source time. No scan when disabled or after the first signal.
    pub fn rendered(
        &mut self,
        frames: &[f32],
        channels: usize,
        rate: u32,
        predicted: Option<Instant>,
    ) {
        let Some(request) = self.waiting else { return };
        if let Some(i) = frames.iter().position(|s| s.abs() >= 0.001) {
            let offset = Duration::from_secs_f64((i / channels) as f64 / f64::from(rate));
            self.signal = Some(Signal {
                command: request.command,
                sent: request.sent,
                predicted: predicted.and_then(|at| at.checked_add(offset)),
            });
            self.waiting = None;
        }
    }

    pub fn supplied(
        &mut self,
        source: f64,
        at: Instant,
        route: &'static str,
        delay: Option<Duration>,
    ) {
        if let Some(pending) = self.pending.take() {
            if route == "device" {
                self.waiting = Some(pending.request);
            }
            self.completed = Some(Measurement {
                pending,
                source,
                output: at,
                route,
                delay,
            });
        }
    }
}

impl Measurement {
    pub fn log(self) {
        let p = self.pending;
        let s = p.request;
        let ms = |at: Instant| at.saturating_duration_since(s.sent).as_secs_f64() * 1000.;
        let predicted = self.delay.and_then(|d| self.output.checked_add(d));
        let error = (self.source - s.target) * 1000.;
        let status = if p.approximate {
            "approximate"
        } else if error.abs() > 1.0 {
            "offset"
        } else {
            "aligned"
        };
        eprintln!(
            "podlist-seek {}",
            serde_json::json!({
                "command": s.command, "route": self.route, "status": status,
                "target_s": s.target, "source_s": self.source, "timeline_error_ms": error,
                "accepted_ms": ms(s.received), "landed_ms": ms(p.landed),
                "first_pcm_ms": p.first_pcm.map(ms), "callback_ms": ms(self.output),
                "predicted_output_ms": predicted.map(ms)
            })
        );
    }
}
