//! Trim Silence, effects and speed on one PCM stream, for hosts that own their
//! decoder and output device. See RENDER.md for the contract with each host.
#![forbid(unsafe_code)]
use crate::dsp::{Effects, Processor, SLICE};
use crate::time_scale::Mark;
use crate::{PauseTrimmer, Run, WsolaTimeScaler};
use std::collections::VecDeque;

/// Consecutive output frames that play the source evenly from `start` to `end`
/// seconds. A pause removed between two pieces is a gap in source time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub frames: usize,
    pub start: f64,
    pub end: f64,
}

/// A stream renderer. After [`Renderer::new`] it does not allocate or lock.
pub struct Renderer {
    rate: usize,
    channels: usize,
    trim: i32,
    trimmer: PauseTrimmer,
    dsp: Processor,
    effects: Effects,
    /// Effects have run since the last reset. They then stay in the path, so
    /// that turning them off fades instead of jumping.
    engaged: bool,
    scaler: WsolaTimeScaler,
    kept: Vec<f32>,
    runs: Vec<Run>,
    /// The newest processed stereo audio. The scaler needs it for the ending.
    reserve: Vec<f32>,
    /// Stereo output. Frames before `read` have been taken.
    output: Vec<f32>,
    read: usize,
    clock: Clock,
    /// Source seconds of the first frame after the last reset.
    origin: f64,
    finished: bool,
}

impl Renderer {
    pub fn new(rate: usize, channels: usize) -> Option<Self> {
        if !(8_000..=192_000).contains(&rate) || !(1..=2).contains(&channels) {
            return None;
        }
        let mut scaler = WsolaTimeScaler::new(rate as u32, 0.5);
        // The largest reserve is at slow speeds. Allow room for the
        // reserve, the scaler input and the overlap played on top.
        let scaling = scaler.reserve_frames() * 3;
        scaler.set_speed(1.0);
        let released = rate / 100 * 7 + SLICE;
        // Half speed doubles everything one block can release.
        let burst = (released + scaling) * 2;
        Some(Self {
            rate,
            channels,
            trim: 0,
            trimmer: PauseTrimmer::new(rate, channels),
            dsp: Processor::new(rate, channels),
            effects: Effects::default(),
            engaged: false,
            scaler,
            kept: Vec::with_capacity(released * channels),
            runs: Vec::with_capacity(16),
            reserve: Vec::with_capacity((released + scaling) * 2),
            output: Vec::with_capacity((read_ahead(rate) + burst * 2) * 2),
            read: 0,
            clock: Clock {
                kept: VecDeque::with_capacity(64),
                pieces: VecDeque::with_capacity(1024),
                ..Clock::default()
            },
            origin: 0.0,
            finished: false,
        })
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    /// 0.5 to 3, for audio not yet processed. NaN counts as 1.
    pub fn set_speed(&mut self, speed: f64) {
        self.scaler.set_speed(speed);
    }

    /// Experimental pitch-aligned joins at 1.5× and above. Off by default.
    pub fn set_experimental_hybrid(&mut self, enabled: bool) {
        self.scaler.set_experimental_hybrid(enabled);
    }

    /// 1 to 3 as in [`PauseTrimmer::process`]. Anything else is off.
    pub fn set_trim(&mut self, strength: i32) {
        self.trim = strength;
    }

    pub fn set_effects(&mut self, effects: Effects) {
        self.effects = effects;
        self.engaged |= effects.normalize || effects.speech > 0 || effects.mono || effects.boost;
    }

    /// Discard everything held and continue from `position` source seconds.
    /// Speed, trim and effects stay as they are.
    pub fn reset(&mut self, position: f64) {
        self.trimmer.reset();
        self.dsp = Processor::new(self.rate, self.channels);
        self.engaged = false;
        self.set_effects(self.effects);
        self.scaler.reset();
        self.reserve.clear();
        self.output.clear();
        self.read = 0;
        self.clock.reset();
        self.origin = position;
        self.finished = false;
    }

    /// Process interleaved `input` and return how many of its frames were
    /// taken. Fewer than offered means that output waits to be read first.
    pub fn write(&mut self, input: &[f32]) -> usize {
        if self.finished {
            return 0;
        }
        self.compact();
        let mut taken = 0;
        let frames = input.len() / self.channels * self.channels;
        let input = input.get(..frames).unwrap_or_default();
        for block in input.chunks(SLICE * self.channels) {
            if self.waiting() >= read_ahead(self.rate) {
                break;
            }
            self.trimmer
                .process(block, self.trim, &mut self.kept, &mut self.runs);
            self.render();
            taken += block.len() / self.channels;
        }
        taken
    }

    /// End the stream. What is held becomes output that ends on the last frame.
    pub fn finish(&mut self) {
        if self.finished {
            return;
        }
        self.finished = true;
        self.compact();
        self.trimmer.drain(&mut self.kept, &mut self.runs);
        self.render();
        self.scaler.finish(&self.reserve, &mut self.output);
        self.reserve.clear();
        self.clock.record(self.scaler.marks());
    }

    /// Move the next piece into interleaved `out`, as far as it fits.
    pub fn read(&mut self, out: &mut [f32]) -> Option<Piece> {
        let channels = self.channels;
        let (piece, samples) = self.take(out.len() / channels)?;
        for (frame, sample) in out.chunks_exact_mut(channels).zip(samples) {
            for (out, v) in frame.iter_mut().zip(sample) {
                *out = *v;
            }
        }
        Some(piece)
    }

    /// The next piece, at most `limit` frames. Mono has two equal channels.
    pub(crate) fn take(&mut self, limit: usize) -> Option<(Piece, &[[f32; 2]])> {
        let mut piece = self.clock.take(limit)?;
        let seconds = |frames: f64| self.origin + frames / self.rate as f64;
        piece.start = seconds(piece.start);
        piece.end = seconds(piece.end);
        let from = self.read;
        self.read += piece.frames * 2;
        let samples = self.output.get(from..self.read).unwrap_or_default();
        Some((piece, samples.as_chunks::<2>().0))
    }

    /// Output frames ready to read.
    pub fn waiting(&self) -> usize {
        (self.output.len() - self.read) / 2
    }

    /// Source seconds of the next frame to read, or where the last one ended.
    pub fn position(&self) -> f64 {
        self.origin + self.clock.position() / self.rate as f64
    }

    /// The stream was finished and all of its output has been read.
    pub fn ended(&self) -> bool {
        self.finished && self.waiting() == 0
    }

    fn compact(&mut self) {
        self.output.drain(..self.read);
        self.read = 0;
    }

    /// Effects and speed for what the trimmer just decided.
    fn render(&mut self) {
        for run in self.runs.drain(..) {
            match run {
                Run::Kept(frames) => self.clock.keep(frames),
                Run::Removed(frames) => self.clock.remove(frames),
            }
        }
        if self.engaged {
            for packet in self.kept.chunks_mut(SLICE * self.channels) {
                self.dsp.block(packet, None, self.effects);
            }
        }
        if self.channels == 2 {
            self.reserve.append(&mut self.kept);
        } else {
            self.reserve
                .extend(self.kept.drain(..).flat_map(|v| [v, v]));
        }

        let held = self.scaler.reserve_frames() * 2;
        let ready = self.reserve.len().saturating_sub(held);
        // Small blocks, so that the scaler's own buffer never grows.
        for block in self.reserve.drain(..ready).as_slice().chunks(SLICE * 2) {
            self.scaler.process(block, &mut self.output);
            self.clock.record(self.scaler.marks());
        }
    }
}

/// Output frames that may wait before `write` stops, 100 ms.
fn read_ahead(rate: usize) -> usize {
    rate / 10
}

#[derive(Clone, Copy)]
struct Stretch {
    start: f64,
    end: f64,
}

/// Follows output frames back through the scaler and trimmer. All times are
/// input frames since the last reset.
#[derive(Default)]
struct Clock {
    /// Input the trimmer kept and the output has not reached yet.
    kept: VecDeque<Stretch>,
    pieces: VecDeque<Piece>,
    /// Input the trimmer has decided.
    decided: f64,
    /// Kept frames given to the scaler, and how many of them the output played.
    given: f64,
    played: f64,
    /// Where the last frame read ended.
    heard: f64,
}

impl Clock {
    fn reset(&mut self) {
        self.kept.clear();
        self.pieces.clear();
        self.decided = 0.0;
        self.given = 0.0;
        self.played = 0.0;
        self.heard = 0.0;
    }

    fn keep(&mut self, frames: usize) {
        let start = self.decided;
        self.decided += frames as f64;
        self.given += frames as f64;
        match self.kept.back_mut() {
            Some(last) if last.end == start => last.end = self.decided,
            _ => self.kept.push_back(Stretch {
                start,
                end: self.decided,
            }),
        }
    }

    fn remove(&mut self, frames: usize) {
        self.decided += frames as f64;
    }

    fn position(&self) -> f64 {
        self.pieces.front().map_or(self.heard, |p| p.start)
    }

    /// Add the output of one scaler call.
    fn record(&mut self, marks: &[Mark]) {
        let mut done = 0;
        for mark in marks {
            self.advance(mark.output - done, mark.input as f64);
            done = mark.output;
        }
    }

    /// `frames` more output frames reach kept frame `played`.
    fn advance(&mut self, frames: usize, played: f64) {
        let played = played.min(self.given).max(self.played);
        let total = played - self.played;
        self.played = played;
        let (mut used, mut done) = (0.0, 0);
        while let Some(front) = self.kept.front_mut() {
            let left = total - used;
            if left <= 1e-6 {
                break;
            }
            let start = front.start;
            let all = front.end - start <= left + 1e-6;
            let end = if all { front.end } else { start + left };
            front.start = end;
            if all {
                self.kept.pop_front();
            }
            used += end - start;
            // Whole output frames, so a pause falls between two of them.
            let until = (frames as f64 * used / total).round() as usize;
            // Rounding a one-frame sliver to zero would count kept
            // audio as a gap. Leave a frame on each side of the cut.
            let until = if frames - done >= 2 && total - used > 1e-6 {
                until.clamp(done + 1, frames - 1)
            } else {
                frames
            };
            self.push(Piece {
                frames: until - done,
                start,
                end,
            });
            done = until;
        }
        // An ending can stretch the last frame over rounding.
        let at = self.pieces.back().map_or(self.heard, |p| p.end);
        self.push(Piece {
            frames: frames - done,
            start: at,
            end: at,
        });
    }

    fn push(&mut self, piece: Piece) {
        if piece.frames == 0 {
            return;
        }
        if let Some(last) = self.pieces.back_mut() {
            let pace = |p: &Piece| (p.end - p.start) / p.frames as f64;
            if (last.end - piece.start).abs() < 1e-6 && (pace(last) - pace(&piece)).abs() < 1e-9 {
                last.frames += piece.frames;
                last.end = piece.end;
                return;
            }
        }
        self.pieces.push_back(piece);
    }

    fn take(&mut self, limit: usize) -> Option<Piece> {
        let front = self.pieces.front_mut().filter(|_| limit > 0)?;
        let mut piece = *front;
        if limit < front.frames {
            piece.end =
                front.start + (front.end - front.start) * limit as f64 / front.frames as f64;
            piece.frames = limit;
            front.start = piece.end;
            front.frames -= limit;
        } else {
            self.pieces.pop_front();
        }
        self.heard = piece.end;
        Some(piece)
    }
}
