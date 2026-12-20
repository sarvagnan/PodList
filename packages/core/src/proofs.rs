//! Kani formal verification harnesses for critical pure-Rust invariants in `podlist-core`.

use crate::domain::id3_chapters::id3_tag_byte_length;
use crate::domain::playback_session::{AudioEndAction, at_audio_end, hold_loaded, should_report};
use crate::domain::playlist::is_finished;
use crate::domain::reducer::resolve_audio_settings;
use crate::domain::types::{AudioChoices, AudioSettings, EnhanceSpeech, TrimSilence};
#[cfg(feature = "playback")]
use crate::playback::WsolaTimeScaler;

#[kani::proof]
fn id3_tag_byte_length_never_panics_or_overflows() {
    let header: [u8; 10] = kani::any();
    let len = id3_tag_byte_length(&header);
    if let Some(total) = len {
        assert_eq!(&header[0..3], b"ID3");
        assert!(header[3] == 3 || header[3] == 4);
        assert!(total >= 10);
        // Maximum 28-bit syncsafe size (0x0fff_ffff) + 10 header + 10 footer.
        assert!(total <= 20 + 0x0fff_ffff);
    }
}

#[kani::proof]
fn is_finished_obeys_duration_and_threshold_bounds() {
    let pos = f64::from(kani::any::<u16>()) * 0.5;
    let dur = f64::from(kani::any::<u16>()) * 0.5;
    let thresh = f64::from(kani::any::<u8>());
    assert!(!is_finished(pos, None, Some(thresh)));
    let finished = is_finished(pos, Some(dur), Some(thresh));
    if pos >= dur {
        assert!(finished);
    } else if dur - pos <= thresh {
        assert!(finished);
    } else {
        assert!(!finished);
    }
}

#[kani::proof]
fn audio_end_and_hold_decisions_are_exhaustive() {
    let sleep_at_end: bool = kani::any();
    let has_next: bool = kani::any();
    let action = at_audio_end(sleep_at_end, has_next);
    if sleep_at_end {
        assert_eq!(action, AudioEndAction::Sleep);
    } else if has_next {
        assert_eq!(action, AudioEndAction::Advance);
    } else {
        assert_eq!(action, AudioEndAction::Stop);
    }

    let playing: bool = kani::any();
    let finished: bool = kani::any();
    let ended: bool = kani::any();
    let hold = hold_loaded(playing, finished, ended);
    if !playing && ended {
        assert!(!hold);
    }
    if playing {
        assert!(hold);
    }

    let pos = f64::from(kani::any::<u16>());
    let last = f64::from(kani::any::<u16>());
    let pending: bool = kani::any();
    let report = should_report(pos, last, finished, pending);
    if pending {
        assert!(report);
    }
    if !pending && finished {
        assert!(!report);
    }
}

#[kani::proof]
fn audio_settings_resolution_honors_defaults_and_legacy_boost() {
    let trim = match kani::any::<u8>() % 4 {
        0 => TrimSilence::Off,
        1 => TrimSilence::Gentle,
        2 => TrimSilence::Balanced,
        _ => TrimSilence::Aggressive,
    };
    let enhance = match kani::any::<u8>() % 3 {
        0 => EnhanceSpeech::Off,
        1 => EnhanceSpeech::Light,
        _ => EnhanceSpeech::Strong,
    };
    let norm: Option<bool> = kani::any();
    let mono: bool = kani::any();
    let legacy_boost: bool = kani::any();

    let settings = AudioSettings {
        defaults: AudioChoices {
            trim_silence: Some(trim),
            normalize_volume: norm,
            enhance_speech: Some(enhance),
            mono_audio: Some(mono),
        },
        subscriptions: Default::default(),
    };
    let resolved = resolve_audio_settings(Some(&settings), "sub-1", legacy_boost);
    assert_eq!(resolved.trim_silence, trim);
    assert_eq!(resolved.enhance_speech, enhance);
    assert_eq!(resolved.mono_audio, mono);
    assert_eq!(resolved.normalize_volume, norm.unwrap_or(false));
    // Mutual exclusion invariant: normalize_volume and legacy volume_boost never double-boost.
    assert!(!(resolved.normalize_volume && resolved.volume_boost));
    assert_eq!(
        resolved.volume_boost,
        legacy_boost && !resolved.normalize_volume
    );
}

#[cfg(feature = "playback")]
#[kani::proof]
fn wsola_speed_clamping_and_construction_never_panics() {
    let speed = f64::from(kani::any::<u8>()) * 0.05;
    // Fixed small sample rate keeps Hann window construction tiny for CBMC while
    // exercising the full constructor and clamping logic across all symbolic speeds.
    let mut scaler = WsolaTimeScaler::new(100, speed);
    assert!(scaler.speed() >= 0.5 && scaler.speed() <= 3.0);
    let new_speed = f64::from(kani::any::<u8>()) * 0.05;
    scaler.set_speed(new_speed);
    assert!(scaler.speed() >= 0.5 && scaler.speed() <= 3.0);
}
