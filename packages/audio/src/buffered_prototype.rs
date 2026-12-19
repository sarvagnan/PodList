//! Host-only experiment. Input is already decoded 48 kHz stereo f32.
//! Both the map and the player use source frame numbers, even after skipping quiet frames.
#![forbid(unsafe_code)]
use super::{Effects, Processor, SLICE};
use crate::timing::{self, Detector, DROP, ONSET, QUIET};

pub const RATE: usize = 48_000;
pub const TICK: usize = RATE / 100;
pub const BLOCK: usize = 10 * TICK;
use super::map::knot;
pub use super::map::Record;
pub const AHEAD: usize = super::map::AHEAD;
pub const RECORD_BYTES: usize = 12;

impl Record {
    pub fn encode(self, out: &mut Vec<u8>) {
        out.extend(self.energy.to_le_bytes());
        out.extend(self.peak.to_le_bytes());
        out.extend(self.quiet.to_le_bytes());
        out.extend(self.onsets.to_le_bytes());
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let [a, b, c, d, e, f, g, h, i, j, k, l] = *bytes else {
            return None;
        };
        let r = Self {
            energy: f32::from_le_bytes([a, b, c, d]),
            peak: f32::from_le_bytes([e, f, g, h]),
            quiet: u16::from_le_bytes([i, j]),
            onsets: u16::from_le_bytes([k, l]),
        };
        (r.energy.is_finite()
            && r.energy >= 0.0
            && r.peak.is_finite()
            && r.peak >= 0.0
            && (r.quiet | r.onsets) < 1024
            && r.quiet & r.onsets == 0)
            .then_some(r)
    }
}

pub struct Analyzer {
    filters: Processor,
    detector: Detector,
    record: Record,
    frames: usize,
    weighted: f64,
    power: f64,
    peak: f64,
}

impl Default for Analyzer {
    fn default() -> Self {
        Self {
            filters: Processor::new(RATE, 2),
            detector: Detector::default(),
            record: Record::default(),
            frames: 0,
            weighted: 0.,
            power: 0.,
            peak: 0.,
        }
    }
}

impl Analyzer {
    // Packet boundaries do not have to align with analysis windows.
    pub fn push(&mut self, pcm: &[[f32; 2]], mut publish: impl FnMut(Record)) {
        for frame in pcm {
            for (&v, ch) in frame.iter().zip(&mut self.filters.state) {
                let v = f64::from(v);
                let k = ch.highpass.apply(ch.shelf.apply(v));
                self.weighted += k * k;
                self.power += v * v;
                self.peak = self.peak.max(v.abs());
            }
            self.frames += 1;
            if self.frames.is_multiple_of(TICK) {
                self.close_tick(TICK);
                if self.frames == BLOCK {
                    publish(self.take());
                }
            }
        }
    }

    fn close_tick(&mut self, frames: usize) {
        let mask = 1 << ((self.frames - 1) / TICK);
        let rms = (self.power / (frames * 2) as f64).sqrt();
        let flags = self.detector.window(rms * 32768., self.peak * 32768., 0);
        if flags & QUIET != 0 {
            self.record.quiet |= mask;
        }
        if flags & ONSET != 0 {
            self.record.onsets |= mask;
        }
        self.record.peak = self.record.peak.max(self.peak as f32);
        self.peak = 0.;
        self.power = 0.;
    }

    fn take(&mut self) -> Record {
        self.record.energy = (self.weighted / self.frames as f64) as f32;
        self.frames = 0;
        self.weighted = 0.;
        std::mem::take(&mut self.record)
    }

    pub fn finish(mut self) -> Option<Record> {
        let tail = self.frames % TICK;
        if tail != 0 {
            self.close_tick(tail);
        }
        (self.frames != 0).then(|| self.take())
    }
}

#[derive(Default)]
pub struct Plan {
    pub records: Vec<Record>,
    gains: Vec<f32>,
}

impl Plan {
    // Only publish stable gains. An underrun must not treat an unfinished prefix as EOF.
    pub fn append(&mut self, r: Record) {
        self.records.push(r);
        if self.records.len() >= AHEAD {
            self.gains.push(knot(&self.records, &self.gains));
        }
    }

    pub fn finish(&mut self) {
        while self.gains.len() < self.records.len() {
            self.gains.push(knot(&self.records, &self.gains));
        }
        if let Some(&last) = self.gains.last() {
            self.gains.push(last);
        }
    }

    pub fn ready(&self, frame: usize) -> bool {
        frame / BLOCK + 1 < self.gains.len()
    }

    fn gain(&self, frame: usize) -> Option<f32> {
        let [a, b] = self.gains.get(frame / BLOCK..)?.first_chunk::<2>()?;
        Some(a + (b - a) * ((frame % BLOCK) as f32 / BLOCK as f32))
    }

    pub fn boundaries(&self) -> Vec<f64> {
        self.records
            .iter()
            .enumerate()
            .filter(|(_, r)| r.onsets != 0)
            .map(|(i, r)| (i * 10 + r.onsets.trailing_zeros() as usize) as f64 / 100. - 0.08)
            .filter(|t| *t >= 0.)
            .collect()
    }

    pub fn resume(&self, elapsed: f64, position: f64, floor: f64) -> Option<f64> {
        timing::resume(elapsed, position, position, floor, &self.boundaries())
    }

    pub fn skips(&self, strength: i32) -> Vec<usize> {
        // Reuse the existing cadence on the cached classifications. Keep 80 ms
        // before every onset so that even a context replay starts on retained PCM.
        let mut cadence = Detector::default();
        let mut drops = Vec::new();
        for (i, r) in self.records.iter().enumerate() {
            for tick in 0..10 {
                let level = if r.quiet & (1 << tick) != 0 {
                    0.
                } else {
                    32768.
                };
                if cadence.window(level, level, strength) & DROP != 0 {
                    drops.push((i * 10 + tick - 8) * TICK);
                }
            }
        }
        drops
    }
}

// Render a contiguous source interval. A seek starts a new renderer at the requested
// frame. Misses use the normal online processor, with a short blend at map handoff.
pub struct Renderer {
    live: Processor,
    mapped: Processor,
    mix: f32,
    last_gain: f32,
    pub misses: usize,
}

impl Renderer {
    pub fn new(ready: bool) -> Self {
        Self {
            live: Processor::new(RATE, 2),
            mapped: Processor::new(RATE, 2),
            mix: if ready { 1. } else { 0. },
            last_gain: 1.,
            misses: 0,
        }
    }

    pub fn render(&mut self, plan: &Plan, start: usize, pcm: &mut [[f32; 2]]) {
        // End limiter slices at each 100 ms boundary even when the full
        // recording is available. The worker delivers whole 100 ms blocks.
        let mut offset = start;
        let mut remaining = pcm;
        while !remaining.is_empty() {
            let n = remaining.len().min(SLICE).min(BLOCK - offset % BLOCK);
            let (frames, rest) = remaining.split_at_mut(n);
            remaining = rest;
            let mut dry = [[0.; 2]; SLICE];
            let Some(online) = dry.get_mut(..frames.len()) else {
                return;
            };
            if self.mix < 1. || !plan.ready(offset + frames.len() - 1) {
                online.copy_from_slice(frames);
                self.live.block(
                    online.as_flattened_mut(),
                    None,
                    Effects {
                        normalize: true,
                        ..Effects::default()
                    },
                );
            }
            for (j, frame) in frames.iter_mut().enumerate() {
                if let Some(g) = plan.gain(offset + j) {
                    self.last_gain = g;
                } else {
                    self.misses += 1;
                }
                for v in frame {
                    *v *= self.last_gain;
                }
            }
            self.mapped
                .block(frames.as_flattened_mut(), None, Effects::default());
            for (j, (frame, other)) in frames.iter_mut().zip(online).enumerate() {
                let dir = if plan.ready(offset + j) { 1. } else { -1. };
                self.mix = (self.mix + dir / 2400.).clamp(0., 1.);
                for (v, x) in frame.iter_mut().zip(other) {
                    *v = *v * self.mix + *x * (1. - self.mix);
                }
            }
            offset += n;
        }
    }
}

// Benchmark the shipping online normalizer using the same 100 ms source
// packets and 256-frame DSP slices as mapped rendering.
pub fn render_online(pcm: &mut [[f32; 2]]) {
    let mut processor = Processor::new(RATE, 2);
    for block in pcm.chunks_mut(BLOCK) {
        for chunk in block.chunks_mut(SLICE) {
            processor.block(
                chunk.as_flattened_mut(),
                None,
                Effects {
                    normalize: true,
                    ..Effects::default()
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn analyze(pcm: &[[f32; 2]]) -> Plan {
        let mut a = Analyzer::default();
        let mut plan = Plan::default();
        for packet in pcm.chunks(257) {
            a.push(packet, |r| plan.append(r));
        }
        if let Some(tail) = a.finish() {
            plan.append(tail);
        }
        plan.finish();
        plan
    }

    #[test]
    fn cached_decisions_keep_source_time_and_the_onset_guard() {
        let mut pcm = vec![[0., 0.]; 2 * RATE];
        pcm.extend(vec![[0., 0.01]; RATE + 17]);
        let plan = analyze(&pcm);
        assert_eq!(plan.records.len(), 31);
        assert!(plan.ready(pcm.len() - 1));
        assert_eq!(plan.boundaries(), vec![1.92]);
        assert_eq!(plan.resume(15., 4., 0.), Some(1.92));
        assert_eq!(plan.resume(15., 4., 2.), Some(2.));
        for (strength, expected) in [(0, 0), (1, 48), (2, 82), (3, 118)] {
            let skips = plan.skips(strength);
            assert_eq!(skips.len(), expected);
            assert!(skips
                .iter()
                .all(|&i| i >= 8 * TICK && i + TICK <= 2 * RATE - 8 * TICK));
        }
    }

    #[test]
    fn seek_beyond_coverage_plays_online_then_joins_without_waiting() {
        let mut a = Analyzer::default();
        let mut plan = Plan::default();
        let block = vec![[0.05, -0.05]; BLOCK];
        for _ in 0..20 {
            a.push(&block, |r| plan.append(r));
        }
        let start = RATE * 3;
        assert!(!plan.ready(start));
        let mut player = Renderer::new(plan.ready(start));
        let mut out = block.clone();
        player.render(&plan, start, &mut out);
        assert_eq!(player.misses, BLOCK);
        assert_eq!(out, block);
        for _ in 0..40 {
            a.push(&block, |r| plan.append(r));
        }
        let mut next = block;
        player.render(&plan, start + BLOCK, &mut next);
        assert_eq!(player.misses, BLOCK);
        assert_eq!(player.mix, 1.);
        assert!(next.windows(2).all(|w| match w {
            [a, b] => (a[0] - b[0]).abs() < 0.001,
            _ => false,
        }));
    }

    #[test]
    fn map_roundtrip_rejects_partial_and_invalid_records() {
        let mut data = Vec::new();
        let r = Record {
            energy: 0.012,
            peak: 0.81,
            quiet: 7,
            onsets: 8,
        };
        r.encode(&mut data);
        assert_eq!(Record::decode(&data), Some(r));
        assert_eq!(Record::decode(&[0; 11]), None);
        assert_eq!(Record::decode(&[255; 12]), None);
    }
}
