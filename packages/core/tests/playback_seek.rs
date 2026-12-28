//! What is heard right after a seek in compressed audio, next to the same audio without
//! the seek and next to WAV. All of it is synthetic and on this machine.
#![cfg(feature = "playback")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod audio_fixtures;

use audio_fixtures::host::{Answer, Dir, Host};
use audio_fixtures::*;
use podlist_core::domain::types::{Chapter, ResolvedAudioSettings};
use podlist_core::playback::{
    AudioDecoder, AudioTrack, PlaybackCommand, PlaybackEngine, PlaybackEvent,
};
use std::time::{Duration, Instant};

/// Compared after each seek. The faults this looks for took up to 200 ms.
const COMPARED: usize = 16_000;
const CHUNK: u64 = 64 * 1024;

/// In samples: how far `heard` is from `expected`, and for how long it differs. None
/// when it never becomes the same.
fn fault(expected: &[f32], at: usize, heard: &[f32]) -> Option<(isize, usize)> {
    let probe = heard.len() / 2..heard.len() / 2 + 1_000;
    let same = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4);
    let shift = (0..6_000isize).flat_map(|n| [n, -n]).find(|shift| {
        let from = (at + probe.start).checked_add_signed(*shift);
        from.and_then(|from| expected.get(from..from + probe.len()))
            .is_some_and(|e| same(e, &heard[probe.clone()]))
    })?;
    let from = at.checked_add_signed(shift)?;
    let pairs = heard.iter().zip(&expected[from..]).enumerate();
    let mut wrong = pairs.filter(|(_, (a, b))| (*a - *b).abs() >= 1e-4);
    Some((shift, wrong.next_back().map_or(0, |(i, _)| i + 1)))
}

/// Seek `decoder` to each target, and compare what it plays from there with `whole`.
fn check(name: &str, decoder: &mut AudioDecoder, whole: &[f32], rate: u32, targets: &[f64]) {
    let ms = |samples: f64| samples * 1000.0 / f64::from(rate);
    for &target in targets {
        let start = Instant::now();
        let landed = decoder.seek(target).unwrap();
        let mut heard = Heard::default();
        while heard.samples.is_empty() && heard.take(decoder).unwrap() {}
        let first_pcm = start.elapsed();
        while heard.samples.len() < COMPARED && heard.take(decoder).unwrap() {}
        let at = (landed * f64::from(rate)).round() as usize;
        let off = (landed - target) * 1000.0;
        let result = fault(whole, at, &heard.samples);
        assert_eq!(
            result,
            Some((0, 0)),
            "{name} to {target}: (shift, wrong samples)"
        );
        assert!(off.abs() <= ms(1.0), "{name} to {target}: {off} ms away");
        if std::env::var_os("PODLIST_SEEK_TRACE").is_some_and(|s| s == "1") {
            println!(
                "podlist-reference {}",
                serde_json::json!({
                    "fixture": name, "target_s": target, "verified_first_pcm_ms": first_pcm.as_secs_f64() * 1e3,
                    "compared_frames": heard.samples.len()
                })
            );
        }
        // The clock runs on from there with every sample.
        for sample in [0, 1, 5_000, COMPARED - 1] {
            let time = landed + sample as f64 / f64::from(rate);
            assert!(
                (heard.time(sample) - time).abs() < 1e-6,
                "{name} to {target}"
            );
        }
    }
}

fn check_memory(name: &str, bytes: &[u8], rate: u32) {
    let whole = Heard::of(&mut open(memory(bytes), rate).unwrap(), usize::MAX).samples;
    let mut decoder = open(memory(bytes), rate).unwrap();
    check(
        name,
        &mut decoder,
        &whole,
        rate,
        &[2.345, 5.0, 1.0, 0.0, 0.013, 4.4321, 7.0],
    );
    let left = COMPARED + Heard::of(&mut decoder, usize::MAX).samples.len();
    let expected = whole.len() - 7 * rate as usize;
    assert!(left.abs_diff(expected) <= COMPARED, "{name}");
    decoder.seek(7.5).unwrap();
    let rest = Heard::of(&mut decoder, usize::MAX).samples;
    assert_eq!(rest.len(), whole.len() - 15 * rate as usize / 2, "{name}");
    assert!(rest.last() == whole.last(), "{name}");
}

#[test]
fn wav_is_the_control() {
    let whole = Heard::of(&mut open(memory(MPEG1), 44_100).unwrap(), usize::MAX);
    check_memory("WAV", &wav(44_100, &whole.samples), 44_100);
}

#[test]
fn a_seek_in_mp3_plays_what_playing_through_would() {
    check_memory("MP3", MPEG1, 44_100);
}

#[test]
fn a_seek_in_mp3_without_a_tag_plays_what_playing_through_would() {
    check_memory("MP3 without a tag", untagged(MPEG1), 44_100);
}

#[test]
fn a_seek_in_mp3_with_tiny_frames_plays_what_playing_through_would() {
    check_memory("MP3 at 16 kbps", MPEG2, 22_050);
}

#[test]
fn a_seek_in_vbr_mp3_plays_what_playing_through_would() {
    check_memory("VBR MP3", VBR, 44_100);
}

#[test]
fn a_seek_in_adts_plays_what_playing_through_would() {
    check_memory("ADTS", ADTS, AAC_RATE);
}

#[test]
fn a_seek_in_m4a_plays_what_playing_through_would() {
    check_memory("M4A", &m4a(Moov::Front, 1), AAC_RATE);
}

/// By how many samples `heard` is after `source`, which was compressed in between.
fn late(source: &[f32], heard: &[f32]) -> isize {
    let from = AAC_RATE as usize;
    let differs = |shift: isize| -> f64 {
        let at = from.checked_add_signed(shift).unwrap();
        let pairs = source[from..from + 8_000].iter().zip(&heard[at..]);
        pairs.map(|(a, b)| f64::from(a - b).powi(2)).sum()
    };
    (-3_000..3_000)
        .min_by(|&a, &b| differs(a).total_cmp(&differs(b)))
        .unwrap()
}

/// Without what the encoder put before and after it.
#[test]
fn m4a_audio_is_when_its_source_has_it() {
    let source = tones();
    let length = source.len() as f64 / f64::from(AAC_RATE);
    for (name, bytes) in [("FFmpeg", FFMPEG_M4A), ("Apple", APPLE_M4A)] {
        let mut decoder = open(memory(bytes), AAC_RATE).unwrap();
        assert_eq!(decoder.duration_seconds(), Some(length), "{name}");
        let whole = Heard::of(&mut decoder, usize::MAX);
        assert_eq!(late(&source, &whole.samples), 0, "{name}");
        assert_eq!(whole.samples.len(), source.len(), "{name}");
        assert_eq!(whole.spans[0].1, 0.0, "{name}");
        assert!((whole.spans.last().unwrap().2 - length).abs() < 1e-9);
        let targets = [1.234, 0.0, 0.01, 2.5, 0.05, 2.0];
        check(name, &mut decoder, &whole.samples, AAC_RATE, &targets);
        assert!((decoder.seek(length).unwrap() - length).abs() < 0.03);
        assert!(Heard::of(&mut decoder, 1).samples.is_empty(), "{name}");
        assert!(decoder.seek(length + 0.5).is_err(), "{name}");

        // The same from hosts, whatever they can do.
        for answer in [Answer::Ranges, Answer::Length, Answer::Chunked] {
            let host = Host::new(bytes, answer, None);
            let mut stream = open(host.uncached(), AAC_RATE).unwrap();
            assert_eq!(
                stream.duration_seconds(),
                Some(length),
                "{name}, {answer:?}"
            );
            let heard = Heard::of(&mut stream, usize::MAX).samples;
            assert!(heard == whole.samples, "{name}, {answer:?}");
            check(name, &mut stream, &whole.samples, AAC_RATE, &targets);
        }
    }
}

/// Those don't say how long they are, so they play to the end of the last packet.
#[test]
fn fragmented_m4a_audio_is_when_its_source_has_it() {
    let source = tones();
    let mut decoder = open(memory(FRAGMENTED_M4A), AAC_RATE).unwrap();
    let whole = Heard::of(&mut decoder, usize::MAX).samples;
    assert_eq!(late(&source, &whole), 0);
    assert!((0..1_024).contains(&(whole.len() - source.len())));
    let targets = [1.234, 0.0, 2.5, 0.05];
    check("fragments", &mut decoder, &whole, AAC_RATE, &targets);
    let host = Host::new(FRAGMENTED_M4A, Answer::Length, None);
    let mut stream = open(host.uncached(), AAC_RATE).unwrap();
    assert!(Heard::of(&mut stream, usize::MAX).samples == whole);
}

/// The tag says how much the encoder added. In the one at 16 kbps that is 529 samples too
/// few, and FFmpeg plays as many of it as this.
#[test]
fn a_tagged_mp3_is_as_long_as_its_tag_says() {
    for (name, bytes, rate, length) in [
        ("MP3", MPEG1, 44_100, 352_800),
        ("MP3 at 16 kbps", MPEG2, 22_050, 176_929),
        ("VBR MP3", VBR, 44_100, 352_800),
    ] {
        let mut decoder = open(memory(bytes), rate).unwrap();
        let known = decoder.duration_seconds().unwrap() * f64::from(rate);
        assert!((known - f64::from(length)).abs() < 1e-6, "{name}: {known}");
        let samples = Heard::of(&mut decoder, usize::MAX).samples.len();
        assert_eq!(samples, length as usize, "{name}");
    }
}

#[test]
fn a_seek_in_vorbis_plays_what_playing_through_would() {
    check_memory("Vorbis", VORBIS, 44_100);
}

/// Seeks in a stream land where the same seeks in a download do, and only fetch what is
/// there, once.
fn check_stream(name: &str, bytes: &[u8], targets: &[f64], budget: u64, first: u64) {
    let host = Host::new(bytes, Answer::Ranges, None);
    let mut stream = open(host.uncached(), 44_100).unwrap();
    let mut local = open(memory(bytes), 44_100).unwrap();
    let (known, exact) = (stream.duration_seconds(), local.duration_seconds());
    if stream.duration_is_approximate() {
        assert!((known.unwrap() - exact.unwrap()).abs() < 0.1, "{name}");
    } else {
        assert_eq!(known, exact, "{name}");
    }
    assert!(!local.duration_is_approximate(), "{name}");
    let opened = host.sent();
    assert!(opened <= budget, "{name}: {opened} bytes to open");
    for &target in targets {
        let before = host.sent();
        let landed = stream.seek(target).unwrap();
        let heard = Heard::of(&mut stream, COMPARED);
        let sent = host.sent() - before;
        assert!(
            (landed - target).abs() <= 1.0 / 44_100.0,
            "{name}: {landed}"
        );
        assert!(
            (local.seek(target).unwrap() - landed).abs() < 1e-9,
            "{name}"
        );
        let expected = Heard::of(&mut local, COMPARED);
        let result = fault(&expected.samples, 0, &heard.samples);
        assert_eq!(
            result,
            Some((0, 0)),
            "{name} to {target}: (shift, wrong samples)"
        );
        println!("{name} to {target}: {sent} of {} bytes", host.size);
        // Without a tag the first one looks at the rest of the file.
        let most = if target == targets[0] { first } else { budget };
        assert!(sent <= most, "{name} to {target}: {sent} bytes");
    }
    // What it just played is still in memory.
    let before = host.sent();
    let last = targets[targets.len() - 1];
    stream.seek(last).unwrap();
    Heard::of(&mut stream, COMPARED);
    assert_eq!(host.sent(), before, "{name}");
}

#[test]
fn a_seek_in_a_constant_mp3_stream_is_exact_and_fetches_little() {
    // Every repetition starts its padding again, so after a few hundred of them, unlike in
    // any real file, a frame would no longer be where the bitrate says.
    let bare = repeated(untagged(MPEG1), 40);
    let targets = [200.0, 7.0, 319.0, 123.456];
    check_stream("MP3 stream", &bare, &targets, 3 * CHUNK, 6 * CHUNK);
}

#[test]
fn a_seek_in_an_m4a_stream_is_exact_and_fetches_little() {
    let bytes = m4a(Moov::Rear, 60);
    check_stream(
        "M4A stream",
        &bytes,
        &[300.0, 7.0, 470.0, 123.456],
        5 * CHUNK,
        5 * CHUNK,
    );
}

/// ADTS says nothing about where its frames are. Reading all of them to find out would take
/// everything before the target.
#[test]
fn a_seek_in_an_adts_stream_is_near_and_fetches_little() {
    let bytes = repeated(ADTS, 60);
    check_variable("ADTS stream", &bytes, 6.0, true);
}

/// Without an index the time of a byte is an estimate, but the seek still doesn't fetch
/// what is before it, and the audio is whole from its first sample.
#[test]
fn a_seek_in_a_variable_stream_is_near_and_fetches_little() {
    let audio = repeated(untagged(VBR), 60);
    check_variable("VBR MP3 with Xing", &vbr::with_xing(&audio), 0.2, false);
    check_variable("VBR MP3 with VBRI", &vbr::with_vbri(&audio), 0.5, false);
    check_variable("VBR MP3 without a tag", &audio, 6.0, true);
}

fn check_variable(name: &str, bytes: &[u8], most: f64, unsure_length: bool) {
    let host = Host::new(bytes, Answer::Ranges, None);
    let mut stream = open(host.uncached(), 44_100).unwrap();
    println!("{name}: {} bytes to open", host.sent());
    assert!(host.sent() <= 6 * CHUNK, "{name}");
    assert_eq!(stream.duration_is_approximate(), unsure_length, "{name}");
    assert!(!stream.position_is_approximate(), "{name}");
    let mut local = open(memory(bytes), 44_100).unwrap();
    for target in [300.0, 20.0, 451.0] {
        let before = host.sent();
        let landed = stream.seek(target).unwrap();
        let heard = Heard::of(&mut stream, COMPARED).samples;
        let sent = host.sent() - before;
        assert!((landed - target).abs() < 1e-4, "{name}: {landed}");
        assert!(sent <= 3 * CHUNK, "{name}: {sent}");
        assert!(stream.position_is_approximate(), "{name}");
        local.seek(target - 6.0).unwrap();
        let near = Heard::of(&mut local, 12 * 44_100).samples;
        let at = near
            .windows(500)
            .position(|w| w.iter().zip(&heard).all(|(a, b)| (a - b).abs() < 1e-4))
            .unwrap_or_else(|| panic!("{name} to {target}: not within 6 s, or damaged"));
        let away = at as f64 / 44_100.0 - 6.0;
        println!(
            "{name} to {target}: {away:.3} s away, {sent} of {} bytes",
            host.size
        );
        assert!(!local.position_is_approximate(), "{name}");
        assert!(away.abs() <= most, "{name} to {target}: {away}");
        assert_eq!(fault(&near, at, &heard), Some((0, 0)), "{name} to {target}");
    }
}

#[test]
fn a_seek_into_the_cache_is_the_same_as_one_to_the_host() {
    let bytes = repeated(untagged(MPEG1), 10);
    let host = Host::new(&bytes, Answer::Ranges, None);
    let dir = Dir::new();
    let (input, _) = host.cached(&dir);
    let mut stream = open(input, 44_100).unwrap();
    let cold = (
        stream.seek(40.5).unwrap(),
        Heard::of(&mut stream, COMPARED).samples,
    );
    stream.seek(3.0).unwrap();
    Heard::of(&mut stream, COMPARED);
    let warm = (
        stream.seek(40.5).unwrap(),
        Heard::of(&mut stream, COMPARED).samples,
    );
    assert!(cold == warm);
}

/// Files that something was added to keep the tag from before. None of it is left out.
#[test]
fn audio_past_what_a_tag_says_is_played() {
    let bytes = [MPEG1, untagged(MPEG1)].concat();
    let mut decoder = open(memory(&bytes), 44_100).unwrap();
    decoder.seek(7.9).unwrap();
    let rest = Heard::of(&mut decoder, usize::MAX).samples.len() as f64 / 44_100.0;
    assert!((rest - 8.1).abs() < 0.1, "{rest}");
}

/// Without a tag the length is a guess, which must not end the audio.
#[test]
fn audio_past_a_wrong_guess_of_its_length_is_played() {
    // The first frames are far larger than the rest.
    let bytes = [&untagged(MPEG1)[..30_000], untagged(VBR), untagged(VBR)].concat();
    let mut decoder = open(memory(&bytes), 44_100).unwrap();
    let samples = Heard::of(&mut decoder, usize::MAX).samples.len();
    assert!(samples as f64 / 44_100.0 > 19.0, "{samples}");
}

#[test]
fn a_seek_to_the_end_ends_and_one_past_it_is_refused() {
    for (name, bytes) in [
        ("MP3", MPEG1.to_vec()),
        ("M4A", m4a(Moov::Front, 1)),
        ("Vorbis", VORBIS.to_vec()),
    ] {
        let mut decoder = open(memory(&bytes), 44_100).unwrap();
        let end = decoder.duration_seconds().unwrap();
        assert!((decoder.seek(end).unwrap() - end).abs() < 0.03, "{name}");
        assert_eq!(
            Heard::of(&mut decoder, usize::MAX).samples.len(),
            0,
            "{name}"
        );
        assert!(decoder.seek(end + 1.0).is_err(), "{name}");
        // It is still open.
        assert!((decoder.seek(3.0).unwrap() - 3.0).abs() < 1e-4, "{name}");
        assert!(!Heard::of(&mut decoder, 100).samples.is_empty(), "{name}");
    }
}

/// At a Chapter and into the next track, as the engine does it.
#[test]
fn the_clock_does_not_jump_at_a_chapter_or_the_next_track() {
    let track = |id: &str, start_position: f64| {
        Box::new(AudioTrack {
            episode_id: id.into(),
            playlist_id: String::new(),
            title: String::new(),
            podcast: String::new(),
            artwork_url: String::new(),
            input: memory(MPEG1),
            start_position,
            duration_hint: None,
            speed: 1.0,
            skip_outro: 0.0,
            audio_settings: ResolvedAudioSettings::default(),
            chapters: [0.0, 2.345]
                .map(|start| Chapter {
                    start,
                    title: String::new(),
                    artwork: None,
                    url: None,
                })
                .to_vec(),
            autoplay: true,
        })
    };
    let (engine, events) = PlaybackEngine::spawn_headless(true);
    let landed = |command: u64, id: &str, target: f64| {
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut last = f64::NEG_INFINITY;
        loop {
            assert!(Instant::now() < deadline, "{id} at {target}");
            let Ok(event) = events.try_recv() else {
                std::thread::sleep(Duration::from_millis(2));
                continue;
            };
            let PlaybackEvent::Snapshot(now) = event else {
                continue;
            };
            if now.command < command || now.episode_id != id || now.buffering || !now.playing {
                continue;
            }
            assert!(
                now.position >= target - 1e-4,
                "{} before {target}",
                now.position
            );
            assert!(now.position >= last, "{} after {last}", now.position);
            last = now.position;
            if last > target + 0.3 {
                break;
            }
        }
    };
    landed(
        engine.send(PlaybackCommand::Load(track("a", 1.0))),
        "a",
        1.0,
    );
    landed(engine.send(PlaybackCommand::JumpChapter(1)), "a", 2.345);
    landed(
        engine.send(PlaybackCommand::Load(track("b", 2.345))),
        "b",
        2.345,
    );
}

#[test]
fn re_opened_downloads_play_the_same_pcm_as_uninterrupted_playback() {
    use podlist_core::playback::AudioInput;
    let dir = Dir::new();
    for (name, bytes) in [
        ("mpeg", repeated(untagged(MPEG1), 6)),
        ("aac", repeated(ADTS, 6)),
    ] {
        let path = dir.path().join(name);
        std::fs::write(&path, &bytes).unwrap();
        let whole = Heard::of(&mut open(memory(&bytes), 44_100).unwrap(), usize::MAX);
        for _ in 0..2 {
            let mut decoder = open(
                AudioInput::LocalFile {
                    path: path.clone(),
                    hint: None,
                },
                44_100,
            )
            .unwrap();
            check(
                name,
                &mut decoder,
                &whole.samples,
                44_100,
                &[23.5, 14.8, 1.5, 25.1],
            );
        }
    }
}
