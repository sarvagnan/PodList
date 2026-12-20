//! Pure-Rust WSOLA (Waveform Similarity Overlap-Add) pitch-preserving time
//! scaler for stereo f32 PCM speech (0.5x – 3.0x speed).

use std::collections::VecDeque;
use std::f32::consts::PI;

/// Overlap-add pitch-preserving time scaler operating on interleaved stereo f32 frames.
pub struct WsolaTimeScaler {
    window_frames: usize,
    half_frames: usize,
    search_frames: usize,
    hann: Vec<f32>,
    speed: f64,
    input: VecDeque<f32>,
    prev_tail: Vec<f32>,
    frac_advance: f64,
}

impl WsolaTimeScaler {
    pub fn new(sample_rate: u32, speed: f64) -> Self {
        // ~40 ms analysis window (good balance for speech formants and low latency).
        let half_frames = ((sample_rate as f64 * 0.020) as usize).clamp(128, 2048);
        let window_frames = half_frames * 2;
        let search_frames = (half_frames / 3).clamp(32, 512);
        let hann: Vec<f32> = (0..window_frames)
            .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / window_frames as f32).cos()))
            .collect();
        Self {
            window_frames,
            half_frames,
            search_frames,
            hann,
            speed: speed.clamp(0.5, 3.0),
            input: VecDeque::with_capacity(window_frames * 8),
            prev_tail: vec![0.0; half_frames * 2],
            frac_advance: 0.0,
        }
    }

    pub fn set_speed(&mut self, speed: f64) {
        self.speed = speed.clamp(0.5, 3.0);
    }

    pub fn speed(&self) -> f64 {
        self.speed
    }

    pub fn reset(&mut self) {
        self.input.clear();
        self.prev_tail.fill(0.0);
        self.frac_advance = 0.0;
    }

    /// Push interleaved stereo f32 input samples and drain pitch-preserved output samples.
    pub fn process(&mut self, stereo_in: &[f32], out: &mut Vec<f32>) {
        if (self.speed - 1.0).abs() < 1e-3 {
            // Bypass with zero artifacts at 1.0x.
            if !self.input.is_empty() {
                out.extend(self.input.drain(..));
            }
            out.extend_from_slice(stereo_in);
            return;
        }

        self.input.extend(stereo_in.iter().copied());
        let needed_frames = self.window_frames + self.search_frames + 1;
        while self.input.len() / 2 >= needed_frames {
            // Find the best matching frame offset in [0..search_frames] against prev_tail
            // using mono sum cross-correlation (stride 4 for speed).
            let mut best_offset = 0usize;
            let mut best_score = f32::NEG_INFINITY;
            for offset in 0..=self.search_frames {
                let mut dot = 0.0_f32;
                let mut energy = 1e-6_f32;
                let mut f = 0usize;
                while f < self.half_frames {
                    let a = self.prev_tail[f * 2] + self.prev_tail[f * 2 + 1];
                    let idx = (offset + f) * 2;
                    let b = self.input[idx] + self.input[idx + 1];
                    dot += a * b;
                    energy += b * b;
                    f += 4;
                }
                let score = dot / energy.sqrt();
                if score > best_score {
                    best_score = score;
                    best_offset = offset;
                }
            }

            // Cross-fade first half with previous tail using Hann window.
            for f in 0..self.half_frames {
                let w_in = self.hann[f];
                let w_prev = 1.0 - w_in;
                let src = (best_offset + f) * 2;
                let l = self.prev_tail[f * 2] * w_prev + self.input[src] * w_in;
                let r = self.prev_tail[f * 2 + 1] * w_prev + self.input[src + 1] * w_in;
                out.push(l);
                out.push(r);
            }

            // Save second half as next overlap tail.
            for f in 0..self.half_frames {
                let src = (best_offset + self.half_frames + f) * 2;
                self.prev_tail[f * 2] = self.input[src];
                self.prev_tail[f * 2 + 1] = self.input[src + 1];
            }

            // Advance input by `half_frames * speed` (preserving fractional remainder).
            let exact = self.half_frames as f64 * self.speed + self.frac_advance;
            let step_frames = exact.floor() as usize;
            self.frac_advance = exact - step_frames as f64;
            let drop_samples = (step_frames * 2).min(self.input.len());
            self.input.drain(..drop_samples);
        }
    }
}
