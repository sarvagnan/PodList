#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use podlist_core::domain::types::{Chapter, EnhanceSpeech, ResolvedAudioSettings, TrimSilence};
use podlist_core::playback::{
    AudioDecoder, AudioInput, AudioTrack, PlaybackCommand, PlaybackEngine, PlaybackEvent,
    SleepMode, WsolaTimeScaler,
};
use std::f32::consts::TAU;
use std::time::{Duration, Instant};

/// Build a valid 16-bit PCM stereo WAV containing a 440 Hz sine tone.
fn synth_wav(sample_rate: u32, duration_secs: f32) -> Vec<u8> {
    let frames = (sample_rate as f32 * duration_secs) as u32;
    let channels: u16 = 2;
    let bits_per_sample: u16 = 16;
    let byte_rate = sample_rate * u32::from(channels) * u32::from(bits_per_sample) / 8;
    let block_align = channels * bits_per_sample / 8;
    let data_bytes = frames * u32::from(block_align);

    let mut out = Vec::with_capacity((44 + data_bytes) as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits_per_sample.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());

    for i in 0..frames {
        let t = i as f32 / sample_rate as f32;
        let sample = ((TAU * 440.0 * t).sin() * 0.25 * i16::MAX as f32) as i16;
        out.extend_from_slice(&sample.to_le_bytes());
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

fn default_audio() -> ResolvedAudioSettings {
    ResolvedAudioSettings {
        trim_silence: TrimSilence::Off,
        normalize_volume: true,
        enhance_speech: EnhanceSpeech::Light,
        mono_audio: false,
        volume_boost: false,
    }
}

#[test]
fn wsola_time_scaler_bypasses_at_1x_and_scales_at_1_5x_and_0_75x() {
    let rate = 48_000u32;
    let frames = 48_000usize; // 1.0 s stereo
    let mut input = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        let s = (TAU * 300.0 * i as f32 / rate as f32).sin() * 0.3;
        input.push(s);
        input.push(s);
    }

    // 1.0x exact bypass
    let mut scaler_1x = WsolaTimeScaler::new(rate, 1.0);
    let mut out_1x = Vec::new();
    scaler_1x.process(&input, &mut out_1x);
    assert_eq!(out_1x, input);

    // 1.5x produces ~2/3 the samples, all finite & bounded.
    let mut scaler_fast = WsolaTimeScaler::new(rate, 1.5);
    let mut out_fast = Vec::new();
    scaler_fast.process(&input, &mut out_fast);
    assert!(out_fast.len() > input.len() / 2 && out_fast.len() < input.len() * 4 / 5);
    assert!(out_fast.iter().all(|s| s.is_finite() && s.abs() <= 1.0));

    // 0.75x produces >1.1x the samples.
    let mut scaler_slow = WsolaTimeScaler::new(rate, 0.75);
    let mut out_slow = Vec::new();
    scaler_slow.process(&input, &mut out_slow);
    assert!(out_slow.len() > input.len());
    assert!(out_slow.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
}

#[test]
fn symphonia_decoder_decodes_seeks_and_applies_podlist_dsp() {
    let wav = synth_wav(44_100, 3.0);
    let mut dec = AudioDecoder::open(
        AudioInput::Memory {
            bytes: wav,
            hint: Some("wav".into()),
        },
        48_000,
        1.25,
        &default_audio(),
    )
    .expect("open wav");

    let dur = dec.duration_seconds().expect("wav duration");
    assert!((dur - 3.0).abs() < 0.05);

    let mut samples = Vec::new();
    assert!(dec.decode_next_into(&mut samples).unwrap());
    assert!(!samples.is_empty());
    let peak = samples.iter().map(|s| s.abs()).fold(0.0_f32, f32::max);
    assert!(
        peak > 0.05,
        "expected nonzero decoded audio, got peak {peak}"
    );

    let seeked = dec.seek(1.5).unwrap();
    assert!((seeked - 1.5).abs() < 0.1, "seek landed at {seeked}");
}

#[test]
fn playback_engine_headless_play_seek_chapter_speed_sleep_pause() {
    let wav = synth_wav(44_100, 4.0);
    let (engine, events) = PlaybackEngine::spawn_headless(true);

    engine.send(PlaybackCommand::Load(Box::new(AudioTrack {
        episode_id: "ep-1".into(),
        playlist_id: "default".into(),
        title: "Test Episode".into(),
        podcast: "Test Podcast".into(),
        artwork_url: String::new(),
        input: AudioInput::Memory {
            bytes: wav,
            hint: Some("wav".into()),
        },
        start_position: 0.0,
        duration_hint: None,
        speed: 1.0,
        skip_outro: 0.,
        audio_settings: default_audio(),
        chapters: vec![
            Chapter {
                start: 0.0,
                title: "Intro".into(),
                artwork: None,
                url: None,
            },
            Chapter {
                start: 2.0,
                title: "Middle".into(),
                artwork: None,
                url: None,
            },
        ],
        autoplay: true,
    })));

    let wait_until = |pred: &dyn Fn(&PlaybackEvent) -> bool| -> PlaybackEvent {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if let Ok(ev) = events.recv_blocking()
                && pred(&ev)
            {
                return ev;
            }
        }
        panic!("timed out waiting for playback event");
    };

    wait_until(&|ev| matches!(ev, PlaybackEvent::Snapshot(s) if s.playing && s.duration >= 3.5));

    engine.send(PlaybackCommand::SetSpeed(1.5));
    wait_until(&|ev| matches!(ev, PlaybackEvent::Snapshot(s) if (s.speed - 1.5).abs() < 0.01));

    engine.send(PlaybackCommand::JumpChapter(1));
    wait_until(&|ev| matches!(ev, PlaybackEvent::Snapshot(s) if s.position >= 1.9));

    engine.send(PlaybackCommand::SetSleep(Some(SleepMode::AfterSeconds(
        60.0,
    ))));
    wait_until(&|ev| matches!(ev, PlaybackEvent::Snapshot(s) if s.sleep_active));

    engine.send(PlaybackCommand::SetSleep(None));
    wait_until(&|ev| matches!(ev, PlaybackEvent::Snapshot(s) if !s.sleep_active));

    engine.send(PlaybackCommand::Pause);
    wait_until(&|ev| matches!(ev, PlaybackEvent::Snapshot(s) if !s.playing));

    engine.send(PlaybackCommand::Shutdown);
}

#[test]
fn playback_engine_sleeps_at_the_end_of_the_playing_chapter() {
    let wav = synth_wav(44_100, 4.0);
    let (engine, events) = PlaybackEngine::spawn_headless(true);
    let chapter = |start: f64, title: &str| Chapter {
        start,
        title: title.into(),
        artwork: None,
        url: None,
    };
    engine.send(PlaybackCommand::Load(Box::new(AudioTrack {
        episode_id: "ep-1".into(),
        playlist_id: "default".into(),
        title: "Test Episode".into(),
        podcast: "Test Podcast".into(),
        artwork_url: String::new(),
        input: AudioInput::Memory {
            bytes: wav,
            hint: Some("wav".into()),
        },
        start_position: 0.0,
        duration_hint: None,
        speed: 1.0,
        skip_outro: 0.,
        audio_settings: default_audio(),
        chapters: vec![
            chapter(0.0, "Intro"),
            chapter(1.5, "Middle"),
            chapter(3.0, "End"),
        ],
        autoplay: true,
    })));
    let wait_until = |pred: &dyn Fn(&PlaybackEvent) -> bool| -> PlaybackEvent {
        let deadline = Instant::now() + Duration::from_secs(8);
        while Instant::now() < deadline {
            if let Ok(ev) = events.recv_blocking()
                && pred(&ev)
            {
                return ev;
            }
        }
        panic!("timed out waiting for playback event");
    };
    wait_until(&|ev| matches!(ev, PlaybackEvent::Snapshot(s) if s.playing));

    engine.send(PlaybackCommand::SetSleep(Some(SleepMode::ChapterEnd)));
    wait_until(&|ev| {
        matches!(ev, PlaybackEvent::Snapshot(s)
            if s.sleep_active && s.sleep == Some(SleepMode::ChapterEnd))
    });

    // Playback really stops at the start of "Middle", not at the end of the file.
    let PlaybackEvent::Snapshot(stopped) =
        wait_until(&|ev| matches!(ev, PlaybackEvent::Snapshot(s) if !s.playing))
    else {
        unreachable!()
    };
    assert!(
        (1.5..1.7).contains(&stopped.position),
        "stopped at {}",
        stopped.position
    );
    assert!(!stopped.sleep_active);
    assert_eq!(stopped.sleep, None);

    // Resuming plays on into the next Chapter without sleeping again.
    engine.send(PlaybackCommand::Play);
    wait_until(&|ev| matches!(ev, PlaybackEvent::Snapshot(s) if s.playing && s.position > 1.9));

    // In the last Chapter, End of Chapter means the end of the Episode.
    engine.send(PlaybackCommand::Seek(3.2));
    engine.send(PlaybackCommand::SetSleep(Some(SleepMode::ChapterEnd)));
    wait_until(
        &|ev| matches!(ev, PlaybackEvent::Snapshot(s) if s.sleep == Some(SleepMode::EpisodeEnd)),
    );
    let ended = wait_until(&|ev| matches!(ev, PlaybackEvent::TrackEnded { .. }));
    assert!(matches!(
        ended,
        PlaybackEvent::TrackEnded {
            sleep_at_end: true,
            ..
        }
    ));

    engine.send(PlaybackCommand::Shutdown);
}

#[test]
fn a_timed_sleep_snapshot_counts_down() {
    let (engine, events) = PlaybackEngine::spawn_headless(true);
    engine.send(PlaybackCommand::SetSleep(Some(SleepMode::AfterSeconds(
        120.0,
    ))));
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        assert!(Instant::now() < deadline, "no sleep snapshot");
        if let Ok(PlaybackEvent::Snapshot(s)) = events.recv_blocking()
            && let Some(SleepMode::AfterSeconds(left)) = s.sleep
        {
            assert!(left > 115.0 && left <= 120.0, "{left}");
            assert!(s.sleep_active);
            break;
        }
    }
    engine.send(PlaybackCommand::Shutdown);
}

#[test]
fn changing_outro_during_playback_uses_the_track_end_path() {
    let (engine, events) = PlaybackEngine::spawn_headless(true);
    engine.send(PlaybackCommand::Load(Box::new(AudioTrack {
        episode_id: "outro".into(),
        playlist_id: "default".into(),
        title: "Test".into(),
        podcast: "Test".into(),
        artwork_url: String::new(),
        input: AudioInput::Memory {
            bytes: synth_wav(44_100, 8.0),
            hint: Some("wav".into()),
        },
        start_position: 0.,
        duration_hint: Some(8.),
        speed: 1.,
        skip_outro: 0.,
        audio_settings: default_audio(),
        chapters: Vec::new(),
        autoplay: true,
    })));
    let deadline = Instant::now() + Duration::from_secs(4);
    let mut changed = false;
    while Instant::now() < deadline {
        match events.try_recv() {
            Ok(PlaybackEvent::Snapshot(s)) if s.playing && !changed => {
                engine.send(PlaybackCommand::SetSkipOutro(7.));
                changed = true;
            }
            Ok(PlaybackEvent::TrackEnded {
                episode_id,
                sleep_at_end,
                ..
            }) => {
                assert!(changed && !sleep_at_end);
                assert_eq!(episode_id, "outro");
                engine.send(PlaybackCommand::Shutdown);
                return;
            }
            _ => std::thread::sleep(Duration::from_millis(5)),
        }
    }
    engine.send(PlaybackCommand::Shutdown);
    panic!("updated outro did not advance playback");
}
