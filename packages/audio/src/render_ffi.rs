//! C and WebAssembly entry points for [`Renderer`]. The contract is in
//! include/podlist_render.h and RENDER.md.
use crate::dsp::SLICE;
use crate::{effects, sample_count, Renderer};
use std::slice;

#[no_mangle]
pub(crate) extern "C" fn pl_stream_create(rate: i32, channels: i32) -> *mut Renderer {
    let (Ok(rate), Ok(channels)) = (usize::try_from(rate), usize::try_from(channels)) else {
        return std::ptr::null_mut();
    };
    Renderer::new(rate, channels).map_or(std::ptr::null_mut(), |r| Box::into_raw(Box::new(r)))
}

#[no_mangle]
pub(crate) unsafe extern "C" fn pl_stream_destroy(stream: *mut Renderer) {
    if !stream.is_null() {
        // SAFETY: pl_stream_create transferred a Box to the caller, who
        // returns ownership once, after the last call on this handle.
        drop(unsafe { Box::from_raw(stream) });
    }
}

#[no_mangle]
pub(crate) extern "C" fn pl_stream_channels(stream: Option<&Renderer>) -> i32 {
    stream.map_or(0, |s| s.channels() as i32)
}

#[no_mangle]
pub(crate) extern "C" fn pl_stream_reset(stream: Option<&mut Renderer>, position: f64) {
    if let Some(stream) = stream {
        stream.reset(position);
    }
}

#[no_mangle]
pub(crate) extern "C" fn pl_stream_speed(stream: Option<&mut Renderer>, speed: f64) {
    if let Some(stream) = stream {
        stream.set_speed(speed);
    }
}

#[no_mangle]
pub(crate) extern "C" fn pl_stream_trim(stream: Option<&mut Renderer>, strength: i32) {
    if let Some(stream) = stream {
        stream.set_trim(strength);
    }
}

#[no_mangle]
pub(crate) extern "C" fn pl_stream_effects(
    stream: Option<&mut Renderer>,
    normalize: i32,
    speech: i32,
    mono: i32,
    boost: i32,
) {
    if let Some(stream) = stream {
        stream.set_effects(effects(normalize, speech, mono, boost));
    }
}

/// Convert and write blocks until the renderer takes no more. `fill` gets the
/// first frame of a block and the interleaved samples to set.
fn write_blocks(
    stream: &mut Renderer,
    frames: usize,
    mut fill: impl FnMut(usize, &mut [f32]),
) -> i32 {
    let channels = stream.channels();
    let mut block = [0f32; 2 * SLICE];
    let mut taken = 0;
    while taken < frames {
        let size = (frames - taken).min(SLICE);
        let Some(block) = block.get_mut(..size * channels) else {
            break;
        };
        fill(taken, block);
        // The renderer takes all or nothing of a block this small.
        if stream.write(block) == 0 {
            break;
        }
        taken += size;
    }
    taken as i32
}

#[no_mangle]
pub(crate) unsafe extern "C" fn pl_stream_write(
    stream: Option<&mut Renderer>,
    left: *const f32,
    right: *const f32,
    frames: i32,
) -> i32 {
    let Some(stream) = stream else { return 0 };
    if left.is_null() || (!right.is_null() && stream.channels() != 2) {
        return 0;
    }
    let stride = if right.is_null() {
        stream.channels()
    } else {
        1
    };
    let Some(count) = sample_count::<f32>(frames, stride) else {
        return 0;
    };
    // SAFETY: the caller supplies `count` aligned, initialized samples that
    // nothing writes during this call.
    let left = unsafe { slice::from_raw_parts(left, count) };
    if right.is_null() {
        return stream.write(left) as i32;
    }
    // SAFETY: planar stereo has two equally sized, readable planes.
    let right = unsafe { slice::from_raw_parts(right, count) };
    write_blocks(stream, count, |from, block| {
        let planes = left.iter().zip(right).skip(from);
        for (frame, (l, r)) in block.as_chunks_mut::<2>().0.iter_mut().zip(planes) {
            *frame = [*l, *r];
        }
    })
}

#[no_mangle]
pub(crate) unsafe extern "C" fn pl_stream_write_i16(
    stream: Option<&mut Renderer>,
    samples: *const i16,
    frames: i32,
) -> i32 {
    let Some(stream) = stream else { return 0 };
    let channels = stream.channels();
    let Some(count) = sample_count::<i16>(frames, channels).filter(|_| !samples.is_null()) else {
        return 0;
    };
    // SAFETY: the caller supplies `count` aligned, initialized samples that
    // nothing writes during this call.
    let input = unsafe { slice::from_raw_parts(samples, count) };
    write_blocks(stream, count / channels, |from, block| {
        for (v, s) in block.iter_mut().zip(input.iter().skip(from * channels)) {
            *v = f32::from(*s) / 32768.0;
        }
    })
}

#[no_mangle]
pub(crate) extern "C" fn pl_stream_finish(stream: Option<&mut Renderer>) {
    if let Some(stream) = stream {
        stream.finish();
    }
}

unsafe fn report(source: *mut f64, start: f64, end: f64) {
    if !source.is_null() {
        // SAFETY: a non-null source has room for two aligned doubles.
        unsafe {
            source.write(start);
            source.add(1).write(end);
        }
    }
}

#[no_mangle]
pub(crate) unsafe extern "C" fn pl_stream_read(
    stream: Option<&mut Renderer>,
    left: *mut f32,
    right: *mut f32,
    frames: i32,
    source: *mut f64,
) -> i32 {
    let Some(stream) = stream else { return 0 };
    let channels = stream.channels();
    if left.is_null() || (!right.is_null() && channels != 2) {
        return 0;
    }
    let stride = if right.is_null() { channels } else { 1 };
    let Some(count) = sample_count::<f32>(frames, stride) else {
        return 0;
    };
    // SAFETY: the caller supplies `count` aligned, initialized samples under
    // exclusive access for this call.
    let left = unsafe { slice::from_raw_parts_mut(left, count) };
    let piece = if right.is_null() {
        stream.read(left)
    } else {
        // SAFETY: planar stereo has two disjoint, equally sized planes.
        let right = unsafe { slice::from_raw_parts_mut(right, count) };
        stream.take(count).map(|(piece, samples)| {
            for ((l, r), v) in left.iter_mut().zip(right).zip(samples) {
                [*l, *r] = *v;
            }
            piece
        })
    };
    let Some(piece) = piece else { return 0 };
    // SAFETY: the caller passes null or two writable doubles.
    unsafe { report(source, piece.start, piece.end) };
    piece.frames as i32
}

#[no_mangle]
pub(crate) unsafe extern "C" fn pl_stream_read_i16(
    stream: Option<&mut Renderer>,
    samples: *mut i16,
    frames: i32,
    source: *mut f64,
) -> i32 {
    let Some(stream) = stream else { return 0 };
    let channels = stream.channels();
    let Some(count) = sample_count::<i16>(frames, channels).filter(|_| !samples.is_null()) else {
        return 0;
    };
    // SAFETY: the caller supplies `count` aligned, initialized samples under
    // exclusive access for this call.
    let out = unsafe { slice::from_raw_parts_mut(samples, count) };
    let Some((piece, samples)) = stream.take(count / channels) else {
        return 0;
    };
    for (frame, sample) in out.chunks_exact_mut(channels).zip(samples) {
        for (s, v) in frame.iter_mut().zip(sample) {
            *s = (v * 32768.0).round_ties_even() as i16;
        }
    }
    // SAFETY: the caller passes null or two writable doubles.
    unsafe { report(source, piece.start, piece.end) };
    piece.frames as i32
}

#[no_mangle]
pub(crate) extern "C" fn pl_stream_waiting(stream: Option<&Renderer>) -> i32 {
    stream.map_or(0, |s| s.waiting() as i32)
}

#[no_mangle]
pub(crate) extern "C" fn pl_stream_position(stream: Option<&Renderer>) -> f64 {
    stream.map_or(0.0, Renderer::position)
}

#[no_mangle]
pub(crate) extern "C" fn pl_stream_ended(stream: Option<&Renderer>) -> i32 {
    stream.is_some_and(Renderer::ended).into()
}

// JavaScript cannot own WebAssembly memory, so it borrows these buffers. They
// are separate from the handles, which the calls above borrow exclusively.
#[cfg(target_arch = "wasm32")]
mod wasm {
    use std::cell::RefCell;

    thread_local! {
        static PCM: RefCell<[[f32; 4096]; 2]> = const { RefCell::new([[0.0; 4096]; 2]) };
        static SOURCE: RefCell<[f64; 2]> = const { RefCell::new([0.0; 2]) };
    }

    #[no_mangle]
    extern "C" fn stream_buffer(channel: usize) -> *mut f32 {
        PCM.with_borrow_mut(|[left, right]| {
            if channel == 0 {
                left.as_mut_ptr()
            } else {
                right.as_mut_ptr()
            }
        })
    }

    #[no_mangle]
    extern "C" fn stream_source() -> *mut f64 {
        SOURCE.with_borrow_mut(|source| source.as_mut_ptr())
    }
}
