//! Audio from hosts that only send a file from its start: what plays while the rest is
//! still on its way, and what counts as its end. Every host is on this machine.
#![cfg(feature = "playback")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod audio_fixtures;

use audio_fixtures::host::{Answer, Dir, Host, until};
use audio_fixtures::*;
use podlist_core::domain::types::ResolvedAudioSettings;
use podlist_core::playback::engine::PlaybackSnapshot;
use podlist_core::playback::{
    AudioDecoder, AudioTrack, DecoderError, PlaybackCommand, PlaybackEngine, PlaybackEvent,
};
use std::thread;
use std::time::{Duration, Instant};

const WHOLE: [Answer; 3] = [Answer::Length, Answer::Chunked, Answer::Unframed];
/// A player that waited for a silent host would take 30 seconds.
const WITHOUT_WAITING: Duration = Duration::from_secs(15);

fn same(a: &[f32], b: &[f32]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4)
}

/// Open with a part of the file, play, seek back and ahead, and play to the end, all
/// from one response.
fn check(name: &str, bytes: &[u8], rate: u32, knows_duration: bool) {
    let whole = Heard::of(&mut open(memory(bytes), rate).unwrap(), usize::MAX).samples;
    let seconds = whole.len() as f64 / f64::from(rate);
    for answer in WHOLE {
        let name = format!("{name}, {answer:?}");
        let host = Host::new(bytes, answer, None);
        host.allow(bytes.len() * 3 / 5);
        let mut decoder = open(host.uncached(), rate).unwrap();
        let duration = decoder.duration_seconds();
        match duration {
            Some(duration) => assert!((duration - seconds).abs() < 0.3, "{name}: {duration}"),
            None => assert!(!knows_duration || answer != Answer::Length, "{name}"),
        }
        let first = Heard::of(&mut decoder, 1).samples;
        println!(
            "{name}: first audio with {} of {} bytes, duration {duration:?}",
            host.sent(),
            bytes.len(),
        );
        assert!(same(&first, &whole[..first.len()]), "{name}");

        let part = |decoder: &mut AudioDecoder, target: f64| {
            let landed = decoder.seek(target).unwrap();
            assert!((landed - target).abs() < 1e-4, "{name}: {landed}");
            let heard = Heard::of(decoder, rate as usize / 4).samples;
            let at = (landed * f64::from(rate)).round() as usize;
            assert!(
                same(&heard, &whole[at..at + heard.len()]),
                "{name} at {target}"
            );
        };
        // Ahead and back in what is here.
        part(&mut decoder, seconds * 0.25);
        part(&mut decoder, seconds * 0.1);
        // Ahead of it, which waits for just that.
        thread::scope(|scope| {
            let ahead = scope.spawn(|| part(&mut decoder, seconds * 0.7));
            thread::sleep(Duration::from_millis(100));
            assert!(!ahead.is_finished(), "{name}");
            host.allow(bytes.len() * 19 / 20);
            ahead.join().unwrap();
        });
        host.allow_all();
        decoder.seek(0.0).unwrap();
        let all = Heard::of(&mut decoder, usize::MAX);
        assert!(
            same(&all.samples, &whole),
            "{name}: {} of {}",
            all.samples.len(),
            whole.len()
        );
        assert!(
            (all.spans.last().unwrap().2 - seconds).abs() < 1e-3,
            "{name}"
        );
        part(&mut decoder, seconds * 0.5);
        assert_eq!(host.count(), 1, "{name}");
    }
}

#[test]
fn mp3_plays_while_it_arrives() {
    check("MP3", MPEG1, 44_100, true);
}

#[test]
fn mp3_without_a_tag_plays_while_it_arrives() {
    check(
        "MP3 without a tag",
        &repeated(untagged(MPEG1), 3),
        44_100,
        true,
    );
}

#[test]
fn adts_plays_while_it_arrives() {
    check("ADTS", &repeated(ADTS, 3), AAC_RATE, true);
}

#[test]
fn m4a_plays_while_it_arrives() {
    check("M4A", &m4a(Moov::Front, 3), AAC_RATE, true);
}

#[test]
fn vorbis_plays_while_it_arrives() {
    // Only its last page has its duration.
    check("Vorbis", VORBIS, 44_100, false);
}

#[test]
fn wav_plays_while_it_arrives() {
    let whole = Heard::of(&mut open(memory(MPEG1), 44_100).unwrap(), usize::MAX);
    check("WAV", &wav(44_100, &whole.samples), 44_100, true);
}

#[test]
fn m4a_with_its_index_last_waits_for_that_and_then_plays() {
    let bytes = m4a(Moov::Rear, 1);
    let whole = Heard::of(&mut open(memory(&bytes), AAC_RATE).unwrap(), usize::MAX).samples;
    for answer in WHOLE {
        let host = Host::new(&bytes, answer, None);
        host.allow(bytes.len() - 100);
        thread::scope(|scope| {
            let opening = scope.spawn(|| open(host.uncached(), AAC_RATE));
            until("the audio", || {
                host.sent() + 2048 + 100 > bytes.len() as u64
            });
            thread::sleep(Duration::from_millis(100));
            assert!(!opening.is_finished(), "{answer:?}");
            host.allow_all();
            let mut decoder = opening.join().unwrap().unwrap();
            assert!(decoder.duration_seconds().is_some());
            assert!(same(&Heard::of(&mut decoder, usize::MAX).samples, &whole));
        });
        assert_eq!(host.count(), 1, "{answer:?}");
    }
}

#[test]
fn a_host_with_ranges_sends_an_index_at_the_end_without_the_rest() {
    let bytes = m4a(Moov::Rear, 60);
    let host = Host::new(&bytes, Answer::Ranges, None);
    let mut decoder = open(host.uncached(), AAC_RATE).unwrap();
    assert!(!Heard::of(&mut decoder, 1).samples.is_empty());
    assert!(
        host.sent() < bytes.len() as u64 / 8,
        "{} of {}",
        host.sent(),
        bytes.len()
    );
}

/// Everything until the decoder stops, and whether it called that the end.
fn play(mut decoder: AudioDecoder) -> (usize, Result<(), DecoderError>) {
    let mut heard = Heard::default();
    loop {
        match heard.take(&mut decoder) {
            Ok(true) => {}
            Ok(false) => return (heard.samples.len(), Ok(())),
            Err(error) => return (heard.samples.len(), Err(error)),
        }
    }
}

/// `UnexpectedEof` would be the end of the Episode to the player.
fn is_failure(result: Result<(), DecoderError>) -> bool {
    match result {
        Ok(()) => false,
        Err(DecoderError::Io(error)) => error.kind() != std::io::ErrorKind::UnexpectedEof,
        Err(_) => true,
    }
}

#[test]
fn a_cut_response_is_not_the_end() {
    let m4a = m4a(Moov::Front, 1);
    for (name, bytes) in [
        ("MP3", MPEG1),
        ("M4A", &m4a),
        ("ADTS", ADTS),
        ("Vorbis", VORBIS),
    ] {
        for answer in WHOLE {
            // Without a length or an end marker only the file itself can tell.
            if answer == Answer::Unframed && !["MP3", "M4A"].contains(&name) {
                continue;
            }
            let host = Host::new(bytes, answer, Some(bytes.len() * 3 / 5));
            let (samples, result) = play(open(host.uncached(), 44_100).unwrap());
            println!("{name}, {answer:?}: {samples} samples, then {result:?}");
            assert!(samples > 44_100, "{name}, {answer:?}: {samples}");
            assert!(is_failure(result), "{name}, {answer:?}");
        }
    }
}

/// The host can hang up before the file is opened. What came isn't the whole file then either.
#[test]
fn a_cut_response_that_is_all_here_still_opens() {
    let m4a = m4a(Moov::Front, 1);
    for _ in 0..20 {
        let dir = Dir::new();
        let host = Host::new(&m4a, Answer::Unframed, Some(m4a.len() * 3 / 5));
        let (input, _control) = host.cached(&dir);
        let mut decoder = open(input, AAC_RATE).unwrap();
        assert!(!Heard::of(&mut decoder, 1).samples.is_empty());
    }
}

#[test]
fn a_response_without_a_length_that_is_all_there_ends() {
    for bytes in [MPEG1, ADTS, VORBIS] {
        let host = Host::new(bytes, Answer::Unframed, None);
        let (samples, result) = play(open(host.uncached(), 44_100).unwrap());
        assert!(
            samples > 7 * 44_100 && result.is_ok(),
            "{samples}, {result:?}"
        );
    }
}

#[test]
fn cancelling_ends_an_opening_or_a_seek_that_waits() {
    let dir = Dir::new();
    for (moov, answer) in [
        (Moov::Rear, Answer::Length),
        (Moov::Rear, Answer::Chunked),
        (Moov::Front, Answer::Length),
        (Moov::Front, Answer::Chunked),
    ] {
        let bytes = m4a(moov, 4);
        let host = Host::new(&bytes, answer, None);
        host.allow(bytes.len() / 3);
        let (input, control) = host.cached(&dir);
        thread::scope(|scope| {
            let waiting = scope.spawn(|| {
                let mut decoder = open(input, AAC_RATE)?;
                assert_eq!(moov, Moov::Front);
                decoder.seek(25.0)
            });
            until("the audio", || host.sent() + 2048 > bytes.len() as u64 / 3);
            thread::sleep(Duration::from_millis(200));
            assert!(!waiting.is_finished(), "{moov:?}, {answer:?}");
            let started = Instant::now();
            control.cancel();
            let result = waiting.join().unwrap().map(|_| ());
            assert!(is_failure(result), "{moov:?}, {answer:?}");
            assert!(started.elapsed() < WITHOUT_WAITING);
        });
    }
}

/// Load `host` near its end in the engine and play until that ends or fails.
fn engine_to_the_end(host: &Host, start_position: f64) -> (PlaybackSnapshot, bool) {
    let (engine, events) = PlaybackEngine::spawn_headless(true);
    engine.send(PlaybackCommand::Load(Box::new(AudioTrack {
        episode_id: "a".into(),
        playlist_id: String::new(),
        title: String::new(),
        podcast: String::new(),
        artwork_url: String::new(),
        input: host.uncached(),
        start_position,
        duration_hint: Some(60.0),
        speed: 1.0,
        skip_outro: 0.0,
        audio_settings: ResolvedAudioSettings::default(),
        chapters: Vec::new(),
        autoplay: true,
    })));
    let deadline = Instant::now() + Duration::from_secs(50);
    let mut last = PlaybackSnapshot::default();
    let mut waited = false;
    loop {
        assert!(Instant::now() < deadline, "{last:?}");
        match events.try_recv() {
            Ok(PlaybackEvent::Snapshot(now)) => {
                if now.buffering && !waited {
                    waited = true;
                    host.allow_all();
                }
                last = now;
                if !last.error.is_empty() {
                    return (last, false);
                }
            }
            Ok(PlaybackEvent::TrackEnded { .. }) => return (last, true),
            Err(_) => thread::sleep(Duration::from_millis(2)),
        }
    }
}

#[test]
fn the_engine_ends_audio_of_unknown_length_where_it_ends() {
    for bytes in [VORBIS, MPEG1] {
        for answer in [Answer::Chunked, Answer::Unframed] {
            let host = Host::new(bytes, answer, None);
            host.allow(bytes.len() / 2);
            let (last, ended) = engine_to_the_end(&host, 7.0);
            assert!(ended, "{answer:?}: {}", last.error);
            assert!(
                (last.position - 8.0).abs() < 0.1,
                "{answer:?}: {}",
                last.position
            );
        }
    }
}

#[test]
fn the_engine_does_not_end_audio_that_was_cut() {
    for (bytes, answer) in [
        (VORBIS, Answer::Length),
        (VORBIS, Answer::Chunked),
        (MPEG1, Answer::Unframed),
    ] {
        let host = Host::new(bytes, answer, Some(bytes.len() * 3 / 5));
        let (last, ended) = engine_to_the_end(&host, 2.0);
        assert!(!ended && !last.playing, "{answer:?}: {last:?}");
        assert!(last.position < 5.0, "{answer:?}: {}", last.position);
    }
}
