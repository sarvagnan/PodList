// Generated tests run on the host. Miri runs the deterministic ABI cases
// separately so it needs neither OS randomness nor a property-test runtime.
#![forbid(unsafe_code)]
use super::*;
use proptest::prelude::*;
use timing::{resume, DROP, ONSET, QUIET};

proptest! {
    #[test]
    fn layouts_agree_and_peaks_stay_bounded(
        rate in 8_000usize..=192_000,
        samples in prop::collection::vec((-1f32..=1.0, -1f32..=1.0), 1..=SLICE),
        speech in 0i32..=2,
        normalize in any::<bool>(), mono in any::<bool>(), boost in any::<bool>(),
    ) {
        let mut planar = Processor::new(rate,2);
        let mut interleaved = Processor::new(rate,2);
        let fx = effects(normalize.into(), speech, mono.into(), boost.into());
        let (mut l,mut r): (Vec<_>,Vec<_>) = samples.iter().copied().unzip();
        let mut pcm: Vec<_> = samples.iter().flat_map(|&(a,b)|[a,b]).collect();
        // Several consecutive packets exercise the filter and peak history.
        for _ in 0..3 {
            planar.block(&mut l,Some(&mut r),fx);
            interleaved.block(&mut pcm,None,fx);
            for ((a,b),[x,y]) in l.iter().zip(&r).zip(pcm.as_chunks::<2>().0) {
                prop_assert_eq!((a,b),(x,y));
                prop_assert!(x.abs() <= 0.80001 && y.abs() <= 0.80001);
            }
        }
    }

    #[test]
    fn context_replay_is_bounded_and_order_independent(
        position in 0f64..=86400.0, elapsed in 0f64..=1800.0,
        age in 0f64..=20.0, drift in -0.4f64..=0.4,
        offsets in prop::collection::vec(-3f64..=16.0, 0..=64),
    ) {
        let floor = (position - age).max(0.);
        let paused = position + drift;
        let mut points: Vec<_> = offsets.iter().map(|&t|position-t).collect();
        let result = resume(elapsed,paused,position,floor,&points);
        let can_replay = elapsed >= 10. && (paused-position).abs() <= 0.25 && position-floor >= 0.5;
        prop_assert_eq!(result.is_some(),can_replay);
        if let Some(target) = result {
            prop_assert!(target >= floor && target >= position-12. && target <= position-0.5);
            points.reverse();
            // Ties may pick either equidistant boundary.
            let fallback = (position - if elapsed < 60. {2.} else if elapsed < 600. {5.} else {10.}).max(floor);
            let distance = (target-fallback).abs();
            prop_assert!(distance <= 1.5);
            prop_assert_eq!(resume(elapsed,paused,position,floor,&points).map(|t|(t-fallback).abs()),Some(distance));
        }
    }

    #[test]
    fn noise_floor_and_speech_transitions(
        windows in 1usize..=500, room in 0f64..=40.0,
        voice in 146f64..=32768.0, strength in 0i32..=3,
    ) {
        let mut d = Detector::default();
        for _ in 0..windows {
            let flags = d.window(room, room, strength);
            prop_assert_ne!(flags & QUIET,0);
            if strength == 0 { prop_assert_eq!(flags & DROP,0); }
        }
        let flags = d.window(voice,voice,strength);
        prop_assert_eq!(flags, if windows >= 16 {ONSET} else {0});
        prop_assert_eq!(d.quiet,0.);
    }
}
