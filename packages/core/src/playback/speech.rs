//! Where speech begins again after a pause, found in the decoded audio before any
//! effect and whether or not pauses are trimmed.

use podlist_audio::Analysis;

/// As many as `pl_resume` takes from the other players. Over a minute of speech.
const KEPT: usize = 64;

/// The decoder's side.
#[derive(Default)]
pub(super) struct SpeechOnsets {
    analysis: Analysis,
    found: Vec<f64>,
}

impl SpeechOnsets {
    /// Listen to stereo frames that start at `start` seconds in the source.
    pub fn hear(&mut self, stereo: &[f32], start: f64, rate: u32) {
        self.analysis
            .inspect(stereo, None, 2, rate as usize, start, 0);
        // At the start of the audio this can be a little before it.
        self.found
            .extend(self.analysis.onset.take().map(|at| at.max(0.0)));
    }

    /// The next audio doesn't follow what was heard.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Those found since the last call.
    pub fn take(&mut self) -> Vec<f64> {
        std::mem::take(&mut self.found)
    }
}

/// Add `onsets` to the latest ones.
pub(super) fn remember(speech: &mut Vec<f64>, onsets: Vec<f64>) {
    speech.extend(onsets);
    let old = speech.len().saturating_sub(KEPT);
    speech.drain(..old);
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 8_000;

    /// Stereo with a tone in the right channel, except in the gap.
    fn audio(seconds: f64, gap: std::ops::Range<f64>) -> Vec<f32> {
        (0..(seconds * f64::from(RATE)) as usize)
            .flat_map(|i| {
                let quiet = gap.contains(&(i as f64 / f64::from(RATE)));
                let tone = if i % 8 < 4 { 0.2 } else { -0.2 };
                [0.0, if quiet { 0.0 } else { tone }]
            })
            .collect()
    }

    #[test]
    fn an_onset_is_a_little_before_the_speech_in_any_packet_size() {
        for frames in [100, 1_152, 4_096] {
            let mut speech = SpeechOnsets::default();
            for (i, packet) in audio(3.0, 1.0..2.0).chunks(frames * 2).enumerate() {
                let start = 30.0 + (i * frames) as f64 / f64::from(RATE);
                speech.hear(packet, start, RATE);
            }
            let found = speech.take();
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(
                found.iter().all(|at| (31.9..31.96).contains(at)),
                "{found:?}"
            );
            assert!(speech.take().is_empty());
        }
    }

    #[test]
    fn audio_after_a_jump_does_not_continue_the_silence_before_it() {
        let mut speech = SpeechOnsets::default();
        speech.hear(&audio(1.0, 0.5..1.0), 0.0, RATE);
        speech.reset();
        speech.hear(&audio(0.5, 0.0..0.0), 50.0, RATE);
        assert!(speech.take().is_empty());
    }

    #[test]
    fn only_the_latest_are_kept() {
        let mut speech = Vec::new();
        for i in 0..100 {
            remember(&mut speech, vec![f64::from(i)]);
        }
        assert_eq!((speech.len(), speech.first()), (KEPT, Some(&36.0)));
    }
}
