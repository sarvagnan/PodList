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
    rate: usize,
    hybrid: bool,
    voiced: bool,
    tail_start: usize,
    window_frames: usize,
    half_frames: usize,
    search_frames: usize,
    hann: Vec<f32>,
    speed: f64,
    input: VecDeque<f32>,
    prev_tail: Vec<f32>,
    joint: Joint,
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
            rate: sample_rate as usize,
            hybrid: false,
            voiced: false,
            tail_start: 0,
            window_frames,
            half_frames,
            search_frames,
            hann,
            speed: usable(speed),
            input: VecDeque::with_capacity(window_frames * 8),
            prev_tail: vec![0.0; half_frames * 2],
            joint: Joint::Silence,
            advance_carry: 0.0,
            passed: 0,
            marks: Vec::with_capacity(64),
        }
    }

    /// Opt in to short pitch-synchronous joins on confident fast speech.
    /// Off by default. The choice survives seeks, the pitch history does not.
    pub fn set_experimental_hybrid(&mut self, enabled: bool) {
        self.hybrid = enabled;
        self.voiced = false;
    }

    pub fn set_speed(&mut self, speed: f64) {
        self.voiced = false;
        self.speed = usable(speed);
    }

    pub fn speed(&self) -> f64 {
        self.speed
    }

    pub fn reset(&mut self) {
        self.input.clear();
        self.prev_tail.resize(self.half_frames * 2, 0.0);
        self.prev_tail.fill(0.0);
        self.joint = Joint::Silence;
        self.advance_carry = 0.0;
        self.voiced = false;
        self.tail_start = 0;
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
        if self.is_bypassed() {
            self.join_input(out);
            return;
        }

        self.input.make_contiguous();
        let step = self.step_frames();
        let needed_frames = self.needed_frames();
        while self.input.len() / 2 >= needed_frames {
            self.complete_tail();
            let overlap = self.prev_tail.get(..step * 2).unwrap_or_default();
            let exact = step as f64 * self.speed + self.advance_carry;
            let hop = exact.floor() as usize;
            let offset = if self.joint == Joint::Input {
                // The input itself continues what 1x played.
                out.extend(self.input.range(..step * 2));
                0
            } else if let Some(offset) = self.attack_offset(0, hop) {
                self.voiced = false;
                self.cross_fade(overlap, offset, out);
                offset
            } else {
                let join = if self.hybrid && self.speed >= 1.5 && self.joint == Joint::Tail {
                    crate::hybrid::join(
                        stereo(overlap),
                        self.input_from(0),
                        self.rate,
                        self.passed.saturating_sub(self.tail_start),
                        self.search_frames,
                        self.voiced,
                    )
                } else {
                    None
                };
                self.voiced = join.is_some();
                if let Some((offset, pitch)) = join {
                    // Preserve the unblended material on either side of a one-period splice.
                    let start = (step - pitch) / 2;
                    out.extend(self.prev_tail.iter().take(2 * start));
                    // Each unblended side advances at 1x. Only the splice
                    // crosses the skipped source time.
                    self.mark(out.len() - before, self.tail_start + start);
                    let fade = self
                        .prev_tail
                        .get(2 * start..2 * (start + pitch))
                        .unwrap_or_default();
                    self.cross_fade(fade, offset + start, out);
                    self.mark(out.len() - before, self.passed + offset + start + pitch);
                    out.extend(
                        self.input
                            .range(2 * (offset + start + pitch)..2 * (offset + step)),
                    );
                    offset
                } else {
                    let offset = self.match_step(overlap, hop);
                    self.cross_fade(overlap, offset, out);
                    offset
                }
            };

            self.tail_start = self.passed + offset + step;
            // An attack late in the hop can put part of the next tail
            // beyond this packet. Complete it before the next join.
            self.prev_tail.clear();
            self.prev_tail.extend(
                self.input
                    .range((offset + step) * 2..)
                    .take(self.half_frames * 2),
            );
            self.mark(out.len() - before, self.passed + offset + step);
            self.joint = Joint::Tail;

            // Preserve the fractional remainder across steps.
            self.advance_carry = exact - hop as f64;
            self.input.drain(..hop * 2);
            self.passed += hop;
        }
    }

    /// Source frames still waiting for a step, excluding the caller's
    /// separate end reserve. A longer hop can borrow from that reserve.
    pub fn buffered_frames(&self) -> usize {
        self.input.len() / 2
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
        self.input.make_contiguous();
        let frames = self.input.len() / 2;
        let half = self.step_frames();
        self.complete_tail();
        // Borrow the overlap's storage, so ending a stream allocates nothing.
        let mut tail = std::mem::take(&mut self.prev_tail);
        if self.joint != Joint::Tail {
            // The input itself continues what 1x played, or starts the file.
            tail.clear();
            tail.extend(self.input.iter().take(half * 2));
        }
        tail.truncate(frames.min(half) * 2);

        let mut left;
        if self.is_bypassed() {
            let reach = self.search_frames.min(frames - tail.len() / 2);
            left = frames - self.best_offset(&tail, 0, reach);
        } else {
            let mut at = self.advance_carry;
            left = (((frames as f64 - at) / self.speed).round() as usize).max(1);
            // Even at the shorter step, reserve half a standard overlap
            // for the ending (normally a 5 ms fade and 5 ms unaltered).
            let room = half + self.half_frames / 2;
            while left >= room && frames >= room {
                let from = (at.max(0.0) as usize).min(frames - room);
                let reach = self.search_frames.min(frames - room - from);
                let hop = ((half as f64 * self.speed) as usize).min(frames - from - half / 2);
                let offset = self
                    .attack_offset(from, hop)
                    .unwrap_or_else(|| self.best_offset(&tail, from, reach));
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
        tail.resize(self.half_frames * 2, 0.0);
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

    fn complete_tail(&mut self) {
        let missing = self.half_frames * 2 - self.prev_tail.len();
        if missing > 0 {
            let skip = self.tail_start + self.prev_tail.len() / 2 - self.passed;
            self.prev_tail
                .extend(self.input.iter().skip(skip * 2).take(missing));
        }
    }

    // The attack scan ends half a step past the hop. Keep that within
    // 50 ms, including at low sample rates.
    fn step_frames(&self) -> usize {
        let ms = if self.speed > 2.5 {
            12
        } else if self.speed > 2.0 {
            16
        } else {
            20
        };
        (self.rate * ms / 1000).clamp(1, self.half_frames)
    }

    fn needed_frames(&self) -> usize {
        let step = self.step_frames();
        let hop = (step as f64 * self.speed).ceil() as usize;
        (self.window_frames + self.search_frames + 1).max(hop + step / 2)
    }

    /// Each hop owns the region between the midpoints of two successive
    /// fades. Place an isolated attack at full gain where possible. Bound the
    /// shift so that the next window can continue without moving backwards.
    fn attack_offset(&self, from: usize, hop: usize) -> Option<usize> {
        let half = self.step_frames();
        if self.speed < 1.5 || hop <= half {
            return None;
        }
        let span = self.input_from(from + half / 2).get(..hop)?;
        let (mut peak, mut at, mut power) = (0.0, 0, 0.0);
        for (i, [l, r]) in span.iter().enumerate() {
            let level = l * l + r * r;
            power += level;
            if level > peak {
                peak = level;
                at = i;
            }
        }
        // High crest factor separates short, sharp sounds from sustained
        // vowels. Measure channel power separately to keep side-only attacks.
        if peak <= 1e-7 || peak * hop as f32 <= 16.0 * power {
            return None;
        }
        // A steady centered voice may mask an isolated stereo difference
        // transient. Accept isolation in the side signal too, but only if
        // that signal accounts for most of the peak.
        let side = |[l, r]: &[f32; 2]| (l - r).powi(2) * 0.5;
        let side_peak = side(span.get(at)?);
        let radius = self.rate / 250;
        let mut outside = span
            .iter()
            .enumerate()
            .filter(|(i, _)| i.abs_diff(at) > radius);
        if outside
            .clone()
            .any(|(_, [l, r])| l * l + r * r > peak * 0.01)
            && (side_peak < peak * 0.5 || outside.any(|(_, f)| side(f) > side_peak * 0.01))
        {
            return None;
        }
        Some(from + at.saturating_sub(half / 2).min(hop - half))
    }

    fn is_bypassed(&self) -> bool {
        (self.speed - 1.0).abs() < 1e-3
    }

    /// Return from scaled audio to 1x with one last cross-fade, then release
    /// everything held. Waits until the input covers the search and overlap.
    fn join_input(&mut self, out: &mut Vec<f32>) {
        if self.input.len() / 2 < self.search_frames + self.half_frames {
            return;
        }
        self.input.make_contiguous();
        self.complete_tail();
        // A low-pitch match may extend past the usual 1x search. Don't
        // release input needed to complete that fade in the next packet.
        if self.prev_tail.len() < self.half_frames * 2 {
            return;
        }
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

    // Low voices may need a whole period beyond the normal search.
    // Only extend a match pinned to a search boundary, and only accept
    // highly periodic material. Use the same lookahead for every block.
    fn match_step(&self, tail: &[f32], hop: usize) -> usize {
        let near = self.best_offset(tail, 0, self.search_frames);
        if self.speed < 1.5
            || self.joint != Joint::Tail
            || (near != 0 && near != self.search_frames)
        {
            return near;
        }
        let tail = stereo(tail);
        let score = |at| crate::hybrid::correlation(tail, self.input_from(at));
        let mut best = score(near).max(0.98);
        if best >= 0.99999 {
            return near;
        }
        let limit = (self.rate / 75)
            .min(hop)
            .min(self.needed_frames() - tail.len());
        let stride = (self.rate / 8000).max(1);
        let mut center = near;
        for at in (self.search_frames + 1..=limit).step_by(stride) {
            let value = score(at);
            if value > best {
                best = value;
                center = at;
            }
        }
        if center == near {
            return near;
        }
        let start = center.saturating_sub(stride);
        let end = (center + stride).min(limit);
        self.best_offset(tail.as_flattened(), start, end - start)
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

#[cfg(test)]
mod hybrid_tests {
    use super::*;

    #[test]
    fn fast_joins_are_opt_in_and_block_independent() {
        // Miri can exercise several joins at each speed in 200 ms of 8 kHz audio.
        check_fast_joins(8_000, 1_600);
        #[cfg(not(miri))]
        check_fast_joins(48_000, 48_000);
    }

    fn check_fast_joins(rate: u32, frames: usize) {
        let period = rate as f32 / 200.;
        let input: Vec<_> = (0..frames)
            .flat_map(|i| {
                let value =
                    (i as f32 * 2. * PI / period).sin() * (0.5 + i as f32 / (2.5 * frames as f32));
                [value, value * 0.8]
            })
            .collect();
        // Miri can round cos() differently on each call. Compare runs with
        // the same Hann window; finish resets the stream between runs.
        let mut scaler = WsolaTimeScaler::new(rate, 1.);
        assert!(!scaler.hybrid);
        let mut run = |speed, block, hybrid| {
            scaler.set_speed(speed);
            scaler.set_experimental_hybrid(hybrid);
            let mut out = Vec::new();
            let keep = scaler.reserve_frames() * 2;
            let (body, end) = input.split_at(input.len() - keep);
            let mut used = false;
            for piece in body.chunks(block) {
                scaler.process(piece, &mut out);
                used |= scaler.voiced;
                assert!(scaler
                    .marks()
                    .windows(2)
                    .all(|p| p.first().map(|m| m.input) < p.last().map(|m| m.input)));
            }
            scaler.finish(end, &mut out);
            assert!(!scaler.voiced);
            (out, used)
        };
        assert_eq!(run(1., 1024, true), (input.clone(), false));
        assert_eq!(run(1.25, 1024, true), run(1.25, 1024, false));
        for speed in [1.5, 2., 2.5, 3.] {
            let (baseline, used) = run(speed, 512, false);
            assert!(!used);
            let (out, used) = run(speed, 512, true);
            assert!(used && out != baseline);
            assert_eq!(out.len(), baseline.len());
            assert_eq!(out, run(speed, 3666, true).0);
        }
    }
}
