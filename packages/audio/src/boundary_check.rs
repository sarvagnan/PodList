// Exercise the exported ABI itself under Miri, including the packets on
// either side of the DSP chunk boundary. No audio device or JNI required.
use super::*;
use std::ptr::{null, null_mut};

#[test]
fn native_buffers() {
    assert!(pl_create(4000, 2).is_null());
    assert!(pl_create(48000, 3).is_null());
    for (rate, channels, frames) in [
        (8000, 1, 1),
        (44100, 2, 255),
        (48000, 2, 256),
        (192000, 2, 257),
    ] {
        let ptr = pl_create(rate, channels);
        assert!(!ptr.is_null());
        let mut pcm = vec![i16::MAX; frames as usize * channels as usize];
        let mut interleaved = vec![-0.4f32; pcm.len()];
        let mut left = vec![0.7; frames as usize];
        let mut right = vec![-0.2; frames as usize];
        // SAFETY: the handle is fresh, and each PCM vector owns distinct,
        // aligned storage with exactly the number of samples passed below.
        unsafe {
            let a = &mut *ptr;
            assert_eq!(pl_channels(Some(a)), channels);
            pl_render_i16(Some(a), pcm.as_mut_ptr(), frames, 1, 2, 1);
            assert!(pcm.iter().all(|s| s.unsigned_abs() < 27000));
            pl_reset(Some(a));
            pl_render(
                Some(a),
                interleaved.as_mut_ptr(),
                null_mut(),
                frames,
                1,
                2,
                1,
                0,
            );
            assert!(interleaved.iter().all(|v| v.is_finite()));
            pl_analyze(a, interleaved.as_ptr(), null(), frames, 5., 1);
            if channels == 2 {
                pl_reset(Some(a));
                pl_analyze(a, left.as_ptr(), right.as_ptr(), frames, 0., 2);
                pl_render(
                    Some(a),
                    left.as_mut_ptr(),
                    right.as_mut_ptr(),
                    frames,
                    1,
                    2,
                    1,
                    0,
                );
                assert!(left.iter().chain(&right).all(|v| v.is_finite()));
            }
            pl_destroy(ptr);
        }
    }
}

#[test]
fn null_inputs_and_resume_boundaries() {
    let points = [30.22, 34.7];
    // SAFETY: null is a documented no-op. The non-null pointer borrows two
    // initialized timestamps from the array above for the duration of the call.
    unsafe {
        assert_eq!(pl_resume(60., 35., 35., 0., points.as_ptr(), 2), 30.22);
        assert_eq!(pl_resume(60., 35., 35., 0., null(), 0), 30.);
        pl_render_i16(None, null_mut(), 0, 0, 0, 0);
        pl_render(None, null_mut(), null_mut(), 0, 0, 0, 0, 0);
        pl_destroy(null_mut());
    }
    assert_eq!(sample_count::<i16>(-1, 2), None);
    assert_eq!(sample_count::<f32>(1, usize::MAX), None);
    assert_eq!(sample_count::<f32>(257, 2), Some(514));
}

#[test]
fn scan_abi_and_mapped_seek() {
    assert!(pl_scan_create(0, 2).is_null());
    assert!(pl_scan_create(44100, 3).is_null());
    let scan = pl_scan_create(8000, 1);
    let audio = pl_create(8000, 1);
    assert!(!scan.is_null() && !audio.is_null());
    // SAFETY: unique live handles. Each scratch pointer is used only until
    // the next call on that handle, within the published buffer length.
    unsafe {
        let state = &mut *scan;
        assert_eq!(pl_scan_push(state, 4097), 0);
        for chunk in [101, 700] {
            let input = slice::from_raw_parts_mut(pl_scan_input(state), chunk);
            for (i, v) in input.iter_mut().enumerate() {
                *v = (i as f32 * 0.3).sin() * 0.05;
            }
            assert_eq!(pl_scan_push(state, chunk), 1);
        }
        assert_eq!(pl_scan_finish(state), 2);
        assert_eq!(pl_scan_finish(state), 2);
        let gains = slice::from_raw_parts(pl_scan_gains(state), 2);
        assert!(gains.iter().all(|x| x.is_finite() && *x <= 4.));
        pl_scan_destroy(scan);
        let dsp = &mut *audio;
        let mut pcm = [0.1; 512];
        pl_render(Some(dsp), pcm.as_mut_ptr(), null_mut(), 512, 1, 0, 0, 0);
        pcm.fill(0.1);
        pl_gain(Some(dsp), 2., 2., 512);
        pl_render(Some(dsp), pcm.as_mut_ptr(), null_mut(), 512, 1, 0, 0, 0);
        assert!(pcm[0] < 0.101 && pcm[511] == 0.2);
        assert!(pcm
            .windows(2)
            .all(|w| matches!(w,[a,b] if (a-b).abs()<0.001)));
        pl_reset(Some(dsp));
        pl_gain(Some(dsp), 0.5, 0.5, 512);
        let mut samples = [4000; 512];
        pl_render_i16(Some(dsp), samples.as_mut_ptr(), 512, 1, 0, 0);
        assert_eq!(samples, [2000; 512]);
        pl_reset(Some(dsp));
        pl_gain(Some(dsp), f32::NAN, 0.5, 512);
        pl_render_i16(Some(dsp), samples.as_mut_ptr(), 512, 1, 0, 0);
        assert_eq!(samples, [2000; 512]);
        pl_destroy(audio);
    }
}
