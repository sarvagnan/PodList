// Small finite domains keep the floating-point proofs reproducible in CI.
// Each harness invokes the production decision, including its guards.
use crate::timing::{resume, Detector, DROP, ONSET, QUIET};

#[kani::proof]
fn quiet_window_cannot_drop_early_or_when_off() {
    let prior: u8 = kani::any();
    let strength: u8 = kani::any();
    let mut detector = Detector {
        quiet: prior.into(),
        floor: 32.0,
    };
    let flags = detector.window(0.0, 0.0, strength.into());
    assert_ne!(flags & QUIET, 0);
    let window = u16::from(prior) + 1;
    let eligible = match strength {
        1 => window > 55 && window.is_multiple_of(3),
        2 => window > 36 && window.is_multiple_of(2),
        3 => window > 24 && !window.is_multiple_of(3),
        _ => false,
    };
    assert_eq!(flags & DROP != 0, eligible);
}

#[kani::proof]
fn speech_ends_quiet_and_is_never_dropped() {
    let prior: u8 = kani::any();
    let strength: u8 = kani::any();
    let floor: u8 = kani::any();
    let mut detector = Detector {
        quiet: prior.into(),
        floor: floor.into(),
    };
    // A speech window above even the maximum adaptive threshold.
    let flags = detector.window(150.0, 400.0, strength.into());
    assert_eq!(flags & (QUIET | DROP), 0);
    assert_eq!(flags & ONSET != 0, prior >= 16);
    assert_eq!(detector.quiet, 0.0);
}

#[kani::proof]
#[kani::unwind(6)]
fn replay_stays_within_chapter_and_time_limits() {
    // Quarter-second increments exercise the half-second minimum and
    // the 1.5-second boundary search on both sides of the fallback.
    let pos = f64::from(kani::any::<u8>()) * 0.25;
    let floor = f64::from(kani::any::<u8>()) * 0.25;
    let elapsed = f64::from(kani::any::<u16>());
    let onset = f64::from(kani::any::<u8>()) * 0.25;
    let result = resume(elapsed, pos, pos, floor, &[onset]);
    if let Some(t) = result {
        assert!(elapsed >= 10.0);
        assert!(t >= floor && t >= 0.0);
        assert!(pos - t >= 0.5 && pos - t <= 12.0);
    } else {
        assert!(elapsed < 10.0 || pos - floor < 0.5);
    }
}

#[kani::proof]
#[kani::unwind(6)]
fn short_interruptions_and_seeks_do_not_replay() {
    let elapsed = f64::from(kani::any::<u16>());
    let pos = f64::from(kani::any::<u8>()) * 0.125;
    let paused = f64::from(kani::any::<u8>()) * 0.125;
    kani::assume(elapsed < 10.0 || (pos - paused).abs() > 0.25);
    assert!(resume(elapsed, paused, pos, 0.0, &[]).is_none());
}
