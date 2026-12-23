//! Removes quiet windows from decoded PCM for Rust players that own their
//! decoder. Same timing as the Android trimmer: 10 ms windows, with the last
//! six held back so the audio before returning speech is never shortened.
#![forbid(unsafe_code)]
use crate::timing::{Detector, DROP, QUIET};
use std::collections::VecDeque;

const TAIL: usize = 6;

/// What happened to consecutive input frames. Runs cover the input in order,
/// so a caller can follow each output frame back to its source time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Run {
    Kept(usize),
    Removed(usize),
}

pub struct PauseTrimmer {
    detector: Detector,
    channels: usize,
    window: usize,
    held: VecDeque<f32>,
    // The incomplete window at the end of `held`.
    count: usize,
    peak: f64,
    energy: f64,
}

impl PauseTrimmer {
    pub fn new(rate: usize, channels: usize) -> Self {
        let channels = channels.max(1);
        let window = (rate / 100).max(1);
        Self {
            detector: Detector::default(),
            channels,
            window,
            held: VecDeque::with_capacity((TAIL + 1) * window * channels),
            count: 0,
            peak: 0.0,
            energy: 0.0,
        }
    }

    /// Append the interleaved frames to keep to `out` and what became of every
    /// decided frame to `runs`. Up to seven windows stay held for a later call.
    /// Strengths are 1 to 3. Any other value releases held audio and passes
    /// `input` through unchanged.
    pub fn process(
        &mut self,
        input: &[f32],
        strength: i32,
        out: &mut Vec<f32>,
        runs: &mut Vec<Run>,
    ) {
        if !(1..=3).contains(&strength) {
            self.drain(out, runs);
            out.extend_from_slice(input);
            record(runs, Run::Kept(input.len() / self.channels));
            return;
        }
        for frame in input.chunks_exact(self.channels) {
            for &sample in frame {
                let v = f64::from(sample) * 32768.0;
                self.peak = self.peak.max(v.abs());
                self.energy += v * v;
                self.held.push_back(sample);
            }
            self.count += 1;
            if self.count == self.window {
                self.close(strength, out, runs);
            }
        }
    }

    fn close(&mut self, strength: i32, out: &mut Vec<f32>, runs: &mut Vec<Run>) {
        let rms = (self.energy / (self.window * self.channels) as f64).sqrt();
        let flags = self.detector.window(rms, self.peak, strength);
        self.count = 0;
        self.peak = 0.0;
        self.energy = 0.0;
        if flags & QUIET == 0 {
            self.release(self.held.len(), out, runs);
            return;
        }
        let samples = self.window * self.channels;
        if self.held.len() <= TAIL * samples {
            return;
        }
        if flags & DROP != 0 {
            self.held.drain(..samples);
            record(runs, Run::Removed(self.window));
        } else {
            self.release(samples, out, runs);
        }
    }

    fn release(&mut self, samples: usize, out: &mut Vec<f32>, runs: &mut Vec<Run>) {
        out.extend(self.held.drain(..samples));
        record(runs, Run::Kept(samples / self.channels));
    }

    /// Release everything held, at the end of the stream or when trimming stops.
    pub fn drain(&mut self, out: &mut Vec<f32>, runs: &mut Vec<Run>) {
        self.release(self.held.len(), out, runs);
        self.detector.quiet = 0.0;
        self.count = 0;
        self.peak = 0.0;
        self.energy = 0.0;
    }

    /// Discard held audio and the learned noise floor, after a seek.
    pub fn reset(&mut self) {
        self.held.clear();
        self.detector = Detector::default();
        self.count = 0;
        self.peak = 0.0;
        self.energy = 0.0;
    }
}

fn record(runs: &mut Vec<Run>, run: Run) {
    match (runs.last_mut(), run) {
        (_, Run::Kept(0) | Run::Removed(0)) => {}
        (Some(Run::Kept(n)), Run::Kept(more)) | (Some(Run::Removed(n)), Run::Removed(more)) => {
            *n += more;
        }
        _ => runs.push(run),
    }
}

// Safe code over seconds of PCM, which Miri would take minutes to interpret.
#[cfg(all(test, not(miri)))]
mod tests {
    use super::*;

    // Frame index, so a splice or a reordered frame is visible, with speech in
    // the right channel only.
    fn signal(speech: usize, gap: usize, noise: f32) -> Vec<f32> {
        (0..speech * 2 + gap)
            .flat_map(|i| {
                let level = if (speech..speech + gap).contains(&i) {
                    noise
                } else {
                    0.05
                };
                let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
                [0.0, sign * level * (1.0 - (i % 97) as f32 / 1000.0)]
            })
            .collect()
    }

    fn render(input: &[f32], rate: usize, strength: i32, packet: usize) -> (Vec<f32>, Vec<Run>) {
        let mut trimmer = PauseTrimmer::new(rate, 2);
        let (mut out, mut runs) = (Vec::new(), Vec::new());
        for part in input.chunks(packet * 2) {
            trimmer.process(part, strength, &mut out, &mut runs);
        }
        trimmer.drain(&mut out, &mut runs);
        (out, runs)
    }

    fn removed(runs: &[Run]) -> usize {
        runs.iter()
            .map(|r| if let Run::Removed(n) = r { *n } else { 0 })
            .sum()
    }

    #[test]
    fn strengths_remove_the_same_windows_as_android() {
        for rate in [8_000, 44_100, 48_000] {
            let window = rate / 100;
            let input = signal(window * 10, window * 200, 0.0007);
            for (strength, windows) in [(0, 0), (1, 48), (2, 82), (3, 118)] {
                let (out, runs) = render(&input, rate, strength, 257);
                assert_eq!(removed(&runs), windows * window, "{rate} {strength}");
                assert_eq!(out.len() / 2 + removed(&runs), input.len() / 2);
                assert_eq!((out, runs), render(&input, rate, strength, 4096));
            }
        }
    }

    #[test]
    fn runs_account_for_every_frame_and_keep_both_edges() {
        let input = signal(4_800, 96_000, 0.0007);
        for strength in 1..=3 {
            let (out, runs) = render(&input, 48_000, strength, 1_152);
            let mut rebuilt = Vec::new();
            let mut rest = input.as_slice();
            for run in &runs {
                let (Run::Kept(n) | Run::Removed(n)) = *run;
                let (part, next) = rest.split_at(n * 2);
                if matches!(run, Run::Kept(_)) {
                    rebuilt.extend_from_slice(part);
                }
                rest = next;
            }
            assert!(rest.is_empty());
            assert_eq!(out, rebuilt);
            // Aggressive, the shortest, keeps 180 ms after speech. All keep the
            // 60 ms before it returns.
            let (after, before) = ((4_800 + 8_640) * 2, (4_800 + 2_880) * 2);
            assert_eq!(out.get(..after), input.get(..after));
            assert_eq!(
                out.get(out.len() - before..),
                input.get(input.len() - before..)
            );
        }
    }

    #[test]
    fn short_pauses_and_speech_pass_unchanged() {
        for gap in [0, 48_000 / 7] {
            let input = signal(24_000, gap, 0.0);
            for strength in 0..=3 {
                assert_eq!(render(&input, 48_000, strength, 126).0, input);
            }
        }
    }

    #[test]
    fn turning_off_releases_held_audio_and_reset_discards_it() {
        let input = signal(4_800, 48_000, 0.0);
        let (first, second) = input.split_at(9_002);
        let (mut out, mut runs) = (Vec::new(), Vec::new());
        let mut trimmer = PauseTrimmer::new(48_000, 2);
        trimmer.process(first, 3, &mut out, &mut runs);
        assert!(out.len() < first.len());
        trimmer.process(second, 0, &mut out, &mut runs);
        assert_eq!(out, input);
        assert_eq!(runs, [Run::Kept(input.len() / 2)]);

        trimmer.process(first, 3, &mut out, &mut runs);
        trimmer.reset();
        let (mut out, mut runs) = (Vec::new(), Vec::new());
        trimmer.drain(&mut out, &mut runs);
        assert!(out.is_empty() && runs.is_empty());
    }
}
