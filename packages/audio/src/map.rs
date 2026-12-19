//! Source-time normalization for completed local downloads. No effect settings
//! or media bytes are stored in the map. One gain per 100 ms, capped at 24 h.
use super::Processor;
// Each point depends only on the preceding point, history and this bounded
// prefix of the future. The progressive prototype can publish identical gains.
pub(super) const AHEAD: usize = 15;
const FLOOR: f64 = 0.00002;
const LIMIT: usize = 24 * 36000;

#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub struct Record {
    pub(super) energy: f32,
    pub(super) peak: f32,
    pub(super) quiet: u16,
    pub(super) onsets: u16,
}

fn windows(records: &[Record]) -> impl Iterator<Item = f64> + '_ {
    records
        .windows(records.len().clamp(1, 4))
        .map(|window| window.iter().map(|r| f64::from(r.energy)).sum::<f64>() / window.len() as f64)
}

fn gain_db(energy: f64) -> f64 {
    (-16.0 + 0.691 - 10.0 * energy.log10()).clamp(-18., 12.)
}

fn correction(records: &[Record]) -> Option<f64> {
    let mean = |threshold| {
        let mut sum = 0.;
        let mut count = 0;
        for energy in windows(records).filter(|v| *v >= threshold) {
            sum += energy;
            count += 1;
        }
        (count > 0).then(|| sum / f64::from(count))
    };
    mean(FLOOR.max(mean(FLOOR)? * 0.1)).map(gain_db)
}

// Each block's two endpoints must leave 20% peak headroom. Also guard
// against a sustained loud entrance with a low crest factor. Allow accents
// up to 7 dB over target. Start the cut as late as a 2.5 dB/100 ms ramp permits.
fn ceiling(records: &[Record], i: usize) -> f64 {
    let mut limit = 12.0_f64;
    for (j, r) in records
        .iter()
        .take(i + AHEAD)
        .enumerate()
        .skip(i.saturating_sub(1))
    {
        let peak = 20.0 * (0.8 / f64::from(r.peak).max(0.001)).log10();
        let level = gain_db(f64::from(r.energy).max(FLOOR)) + 7.0;
        limit = limit.min(peak.min(level) + 2.5 * j.saturating_sub(i) as f64);
    }
    limit
}

pub(super) fn knot(records: &[Record], gains: &[f32]) -> f32 {
    let i = gains.len();
    let next = records.get(i..).unwrap_or_default();
    let upcoming = next.get(..12).unwrap_or(next);
    let previous = gains.last().map_or_else(
        || correction(upcoming).unwrap_or_default(),
        |g| 20.0 * f64::from(*g).log10(),
    );

    // Follow phrases rather than individual syllables. Hold through pauses.
    // When a whole upcoming phrase is softer, let the loudest 400 ms of
    // that phrase release the gain without waiting for old speech to expire.
    let recent = records
        .get(i.saturating_sub(19)..(i + 2).min(records.len()))
        .unwrap_or_default();
    let mut target = correction(recent).unwrap_or(previous);
    if next.first().is_some_and(|r| f64::from(r.energy) >= FLOOR) {
        let loudest = windows(upcoming).fold(FLOOR, f64::max);
        target = target.max(gain_db(loudest));
    }
    let delta = target - previous;
    // Ordinary changes are limited to 0.5 dB per 100 ms. Recover up to
    // twice as fast after a large drop, then ease into the new level.
    let recovery = (delta * 0.1).clamp(0.5, 1.);
    let db = previous + (delta * 0.22).clamp(-0.5, recovery);
    10_f64.powf(db.min(ceiling(records, i)) / 20.) as f32
}

pub struct Scan {
    filter: Processor,
    frames: usize,
    energy: f64,
    peak: f32,
    records: Vec<Record>,
    gains: Vec<f32>,
    pub input: [f32; 4096],
}

impl Scan {
    pub fn new(rate: usize, channels: usize) -> Self {
        Self {
            filter: Processor::new(rate, channels),
            frames: 0,
            energy: 0.,
            peak: 0.,
            records: Vec::new(),
            gains: Vec::new(),
            input: [0.; 4096],
        }
    }

    pub fn channels(&self) -> usize {
        self.filter.channels
    }

    pub fn push(&mut self, count: usize) -> bool {
        let channels = self.channels();
        if count == 0
            || count > self.input.len()
            || !count.is_multiple_of(channels)
            || !self.gains.is_empty()
        {
            return false;
        }
        for i in (0..count).step_by(channels) {
            if self.records.len() == LIMIT {
                return false;
            }
            let Some(frame) = self.input.get(i..i + channels) else {
                return false;
            };
            for (&sample, ch) in frame.iter().zip(&mut self.filter.state) {
                if !sample.is_finite() || sample.abs() > 16. {
                    return false;
                }
                let v = ch.highpass.apply(ch.shelf.apply(f64::from(sample)));
                self.energy += v * v;
                self.peak = self.peak.max(sample.abs());
            }
            self.frames += 1;
            // Fractional window lengths must not accumulate timing drift.
            let start = self.records.len() as u64 * self.filter.rate as u64;
            if self.frames as u64 == (start + self.filter.rate as u64) / 10 - start / 10 {
                self.close();
            }
        }
        true
    }

    fn close(&mut self) {
        self.records.push(Record {
            energy: (self.energy / self.frames as f64) as f32,
            peak: self.peak,
            ..Record::default()
        });
        self.frames = 0;
        self.energy = 0.;
        self.peak = 0.;
    }

    pub fn finish(&mut self) -> &[f32] {
        if self.frames > 0 {
            self.close();
        }
        if self.gains.is_empty() {
            self.gains.reserve(self.records.len());
            for _ in &self.records {
                self.gains.push(knot(&self.records, &self.gains));
            }
        }
        &self.gains
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(records: Vec<Record>) -> Vec<f32> {
        let mut scan = Scan::new(48000, 2);
        scan.records = records;
        scan.finish().to_vec()
    }

    fn speech(db: f32) -> Record {
        let energy = 10_f32.powf((-15.309 - db) / 10.);
        Record {
            energy,
            peak: energy.sqrt() * 1.5,
            ..Record::default()
        }
    }

    #[test]
    fn syllables_do_not_drive_the_gain() {
        let alternating = (0..100)
            .map(|i| speech(if i % 10 < 5 { 4. } else { -4. }))
            .collect();
        let gains = plan(alternating);
        // The initial estimate can enter fast recovery. Check the ordinary
        // step bound once the full history is available.
        for pair in gains.windows(2).skip(20) {
            if let [a, b] = pair {
                assert!((20. * (b / a).log10()).abs() <= 0.501);
            }
        }
        let settled = gains.iter().skip(20).copied();
        let high = settled.clone().fold(0., f32::max);
        let low = settled.fold(f32::INFINITY, f32::min);
        assert!(20. * (high / low).log10() < 1.);
    }

    #[test]
    fn loud_break_leaves_the_quiet_phrase_intact_and_recovers() {
        let quiet = speech(10.);
        let loud = speech(-5.);
        let records = [vec![quiet; 60], vec![loud; 60], vec![quiet; 60]].concat();
        let gains = plan(records.clone());
        let db = |i: usize| gains.get(i).map(|g| 20. * g.log10());
        assert!(db(55).is_some_and(|x| x > 9.9));
        assert!(db(80).is_some_and(|x| (x + 5.).abs() < 1.));
        assert!(db(150).is_some_and(|x| x > 9.));
        for (r, pair) in records.iter().zip(gains.windows(2)) {
            if let [a, b] = pair {
                assert!(r.peak * a.max(*b) <= 0.80001);
                assert!((-2.501..=1.001).contains(&(20. * (b / a).log10())));
            }
        }
    }

    #[test]
    fn silent_and_partial_recordings_are_finite() {
        assert!(plan(vec![]).is_empty());
        assert_eq!(plan(vec![Record::default(); 64]), vec![1.; 64]);
        let impulse = Record {
            energy: 0.01,
            peak: 1.,
            ..Record::default()
        };
        assert!(matches!(plan(vec![impulse]).as_slice(), [g] if *g > 0. && *g <= 0.8));
    }

    #[test]
    fn packet_size_does_not_change_gain_or_timing() {
        for (rate, channels) in [(11025, 1), (44100, 2), (48000, 2)] {
            let input = (0..rate * channels * 2)
                .map(|i| (i as f32 * 0.2).sin() * if i < rate * channels { 0.04 } else { 0.7 })
                .collect::<Vec<_>>();
            let render = |size| {
                let mut scan = Scan::new(rate, channels);
                for packet in input.chunks(size) {
                    if let Some(buf) = scan.input.get_mut(..packet.len()) {
                        buf.copy_from_slice(packet);
                    }
                    assert!(scan.push(packet.len()));
                }
                scan.finish().to_vec()
            };
            let gains = render(198);
            assert_eq!(gains, render(4096));
            assert_eq!(gains.len(), 20);
            assert!(gains.first() > gains.last());
        }
    }
}
