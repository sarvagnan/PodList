//! Experimental alternative to a long WSOLA crossfade for stable voiced speech.
//! No extra lookahead. Both channels use the same period and splice point.
type Frame = [f32; 2];

fn mono([l, r]: &Frame) -> f32 {
    l + r
}

pub(super) fn correlation(a: &[Frame], b: &[Frame]) -> f32 {
    let (mut aa, mut ab, mut bb) = (0., 0., 0.);
    for (x, y) in a.iter().zip(b).step_by(4) {
        let (x, y) = (mono(x), mono(y));
        aa += x * x;
        ab += x * y;
        bb += y * y;
    }
    // Normalization alone would accept the same pitch on either side
    // of a sharp level change. Apply the energy bound across the join too.
    if aa.max(bb) > 5. * aa.min(bb) {
        return 0.;
    }
    ab / (aa * bb + 1e-10).sqrt()
}

// Reject abrupt changes in energy (including attacks) and very quiet windows.
fn steady(input: &[Frame]) -> bool {
    let mut low = f32::MAX;
    let mut high = 0f32;
    for block in input.chunks_exact((input.len() / 4).max(1)) {
        let power = block.iter().map(|f| mono(f).powi(2)).sum::<f32>() / block.len() as f32;
        low = low.min(power);
        high = high.max(power);
    }
    low > 1e-6 && high < 5. * low
}

// Coarse search followed by sample resolution around the first strong peak.
// Integer multiples of the period are expected. Competing peaks are not.
fn period(input: &[Frame], rate: usize, threshold: f32) -> Option<usize> {
    if !steady(input) {
        return None;
    }
    let min = (rate / 350).max(4);
    let max = (rate / 85).min(input.len() / 2);
    let step = (rate / 12000).max(1);
    let score = |n| input.get(n..).map_or(-1., |rest| correlation(input, rest));
    let mut peak = None;
    let mut competing = -1f32;
    for lag in (min..=max).step_by(step) {
        let value = score(lag);
        if value < 0.72 || value < score(lag - step) || value <= score(lag + step) {
            continue;
        }
        match peak {
            None if value >= threshold => peak = Some(lag),
            Some(p) if lag.abs_diff(lag.div_ceil(p) * p).min(lag % p) <= p / 12 => {}
            _ => competing = competing.max(value),
        }
    }
    let peak = peak?;
    let lag = (peak - step..=peak + step).max_by(|a, b| score(*a).total_cmp(&score(*b)))?;
    (score(lag) > competing + 0.07).then_some(lag)
}

/// Distance from the start of the previous tail to the current search window
/// is known exactly. Choose a whole number of periods inside that window.
pub(super) fn join(
    tail: &[Frame],
    input: &[Frame],
    rate: usize,
    distance: usize,
    reach: usize,
    voiced: bool,
) -> Option<(usize, usize)> {
    let threshold = if voiced { 0.87 } else { 0.94 };
    let p = period(tail, rate, threshold)?;
    let q = period(input.get(..tail.len())?, rate, threshold)?;
    if p.abs_diff(q) > p / 25 {
        return None;
    }
    let pitch = (p + q).div_ceil(2);
    let mut offset = distance.next_multiple_of(pitch) - distance;
    let mut best = None;
    let mut confidence = threshold;
    while offset <= reach {
        let candidate = input.get(offset..offset + tail.len())?;
        let score = correlation(tail, candidate);
        if score > confidence && steady(candidate) {
            best = Some((offset, pitch));
            confidence = score;
        }
        offset += pitch;
    }
    let (center, pitch) = best?;
    // Rounding the period once per skipped cycle compounds the phase
    // error. Refine the actual splice over the accumulated rounding range.
    let radius = ((distance + center) / pitch).div_ceil(2);
    let mut aligned = center;
    for offset in center.saturating_sub(radius)..=(center + radius).min(reach) {
        let candidate = input.get(offset..offset + tail.len())?;
        let score = correlation(tail, candidate);
        if score > confidence && steady(candidate) {
            aligned = offset;
            confidence = score;
        }
    }
    Some((aligned, pitch))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tone(n: usize, pitch: f32) -> Vec<Frame> {
        (0..n)
            .map(|i| [(i as f32 * std::f32::consts::TAU / pitch).sin(); 2])
            .collect()
    }

    #[test]
    fn matching_pitch_cannot_mask_a_level_jump() {
        for (a, b) in [(0.01, 0.8), (0.8, 0.01)] {
            let scaled = |n, scale| {
                tone(n, 240.)
                    .into_iter()
                    .map(|[x, _]| [x * scale; 2])
                    .collect::<Vec<_>>()
            };
            let (tail, next) = (scaled(960, a), scaled(1280, b));
            for voiced in [false, true] {
                assert_eq!(join(&tail, &next, 48000, 1440, 320, voiced), None);
            }
        }
    }

    #[test]
    fn whole_period_or_fallback() {
        let tail = tone(960, 240.);
        let next = tone(1800, 240.);
        assert_eq!(
            join(
                &tail,
                next.get(121..).unwrap_or_default(),
                48000,
                1081,
                320,
                false
            ),
            Some((119, 240))
        );
        assert_eq!(join(&tail, &next, 48000, 1081, 50, false), None);
        assert_eq!(join(&tail, &tone(1280, 180.), 48000, 960, 320, true), None);
        let mut attack = next.clone();
        attack.iter_mut().take(280).for_each(|f| *f = [0.; 2]);
        assert_eq!(join(&tail, &attack, 48000, 960, 320, true), None);
        let mixed: Vec<_> = next
            .iter()
            .zip(tone(1800, 169.))
            .map(|(x, y)| [mono(x) + mono(&y); 2])
            .collect();
        assert_eq!(join(&mixed, &mixed, 48000, 960, 320, false), None);
    }
}
