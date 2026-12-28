//! The end of a file through the scaler, the decoder and the headless engine,
//! on synthetic stereo. Every render must end on the file's own last samples,
//! at the file's own last source time, once.
#![cfg(feature = "playback")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use podlist_core::domain::types::{Chapter, ResolvedAudioSettings, TrimSilence};
use podlist_core::playback::{
    AudioDecoder, AudioInput, AudioTrack, PlaybackCommand, PlaybackEngine, PlaybackEvent,
    SleepMode, SourceSpan, WsolaTimeScaler,
};
use std::f64::consts::TAU;
use std::time::{Duration, Instant};

const RATE: u32 = 48_000;
const SPEEDS: [f64; 10] = [0.5, 0.75, 0.9, 1.0, 1.1, 1.5, 2.0, 2.35, 2.5, 3.0];
const TRIMS: [TrimSilence; 2] = [TrimSilence::Off, TrimSilence::Aggressive];

/// Loud and never repeating, so the last samples cannot match by accident.
fn speech(frames: usize) -> Vec<i16> {
    let mut seed = 1u32;
    (0..frames)
        .map(|i| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let tone = (TAU * 220.0 * i as f64 / RATE as f64).sin() * 8_000.0;
            tone as i16 + (seed >> 21) as i16
        })
        .collect()
}

fn float(samples: &[i16]) -> Vec<f32> {
    samples.iter().map(|&s| s as f32 / 32768.0).collect()
}

fn stereo(samples: &[f32]) -> Vec<f32> {
    samples.iter().flat_map(|&s| [s, -s]).collect()
}

/// The left channel, after checking that the right one mirrors it.
fn left(pcm: &[f32]) -> Vec<f32> {
    let frames = pcm.as_chunks::<2>().0;
    assert!(frames.iter().all(|f| f[0].is_finite() && f[0] == -f[1]));
    frames.iter().map(|f| f[0]).collect()
}

/// 16-bit stereo WAV with `samples` on the left, inverted on the right.
fn wav(rate: u32, samples: &[i16]) -> AudioInput {
    let data = samples.len() as u32 * 4;
    let mut out = b"RIFF".to_vec();
    out.extend((36 + data).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1u16, 2].map(u16::to_le_bytes).concat());
    out.extend([rate, rate * 4].map(u32::to_le_bytes).concat());
    out.extend([4u16, 16].map(u16::to_le_bytes).concat());
    out.extend(b"data");
    out.extend(data.to_le_bytes());
    for &s in samples {
        out.extend([s, -s].map(i16::to_le_bytes).concat());
    }
    AudioInput::Memory {
        bytes: out,
        hint: Some("wav".into()),
    }
}

fn settings(trim_silence: TrimSilence) -> ResolvedAudioSettings {
    ResolvedAudioSettings {
        trim_silence,
        ..Default::default()
    }
}

fn open(samples: &[i16], speed: f64, trim: TrimSilence) -> AudioDecoder {
    AudioDecoder::open(wav(RATE, samples), RATE, speed, &settings(trim)).unwrap()
}

#[derive(Default)]
struct Output {
    pcm: Vec<f32>,
    spans: Vec<SourceSpan>,
}

impl Output {
    fn step(&mut self, dec: &mut AudioDecoder) -> bool {
        let before = self.pcm.len();
        let more = dec.decode_next_into(&mut self.pcm).unwrap();
        let added = self.pcm.len() - before;
        assert_eq!(more, added > 0);
        let frames: f64 = dec.source_spans().iter().map(|s| s.frames).sum();
        assert!((frames - (added / 2) as f64).abs() < 1e-3);
        self.spans.extend(dec.source_spans());
        more
    }

    /// Decode to the end, then make sure that the end stays the end.
    fn rest(mut self, dec: &mut AudioDecoder) -> Self {
        while self.step(dec) {}
        for _ in 0..3 {
            assert!(dec.is_finished());
            assert!(!self.step(dec));
            assert!(dec.source_spans().is_empty());
        }
        self
    }

    fn assert_clock_reaches(&self, end: f64, what: &str) {
        for pair in self.spans.windows(2) {
            assert!(pair[1].start >= pair[0].end - 1e-6, "{what}: {pair:?}");
        }
        let last = self.spans.last().unwrap().end;
        assert!((last - end).abs() < 1e-6, "{what}: ended at {last}");
    }
}

/// The last `frames` of `out` are the last of `source`, sample for sample.
fn assert_same_end(out: &[f32], source: &[f32], frames: usize, what: &str) {
    let (out_from, from) = (out.len() - frames, source.len() - frames);
    assert!(out[out_from..] == source[from..], "{what}");
}

#[test]
fn the_scaler_ends_on_the_last_frame_after_exactly_the_length_asked_for() {
    for rate in [8_000, 44_100, 48_000] {
        let step = rate as usize / 50;
        let input = stereo(&float(&speech(step * 10)));
        for speed in SPEEDS {
            // Every phase of the step that the end can fall on.
            for frames in (0..step * 10).step_by(step / 5).chain([1, 2, 3, 5]) {
                let what = format!("{rate} Hz {speed}x {frames} frames");
                let input = &input[..frames * 2];
                let mut scaler = WsolaTimeScaler::new(rate, speed);
                let reserve = scaler.reserve_frames().min(frames);
                let (first, rest) = input.split_at((frames - reserve) * 2);
                let mut out = Vec::new();
                scaler.process(first, &mut out);
                scaler.finish(rest, &mut out);

                let wanted = (frames as f64 / speed).round() as usize;
                let wanted = wanted.max(frames.min(1));
                if speed < 1.0 && frames < step * 3 / 2 {
                    // Too short to slow down. Fading it into itself can round.
                    assert_eq!(out.len(), input.len(), "{what}");
                    let same = out.iter().zip(input).all(|(a, b)| (a - b).abs() < 1e-6);
                    assert!(same, "{what}");
                } else {
                    assert_eq!(out.len() / 2, wanted, "{what}");
                }
                if speed == 1.0 {
                    assert_eq!(out, input, "{what}");
                }
                // The last fade leaves at least 5 ms.
                if out.len() / 2 > step * 3 / 2 {
                    assert_same_end(&left(&out), &left(input), step / 8, &what);
                }

                let length = out.len();
                scaler.finish(&[], &mut out);
                assert_eq!(out.len(), length, "{what}: finished twice");
            }
        }
    }
}

#[test]
fn finishing_without_a_reserve_or_after_any_change_keeps_the_end_and_resets() {
    let input = stereo(&float(&speech(20_000)));
    let next = stereo(&float(&speech(9_000)));
    for before in [0.5, 1.0, 1.5, 2.0, 2.5, 3.0] {
        for after in [0.75, 1.0, 2.0, 3.0] {
            for frames in (6_000..9_000).step_by(431) {
                let what = format!("{before}x then {after}x at {frames}");
                let mut scaler = WsolaTimeScaler::new(RATE, before);
                let mut out = Vec::new();
                scaler.process(&input[..frames * 2], &mut out);
                let played = out.len() / 2;
                let buffered = scaler.buffered_frames();
                assert!(buffered + scaler.reserve_frames() <= 5760, "{what}");
                scaler.set_speed(after);
                scaler.finish(&[], &mut out);
                assert!(left(&out).iter().all(|s| s.abs() < 0.4), "{what}");
                // Only the pending input is released, even after a speed
                // change. At 1x a search can use up to 320 frames.
                let added = (out.len() / 2 - played) as f64 * after;
                assert!(added <= buffered as f64 + after, "{what}: added {added}");
                if buffered >= 1_440 {
                    let tolerance = if after == 1.0 { 320.0 } else { after };
                    assert!(
                        (added - buffered as f64).abs() <= tolerance,
                        "{what}: added {added} for {buffered}"
                    );
                }

                out.clear();
                scaler.process(&next, &mut out);
                let mut fresh = Vec::new();
                WsolaTimeScaler::new(RATE, after).process(&next, &mut fresh);
                assert!(out == fresh, "{what}: kept something");
            }
        }
    }
}

#[test]
fn files_of_any_length_play_to_their_last_sample() {
    // Decoder packets hold 1,152 frames. Most of these end inside one.
    for frames in [
        1, 2, 100, 479, 960, 1_152, 1_153, 2_241, 3_519, 5_761, 9_600, 24_123,
    ] {
        let samples = speech(frames);
        let source = float(&samples);
        for trim in TRIMS {
            for speed in SPEEDS {
                let what = format!("{frames} frames {speed}x {trim:?}");
                let out = Output::default().rest(&mut open(&samples, speed, trim));
                out.assert_clock_reaches(frames as f64 / RATE as f64, &what);
                let out = left(&out.pcm);
                if speed == 1.0 {
                    assert!(out == source, "{what}");
                } else if speed > 1.0 || frames >= 1_440 {
                    let wanted = (frames as f64 / speed).round().max(1.0) as usize;
                    assert_eq!(out.len(), wanted, "{what}");
                }
                if out.len() > 1_440 {
                    assert_same_end(&out, &source, 120, &what);
                }
            }
        }
    }
}

#[test]
fn a_word_that_ends_the_file_is_heard_after_a_pause() {
    // Quiet, then 60 ms of speech with nothing after it.
    for pause in [5_000, 72_517] {
        let word = speech(2_880);
        let samples = [speech(6_000), vec![0; pause], word.clone()].concat();
        let end = samples.len() as f64 / RATE as f64;
        for trim in TRIMS {
            for speed in SPEEDS {
                let what = format!("{pause} {speed}x {trim:?}");
                let out = Output::default().rest(&mut open(&samples, speed, trim));
                out.assert_clock_reaches(end, &what);
                let pcm = left(&out.pcm);
                assert_same_end(&pcm, &float(&word), 240, &what);
                let trimmed: f64 = out.spans.windows(2).map(|p| p[1].start - p[0].end).sum();
                assert_eq!(
                    trimmed > 0.1,
                    trim != TrimSilence::Off && pause > 48_000,
                    "{what}"
                );
                let kept = (end - trimmed) * RATE as f64 / speed;
                assert!((pcm.len() as f64 - kept).abs() < 1.0, "{what}");
            }
        }
    }
}

#[test]
fn changing_to_1x_near_the_end_keeps_the_rest_of_the_file() {
    for frames in [12_000, 13_343] {
        let samples = speech(frames);
        let source = float(&samples);
        for trim in TRIMS {
            for speed in [0.5, 1.5, 2.0, 2.5, 3.0] {
                // One more packet before each change, until the file runs out.
                let mut packets = 0;
                loop {
                    let mut dec = open(&samples, speed, trim);
                    let mut out = Output::default();
                    if !(0..packets).all(|_| out.step(&mut dec)) || dec.is_finished() {
                        break;
                    }
                    packets += 1;
                    let what = format!("{frames} {speed}x {trim:?} after {packets}");
                    let played = out.pcm.len() / 2;
                    let clock = out.spans.last().map_or(0.0, |s| s.end);
                    dec.set_speed(1.0);
                    let out = out.rest(&mut dec);
                    out.assert_clock_reaches(frames as f64 / RATE as f64, &what);
                    let pcm = left(&out.pcm);
                    // The clock follows the last audible source sample.
                    // The next hop starts at played * speed, which can
                    // precede or follow it. Opposite channels cancel in
                    // the alignment search so this fixture has zero shift.
                    if played > 0 {
                        let heard = (clock * RATE as f64).round() as usize;
                        assert!((pcm[played - 1] - source[heard - 1]).abs() < 1e-5, "{what}");
                    }
                    let owed = frames - (played as f64 * speed).round() as usize;
                    assert_eq!(pcm.len() - played, owed, "{what}");
                    let exact = owed.saturating_sub(960).max(200);
                    assert_same_end(&pcm, &source, exact, &what);
                }
                assert!(packets > 3, "{speed}x only tried {packets}");
            }
        }
    }
}

#[test]
fn passing_through_other_speeds_before_any_plays_leaves_1x_exact() {
    let samples = speech(20_000);
    for trim in TRIMS {
        let mut dec = open(&samples, 1.0, trim);
        let mut out = Output::default();
        out.step(&mut dec);
        for speed in [3.0, 1.5, 1.0] {
            dec.set_speed(speed);
        }
        let out = out.rest(&mut dec);
        assert!(left(&out.pcm) == float(&samples));
    }
}

#[test]
fn a_seek_after_the_end_or_with_audio_in_reserve_starts_clean() {
    let samples = speech(24_123);
    for trim in TRIMS {
        for speed in [0.75, 1.0, 1.5, 3.0] {
            for target in [0.0, 0.25, 0.45, 0.501] {
                let what = format!("{speed}x {trim:?} to {target}");
                let mut fresh = open(&samples, speed, trim);
                let landed = fresh.seek(target).unwrap();
                let fresh = Output::default().rest(&mut fresh);

                for packets in [1, 3, usize::MAX] {
                    let mut dec = open(&samples, speed, trim);
                    let mut old = Output::default();
                    (0..packets).all(|_| old.step(&mut dec));
                    assert_eq!(dec.seek(target).unwrap(), landed);
                    assert!(dec.source_spans().is_empty() && !dec.is_finished());
                    let out = Output::default().rest(&mut dec);
                    assert!(out.pcm == fresh.pcm, "{what}");
                    assert_eq!(out.spans, fresh.spans, "{what}");
                    assert_eq!(out.spans[0].start, landed, "{what}");
                    out.assert_clock_reaches(24_123.0 / RATE as f64, &what);
                }
            }
        }
    }
}

#[test]
fn a_resampled_file_ends_at_its_own_duration() {
    let samples = speech(30_001);
    for trim in TRIMS {
        for speed in SPEEDS {
            let input = wav(44_100, &samples);
            let mut dec = AudioDecoder::open(input, RATE, speed, &settings(trim)).unwrap();
            let out = Output::default().rest(&mut dec);
            let seconds = 30_001.0 / 44_100.0;
            out.assert_clock_reaches(seconds, &format!("{speed}x {trim:?}"));
            let wanted = seconds * RATE as f64 / speed;
            let frames = (out.pcm.len() / 2) as f64;
            assert!((frames - wanted).abs() <= 2.0, "{speed}x: {frames}");
        }
    }
}

struct Player(PlaybackEngine, async_channel::Receiver<PlaybackEvent>);

impl Player {
    fn load(samples: &[i16], speed: f64, trim: TrimSilence, chapters: &[f64]) -> Self {
        let (engine, events) = PlaybackEngine::spawn_headless(true);
        engine.send(PlaybackCommand::Load(Box::new(AudioTrack {
            episode_id: "tail".into(),
            playlist_id: "default".into(),
            title: String::new(),
            podcast: String::new(),
            artwork_url: String::new(),
            input: wav(RATE, samples),
            start_position: 0.0,
            duration_hint: None,
            speed,
            skip_outro: 0.0,
            audio_settings: settings(trim),
            chapters: chapters
                .iter()
                .map(|&start| Chapter {
                    start,
                    title: String::new(),
                    artwork: None,
                    url: None,
                })
                .collect(),
            autoplay: true,
        })));
        Self(engine, events)
    }

    fn next(&self) -> PlaybackEvent {
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            if let Ok(event) = self.1.try_recv() {
                return event;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("no playback event");
    }

    /// The last Position and whether it slept, after exactly one end event.
    fn end(&self) -> (f64, bool) {
        let mut position = 0.0;
        let slept = loop {
            match self.next() {
                PlaybackEvent::Snapshot(s) => position = s.position,
                PlaybackEvent::TrackEnded { sleep_at_end, .. } => break sleep_at_end,
            }
        };
        std::thread::sleep(Duration::from_millis(150));
        assert!(self.1.try_recv().is_err(), "an event after the end");
        (position, slept)
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.0.send(PlaybackCommand::Shutdown);
    }
}

#[test]
fn the_engine_ends_and_sleeps_once_at_the_real_end() {
    let samples = speech(33_333);
    let end = 33_333.0 / RATE as f64;
    for trim in TRIMS {
        for speed in [1.0, 1.5, 2.0, 3.0] {
            for sleep in [None, Some(SleepMode::EpisodeEnd)] {
                let player = Player::load(&samples, speed, trim, &[]);
                player.0.send(PlaybackCommand::SetSleep(sleep));
                let (position, slept) = player.end();
                assert!((position - end).abs() < 1e-3, "{speed}x: {position}");
                assert_eq!(slept, sleep.is_some());
            }
        }
    }
}

#[test]
fn sleeping_at_a_chapter_inside_the_tail_keeps_what_follows() {
    let samples = speech(48_000);
    // Both starts are inside the audio that only the end of the file releases.
    for boundary in [0.94, 0.98] {
        for speed in [1.5, 3.0] {
            let player = Player::load(&samples, speed, TrimSilence::Off, &[0.0, boundary]);
            let sleep = Some(SleepMode::ChapterEnd);
            player.0.send(PlaybackCommand::SetSleep(sleep));
            let mut playing = false;
            let stopped = loop {
                match player.next() {
                    PlaybackEvent::Snapshot(s) if playing && !s.playing => break s.position,
                    PlaybackEvent::Snapshot(s) => playing = s.playing,
                    PlaybackEvent::TrackEnded { .. } => panic!("ended before the sleep"),
                }
            };
            assert!((stopped - boundary).abs() < 0.002, "{speed}x: {stopped}");
            player.0.send(PlaybackCommand::Play);
            let (position, slept) = player.end();
            assert!((position - 1.0).abs() < 1e-3, "{speed}x: {position}");
            assert!(!slept);
        }
    }
}

#[test]
fn desktop_spans_track_heard_frames_inside_packets() {
    let mut bytes = b"RIFF".to_vec();
    let data = 6 * RATE * 8;
    bytes.extend((36 + data).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16u32.to_le_bytes());
    bytes.extend([3u16, 2].map(u16::to_le_bytes).concat());
    bytes.extend([RATE, RATE * 8].map(u32::to_le_bytes).concat());
    bytes.extend([8u16, 32].map(u16::to_le_bytes).concat());
    bytes.extend(b"data");
    bytes.extend(data.to_le_bytes());
    const RAMP: f32 = 1.0 / (1u32 << 26) as f32;
    for i in 0..RATE * 6 {
        let tone = 0.3 * (TAU * 220. * i as f64 / RATE as f64).sin();
        bytes.extend((tone as f32).to_le_bytes());
        bytes.extend((i as f32 * RAMP).to_le_bytes());
    }
    for (rate, speed, change) in [
        (RATE, 2.5, false),
        (RATE, 3., false),
        (44_100, 2.5, true),
        (8_000, 3., true),
    ] {
        let input = AudioInput::Memory {
            bytes: bytes.clone(),
            hint: Some("wav".into()),
        };
        let mut dec = AudioDecoder::open(input, rate, speed, &settings(TrimSilence::Off)).unwrap();
        let mut output = Output::default();
        if change {
            for next in [1., 1.5, 2.5, 3.].into_iter().cycle().take(24) {
                for _ in 0..3 {
                    assert!(output.step(&mut dec));
                }
                dec.set_speed(next);
            }
        }
        let output = output.rest(&mut dec);
        output.assert_clock_reaches(6., "ramp");
        let mut start = 0.0_f64;
        let mut worst = 0.0_f64;
        for span in output.spans {
            for frame in start.ceil() as usize..(start + span.frames).ceil() as usize {
                if frame > rate as usize / 50 && frame + rate as usize / 50 < output.pcm.len() / 2 {
                    let source =
                        span.start + (span.end - span.start) * (frame as f64 - start) / span.frames;
                    let heard = f64::from(output.pcm[2 * frame + 1] / RAMP) / RATE as f64;
                    worst = worst.max((source - heard).abs() * 1000.);
                }
            }
            start += span.frames;
        }
        eprintln!("{rate} Hz {speed}x changes={change} maximum error {worst} ms");
        assert!(
            worst < 6.,
            "{rate} Hz {speed}x changes={change}: {worst} ms"
        );
    }
}
