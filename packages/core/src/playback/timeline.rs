//! Which source time each queued audio frame came from. Trimmed pauses are
//! gaps between spans, and a changed speed is a different slope, so consuming
//! frames always lands on the source time of the audio actually heard.

use std::collections::VecDeque;

/// `frames` output frames that play the source from `start` to `end` seconds.
/// Frames are fractional because resampling and speed divide them unevenly.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourceSpan {
    pub frames: f64,
    pub start: f64,
    pub end: f64,
}

#[derive(Debug, Default)]
pub(super) struct Timeline {
    spans: VecDeque<SourceSpan>,
    frames: f64,
    heard: f64,
}

impl Timeline {
    /// Forget everything queued and continue from `position`.
    pub fn reset(&mut self, position: f64) {
        self.spans.clear();
        self.frames = 0.0;
        self.heard = position;
    }

    pub fn push(&mut self, span: SourceSpan) {
        if span.frames > 0.0 {
            self.frames += span.frames;
            self.spans.push_back(span);
        }
    }

    pub fn frames(&self) -> f64 {
        self.frames
    }

    /// Source time of the next frame, or where the last consumed one ended.
    pub fn position(&self) -> f64 {
        self.spans.front().map_or(self.heard, |s| s.start)
    }

    /// Source time where the queued audio ends.
    pub fn end(&self) -> f64 {
        self.spans.back().map_or(self.heard, |s| s.end)
    }

    /// Whole frames that play before source time `at`, counting no further
    /// than `limit`.
    pub fn frames_before(&self, at: f64, limit: usize) -> usize {
        let mut frames = 0.0;
        for span in &self.spans {
            if span.start >= at || frames >= limit as f64 {
                break;
            }
            if span.end > at {
                frames += span.frames * (at - span.start) / (span.end - span.start);
                break;
            }
            frames += span.frames;
        }
        // Rounding errors must not turn an exact boundary into one more frame.
        ((frames - 1e-6).ceil().max(0.0) as usize).min(limit)
    }

    /// Consume up to `frames` frames, handing their spans to `each` in order.
    pub fn take(&mut self, frames: f64, mut each: impl FnMut(SourceSpan)) {
        let mut left = frames;
        while left > 0.0
            && let Some(front) = self.spans.front_mut()
        {
            let taken = if front.frames <= left + 1e-6 {
                let whole = *front;
                self.spans.pop_front();
                whole
            } else {
                let middle = front.start + (front.end - front.start) * left / front.frames;
                let part = SourceSpan {
                    frames: left,
                    start: front.start,
                    end: middle,
                };
                front.frames -= left;
                front.start = middle;
                part
            };
            left -= taken.frames;
            self.frames -= taken.frames;
            self.heard = taken.end;
            each(taken);
        }
        if self.spans.is_empty() {
            self.frames = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(frames: f64, start: f64, end: f64) -> SourceSpan {
        SourceSpan { frames, start, end }
    }

    #[test]
    fn position_follows_gaps_and_speed() {
        let mut line = Timeline::default();
        line.reset(5.0);
        assert_eq!((line.position(), line.end()), (5.0, 5.0));
        line.push(span(100.0, 5.0, 6.0));
        line.push(span(50.0, 8.0, 9.0));
        assert_eq!((line.frames(), line.end()), (150.0, 9.0));

        let mut taken = Vec::new();
        line.take(50.0, |s| taken.push(s));
        assert_eq!(line.position(), 5.5);
        line.take(75.0, |s| taken.push(s));
        assert_eq!(line.position(), 8.5);
        assert_eq!(
            taken,
            [
                span(50.0, 5.0, 5.5),
                span(50.0, 5.5, 6.0),
                span(25.0, 8.0, 8.5)
            ]
        );
        line.take(1_000.0, |_| {});
        assert_eq!((line.position(), line.frames()), (9.0, 0.0));
    }

    #[test]
    fn a_boundary_stops_on_its_frame_or_at_the_gap_that_contains_it() {
        let mut line = Timeline::default();
        line.push(span(100.0, 0.0, 1.0));
        line.push(span(100.0, 3.0, 4.0));
        assert_eq!(line.frames_before(0.255, 1_000), 26);
        assert_eq!(line.frames_before(0.25, 1_000), 25);
        assert_eq!(line.frames_before(2.0, 1_000), 100);
        assert_eq!(line.frames_before(3.5, 1_000), 150);
        assert_eq!(line.frames_before(9.0, 120), 120);
        line.take(100.0, |_| {});
        assert_eq!(line.frames_before(2.0, 1_000), 0);
        assert!(line.position() >= 2.0);
    }
}
