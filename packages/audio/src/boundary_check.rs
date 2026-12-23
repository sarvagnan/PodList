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

// 8 kHz keeps the renderer's windows small enough for Miri.
#[test]
fn stream_abi() {
    use crate::render_ffi::*;
    assert!(pl_stream_create(-1, 2).is_null());
    assert!(pl_stream_create(8000, 3).is_null());
    let mut source = [0f64; 2];
    // SAFETY: each handle is live and used by one call at a time. Every buffer
    // has the frames passed with it, and null is documented for the rest.
    unsafe {
        assert_eq!(pl_stream_write(None, null(), null(), 1), 0);
        assert_eq!(
            pl_stream_read(None, null_mut(), null_mut(), 1, null_mut()),
            0
        );
        pl_stream_destroy(null_mut());
        for channels in [1, 2] {
            let handle = pl_stream_create(8000, channels);
            let s = &mut *handle;
            assert_eq!(pl_stream_channels(Some(s)), channels);
            pl_stream_speed(Some(s), 1.5);
            pl_stream_trim(Some(s), 1);
            pl_stream_effects(Some(s), 0, 1, 0, 0);
            pl_stream_reset(Some(s), 7.0);
            assert_eq!(pl_stream_write(Some(s), null(), null(), 1), 0);
            assert_eq!(pl_stream_write_i16(Some(s), null(), 1), 0);

            // PCM16 in and out.
            let pcm: Vec<i16> = (0..900 * channels).map(|i| (i % 64 * 100) as i16).collect();
            assert_eq!(pl_stream_write_i16(Some(s), pcm.as_ptr(), -1), 0);
            assert_eq!(pl_stream_write_i16(Some(s), pcm.as_ptr(), 900), 900);
            pl_stream_finish(Some(s));
            assert_eq!(pl_stream_waiting(Some(s)), 600);
            let mut out = vec![0i16; 257 * channels as usize];
            let (mut made, mut end) = (0, 7.0);
            loop {
                assert_eq!(pl_stream_position(Some(s)), end);
                let n = pl_stream_read_i16(Some(s), out.as_mut_ptr(), 257, source.as_mut_ptr());
                if n == 0 {
                    break;
                }
                assert_eq!(source[0], end);
                (made, end) = (made + n, source[1]);
            }
            assert_eq!((made, pl_stream_ended(Some(s))), (600, 1));
            assert!((end - 7.1125).abs() < 1e-9);

            // Float, planar for stereo. A right plane is refused for mono.
            pl_stream_reset(Some(s), 0.0);
            pl_stream_speed(Some(s), 1.0);
            pl_stream_trim(Some(s), 0);
            pl_stream_effects(Some(s), 0, 0, 0, 0);
            pl_stream_reset(Some(s), 0.0);
            let left: Vec<f32> = (0..300).map(|i| i as f32 / 300.0).collect();
            let right: Vec<f32> = left.iter().map(|v| -v).collect();
            let (mut l, mut r) = (vec![0f32; 300], vec![0f32; 300]);
            let (from, to) = if channels == 2 {
                (right.as_ptr(), r.as_mut_ptr())
            } else {
                assert_eq!(
                    pl_stream_write(Some(s), left.as_ptr(), right.as_ptr(), 300),
                    0
                );
                (null(), null_mut())
            };
            assert_eq!(pl_stream_write(Some(s), left.as_ptr(), from, 300), 300);
            assert_eq!(
                pl_stream_read(Some(s), l.as_mut_ptr(), to, 300, null_mut()),
                300
            );
            assert_eq!(l, left);
            assert!(channels == 1 || r == right);
            pl_stream_destroy(handle);
        }
    }
}
