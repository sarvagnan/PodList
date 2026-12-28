//! Speed scaling on synthetic stereo. The left channel is a tone. The right
//! channel is a quiet ramp that names the source frame each output frame plays.
#![cfg(feature = "playback")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use podlist_core::playback::WsolaTimeScaler;
use std::f64::consts::PI;

const LEVEL: f64 = 0.3;
const RAMP: f32 = 1.0 / (1u32 << 26) as f32;
const SPEEDS: [f64; 11] = [0.5, 0.75, 0.9, 1.1, 1.5, 2.0, 2.25, 2.35, 2.5, 2.75, 3.0];
/// Block lengths in frames, repeated until the input ends.
const BLOCKS: [&[usize]; 5] = [
    &[1152],
    &[1024],
    &[usize::MAX],
    &[1, 7, 4096, 333, 0, 2048, 64],
    &[97],
];

fn source(rate: u32, seconds: f64, hz: f64) -> Vec<f32> {
    (0..(rate as f64 * seconds) as usize)
        .flat_map(|i| {
            let tone = LEVEL * (2.0 * PI * hz * i as f64 / rate as f64).sin();
            [tone as f32, i as f32 * RAMP]
        })
        .collect()
}

/// Feed `input` in `blocks`, changing speed at each `(source frame, speed)`.
/// Returns the output and the output frame of each change.
fn play(
    scaler: &mut WsolaTimeScaler,
    input: &[f32],
    blocks: &[usize],
    changes: &[(usize, f64)],
) -> (Vec<f32>, Vec<usize>) {
    let (mut out, mut marks, mut at) = (Vec::new(), Vec::new(), 0);
    let mut sizes = blocks.iter().copied().cycle();
    let mut changes = changes.iter().copied().peekable();
    let total = input.len() / 2;
    while at < total {
        if let Some((_, speed)) = changes.next_if(|c| c.0 == at) {
            scaler.set_speed(speed);
            marks.push(out.len() / 2);
        }
        let stop = changes.peek().map_or(total, |c| c.0.min(total));
        let end = at.saturating_add(sizes.next().unwrap()).min(stop);
        scaler.process(&input[at * 2..end * 2], &mut out);
        at = end;
    }
    (out, marks)
}

fn ms(rate: u32, ms: f64) -> f64 {
    rate as f64 * ms / 1000.0
}

/// The largest sample step relative to the tone's own largest step.
fn step_ratio(out: &[f32], rate: u32, hz: f64) -> f64 {
    let largest = out
        .as_chunks::<2>()
        .0
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).abs())
        .fold(0.0_f32, f32::max);
    largest as f64 / (2.0 * LEVEL * (PI * hz / rate as f64).sin())
}

#[test]
fn length_and_source_time_hold_at_every_speed_and_block_length() {
    for rate in [8_000, 22_050, 44_100, 48_000, 96_000] {
        let input = source(rate, 0.8, 220.0);
        for speed in SPEEDS {
            let mut first: Option<Vec<f32>> = None;
            for blocks in BLOCKS {
                let mut scaler = WsolaTimeScaler::new(rate, speed);
                let (out, _) = play(&mut scaler, &input, blocks, &[]);
                let what = format!("{rate} Hz {speed}x {:?}", &blocks[..1]);

                // Only the audio still held at the end is missing.
                let short = input.len() as f64 / 2.0 - out.len() as f64 / 2.0 * speed;
                assert!(short.abs() < ms(rate, 50.0), "{what}: {short} frames short");

                // A window's search and overlap are all that move the source.
                for (i, frame) in out.as_chunks::<2>().0.iter().enumerate() {
                    if (i as f64) < ms(rate, 20.0) {
                        continue; // fades in from silence
                    }
                    let error = (frame[1] / RAMP) as f64 - i as f64 * speed;
                    assert!(error.abs() < ms(rate, 45.0), "{what}: {error} at {i}");
                }
                assert!(step_ratio(&out, rate, 220.0) < 1.1, "{what}");
                match &first {
                    Some(first) => assert!(*first == out, "{what} depends on its blocks"),
                    None => first = Some(out),
                }
            }
        }
    }
}

#[test]
fn high_speed_error_does_not_grow_with_length() {
    for speed in [2.35, 2.5, 3.0] {
        for seconds in [3.0, 30.0] {
            let input = source(16_000, seconds, 220.0);
            let mut scaler = WsolaTimeScaler::new(16_000, speed);
            let (out, _) = play(&mut scaler, &input, &[1152], &[]);
            let error = out.len() as f64 / 2.0 / 16.0 - seconds * 1000.0 / speed;
            assert!(error.abs() < 21.0, "{speed}x {seconds}s: {error} ms");
        }
    }
}

#[test]
fn repeated_changes_through_1x_stay_smooth_and_keep_source_time() {
    for rate in [8_000, 44_100, 48_000] {
        for speed in [0.5, 0.8, 1.5, 2.5, 3.0] {
            // Uneven spacing puts the changes at different phases.
            let changes: Vec<_> = (0..24)
                .map(|i| {
                    let at = i * rate as usize / 12 + i * i * 37 % (rate as usize / 50);
                    (at, if i % 2 == 0 { 1.0 } else { speed })
                })
                .collect();
            let input = source(rate, 2.05, 220.0);
            let mut first: Option<Vec<f32>> = None;
            for blocks in BLOCKS {
                let mut scaler = WsolaTimeScaler::new(rate, 1.0);
                let (out, marks) = play(&mut scaler, &input, blocks, &changes);
                let what = format!("{rate} Hz 1x-{speed}x {:?}", &blocks[..1]);
                let step = step_ratio(&out, rate, 220.0);
                assert!(step < 1.1, "{what}: step {step}");

                // Each change applies from its output frame on. Every frame
                // plays near the source time that asks for, so nothing old
                // returns and no error builds up.
                let (mut wanted, mut now) = (0.0, 1.0);
                let mut due = marks.iter().zip(&changes).peekable();
                for (i, frame) in out.as_chunks::<2>().0.iter().enumerate() {
                    while let Some((_, change)) = due.next_if(|(mark, _)| **mark == i) {
                        now = change.1;
                    }
                    let error = (frame[1] / RAMP) as f64 - wanted;
                    assert!(error.abs() < ms(rate, 48.0), "{what}: {error} at {i}");
                    wanted += now;
                }

                // Once a return to 1x settles, samples are the source's own.
                for (i, pair) in marks.windows(2).enumerate().step_by(2) {
                    let settled = pair[0] + if i == 0 { 0 } else { ms(rate, 21.0) as usize };
                    let from = (out[settled * 2 + 1] / RAMP).round() as usize;
                    let len = (pair[1] - settled) * 2;
                    assert!(
                        out[settled * 2..][..len] == input[from * 2..][..len],
                        "{what}: 1x section {i} changed samples"
                    );
                }
                match &first {
                    Some(first) => assert!(*first == out, "{what} depends on its blocks"),
                    None => first = Some(out),
                }
            }
        }
    }
}

#[test]
fn a_low_tone_outside_the_search_still_changes_without_a_click() {
    let input = source(48_000, 3.0, 70.0);
    for speed in [0.5, 1.5, 2.5, 3.0] {
        for shift in (0..700).step_by(53) {
            let changes = [
                (30_000 + shift, speed),
                (70_000 + shift, 1.0),
                (90_000 + shift, speed),
                (120_000 + shift, 1.0),
            ];
            let mut scaler = WsolaTimeScaler::new(48_000, 1.0);
            let (out, _) = play(&mut scaler, &input, &[1152], &changes);
            let step = step_ratio(&out, 48_000, 70.0);
            assert!(step < 1.5, "{speed}x shift {shift}: step {step}");
        }
    }
}

#[test]
fn changes_faster_than_a_window_lose_nothing() {
    let input = source(48_000, 1.0, 220.0);
    // Passing through another speed before any of it plays leaves 1x exact.
    let mut scaler = WsolaTimeScaler::new(48_000, 1.0);
    let (out, _) = play(
        &mut scaler,
        &input,
        &[100],
        &[(9_600, 1.5), (9_700, 3.0), (10_000, 1.0)],
    );
    assert!(out == input);

    // Changes on every block neither stall the output nor build up an error.
    let changes: Vec<_> = (1..400)
        .map(|i| (i * 100, [1.0, 3.0, 1.0, 0.5][i % 4]))
        .collect();
    let mut scaler = WsolaTimeScaler::new(48_000, 1.0);
    let (out, _) = play(&mut scaler, &input, &[100], &changes);
    assert!(step_ratio(&out, 48_000, 220.0) < 1.1);
    let last = (out[out.len() - 1] / RAMP) as f64;
    assert!(input.len() as f64 / 2.0 - last < ms(48_000, 50.0), "{last}");
}

#[test]
fn held_audio_stays_under_50_ms_and_is_released_at_1x() {
    for rate in [8_000, 44_100, 48_000, 96_000] {
        let input = source(rate, 1.0, 220.0);
        for speed in SPEEDS {
            let mut scaler = WsolaTimeScaler::new(rate, speed);
            let mut out = Vec::new();
            for (i, block) in input.chunks(200).enumerate() {
                scaler.process(block, &mut out);
                let held = (i + 1) as f64 * 100.0 - out.len() as f64 / 2.0 * speed;
                assert!(held < ms(rate, 50.0), "{rate} Hz {speed}x holds {held}");
            }
            scaler.set_speed(1.0);
            scaler.process(&input[..ms(rate, 50.0) as usize * 2], &mut out);
            let before = out.len();
            scaler.process(&input[..200], &mut out);
            assert!(out[before..] == input[..200], "{rate} Hz {speed}x");
        }
    }
}

#[test]
fn reset_forgets_everything_already_played() {
    let old = source(48_000, 0.7, 330.0);
    let new = source(48_000, 0.5, 220.0);
    for before in [0.5, 1.0, 1.5, 3.0] {
        for via in [before, 1.0, 2.5] {
            for after in [0.75, 1.0, 1.5, 3.0] {
                let mut used = WsolaTimeScaler::new(48_000, before);
                play(&mut used, &old, &[1152], &[(24_000, via)]);
                used.reset();
                used.set_speed(after);
                let mut fresh = WsolaTimeScaler::new(48_000, after);
                let (used, _) = play(&mut used, &new, &[1152], &[]);
                let (fresh, _) = play(&mut fresh, &new, &[1152], &[]);
                assert!(used == fresh, "{before}x, {via}x, seek, {after}x");
            }
        }
    }
}

#[test]
fn both_modes_bound_lookahead_and_flush_to_exact_length() {
    for rate in [8_000, 11_025, 48_000, 192_000] {
        let input = source(rate, 1.003, 220.);
        for hybrid in [false, true] {
            for speed in [1.5, 2., 2.35, 2.5, 3.] {
                let mut scaler = WsolaTimeScaler::new(rate, speed);
                scaler.set_experimental_hybrid(hybrid);
                let reserve = scaler.reserve_frames();
                let (body, tail) = input.split_at(input.len() - reserve * 2);
                let mut out = Vec::new();
                for block in body.chunks(226) {
                    scaler.process(block, &mut out);
                    let held = scaler.buffered_frames();
                    let what = format!("{rate} Hz {speed}x hybrid={hybrid} held={held}");
                    assert!((held as f64) < ms(rate, 50.), "{what}");
                    assert!(((held + reserve) as f64) <= ms(rate, 120.), "{what}");
                }
                scaler.finish(tail, &mut out);
                assert_eq!(
                    out.len() / 2,
                    (input.len() as f64 / 2. / speed).round() as usize
                );
                assert_eq!(out.last(), input.last());
            }
        }
    }
}

#[test]
fn returning_to_normal_speed_waits_for_a_late_low_pitch_tail() {
    let rate = 192_000;
    let input: Vec<_> = (0..30_000)
        .flat_map(|i| [(LEVEL * (2.0 * PI * i as f64 * 82. / rate as f64).sin()) as f32; 2])
        .collect();
    // Four hops leave the matched tail beyond the normal 1x search.
    // Splitting the next packet must not truncate the crossfade.
    let at = 4609 + 3 * 3072;
    let changes = [(at, 1.), (at + 1279, 2.)];
    let run = |blocks: &[usize]| {
        let mut scaler = WsolaTimeScaler::new(rate, 1.5);
        play(&mut scaler, &input, blocks, &changes).0
    };
    let whole = run(&[usize::MAX]);
    let split = run(&[at, 1023, 256]);
    assert_eq!(whole.len(), split.len());
    assert!(whole == split);
}
