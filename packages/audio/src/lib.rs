//! One processor per stream. Native clients own the opaque handle on the audio
//! thread. The browser owns one instance per worklet and shares no audio memory.
#![deny(unsafe_op_in_unsafe_fn, unused_must_use)]
mod dsp;
mod hybrid;
mod render;
mod render_ffi;
mod time_scale;
mod timing;
mod trim;
#[cfg(feature = "buffered-prototype")]
pub use dsp::buffered;
pub use dsp::Effects;
use dsp::{Processor, SLICE};
pub use render::{Piece, Renderer};
use std::slice;
pub use time_scale::{Mark, WsolaTimeScaler};
pub use timing::{resume, Analysis};
pub use trim::{PauseTrimmer, Run};
#[cfg(test)]
mod boundary_check;
#[cfg(kani)]
mod proofs;
#[cfg(all(test, not(miri), not(kani)))]
mod properties;
use timing::Detector;

/// Safe Rust entry point for in-process Rust callers (such as `podlist-core`).
pub struct StreamProcessor {
    dsp: Processor,
    timing: Analysis,
}

impl StreamProcessor {
    pub fn new(rate: usize, channels: usize) -> Option<Self> {
        if !(8_000..=192_000).contains(&rate) || !(1..=2).contains(&channels) {
            return None;
        }
        Some(Self {
            dsp: Processor::new(rate, channels),
            timing: Analysis::default(),
        })
    }

    pub fn channels(&self) -> usize {
        self.dsp.channels
    }

    pub fn reset(&mut self) {
        self.dsp = Processor::new(self.dsp.rate, self.dsp.channels);
        self.timing = Analysis::default();
    }

    pub fn render_interleaved(&mut self, samples: &mut [f32], effects: Effects) {
        let stride = self.dsp.channels;
        for packet in samples.chunks_mut(SLICE * stride) {
            self.dsp.block(packet, None, effects);
        }
    }

    pub fn render_planar(&mut self, left: &mut [f32], right: &mut [f32], effects: Effects) {
        if self.dsp.channels != 2 {
            return;
        }
        let len = left.len().min(right.len());
        if let (Some(l), Some(r)) = (left.get_mut(..len), right.get_mut(..len)) {
            for (lc, rc) in l.chunks_mut(SLICE).zip(r.chunks_mut(SLICE)) {
                self.dsp.block(lc, Some(rc), effects);
            }
        }
    }

    pub fn analyze_interleaved(&mut self, samples: &[f32], start: f64, strength: i32) -> f64 {
        self.timing.inspect(
            samples,
            None,
            self.dsp.channels,
            self.dsp.rate,
            start,
            strength,
        )
    }

    pub fn ramp_gain(&mut self, from: f32, to: f32, frames: usize) {
        self.dsp.ramp(from, to, frames);
    }
}

struct Audio {
    dsp: Processor,
    timing: Analysis,
}

fn effects(normalize: i32, speech: i32, mono: i32, boost: i32) -> Effects {
    Effects {
        normalize: normalize != 0,
        speech: speech.clamp(0, 2) as u8,
        mono: mono != 0,
        boost: boost != 0,
    }
}

// SAFETY: the caller provides an exclusive live handle, non-overlapping buffers
// with frames * channels samples (or frames per plane), and destroys exactly once.
// Only calls across this ABI use raw pointers. DSP and timing take bounded slices.
#[no_mangle]
extern "C" fn pl_create(rate: i32, channels: i32) -> *mut Audio {
    if !(8000..=192000).contains(&rate) || !(1..=2).contains(&channels) {
        return std::ptr::null_mut();
    }
    Box::into_raw(Box::new(Audio {
        dsp: Processor::new(rate as usize, channels as usize),
        timing: Analysis::default(),
    }))
}

#[no_mangle]
unsafe extern "C" fn pl_destroy(a: *mut Audio) {
    if !a.is_null() {
        // SAFETY: pl_create transferred a Box to the caller, who returns
        // ownership once, after all render callbacks have finished.
        drop(unsafe { Box::from_raw(a) });
    }
}

#[no_mangle]
extern "C" fn pl_reset(a: Option<&mut Audio>) {
    if let Some(a) = a {
        a.dsp = Processor::new(a.dsp.rate, a.dsp.channels);
        a.timing = Analysis::default();
    }
}

// slice::from_raw_parts requires a byte size <= isize::MAX, even on
// 32-bit Android. The adapter must independently check the backing storage.
fn sample_count<T>(frames: i32, stride: usize) -> Option<usize> {
    let count = usize::try_from(frames).ok()?.checked_mul(stride)?;
    (count > 0 && count <= isize::MAX as usize / size_of::<T>()).then_some(count)
}

#[no_mangle]
extern "C" fn pl_channels(a: Option<&Audio>) -> i32 {
    a.map_or(0, |audio| audio.dsp.channels as i32)
}

#[no_mangle]
unsafe extern "C" fn pl_render(
    a: Option<&mut Audio>,
    l: *mut f32,
    r: *mut f32,
    frames: i32,
    normalize: i32,
    speech: i32,
    mono: i32,
    boost: i32,
) {
    let Some(a) = a else { return };
    if l.is_null() || (!r.is_null() && a.dsp.channels != 2) {
        return;
    }
    let stride = if r.is_null() { a.dsp.channels } else { 1 };
    let Some(count) = sample_count::<f32>(frames, stride) else {
        return;
    };
    let fx = effects(normalize, speech, mono, boost);
    // SAFETY: the caller supplies an aligned, writable PCM buffer with
    // frames * stride samples under exclusive access for this call.
    let left = unsafe { slice::from_raw_parts_mut(l, count) };
    if r.is_null() {
        for packet in left.chunks_mut(SLICE * stride) {
            a.dsp.block(packet, None, fx);
        }
    } else {
        // SAFETY: planar stereo has two disjoint, equally sized planes.
        let right = unsafe { slice::from_raw_parts_mut(r, count) };
        for (l, r) in left.chunks_mut(SLICE).zip(right.chunks_mut(SLICE)) {
            a.dsp.block(l, Some(r), fx);
        }
    }
}

#[no_mangle]
unsafe extern "C" fn pl_render_i16(
    a: Option<&mut Audio>,
    samples: *mut i16,
    frames: i32,
    normalize: i32,
    speech: i32,
    mono: i32,
) {
    let Some(a) = a else { return };
    if samples.is_null() || frames <= 0 {
        return;
    }
    let mut buf = [0f32; 2 * SLICE];
    let ch = a.dsp.channels;
    let fx = effects(normalize, speech, mono, 0);
    let Some(count) = sample_count::<i16>(frames, ch) else {
        return;
    };
    // SAFETY: JNI validates the direct buffer's capacity and alignment.
    // The decoder exclusively owns these interleaved samples while rendering.
    let input = unsafe { slice::from_raw_parts_mut(samples, count) };
    for pcm in input.chunks_mut(SLICE * ch) {
        let Some(data) = buf.get_mut(..pcm.len()) else {
            return;
        };
        for (v, &s) in data.iter_mut().zip(pcm.iter()) {
            *v = s as f32 / 32768.0;
        }
        a.dsp.block(data, None, fx);
        for (s, &v) in pcm.iter_mut().zip(data.iter()) {
            *s = (v * 32768.0).round_ties_even() as i16;
        }
    }
}

#[no_mangle]
extern "C" fn pl_window(state: &mut Detector, rms: f64, peak: f64, strength: i32) -> i32 {
    state.window(rms, peak, strength)
}

#[no_mangle]
unsafe extern "C" fn pl_analyze(
    a: &mut Audio,
    l: *const f32,
    r: *const f32,
    frames: i32,
    start: f64,
    strength: i32,
) -> f64 {
    if l.is_null() || (!r.is_null() && a.dsp.channels != 2) {
        return 1.0;
    }
    let stride = if r.is_null() { a.dsp.channels } else { 1 };
    let Some(count) = sample_count::<f32>(frames, stride) else {
        return 1.0;
    };
    // SAFETY: the tap has validated the PCM layout and the number of
    // readable samples in each plane. Both borrows end before rendering.
    let left = unsafe { slice::from_raw_parts(l, count) };
    let right = if r.is_null() {
        None
    } else {
        // SAFETY: a non-null right plane contains the same number of samples.
        Some(unsafe { slice::from_raw_parts(r, count) })
    };
    a.timing
        .inspect(left, right, a.dsp.channels, a.dsp.rate, start, strength)
}

#[no_mangle]
extern "C" fn pl_onset(a: &Audio) -> f64 {
    a.timing.onset.unwrap_or(-1.0)
}
#[no_mangle]
extern "C" fn pl_since(a: &Audio) -> f64 {
    a.timing.since.unwrap_or(-1.0)
}

#[no_mangle]
unsafe extern "C" fn pl_resume(
    elapsed: f64,
    paused: f64,
    position: f64,
    floor: f64,
    ptr: *const f64,
    n: i32,
) -> f64 {
    let boundaries = if !(1..=64).contains(&n) || ptr.is_null() {
        &[]
    } else {
        // SAFETY: each adapter passes its initialized boundary list for
        // this call only. All clients retain at most 64 timestamps.
        unsafe { slice::from_raw_parts(ptr, n as usize) }
    };
    timing::resume(elapsed, paused, position, floor, boundaries).unwrap_or(-1.0)
}

#[cfg(target_arch = "wasm32")]
mod wasm {
    use super::*;
    use std::cell::RefCell;
    pub(super) fn set_gain(from: f32, to: f32, frames: usize) {
        STATE.with_borrow_mut(|w| w.audio.dsp.ramp(from, to, frames));
    }
    struct Worklet {
        audio: Audio,
        pcm: [[f32; 2048]; 2],
    }
    thread_local! {
        static STATE:RefCell<Worklet> = RefCell::new(Worklet {
            audio:Audio {dsp: Processor::new(48000,2),timing:Analysis::default()},
            pcm:[[0.0;2048];2],
        });
    }
    #[no_mangle]
    extern "C" fn configure(rate: usize) {
        STATE.with_borrow_mut(|w| {
            w.audio.dsp = Processor::new(rate.clamp(8000, 192000), 2);
            w.audio.timing = Analysis::default();
        })
    }
    #[no_mangle]
    extern "C" fn reset_timing() {
        STATE.with_borrow_mut(|w| w.audio.timing = Analysis::default())
    }

    #[no_mangle]
    extern "C" fn channel(n: usize) -> *mut f32 {
        STATE.with_borrow_mut(|w| {
            let [left, right] = &mut w.pcm;
            if n == 0 {
                left.as_mut_ptr()
            } else {
                right.as_mut_ptr()
            }
        })
    }
    #[no_mangle]
    extern "C" fn process(n: usize, normalize: i32, speech: i32, mono: i32, boost: i32) {
        STATE.with_borrow_mut(|w| {
            let [l, r] = &mut w.pcm;
            let fx = effects(normalize, speech, mono, boost);
            let (Some(l), Some(r)) = (l.get_mut(..n), r.get_mut(..n)) else {
                return;
            };
            for (left, right) in l.chunks_mut(SLICE).zip(r.chunks_mut(SLICE)) {
                w.audio.dsp.block(left, Some(right), fx);
            }
        })
    }
    #[no_mangle]
    extern "C" fn analyze(n: usize, strength: i32, start: f64) -> f64 {
        STATE.with_borrow_mut(|w| {
            let [l, r] = &w.pcm;
            let (Some(l), Some(r)) = (l.get(..n), r.get(..n)) else {
                return 1.0;
            };
            w.audio
                .timing
                .inspect(l, Some(r), 2, w.audio.dsp.rate, start, strength)
        })
    }
    #[no_mangle]
    extern "C" fn onset() -> f64 {
        STATE.with_borrow(|w| pl_onset(&w.audio))
    }
}

#[cfg(target_arch = "wasm32")]
thread_local! {static BOUNDARIES: std::cell::RefCell<[f64;64]> = const {std::cell::RefCell::new([0.0;64])};}

#[cfg(target_arch = "wasm32")]
#[no_mangle]
extern "C" fn resume_input() -> *mut f64 {
    BOUNDARIES.with_borrow_mut(|v| v.as_mut_ptr())
}

// The background decoder owns this handle and writes <=4096 interleaved
// Float32 samples per call. Both returned pointers expire on destruction.
pub use dsp::map::Scan;
#[no_mangle]
extern "C" fn pl_scan_create(rate: i32, channels: i32) -> *mut Scan {
    if !(8000..=192000).contains(&rate) || !(1..=2).contains(&channels) {
        return std::ptr::null_mut();
    }
    Box::into_raw(Box::new(Scan::new(rate as usize, channels as usize)))
}
#[no_mangle]
unsafe extern "C" fn pl_scan_destroy(ptr: *mut Scan) {
    if !ptr.is_null() {
        // SAFETY: unique ownership returned once after the last read of gains.
        drop(unsafe { Box::from_raw(ptr) });
    }
}
#[no_mangle]
extern "C" fn pl_scan_input(scan: &mut Scan) -> *mut f32 {
    scan.input.as_mut_ptr()
}
#[no_mangle]
extern "C" fn pl_scan_push(scan: &mut Scan, samples: usize) -> i32 {
    scan.push(samples) as i32
}
#[no_mangle]
extern "C" fn pl_scan_finish(scan: &mut Scan) -> usize {
    scan.finish().len()
}
#[no_mangle]
extern "C" fn pl_scan_gains(scan: &mut Scan) -> *const f32 {
    scan.finish().as_ptr()
}
#[no_mangle]
extern "C" fn pl_gain(audio: Option<&mut Audio>, from: f32, to: f32, frames: i32) {
    if let Some(audio) = audio {
        audio.dsp.ramp(from, to, frames.max(0) as usize);
    }
}

#[cfg(target_arch = "wasm32")]
#[no_mangle]
extern "C" fn ramp(from: f32, to: f32, frames: usize) {
    wasm::set_gain(from, to, frames)
}
