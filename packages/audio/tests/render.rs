//! The streaming renderer against the scaler and trimmer it is built from, on
//! synthetic PCM. The right channel is a quiet ramp that names the source frame.
#![allow(clippy::indexing_slicing, clippy::unwrap_used, clippy::panic)]

use podlist_audio::{Effects, PauseTrimmer, Piece, Renderer, WsolaTimeScaler};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::f64::consts::PI;

const RAMP: f32 = 1.0 / (1u32 << 26) as f32;
const SPEEDS: [f64; 8] = [0.5, 0.8, 1.0, 1.25, 1.5, 2.0, 2.5, 3.0];

struct Counting;
thread_local!(static ALLOCATIONS: Cell<usize> = const { Cell::new(0) });

// SAFETY: every call goes to the system allocator with its arguments unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.with(|n| n.set(n.get() + 1));
        // SAFETY: as the caller promised for `alloc`.
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: as the caller promised for `dealloc`.
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCATIONS.with(|n| n.set(n.get() + 1));
        // SAFETY: as the caller promised for `realloc`.
        unsafe { System.realloc(ptr, layout, size) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

fn tone(rate: usize, seconds: f64) -> Vec<f32> {
    (0..(rate as f64 * seconds) as usize)
        .flat_map(|i| {
            let tone = 0.3 * (2.0 * PI * 220.0 * i as f64 / rate as f64).sin();
            [tone as f32, i as f32 * RAMP]
        })
        .collect()
}

/// Speech-like tone with a pause of `gap` seconds every second.
fn phrases(rate: usize, seconds: usize, gap: f64) -> Vec<f32> {
    let mut pcm = tone(rate, seconds as f64);
    for (i, frame) in pcm.as_chunks_mut::<2>().0.iter_mut().enumerate() {
        if i % rate > (rate as f64 * (1.0 - gap)) as usize {
            frame[0] = 0.0;
        }
    }
    pcm
}

#[derive(Default)]
struct Played {
    pcm: Vec<f32>,
    pieces: Vec<Piece>,
}

impl Played {
    fn drain(&mut self, r: &mut Renderer, sizes: &mut impl Iterator<Item = usize>) {
        let mut buffer = vec![0.0; 8192 * r.channels()];
        loop {
            let size = sizes.next().unwrap() * r.channels();
            let at = r.position();
            let Some(piece) = r.read(&mut buffer[..size]) else {
                assert_eq!(r.waiting(), 0);
                break;
            };
            assert!(piece.frames > 0 && piece.end >= piece.start);
            assert_eq!(at, piece.start);
            self.pcm
                .extend_from_slice(&buffer[..piece.frames * r.channels()]);
            self.pieces.push(piece);
        }
    }
}

/// Play `input`, changing speed at each source frame in `changes`.
fn play(r: &mut Renderer, input: &[f32], sizes: &[usize], changes: &[(usize, f64)]) -> Played {
    let mut played = Played::default();
    let mut writes = sizes.iter().copied().cycle();
    let mut reads = sizes.iter().rev().copied().cycle();
    let (mut at, total) = (0, input.len() / r.channels());
    let mut changes = changes.iter().peekable();
    while at < total {
        if let Some((_, speed)) = changes.next_if(|c| c.0 == at) {
            r.set_speed(*speed);
        }
        let stop = changes.peek().map_or(total, |c| c.0);
        let end = (at + writes.next().unwrap()).min(stop);
        at += r.write(&input[at * r.channels()..end * r.channels()]);
        played.drain(r, &mut reads);
    }
    assert!(!r.ended());
    r.finish();
    r.finish();
    assert_eq!(r.write(input), 0);
    played.drain(r, &mut reads);
    assert!(r.ended());
    played
}

/// What the desktop decoder does with the same parts.
fn reference(input: &[f32], rate: usize, speed: f64, strength: i32) -> Vec<f32> {
    let (mut kept, mut runs, mut out) = (Vec::new(), Vec::new(), Vec::new());
    let mut trimmer = PauseTrimmer::new(rate, 2);
    trimmer.process(input, strength, &mut kept, &mut runs);
    trimmer.drain(&mut kept, &mut runs);
    let mut scaler = WsolaTimeScaler::new(rate as u32, speed);
    let ready = kept.len().saturating_sub(scaler.reserve_frames() * 2);
    scaler.process(&kept[..ready], &mut out);
    scaler.finish(&kept[ready..], &mut out);
    out
}

fn stages_run_once(rate: usize) {
    let input = phrases(rate, 2, 0.7);
    for speed in SPEEDS {
        for strength in 0..=3 {
            let expected = reference(&input, rate, speed, strength);
            for sizes in [&[1152][..], &[128], &[4096], &[1, 333, 7, 2048, 64]] {
                let mut r = Renderer::new(rate, 2).unwrap();
                r.set_speed(speed);
                r.set_trim(strength);
                r.reset(0.0);
                let played = play(&mut r, &input, sizes, &[]);
                let what = format!("{rate} Hz {speed}x trim {strength} {sizes:?}");
                assert!(played.pcm == expected, "{what}");

                // Pieces describe every frame and end with the source.
                let frames: usize = played.pieces.iter().map(|p| p.frames).sum();
                assert_eq!(frames * 2, played.pcm.len(), "{what}");
                let last = played.pieces.last().unwrap().end;
                assert!((last - 2.0).abs() < 1e-6, "{what}: {last}");
            }
        }
    }
}

#[test]
fn each_stage_runs_once_at_8_khz() {
    stages_run_once(8_000);
}

#[test]
fn each_stage_runs_once_at_44_1_khz() {
    stages_run_once(44_100);
}

#[test]
fn each_stage_runs_once_at_48_khz() {
    stages_run_once(48_000);
}

/// The largest distance, in ms, between a frame's reported source time and the
/// source frame that its ramp names. Skips the ends, where fades hide the ramp.
fn clock_error(played: &Played, rate: usize, origin: f64) -> f64 {
    let (mut at, mut worst) = (0, 0.0_f64);
    let total = played.pcm.len() / 2;
    for piece in &played.pieces {
        for i in 0..piece.frames {
            let source = piece.start + (piece.end - piece.start) * i as f64 / piece.frames as f64;
            let heard = f64::from(played.pcm[at * 2 + 1] / RAMP) / rate as f64;
            if at > rate / 50 && at + rate / 50 < total {
                worst = worst.max((source - origin - heard).abs() * 1000.0);
            }
            at += 1;
        }
    }
    worst
}

fn position_follows_speed(rate: usize) {
    for hybrid in [false, true] {
        check_speed_clock(rate, hybrid);
    }
}

fn check_speed_clock(rate: usize, hybrid: bool) {
    let input = tone(rate, 6.0);
    for sizes in [&[1152][..], &[128], &[1, 333, 7, 2048, 64]] {
        let speeds = [2.5, 1.0, 3.0, 0.5, 1.0, 1.5, 0.8, 2.0, 1.0];
        let changes: Vec<_> = (0..45)
            .map(|i| (rate / 10 + i * rate / 9 + i * i % 97, speeds[i % 9]))
            .collect();
        let mut r = Renderer::new(rate, 2).unwrap();
        r.set_experimental_hybrid(hybrid);
        r.reset(100.0);
        let played = play(&mut r, &input, sizes, &changes);
        // Source time has no gaps, so nothing was skipped or repeated.
        assert_eq!(played.pieces[0].start, 100.0);
        for pair in played.pieces.windows(2) {
            assert!((pair[0].end - pair[1].start).abs() < 1e-6);
        }
        assert!((played.pieces.last().unwrap().end - 106.0).abs() < 1e-6);
        let error = clock_error(&played, rate, 100.0);
        assert!(error < 6.0, "{rate} Hz {sizes:?}: {error} ms");
    }
    for speed in SPEEDS {
        let mut r = Renderer::new(rate, 2).unwrap();
        r.set_experimental_hybrid(hybrid);
        r.set_speed(speed);
        let played = play(&mut r, &input, &[512], &[]);
        let error = clock_error(&played, rate, 0.0);
        // A slowed ending replays up to 10 ms while the clock holds still.
        let limit = match speed {
            1.0 => 0.03,
            0.0..1.0 => 11.0,
            _ => 6.0,
        };
        assert!(error < limit, "{rate} Hz {speed}x: {error} ms");
        let length = played.pcm.len() as f64 / 2.0 - input.len() as f64 / 2.0 / speed;
        assert!(length.abs() <= 1.0, "{rate} Hz {speed}x: {length} frames");
    }
}

#[test]
fn position_follows_speed_at_8_khz() {
    position_follows_speed(8_000);
}

#[test]
fn position_follows_speed_at_44_1_khz() {
    position_follows_speed(44_100);
}

#[test]
fn position_follows_speed_at_48_khz() {
    position_follows_speed(48_000);
}

#[test]
fn removed_pauses_are_gaps_in_source_time() {
    let rate = 48_000;
    let input = phrases(rate, 6, 0.7);
    for speed in [0.5, 1.0, 1.5, 2.5] {
        let mut r = Renderer::new(rate, 2).unwrap();
        r.set_speed(speed);
        r.set_trim(3);
        let played = play(&mut r, &input, &[1024], &[]);
        let gaps: Vec<f64> = played
            .pieces
            .windows(2)
            .map(|p| p[1].start - p[0].end)
            .filter(|gap| *gap > 1e-6)
            .collect();
        let mut trimmer = PauseTrimmer::new(rate, 2);
        let (mut kept, mut runs) = (Vec::new(), Vec::new());
        trimmer.process(&input, 3, &mut kept, &mut runs);
        trimmer.drain(&mut kept, &mut runs);
        let removed = (input.len() - kept.len()) as f64 / 2.0 / rate as f64;
        assert!(removed > 1.0);
        assert!(
            (gaps.iter().sum::<f64>() - removed).abs() < 1e-6,
            "{speed}x"
        );
        if speed == 1.0 {
            assert!(clock_error(&played, rate, 0.0) < 0.03);
        }
    }
}

#[test]
fn reset_forgets_the_old_audio_and_keeps_the_settings() {
    let (old, new) = (tone(48_000, 1.3), phrases(48_000, 3, 0.7));
    for (speed, trim) in [(1.0, 0), (1.5, 2), (2.5, 3), (0.5, 1)] {
        let make = || {
            let mut r = Renderer::new(48_000, 2).unwrap();
            r.set_speed(speed);
            r.set_trim(trim);
            r.set_effects(Effects {
                speech: 2,
                normalize: true,
                ..Effects::default()
            });
            r.reset(42.5);
            r
        };
        let fresh = play(&mut make(), &new, &[1000], &[]);
        assert_eq!(fresh.pieces[0].start, 42.5);
        // Reset in the middle of a stream, and after one has ended.
        let mut used = make();
        used.write(&old);
        used.reset(42.5);
        assert_eq!((used.waiting(), used.position()), (0, 42.5));
        for _ in 0..2 {
            let again = play(&mut used, &new, &[1000], &[]);
            assert!(again.pcm == fresh.pcm && again.pieces == fresh.pieces);
            used.reset(42.5);
        }
    }
}

#[test]
fn writes_stop_until_output_is_read_and_lose_nothing() {
    let input = tone(48_000, 2.0);
    let mut r = Renderer::new(48_000, 2).unwrap();
    r.set_speed(0.5);
    let taken = r.write(&input);
    assert!(taken > 0 && taken < input.len() / 2);
    assert_eq!(r.write(&input[taken * 2..]), 0);
    let mut played = Played::default();
    let mut at = taken;
    while at < input.len() / 2 {
        played.drain(&mut r, &mut std::iter::repeat(100));
        at += r.write(&input[at * 2..]);
    }
    r.finish();
    played.drain(&mut r, &mut std::iter::repeat(100));
    assert!(played.pcm == reference(&input, 48_000, 0.5, 0));
}

fn never_allocates(rate: usize) {
    for channels in [1, 2] {
        let stereo = phrases(rate, 3, 0.6);
        let input: Vec<f32> = stereo
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|f| &f[..channels])
            .copied()
            .collect();
        let mut out = vec![0.0; 512 * channels];
        let mut r = Renderer::new(rate, channels).unwrap();
        let before = ALLOCATIONS.get();
        for (pass, block) in [1, 128, 4096, usize::MAX].into_iter().enumerate() {
            r.set_effects(Effects {
                normalize: pass % 2 == 1,
                ..Effects::default()
            });
            // Single frames start late in the audio, before its last pause.
            let start = if block == 1 { rate * 2 * channels } else { 0 };
            let (mut at, mut count) = (start, 0);
            while at < input.len() {
                if block > 1 || count % 1000 == 0 {
                    r.set_speed([3.0, 0.5, 1.0, 2.5, 0.5, 1.0][count % 6]);
                    r.set_trim([3, 3, 0, 1][count % 4]);
                }
                count += 1;
                let end = at + block.min((input.len() - at) / channels) * channels;
                at += r.write(&input[at..end]) * channels;
                // Leave output waiting as a slow reader would.
                if count % 3 == 0 || r.waiting() > rate / 10 {
                    while r.read(&mut out).is_some() {}
                }
            }
            // End at each kind of speed with output still waiting.
            r.set_speed([0.5, 1.0, 3.0, 0.5][pass]);
            r.finish();
            while r.read(&mut out).is_some() {}
            assert!(r.ended());
            r.reset(0.0);
        }
        assert_eq!(ALLOCATIONS.get() - before, 0, "{rate} Hz {channels} ch");
    }
}

#[test]
fn nothing_allocates_at_8_khz() {
    never_allocates(8_000);
}

#[test]
fn nothing_allocates_at_11_khz() {
    never_allocates(11_025);
}

#[test]
fn nothing_allocates_at_48_khz() {
    never_allocates(48_000);
}

#[test]
fn nothing_allocates_at_192_khz() {
    never_allocates(192_000);
}

#[test]
fn mono_matches_a_stereo_stream_with_equal_channels() {
    let mono: Vec<f32> = phrases(44_100, 3, 0.6)
        .as_chunks::<2>()
        .0
        .iter()
        .map(|f| f[0])
        .collect();
    let both: Vec<f32> = mono.iter().flat_map(|v| [*v, *v]).collect();
    let render = |input: &[f32], channels| {
        let mut r = Renderer::new(44_100, channels).unwrap();
        r.set_trim(2);
        play(&mut r, input, &[777], &[(10_000, 1.7), (80_000, 1.0)])
    };
    let (one, two) = (render(&mono, 1), render(&both, 2));
    assert!(one
        .pcm
        .iter()
        .flat_map(|v| [*v, *v])
        .eq(two.pcm.iter().copied()));
    assert_eq!(one.pieces, two.pieces);
}

#[test]
fn effects_run_before_speed_and_only_when_asked() {
    // A loud input passes untouched at 1x with effects off, limiter included.
    let loud: Vec<f32> = tone(48_000, 1.0).iter().map(|v| v * 3.0).collect();
    let mut r = Renderer::new(48_000, 2).unwrap();
    assert!(play(&mut r, &loud, &[480], &[]).pcm == loud);

    let boost = Effects {
        boost: true,
        ..Effects::default()
    };
    let mut dsp = podlist_audio::StreamProcessor::new(48_000, 2).unwrap();
    let mut processed = loud.clone();
    dsp.render_interleaved(&mut processed, boost);
    r.set_effects(boost);
    r.set_speed(1.5);
    r.reset(0.0);
    // Blocks of whole DSP slices, because its limiter works slice by slice.
    let played = play(&mut r, &loud, &[256], &[]);
    assert!(played.pcm == reference(&processed, 48_000, 1.5, 0));

    // Turning them off mid-stream fades instead of jumping back.
    let quiet = tone(48_000, 1.0);
    let mut r = Renderer::new(48_000, 2).unwrap();
    r.set_effects(Effects {
        mono: true,
        ..Effects::default()
    });
    r.write(&quiet[..9_600]);
    let mut played = Played::default();
    played.drain(&mut r, &mut std::iter::repeat(512));
    r.set_effects(Effects::default());
    r.write(&quiet[9_600..19_200]);
    played.drain(&mut r, &mut std::iter::repeat(512));
    let step = played
        .pcm
        .as_chunks::<2>()
        .0
        .iter()
        .map(|f| f[1])
        .collect::<Vec<_>>();
    assert!(step.windows(2).all(|w| (w[1] - w[0]).abs() < 0.01));
}

#[test]
fn unusable_formats_and_speeds_are_refused() {
    for (rate, channels) in [(7_999, 2), (192_001, 2), (48_000, 0), (48_000, 3)] {
        assert!(Renderer::new(rate, channels).is_none());
    }
    let input = tone(48_000, 0.5);
    for (asked, used) in [
        (f64::NAN, 1.0),
        (f64::INFINITY, 3.0),
        (-1.0, 0.5),
        (0.0, 0.5),
    ] {
        let mut r = Renderer::new(48_000, 2).unwrap();
        r.set_speed(asked);
        let played = play(&mut r, &input, &[512], &[]);
        assert!(played.pcm == reference(&input, 48_000, used, 0), "{asked}");
    }
    // Streams of no audio or almost none still end.
    for frames in [0, 1, 2, 100, 1_300] {
        for speed in SPEEDS {
            let mut r = Renderer::new(48_000, 2).unwrap();
            r.set_speed(speed);
            r.set_trim(3);
            let played = play(&mut r, &input[..frames * 2], &[64], &[]);
            assert!(played.pcm == reference(&input[..frames * 2], 48_000, speed, 3));
            assert_eq!(played.pcm.is_empty(), frames == 0);
        }
    }
}

/// The isolated bursts of scripts/audio/speed.py: 8 ms at 2.5 kHz in quiet
/// noise, 250 to 300 ms apart. Returns the PCM and the frame of each burst.
fn bursts(rate: usize) -> (Vec<f32>, Vec<usize>) {
    let mut state = 890u32;
    let mut random = move || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(state >> 8) / f64::from(1 << 24)
    };
    let mut at = 0.0;
    let starts: Vec<usize> = (0..30)
        .map(|_| {
            at += 0.25 + 0.05 * random();
            (at * rate as f64) as usize
        })
        .collect();
    let mut mono: Vec<f64> = (0..rate * 9).map(|_| 0.001 * (random() - 0.5)).collect();
    for start in &starts {
        for i in 0..rate / 125 {
            let t = i as f64 / rate as f64;
            mono[start + i] += 0.5 * (-t / 0.0012).exp() * (2.0 * PI * 2500.0 * t).sin();
        }
    }
    let pcm = mono.iter().flat_map(|v| [*v as f32, (*v * 0.5) as f32]);
    (pcm.collect(), starts)
}

/// Bursts not heard within 60 ms of their time, by the same rule as speed.py:
/// more than 12 dB down counts as lost.
fn lost(pcm: &[f32], starts: &[usize], rate: usize, speed: f64) -> usize {
    let peak = 0.36;
    let near = |start: &&usize| {
        let at = (**start as f64 / speed) as usize;
        let from = at.saturating_sub(rate * 6 / 100) * 2;
        let to = ((at + rate * 6 / 100) * 2).min(pcm.len());
        pcm[from..to].iter().any(|v| v.abs() > peak / 4.0)
    };
    starts.len() - starts.iter().filter(near).count()
}

#[test]
fn fast_speech_keeps_isolated_attacks() {
    for rate in [8_000, 44_100, 48_000] {
        let (input, starts) = bursts(rate);
        for speed in [0.5, 1.0, 1.25, 1.5, 2.0, 2.5, 3.0] {
            for hybrid in [false, true] {
                let mut r = Renderer::new(rate, 2).unwrap();
                r.set_experimental_hybrid(hybrid);
                r.set_speed(speed);
                let played = play(&mut r, &input, &[127, 333, 7, 2048, 64], &[]);
                let missing = lost(&played.pcm, &starts, rate, speed);
                assert_eq!(missing, 0, "{rate} Hz {speed}x hybrid={hybrid}");
            }
        }
    }
}

#[test]
fn side_only_attacks_survive_once_across_hop_boundaries() {
    let rate = 48_000;
    for (speed, hop) in [(2.5, 1920), (3.0, 1728)] {
        // Move a one-frame pulse across the whole hop. The channels
        // cancel in the mono signal used by the pitch search.
        let starts: Vec<_> = (0..hop)
            .step_by(31)
            .enumerate()
            .map(|(n, phase)| (n + 1) * 4 * hop + phase)
            .collect();
        let mut input = vec![0.; (starts.len() + 3) * 4 * hop * 2];
        for &at in &starts {
            input[2 * at] = 0.5;
            input[2 * at + 1] = -0.5;
        }
        for hybrid in [false, true] {
            let render = |blocks: &[usize]| {
                let mut r = Renderer::new(rate, 2).unwrap();
                r.set_experimental_hybrid(hybrid);
                r.set_speed(speed);
                play(&mut r, &input, blocks, &[]).pcm
            };
            let pcm = render(&[1, 113, 2077]);
            assert!(pcm == render(&[1152]));
            let peaks: Vec<_> = pcm
                .as_chunks::<2>()
                .0
                .iter()
                .enumerate()
                .filter(|(_, pair)| pair[0].abs() > 0.1)
                .collect();
            assert_eq!(peaks.len(), starts.len(), "{speed}x hybrid={hybrid}");
            for ((frame, pair), at) in peaks.iter().zip(&starts) {
                assert_eq!(pair[0], -pair[1]);
                assert!((*frame as f64 * speed - *at as f64).abs() < hop as f64);
            }
        }
    }
}

#[test]
fn short_low_rate_endings_track_the_crossfade() {
    for rate in [8000, 11025] {
        let input: Vec<_> = (0..4 * rate + 37)
            .flat_map(|i| {
                let tone = (2. * PI * 147. * i as f64 / rate as f64).sin();
                [0.3 * tone as f32, i as f32 * RAMP]
            })
            .collect();
        for hybrid in [false, true] {
            let mut r = Renderer::new(rate, 2).unwrap();
            r.set_experimental_hybrid(hybrid);
            r.set_speed(3.);
            let played = play(&mut r, &input, &[113, 1024], &[]);
            let error = clock_error(&played, rate, 0.);
            assert!(error < 6., "{rate} Hz hybrid={hybrid}: {error} ms");
        }
    }
}

#[test]
fn masked_stereo_attacks_survive_fast_speech() {
    let rate = 48000;
    let starts: Vec<_> = (0..51).map(|i| 4800 + i * 9571).collect();
    let mut input: Vec<_> = (0..rate * 11)
        .flat_map(|i| [0.12 * (2. * PI * 220. * i as f64 / rate as f64).sin() as f32; 2])
        .collect();
    for &at in &starts {
        input[2 * at] += 0.6;
        input[2 * at + 1] -= 0.6;
    }
    for hybrid in [true, false] {
        for speed in [3., 2.5] {
            let mut r = Renderer::new(rate, 2).unwrap();
            r.set_experimental_hybrid(hybrid);
            r.set_speed(speed);
            let played = play(&mut r, &input, &[113, 1024], &[]);
            let hits: Vec<_> = played
                .pcm
                .as_chunks::<2>()
                .0
                .iter()
                .enumerate()
                .filter(|(_, pair)| (pair[0] - pair[1]).abs() > 0.3)
                .map(|(at, _)| at)
                .collect();
            assert_eq!(hits.len(), starts.len(), "{speed}x hybrid={hybrid}");
            for (at, source) in hits.iter().zip(&starts) {
                assert!((*at as f64 * speed - *source as f64).abs() < rate as f64 * 0.06 * speed);
            }
        }
    }
}

#[test]
fn steady_tones_keep_their_pitch() {
    for hybrid in [true, false] {
        for (rate, hz, speed) in [
            (48000, 330., 3.),
            (48000, 220., 3.),
            (8000, 147., 3.),
            (48000, 82., 1.5),
            (192000, 82., 1.75),
        ] {
            let input: Vec<_> = (0..rate * 3)
                .flat_map(|i| [0.3 * (2. * PI * hz * i as f64 / rate as f64).sin() as f32; 2])
                .collect();
            let mut r = Renderer::new(rate, 2).unwrap();
            r.set_experimental_hybrid(hybrid);
            r.set_speed(speed);
            let played = play(&mut r, &input, &[1024], &[]);
            // Measure cycles across the steady section, excluding the file fades.
            let crossings: Vec<_> = played
                .pcm
                .as_chunks::<2>()
                .0
                .windows(2)
                .enumerate()
                .filter(|(i, p)| {
                    *i > rate / 10 && *i < rate * 9 / 10 && p[0][0] < 0. && p[1][0] >= 0.
                })
                .map(|(i, _)| i)
                .collect();
            let periods = crossings.len() - 1;
            let measured = (periods * rate) as f64 / (crossings[periods] - crossings[0]) as f64;
            assert!(
                (measured - hz).abs() < 0.6,
                "{rate} Hz {speed}x hybrid={hybrid}: {hz} became {measured}"
            );
        }
    }
}
