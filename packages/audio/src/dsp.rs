#![forbid(unsafe_code)]
use std::f64::consts::PI;

#[path = "map.rs"]
pub mod map;

// Opt-in host experiment. Reuse the exact filters without exposing the DSP state via FFI.
#[cfg(feature = "buffered-prototype")]
#[path = "buffered_prototype.rs"]
pub mod buffered;

pub const SLICE: usize = 256;
const HISTORY: usize = 30;

#[derive(Default, Clone, Copy)]
struct Filter {
    b: [f64; 3],
    a: [f64; 2],
    x: [f64; 2],
    y: [f64; 2],
}

impl Filter {
    fn apply(&mut self, x: f64) -> f64 {
        let y = x * self.b[0] + self.x[0] * self.b[1] + self.x[1] * self.b[2]
            - self.y[0] * self.a[0]
            - self.y[1] * self.a[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        y
    }
}

#[derive(Clone, Copy, Default)]
pub struct Effects {
    pub normalize: bool,
    pub speech: u8,
    pub mono: bool,
    pub boost: bool,
}

#[derive(Clone, Copy)]
struct Channel {
    shelf: Filter,
    highpass: Filter,
    low: f32,
    high: f32,
}

pub struct Processor {
    pub rate: usize,
    pub channels: usize,
    state: [Channel; 2],
    energy: f64,
    count: usize,
    history: [f64; HISTORY],
    cursor: usize,
    gain: f64,
    target: f64,
    mapped: f64,
    step: f64,
    remaining: usize,
    blend: f64,
    started: bool,
    slew: f64,
    release: f64,
    limiter: f64,
    envelope: f32,
    low_alpha: f32,
    high_alpha: f32,
    attack: f32,
    decay: f32,
    kernel: [[f32; 12]; 3],
    prior: [[f32; 2]; 11],
    mix: f32,
    clarity: f32,
    smooth: f32,
}

impl Processor {
    pub fn new(rate: usize, channels: usize) -> Self {
        let hz = rate as f64;
        let pole = |time: f64| 1.0 - (-1.0 / (hz * time)).exp();
        // Bilinear transform of the K-weighting shelf and high pass at the actual PCM rate.
        let k = (PI * 1681.974450955533 / hz).tan();
        let q = 0.7071752369554196;
        let h = 10f64.powf(3.999843853973347 / 20.0);
        let b = h.powf(0.4996667741545416);
        let d = 1.0 + k / q + k * k;
        let shelf = Filter {
            b: [
                (h + b * k / q + k * k) / d,
                2.0 * (k * k - h) / d,
                (h - b * k / q + k * k) / d,
            ],
            a: [2.0 * (k * k - 1.0) / d, (1.0 - k / q + k * k) / d],
            ..Default::default()
        };
        let k = (PI * 38.13547087602444 / hz).tan();
        let q = 0.5003270373238773;
        let d = 1.0 + k / q + k * k;
        let highpass = Filter {
            b: [1.0, -2.0, 1.0],
            a: [2.0 * (k * k - 1.0) / d, (1.0 - k / q + k * k) / d],
            ..Default::default()
        };
        let mut kernel = [[0.0; 12]; 3];
        for (p, phase) in kernel.iter_mut().enumerate() {
            let mut total = 0.0;
            for (j, tap) in phase.iter_mut().enumerate() {
                let t = PI * (j as f64 - 5.0 - (p + 1) as f64 * 0.25);
                let w = t.sin() / t * (0.5 + 0.5 * (t / 6.0).cos());
                *tap = w as f32;
                total += w;
            }
            for tap in phase {
                *tap = (*tap as f64 / total) as f32;
            }
        }
        Self {
            rate,
            channels,
            state: [Channel {
                shelf,
                highpass,
                low: 0.0,
                high: 0.0,
            }; 2],
            energy: 0.0,
            count: 0,
            history: [0.0; HISTORY],
            cursor: 0,
            gain: 1.0,
            target: 1.0,
            mapped: 1.0,
            step: 0.,
            remaining: 0,
            blend: 0.,
            started: false,
            limiter: 1.0,
            slew: pole(0.32),
            release: pole(0.12),
            envelope: 0.0,
            low_alpha: (1.0 - (-2.0 * PI * 220.0 / hz).exp()) as f32,
            high_alpha: (1.0 - (-2.0 * PI * 4200.0 / hz).exp()) as f32,
            attack: pole(0.004) as f32,
            decay: pole(0.15) as f32,
            kernel,
            prior: [[0.0; 2]; 11],
            mix: 0.0,
            clarity: 0.0,
            smooth: pole(0.008) as f32,
        }
    }

    // Reject quiet windows rather than chasing room tone between phrases.
    fn measure(&mut self) {
        let energy = self.energy / self.count as f64;
        self.energy = 0.0;
        self.count = 0;
        if energy < 0.00002 || !energy.is_finite() {
            return;
        }
        if let Some(slot) = self.history.get_mut(self.cursor) {
            *slot = energy;
        }
        self.cursor = (self.cursor + 1) % HISTORY;
        let gate = self.history.iter().copied().fold(0.0, f64::max) * 0.05;
        let mut sum = 0.0;
        let mut n = 0;
        for &value in &self.history {
            if value >= gate {
                sum += value;
                n += 1;
            }
        }
        let lufs = -0.691 + 10.0 * (sum / n as f64).log10();
        let db = -16.0 - lufs;
        self.target = if db.abs() < 1.0 {
            1.0
        } else {
            10f64.powf(db.clamp(-18.0, 12.0) / 20.0)
        };
    }

    // One source-time ramp for the next render call. An already-playing
    // stream crossfades over 50 ms. A freshly reset seek starts at mapped gain.
    pub fn ramp(&mut self, from: f32, to: f32, frames: usize) {
        self.remaining = 0;
        if frames == 0 || ![from, to].iter().all(|g| (0.0..=4.).contains(g)) {
            return;
        }
        self.mapped = f64::from(from);
        self.step = f64::from(to - from) / frames as f64;
        self.remaining = frames;
        if !self.started {
            self.blend = 1.;
        }
    }

    // In-place planar or interleaved PCM. All scratch space is bounded independently
    // of the decoder's packet size. No allocations, locks or host calls in this loop.
    pub fn block(&mut self, left: &mut [f32], right: Option<&mut [f32]>, fx: Effects) {
        let ch = self.channels;
        let count = match (ch, &right) {
            (1, None) => left.len(),
            (2, Some(r)) if r.len() == left.len() => left.len(),
            (2, None) if left.len().is_multiple_of(2) => left.len() / 2,
            _ => return,
        };
        if count > SLICE {
            return;
        }

        // Every scratch frame has two slots. Mono uses only the first one.
        // Keep the history prefix even for packets shorter than 11 frames.
        let mut scratch = [[0f32; 2]; SLICE + 11];
        let Some(buffer) = scratch.get_mut(..count + 11) else {
            return;
        };
        let Some((history, frames)) = buffer.split_at_mut_checked(11) else {
            return;
        };
        history.copy_from_slice(&self.prior);
        if let Some(r) = right.as_deref() {
            for (dest, (&l, &r)) in frames.iter_mut().zip(left.iter().zip(r)) {
                *dest = [l, r];
            }
        } else if ch == 2 {
            frames.copy_from_slice(left.as_chunks::<2>().0);
        } else {
            for (dest, &v) in frames.iter_mut().zip(left.iter()) {
                dest[0] = v;
            }
        }

        for x in frames {
            self.mix += self.smooth * (fx.mono as u8 as f32 - self.mix);
            self.clarity += self.smooth * (fx.speech as f32 - self.clarity);
            let mid = 0.5 * (x[0] + x[1]);
            let mut peak = 0f32;
            for (state, v) in self.state.iter_mut().zip(x.iter_mut()).take(ch) {
                if ch == 2 {
                    *v += (mid - *v) * self.mix;
                }
                state.low += self.low_alpha * (*v - state.low);
                state.high += self.high_alpha * (*v - state.high);
                *v += self.clarity * (0.16 * (state.high - state.low) - 0.12 * state.low);
                peak = peak.max(v.abs());
            }
            self.envelope += (if peak > self.envelope {
                self.attack
            } else {
                self.decay
            }) * (peak - self.envelope);
            let comp = 1.0 + self.clarity * ((0.19 - self.envelope) * 1.3).clamp(-0.25, 0.30);
            self.gain += self.slew * ((if fx.normalize { self.target } else { 1.0 }) - self.gain);
            self.started = true;
            let active = fx.normalize && self.remaining > 0;
            let fade = 20. / self.rate as f64;
            self.blend = (self.blend + if active { fade } else { -fade }).clamp(0., 1.);
            let applied = self.gain + self.blend * (self.mapped - self.gain);
            if self.remaining > 0 {
                self.remaining -= 1;
                self.mapped += self.step;
            }
            for (state, v) in self.state.iter_mut().zip(x.iter_mut()).take(ch) {
                let value = (*v * comp) as f64;
                let weighted = state.highpass.apply(state.shelf.apply(value));
                self.energy += weighted * weighted;
                *v = (value
                    * applied
                    * if fx.boost && !fx.normalize {
                        1.9952623
                    } else {
                        1.0
                    }) as f32;
            }
            self.count += 1;
            if self.count >= self.rate / 10 {
                self.measure();
            }
        }

        // Each window contains eleven history samples and one new sample.
        // Both channels share a gain so the limiter preserves stereo balance.
        let mut peak = 0f32;
        for window in buffer.array_windows::<12>() {
            peak = peak.max(window[11][0].abs()).max(window[11][1].abs());
            for phase in &self.kernel {
                let mut l = 0.0f32;
                let mut r = 0.0f32;
                for (k, [a, b]) in phase.iter().zip(window) {
                    l += k * a;
                    r += k * b;
                }
                peak = peak.max(l.abs()).max(r.abs());
            }
        }
        if let Some(tail) = buffer.last_chunk::<11>() {
            self.prior = *tail;
        }
        let ceiling = if peak > 0.80 { 0.80 / peak as f64 } else { 1.0 };
        self.limiter = self.limiter.min(ceiling);
        let output = buffer.iter().skip(11).map(|[l, r]| {
            self.limiter += self.release * (ceiling - self.limiter);
            [
                (*l as f64 * self.limiter) as f32,
                (*r as f64 * self.limiter) as f32,
            ]
        });
        if let Some(right) = right {
            for ((l, r), [a, b]) in left.iter_mut().zip(right).zip(output) {
                *l = a;
                *r = b;
            }
        } else if ch == 2 {
            for (frame, values) in left.as_chunks_mut::<2>().0.iter_mut().zip(output) {
                *frame = values;
            }
        } else {
            for (v, [a, _]) in left.iter_mut().zip(output) {
                *v = a;
            }
        }
    }
}
