//! Resume with Context moves back on its own, which must not look like the
//! listener going there.

use super::PlaybackSession;
use crate::domain::listening::Sample;

impl PlaybackSession {
    /// Play again from `position`, a little before the pause. The engine needs a
    /// seek, as after [`Self::seek`]. The saved Position stays until the next
    /// report, which is due no sooner than one that follows a report made now.
    pub fn replay(&mut self, at: i64, position: f64) {
        self.expect_landing(position);
        let tracker = &mut self.tracker;
        tracker.position = position;
        tracker.last_report_at = Some(at);
        if tracker.playing {
            tracker.sample_anchor = Some(Sample { at, position });
        }
    }
}
