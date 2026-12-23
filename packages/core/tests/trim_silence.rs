//! Trim Silence through the decoder and the headless engine, on synthetic
//! one-sided stereo. Output frames are checked against the source time that
//! the decoder claims for them.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use podlist_core::domain::types::{Chapter, ResolvedAudioSettings, TrimSilence};
use podlist_core::playback::{
    AudioDecoder, AudioInput, AudioTrack, PlaybackCommand, PlaybackEngine, PlaybackEvent,
    SleepMode, SourceSpan, WsolaTimeScaler,
};
use std::f64::consts::TAU;
use std::time::{Duration, Instant};

const STRENGTHS: [TrimSilence; 3] = [
    TrimSilence::Gentle,
    TrimSilence::Balanced,
    TrimSilence::Aggressive,
];

/// Speech at 0–1 s, 3–4 s and 6 s to the end, with room tone between.
const SPEECH: [(f64, f64); 3] = [(0.0, 1.0), (3.0, 4.0), (6.0, 6.503)];
const DURATION: f64 = 6.503;

fn source(rate: u32, seconds: f64) -> Vec<i16> {
    (0..(seconds * rate as f64).round() as usize)
        .map(|i| {
            let t = i as f64 / rate as f64;
            let (hz, level) = if SPEECH.iter().any(|&(a, b)| t >= a && t < b) {
                (440.0, 8_000.0)
            } else {
                (73.0, 24.0)
            };
            ((TAU * hz * t).sin() * level) as i16
        })
        .collect()
}

/// 16-bit stereo WAV with `samples` in the right channel only.
fn wav(rate: u32, samples: &[i16]) -> AudioInput {
    let data = samples.len() as u32 * 4;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for &sample in samples {
        out.extend_from_slice(&0i16.to_le_bytes());
        out.extend_from_slice(&sample.to_le_bytes());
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

fn open(rate: u32, samples: &[i16], speed: f64, trim: TrimSilence) -> AudioDecoder {
    AudioDecoder::open(wav(rate, samples), 48_000, speed, &settings(trim)).unwrap()
}

#[derive(Default)]
struct Output {
    right: Vec<f32>,
    spans: Vec<SourceSpan>,
}

impl Output {
    /// Decode one chunk. False at the end of the file.
    fn step(&mut self, dec: &mut AudioDecoder) -> bool {
        let mut pcm = Vec::new();
        let more = dec.decode_next_into(&mut pcm).unwrap();
        assert_eq!(more, !pcm.is_empty());
        let frames: f64 = dec.source_spans().iter().map(|s| s.frames).sum();
        assert!((frames - (pcm.len() / 2) as f64).abs() < 1e-3);
        for frame in pcm.as_chunks::<2>().0 {
            assert_eq!(frame[0], 0.0);
            self.right.push(frame[1]);
        }
        self.spans.extend(dec.source_spans());
        more
    }

    fn rest(mut self, dec: &mut AudioDecoder) -> Self {
        while self.step(dec) {}
        self
    }

    fn source_time(&self, frame: usize) -> f64 {
        let mut at = 0.0;
        for span in &self.spans {
            if frame as f64 + 0.001 < at + span.frames {
                let into = (frame as f64 - at).max(0.0) / span.frames;
                return span.start + into * (span.end - span.start);
            }
            at += span.frames;
        }
        panic!("frame {frame} has no source time");
    }

    fn removed(&self) -> f64 {
        self.spans
            .windows(2)
            .map(|pair| pair[1].start - pair[0].end)
            .sum()
    }

    /// Source time only moves forward, from the start to `end`.
    fn assert_covers(&self, end: f64, tolerance: f64) {
        assert!(self.spans[0].start.abs() < 1e-9);
        for pair in self.spans.windows(2) {
            assert!(pair[0].end >= pair[0].start - 1e-9);
            assert!(pair[1].start >= pair[0].end - 1e-6, "{pair:?}");
        }
        let last = self.spans.last().unwrap().end;
        assert!((last - end).abs() <= tolerance, "ended at {last}");
    }

    /// The source times where speech starts and stops in the output.
    fn speech(&self) -> Vec<(f64, f64)> {
        let loud: Vec<usize> = (0..self.right.len())
            .filter(|&i| self.right[i].abs() > 0.05)
            .collect();
        loud.chunk_by(|a, b| b - a < 4_800)
            .map(|run| {
                (
                    self.source_time(run[0]),
                    self.source_time(*run.last().unwrap()),
                )
            })
            .collect()
    }

    fn assert_speech_in_place(&self, tolerance: f64) {
        let speech = self.speech();
        assert_eq!(speech.len(), SPEECH.len(), "{speech:?}");
        for (found, expected) in speech.iter().zip(SPEECH) {
            assert!((found.0 - expected.0).abs() < tolerance, "{found:?}");
            assert!((found.1 - expected.1).abs() < tolerance, "{found:?}");
        }
    }
}

#[test]
fn off_leaves_every_sample_and_its_time_unchanged() {
    let samples = source(48_000, DURATION);
    let expected: Vec<f32> = samples.iter().map(|&s| s as f32 / 32768.0).collect();
    let out = Output::default().rest(&mut open(48_000, &samples, 1.0, TrimSilence::Off));
    assert_eq!(out.right, expected);
    assert!(out.removed().abs() < 1e-6);
    out.assert_covers(DURATION, 1e-6);

    // At other speeds the output is the scaler's and nothing else, to the end.
    let stereo: Vec<f32> = expected.iter().flat_map(|&s| [0.0, s]).collect();
    for speed in [0.75, 1.5] {
        let out = Output::default().rest(&mut open(48_000, &samples, speed, TrimSilence::Off));
        let mut scaled = Vec::new();
        let mut scaler = WsolaTimeScaler::new(48_000, speed);
        let (first, rest) = stereo.split_at(stereo.len() - scaler.reserve_frames() * 2);
        scaler.process(first, &mut scaled);
        scaler.finish(rest, &mut scaled);
        let scaled: Vec<f32> = scaled.as_chunks::<2>().0.iter().map(|f| f[1]).collect();
        assert_eq!(out.right, scaled);
        assert!(out.removed().abs() < 1e-6);
        out.assert_covers(DURATION, 1e-6);
    }
}

#[test]
fn every_strength_plays_each_kept_frame_at_its_own_source_time() {
    let samples = source(48_000, DURATION);
    let mut lengths = vec![samples.len()];
    // Two 2 s pauses, each losing the same 10 ms windows as on Android.
    for (trim, windows) in STRENGTHS.into_iter().zip([48, 82, 118]) {
        let out = Output::default().rest(&mut open(48_000, &samples, 1.0, trim));
        out.assert_covers(DURATION, 1e-6);
        assert!((out.removed() - windows as f64 * 0.02).abs() < 1e-6);
        assert_eq!(out.right.len(), samples.len() - windows * 2 * 480);

        let mut at = 0;
        for span in &out.spans {
            let first = (span.start * 48_000.0).round() as usize;
            for i in 0..span.frames.round() as usize {
                assert_eq!(out.right[at], samples[first + i] as f32 / 32768.0);
                at += 1;
            }
        }
        assert_eq!(at, out.right.len());

        // All speech, 180 ms after it and 60 ms before it are played.
        for (start, end) in SPEECH {
            let (start, end) = ((start - 0.06).max(0.0), (end + 0.18).min(DURATION));
            assert!(!out.spans.windows(2).any(|p| p[1].start - p[0].end > 1e-6
                && p[0].end < end - 1e-6
                && p[1].start > start + 1e-6));
        }
        lengths.push(out.right.len());
    }
    assert!(lengths.is_sorted_by(|a, b| a > b), "{lengths:?}");
}

#[test]
fn speed_and_resampling_keep_speech_at_its_source_time_to_the_end() {
    let samples = source(44_100, DURATION);
    let check = |trim: TrimSilence, speed: f64| {
        let out = Output::default().rest(&mut open(44_100, &samples, speed, trim));
        out.assert_covers(DURATION, 1e-3);
        // Inside one 20 ms output block the scaler plays at 1x, after a
        // search of up to 7 ms, so its content is that far from the clock.
        out.assert_speech_in_place(0.015 + 0.02 * (speed - 1.0).abs());
        // The audio the scaler still held at the end is played.
        let tail = &out.right[out.right.len() - 1_200..];
        assert!(tail.iter().any(|s| s.abs() > 0.05), "{trim:?} {speed}");
    };
    // Unoptimized scaling is slow enough to be worth a thread per strength.
    std::thread::scope(|scope| {
        for trim in STRENGTHS {
            let check = &check;
            scope.spawn(move || {
                for speed in [0.5, 1.0, 1.5, 2.0, 3.0] {
                    check(trim, speed);
                }
            });
        }
    });
}

#[test]
fn trailing_silence_and_partial_windows_are_flushed_once() {
    // Ends 2.007 s into the pause, between two detector windows.
    let samples = source(48_000, 3.0 - 0.003);
    for speed in [1.0, 1.5] {
        let mut dec = open(48_000, &samples, speed, TrimSilence::Aggressive);
        let out = Output::default().rest(&mut dec);
        out.assert_covers(2.997, 1e-3);
        assert!(out.removed() > 1.0);
        assert!(dec.is_finished());
        let mut again = Vec::new();
        assert!(!dec.decode_next_into(&mut again).unwrap());
        assert!(again.is_empty() && dec.source_spans().is_empty());
    }
    // Shorter than one window.
    let out = Output::default().rest(&mut open(48_000, &samples[..123], 1.0, TrimSilence::Gentle));
    assert_eq!(out.right.len(), 123);
}

#[test]
fn speed_and_strength_changes_during_playback_keep_the_clock() {
    let samples = source(44_100, DURATION);
    let mut dec = open(44_100, &samples, 1.0, TrimSilence::Aggressive);
    let mut out = Output::default();
    // Each change lands at a different point: speech, pause and speech again.
    for (until, speed, trim) in [
        (0.5, 2.0, TrimSilence::Aggressive),
        (2.0, 1.25, TrimSilence::Gentle),
        (3.4, 0.75, TrimSilence::Balanced),
        (4.6, 1.5, TrimSilence::Off),
        (5.0, 1.0, TrimSilence::Aggressive),
    ] {
        while out.spans.last().is_none_or(|s| s.end < until) {
            assert!(out.step(&mut dec));
        }
        dec.set_speed(speed);
        dec.set_audio_settings(&settings(trim));
    }
    let out = out.rest(&mut dec);
    out.assert_covers(DURATION, 1e-3);
    out.assert_speech_in_place(0.035);
}

#[test]
fn a_seek_discards_held_audio_and_restarts_the_clock() {
    let samples = source(48_000, DURATION);
    for trim in STRENGTHS {
        let mut dec = open(48_000, &samples, 1.0, trim);
        let mut before = Output::default();
        while before.spans.last().is_none_or(|s| s.end < 2.0) {
            before.step(&mut dec);
        }
        // Into a pause, so the quiet count must start again too.
        let landed = dec.seek(4.5).unwrap();
        assert!((landed - 4.5).abs() < 0.05);
        let out = Output::default().rest(&mut dec);
        assert_eq!(out.spans[0].start, landed);
        let first = (landed * 48_000.0).round() as usize;
        let quiet = 24 * 480;
        for (i, sample) in out.right[..quiet - 7 * 480].iter().enumerate() {
            assert_eq!(*sample, samples[first + i] as f32 / 32768.0);
        }
        assert_eq!(out.speech().len(), 1);
        assert!((out.speech()[0].0 - 6.0).abs() < 0.01);
        assert!((out.spans.last().unwrap().end - DURATION).abs() < 1e-6);
    }
}

fn track(speed: f64, trim: TrimSilence, skip_outro: f64) -> PlaybackCommand {
    let chapter = |start| Chapter {
        start,
        title: String::new(),
        artwork: None,
        url: None,
    };
    PlaybackCommand::Load(Box::new(AudioTrack {
        episode_id: "trim".into(),
        playlist_id: "default".into(),
        title: String::new(),
        podcast: String::new(),
        artwork_url: String::new(),
        input: wav(44_100, &source(44_100, DURATION)),
        start_position: 0.0,
        duration_hint: None,
        speed,
        skip_outro,
        audio_settings: settings(trim),
        chapters: vec![chapter(0.0), chapter(2.5), chapter(6.0)],
        autoplay: true,
    }))
}

/// Next event, failing rather than hanging when the engine goes quiet.
fn next(events: &async_channel::Receiver<PlaybackEvent>) -> PlaybackEvent {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if let Ok(event) = events.try_recv() {
            return event;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("no playback event");
}

#[test]
fn engine_reports_heard_positions_and_ends_once() {
    let (engine, events) = PlaybackEngine::spawn_headless(true);
    engine.send(track(1.0, TrimSilence::Aggressive, 0.0));
    let mut started = None;
    let mut last = 0.0;
    let ended_after = loop {
        match next(&events) {
            PlaybackEvent::Snapshot(s) => {
                assert!(s.error.is_empty(), "{}", s.error);
                assert!(s.position >= last, "{} after {last}", s.position);
                last = s.position;
                if s.playing {
                    let since = started.get_or_insert_with(Instant::now).elapsed();
                    // Queued audio is not heard yet. Nothing is trimmed here.
                    if s.position < 1.0 {
                        assert!(s.position <= since.as_secs_f64() + 0.1, "{}", s.position);
                    }
                }
            }
            PlaybackEvent::TrackEnded { sleep_at_end, .. } => {
                assert!(!sleep_at_end);
                break started.unwrap().elapsed().as_secs_f64();
            }
        }
    };
    assert!((last - DURATION).abs() < 0.001, "ended at {last}");
    // All the kept audio was played before the end was reported.
    assert!(ended_after > DURATION - 2.36 - 0.1, "{ended_after}");
    std::thread::sleep(Duration::from_millis(300));
    assert!(events.try_recv().is_err());
    engine.send(PlaybackCommand::Shutdown);
}

#[test]
fn engine_sleeps_at_a_chapter_inside_a_trimmed_pause_then_resumes() {
    for speed in [1.5, 3.0] {
        let (engine, events) = PlaybackEngine::spawn_headless(true);
        engine.send(track(speed, TrimSilence::Aggressive, 0.0));
        engine.send(PlaybackCommand::SetSleep(Some(SleepMode::ChapterEnd)));
        let mut playing = false;
        let stopped = loop {
            if let PlaybackEvent::Snapshot(s) = next(&events) {
                if playing && !s.playing {
                    break s;
                }
                playing = s.playing;
            }
        };
        // The boundary itself, or the first kept audio after it.
        assert!((2.5..2.53).contains(&stopped.position), "{stopped:?}");
        assert!(!stopped.sleep_active);

        engine.send(PlaybackCommand::Play);
        let mut resumed = None;
        loop {
            match next(&events) {
                PlaybackEvent::Snapshot(s) => {
                    resumed.get_or_insert(s.position);
                }
                PlaybackEvent::TrackEnded { sleep_at_end, .. } => {
                    assert!(!sleep_at_end);
                    break;
                }
            }
        }
        // Audio queued past the boundary was kept, not skipped.
        assert!((resumed.unwrap() - stopped.position).abs() < 0.001);
        engine.send(PlaybackCommand::Shutdown);
    }
}

#[test]
fn engine_seek_and_outro_use_source_time_while_trimming() {
    let (engine, events) = PlaybackEngine::spawn_headless(true);
    engine.send(track(2.0, TrimSilence::Balanced, 0.4));
    engine.send(PlaybackCommand::Seek(4.2));
    engine.send(PlaybackCommand::SetSleep(Some(SleepMode::EpisodeEnd)));
    let mut last = 0.0;
    let mut sought = false;
    loop {
        match next(&events) {
            PlaybackEvent::Snapshot(s) => {
                sought |= s.position > 4.0;
                if sought {
                    assert!(s.position >= 4.15 && s.position >= last, "{}", s.position);
                }
                last = s.position;
            }
            PlaybackEvent::TrackEnded { sleep_at_end, .. } => {
                assert!(sleep_at_end);
                break;
            }
        }
    }
    // Stops at the outro in source seconds, within one decoded chunk.
    assert!((DURATION - 0.4..DURATION - 0.25).contains(&last), "{last}");
    engine.send(PlaybackCommand::Shutdown);
}
