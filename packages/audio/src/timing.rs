#![forbid(unsafe_code)]
// All levels use the same 10 ms windows. Energy and peak are in signed PCM16
// units, measured before filtering, gain or channel mixing.
#[repr(C)]
pub struct Detector {
    pub floor: f64,
    pub quiet: f64,
}

pub const QUIET: i32 = 1;
pub const DROP: i32 = 2;
pub const ONSET: i32 = 4;

impl Default for Detector {
    fn default() -> Self {
        Self {
            floor: 32.0,
            quiet: 0.0,
        }
    }
}

impl Detector {
    pub fn window(&mut self, rms: f64, peak: f64, strength: i32) -> i32 {
        if rms < 130.0 {
            self.floor += (rms - self.floor) * if rms < self.floor { 0.15 } else { 0.035 };
        }
        let limit = (self.floor * 2.4).clamp(42.0, 145.0);
        if peak > limit * 3.5 || rms > limit || !rms.is_finite() {
            let onset = self.quiet >= 16.0;
            self.quiet = 0.0;
            return if onset { ONSET } else { 0 };
        }
        self.quiet += 1.0;
        let tick = self.quiet as u64;
        let drop = match strength {
            1 => tick > 55 && tick.is_multiple_of(3),
            2 => tick > 36 && tick.is_multiple_of(2),
            3 => tick > 24 && !tick.is_multiple_of(3),
            _ => false,
        };
        QUIET | if drop { DROP } else { 0 }
    }

    // Fixed-size output callbacks cannot remove frames. Their transports
    // accelerate while the same detector is inside the compressible region.
    fn factor(&self, strength: i32) -> f64 {
        match strength {
            1 if self.quiet > 55.0 => 1.5,
            2 if self.quiet > 36.0 => 2.0,
            3 if self.quiet > 24.0 => 3.0,
            _ => 1.0,
        }
    }
}

#[derive(Default)]
pub struct Analysis {
    detector: Detector,
    count: usize,
    peak: f64,
    energy: f64,
    pub onset: Option<f64>,
    pub since: Option<f64>,
}

impl Analysis {
    pub fn inspect(
        &mut self,
        left: &[f32],
        right: Option<&[f32]>,
        channels: usize,
        rate: usize,
        start: f64,
        strength: i32,
    ) -> f64 {
        if !(1..=2).contains(&channels)
            || rate < 100
            || right.is_some_and(|r| channels != 2 || r.len() != left.len())
        {
            return 1.0;
        }
        let mut right_samples = right.into_iter().flatten();
        let stride = if right.is_some() { 1 } else { channels };
        let window = rate / 100;
        for (i, frame) in left.chunks_exact(stride).enumerate() {
            for &sample in frame.iter().chain(right_samples.next()) {
                let v = sample as f64 * 32768.0;
                self.peak = self.peak.max(v.abs());
                self.energy += v * v;
            }
            self.count += 1;
            if self.count == window {
                let rms = (self.energy / (window * channels) as f64).sqrt();
                let flags = self.detector.window(rms, self.peak, strength);
                self.count = 0;
                self.energy = 0.0;
                self.peak = 0.0;
                let end = start + (i + 1) as f64 / rate as f64;
                if flags & ONSET != 0 {
                    self.onset = Some(end - window as f64 / rate as f64 - 0.08);
                }
                if self.detector.factor(strength) > 1.0 {
                    self.since.get_or_insert(end);
                } else {
                    self.since = None;
                }
            }
        }
        self.detector.factor(strength)
    }
}

pub fn resume(
    elapsed: f64,
    paused: f64,
    position: f64,
    floor: f64,
    boundaries: &[f64],
) -> Option<f64> {
    if ![elapsed, paused, position, floor]
        .iter()
        .all(|v| v.is_finite())
        || (paused - position).abs() > 0.25
        || elapsed < 10.0
    {
        return None;
    }
    let offset = if elapsed < 60.0 {
        2.0
    } else if elapsed < 600.0 {
        5.0
    } else {
        10.0
    };
    let fallback = (position - offset).max(floor).max(0.0);
    if position - fallback < 0.5 {
        return None;
    }
    let first = (position - 12.0).max(floor).max(0.0);
    Some(
        boundaries
            .iter()
            .copied()
            .filter(|&t| t >= first && t <= position - 0.5 && (t - fallback).abs() <= 1.5)
            .min_by(|a, b| (a - fallback).abs().total_cmp(&(b - fallback).abs()))
            .unwrap_or(fallback),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resume_obeys_seek_intro_and_chapter_boundaries() {
        assert_eq!(resume(9.999, 35., 35., 0., &[]), None);
        assert_eq!(resume(600., 35., 35.26, 0., &[]), None);
        assert_eq!(resume(60., 35., 35., 28., &[27., 30.22, 31.]), Some(30.22));
        assert_eq!(resume(600., 35., 35., 31., &[30.99]), Some(31.));
        assert_eq!(resume(10., 35., 35., 0., &[]), Some(33.));
        assert_eq!(resume(600., 35., 35., 34.6, &[]), None);
    }
    #[test]
    fn planar_and_interleaved_quiet_intervals_match() {
        for (level, expected) in [(0, 1.0), (1, 1.5), (2, 2.0), (3, 3.0)] {
            for planar in [true, false] {
                let mut analysis = Analysis::default();
                let mut block = |i, signal| {
                    // One 10 ms window at the lowest supported sample rate.
                    let frame = [[0f32, signal]; 80];
                    let right = [signal; 80];
                    let (l, r) = if planar {
                        (&[0.0; 80][..], Some(&right[..]))
                    } else {
                        (frame.as_flattened(), None)
                    };
                    analysis.inspect(l, r, 2, 8000, i as f64 * 0.01, level)
                };
                for i in 0..16 {
                    assert_eq!(block(i, 0.), 1.0);
                }
                for i in 16..60 {
                    block(i, 0.);
                }
                assert_eq!(block(60, 0.), expected);
                assert_eq!(block(61, 0.01), 1.0);
                assert!(analysis.onset.is_some_and(|t| (t - 0.53).abs() < 0.00001));
            }
        }
    }
}
