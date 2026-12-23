//! Pure-Rust WSOLA (Waveform Similarity Overlap-Add) pitch-preserving time
//! scaler for stereo f32 PCM speech (0.5x – 3.0x speed). The one implementation
//! behind the desktop decoder and [`crate::Renderer`]. Nothing here allocates
//! once its buffers have grown, which [`crate::Renderer`] relies on.
#![forbid(unsafe_code)]

use std::collections::VecDeque;
use std::f32::consts::PI;

/// What the next output frame has to continue from.
#[derive(Clone, Copy, PartialEq)]
enum Joint {
    /// Nothing has played since the start or a reset.
    Silence,
    /// Unaltered 1x audio played up to the front of `input`.
    Input,
    /// Scaled audio played, and `prev_tail` follows it.
    Tail,
}

/// Overlap-add pitch-preserving time scaler operating on interleaved stereo f32 frames.
pub struct WsolaTimeScaler {
    window_frames: usize,
    half_frames: usize,
    search_frames: usize,
    hann: Vec<f32>,
    speed: f64,
    input: VecDeque<f32>,
    prev_tail: Vec<f32>,
    joint: Joint,
    /// Input frames the last step passed over that have not arrived yet.
    skip_frames: usize,
    /// Source frames owed to the next step: a fraction, less any lead that
    /// joining 1x took.
    advance_carry: f64,
    /// Input frames dropped from the front of `input` since the last reset.
    passed: usize,
    marks: Vec<Mark>,
}

/// A point where the output plays one input frame unblended. Between two marks
/// it moves evenly, give or take the cross-fade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    /// Output frames before it in the last call.
    pub output: usize,
    /// Input frames before it since the reset before that call.
    pub input: usize,
}

/// A speed the scaler can use. NaN would leave a step that never advances.
fn usable(speed: f64) -> f64 {
    if speed.is_nan() {
        1.0
    } else {
        speed.clamp(0.5, 3.0)
    }
}

fn stereo(samples: &[f32]) -> &[[f32; 2]] {
    samples.as_chunks::<2>().0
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
            speed: usable(speed),
            input: VecDeque::with_capacity(window_frames * 8),
            prev_tail: vec![0.0; half_frames * 2],
            joint: Joint::Silence,
            skip_frames: 0,
            advance_carry: 0.0,
            passed: 0,
            marks: Vec::with_capacity(64),
        }
    }

    pub fn set_speed(&mut self, speed: f64) {
        self.speed = usable(speed);
    }

    pub fn speed(&self) -> f64 {
        self.speed
    }

    pub fn reset(&mut self) {
        self.input.clear();
        self.prev_tail.fill(0.0);
        self.joint = Joint::Silence;
        self.skip_frames = 0;
        self.advance_carry = 0.0;
        self.passed = 0;
    }

    /// Where the audio appended by the last [`Self::process`] or
    /// [`Self::finish`] came from. The last mark is the end of that output.
    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }

    /// Push interleaved stereo f32 input samples and drain pitch-preserved
    /// output samples. The output does not depend on how the input is divided.
    pub fn process(&mut self, stereo_in: &[f32], out: &mut Vec<f32>) {
        let before = out.len();
        self.marks.clear();
        if self.is_bypassed() && self.joint != Joint::Tail {
            // 1.0x plays the input untouched.
            self.passed += (self.input.len() + stereo_in.len()) / 2;
            out.extend(self.input.drain(..));
            out.extend_from_slice(stereo_in);
            if !stereo_in.is_empty() {
                self.joint = Joint::Input;
            }
            self.mark(out.len() - before, self.passed);
            return;
        }

        self.input.extend(stereo_in.iter().copied());
        self.skip_input();
        if self.is_bypassed() {
            self.join_input(out);
            return;
        }

        self.input.make_contiguous();
        let needed_frames = self.needed_frames();
        while self.input.len() / 2 >= needed_frames {
            let offset = if self.joint == Joint::Input {
                // The input itself continues what 1x played.
                out.extend(self.input.range(..self.half_frames * 2));
                0
            } else {
                let offset = self.best_offset(&self.prev_tail, 0, self.search_frames);
                self.cross_fade(&self.prev_tail, offset, out);
                offset
            };

            // Save second half as next overlap tail.
            let tail = (offset + self.half_frames) * 2;
            for (kept, sample) in self.prev_tail.iter_mut().zip(self.input.range(tail..)) {
                *kept = *sample;
            }
            self.mark(out.len() - before, self.passed + offset + self.half_frames);
            self.joint = Joint::Tail;

            // Advance input by `half_frames * speed` (preserving fractional
            // remainder). A fast step can end beyond the input held so far.
            let exact = self.half_frames as f64 * self.speed + self.advance_carry;
            self.skip_frames = exact.floor() as usize;
            self.advance_carry = exact - self.skip_frames as f64;
            self.skip_input();
        }
    }

    /// How much of the newest input to keep back for [`Self::finish`]. A step
    /// can pass over more than it plays, so one that runs too close to the end
    /// leaves no output for the last frames.
    pub fn reserve_frames(&self) -> usize {
        if self.is_bypassed() {
            return 0;
        }
        // After the longest step, at 3x, half a window of output is left.
        self.half_frames * 6 - self.needed_frames()
    }

    /// Play what is held and then `rest`, the last of the input, ending on its
    /// last frame. The whole output takes `input / speed`, except that ending
    /// at 1x keeps the alignment of [`Self::join_input`], and less than one
    /// and a half steps of input is never slowed down. Resets the scaler.
    pub fn finish(&mut self, rest: &[f32], out: &mut Vec<f32>) {
        if self.is_bypassed() && self.joint != Joint::Tail {
            self.process(rest, out);
            self.reset();
            return;
        }

        let before = out.len();
        self.marks.clear();
        self.input.extend(rest.iter().copied());
        self.skip_input();
        self.input.make_contiguous();
        let frames = self.input.len() / 2;
        let half = self.half_frames;
        // Borrow the overlap's storage, so ending a stream allocates nothing.
        let mut tail = std::mem::take(&mut self.prev_tail);
        if self.joint != Joint::Tail {
            // The input itself continues what 1x played, or starts the file.
            tail.clear();
            tail.extend(self.input.iter().take(half * 2));
        }
        tail.truncate(frames * 2);

        let mut left;
        if self.is_bypassed() {
            let reach = self.search_frames.min(frames - tail.len() / 2);
            left = frames - self.best_offset(&tail, 0, reach);
        } else {
            let mut at = self.advance_carry;
            left = (((frames as f64 - at) / self.speed).round() as usize).max(1);
            // Every step leaves at least half a step of output, and of tail,
            // for the end.
            let room = half + half / 2;
            while left >= room && frames >= room {
                let from = (at.max(0.0) as usize).min(frames - room);
                let reach = self.search_frames.min(frames - room - from);
                let offset = self.best_offset(&tail, from, reach);
                self.cross_fade(&tail, offset, out);
                let faded = offset + tail.len() / 2;
                let played = offset + half;
                out.extend(self.input.range(faded * 2..played * 2));
                self.mark(out.len() - before, self.passed + played);
                tail.clear();
                tail.extend(self.input.range(played * 2..).take(half * 2));
                at += half as f64 * self.speed;
                left -= half;
            }
        }

        // The rest of the output is the end of the input. The fade takes at
        // most half of it, so the last samples stay unaltered.
        left = left.min(frames);
        tail.truncate(left / 2 * 2);
        let start = frames - left;
        self.cross_fade(&tail, start, out);
        self.mark(out.len() - before, self.passed + start + tail.len() / 2);
        out.extend(self.input.range(start * 2 + tail.len()..));
        self.mark(out.len() - before, self.passed + frames);
        tail.resize(half * 2, 0.0);
        self.prev_tail = tail;
        self.reset();
    }

    /// `samples` of output since the call began end at input frame `input`.
    fn mark(&mut self, samples: usize, input: usize) {
        let output = samples / 2;
        if self.marks.last().map_or(0, |m| m.output) < output {
            self.marks.push(Mark { output, input });
        }
    }

    /// Input a step needs for its window and search.
    fn needed_frames(&self) -> usize {
        self.window_frames + self.search_frames + 1
    }

    fn is_bypassed(&self) -> bool {
        (self.speed - 1.0).abs() < 1e-3
    }

    /// Drop the input the last step passed over, as far as it has arrived.
    fn skip_input(&mut self) {
        let frames = self.skip_frames.min(self.input.len() / 2);
        self.input.drain(..frames * 2);
        self.passed += frames;
        self.skip_frames -= frames;
    }

    /// Return from scaled audio to 1x with one last cross-fade, then release
    /// everything held. Waits until the input covers the search and overlap.
    fn join_input(&mut self, out: &mut Vec<f32>) {
        if self.input.len() / 2 < self.search_frames + self.half_frames {
            return;
        }
        self.input.make_contiguous();
        let offset = self.best_offset(&self.prev_tail, 0, self.search_frames);
        self.cross_fade(&self.prev_tail, offset, out);
        let faded = offset + self.half_frames;
        self.mark(self.half_frames * 2, self.passed + faded);
        let plain = self.input.len() - faded * 2;
        self.passed += self.input.len() / 2;
        out.extend(self.input.drain(..).skip(faded * 2));
        self.mark(self.half_frames * 2 + plain, self.passed);
        self.joint = Joint::Input;
        // 1x keeps this lead. The next step takes it back, so repeated changes
        // do not add up.
        self.advance_carry -= offset as f64;
    }

    /// The input from `frame` on. Callers make `input` contiguous first.
    fn input_from(&self, frame: usize) -> &[[f32; 2]] {
        let (input, wrapped) = self.input.as_slices();
        debug_assert!(wrapped.is_empty());
        stereo(input).get(frame..).unwrap_or_default()
    }

    /// The input frame from `from` to `from + reach` that best continues as
    /// `tail`, using mono sum cross-correlation (stride 4 for speed).
    fn best_offset(&self, tail: &[f32], from: usize, reach: usize) -> usize {
        let mut best_offset = from;
        let mut best_score = f32::NEG_INFINITY;
        for offset in from..=from + reach {
            let mut dot = 0.0_f32;
            let mut energy = 1e-6_f32;
            let every_fourth = self.input_from(offset).iter().step_by(4);
            for ([tl, tr], [il, ir]) in stereo(tail).iter().step_by(4).zip(every_fourth) {
                let a = tl + tr;
                let b = il + ir;
                dot += a * b;
                energy += b * b;
            }
            let score = dot / energy.sqrt();
            if score > best_score {
                best_score = score;
                best_offset = offset;
            }
        }
        best_offset
    }

    /// Fade from all of `tail`, at most half a window, to the input at `offset`
    /// over half a Hann window.
    fn cross_fade(&self, tail: &[f32], offset: usize, out: &mut Vec<f32>) {
        let frames = tail.len() / 2;
        let pairs = stereo(tail).iter().zip(self.input_from(offset));
        for (f, ([tl, tr], [il, ir])) in pairs.enumerate() {
            let rise = self.hann.get(f * self.half_frames / frames);
            let w_in = rise.copied().unwrap_or(1.0);
            let w_prev = 1.0 - w_in;
            out.push(tl * w_prev + il * w_in);
            out.push(tr * w_prev + ir * w_in);
        }
    }
}
