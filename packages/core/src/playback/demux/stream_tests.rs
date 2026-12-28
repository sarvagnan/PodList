//! Seeks in half-hour files without an index, from a host on this machine that sends
//! ranges. Every frame has its number in its last bytes, so these see how far a clock is
//! from the audio, and that it says so.

use super::vbr::{DELAY, FRAME, RATE, adts_passages, constant, passages, with_xing};
use super::*;
use crate::playback::stream::{StreamCache, StreamRequest};
use std::time::Duration;

#[path = "../../../tests/audio_fixtures/host.rs"]
#[allow(dead_code)]
mod host;
use host::{Answer, Dir, Host, until};

const CHUNK: u64 = 64 * 1024;
const AAC: f64 = 1024.0;
/// A second is this much more than any difference that rounding makes.
const EXACT: f64 = 1e-6;
/// Starts and ends with music.
const MUSIC: [(f64, usize); 3] = [(300.0, 160), (1_200.0, 64), (300.0, 160)];

struct Player {
    host: Host,
    demuxer: Demuxer,
    samples: f64,
    /// Samples that the clock leaves out at the start.
    delay: f64,
    _dir: Option<Dir>,
}

impl Player {
    /// With nothing loaded ahead, so that every byte sent was needed.
    fn new(bytes: &[u8], samples: f64) -> Self {
        let host = Host::new(bytes, Answer::Ranges, None);
        let demuxer = Demuxer::open(host.uncached()).unwrap();
        Self {
            host,
            demuxer,
            samples,
            delay: 0.0,
            _dir: None,
        }
    }

    /// As the app streams, through a cache on disk.
    fn cached(bytes: &[u8], samples: f64) -> Self {
        let host = Host::new(bytes, Answer::Ranges, None);
        let dir = Dir::new();
        let (input, _) = host.cached(&dir);
        let demuxer = Demuxer::open(input).unwrap();
        Self {
            host,
            demuxer,
            samples,
            delay: 0.0,
            _dir: Some(dir),
        }
    }

    /// The next packet's time by the clock, and by its number.
    fn next(&mut self) -> Option<(f64, f64)> {
        let unit = self.demuxer.next().unwrap()?;
        let number = u32::from_be_bytes(*unit.packet.buf().last_chunk().unwrap());
        Some((
            unit.start,
            (f64::from(number) * self.samples - self.delay) / RATE,
        ))
    }

    fn play(&mut self, seconds: f64) -> (f64, f64) {
        let (start, _) = self.next().unwrap();
        loop {
            let (clock, real) = self.next().unwrap();
            if clock >= start + seconds {
                return (clock, real);
            }
        }
    }

    /// Bytes to get there and play a little, and how far off the clock is then.
    fn seek(&mut self, target: f64) -> (u64, f64) {
        let before = self.host.sent();
        assert_eq!(self.demuxer.seek(target).unwrap(), target);
        let (clock, real) = self.next().unwrap();
        assert!((0.02..1.0).contains(&(target - clock)), "{target}: {clock}");
        self.play(0.5);
        let sent = self.host.sent() - before;
        let guess = self.is_guess();
        let away = clock - real;
        assert!(guess || away.abs() < EXACT, "{target}: {away} s, unmarked");
        (sent, away)
    }

    fn is_guess(&self) -> bool {
        self.demuxer.clock().approximate.position
    }

    // Exercise the byte limit independently of disk and loopback speed on CI.
    fn allow_full_scan(&mut self) {
        self.demuxer.arrival.as_mut().unwrap().scan_budget = Duration::from_secs(10);
    }
}

/// Every frame, wherever a seek went, is exact or says that it isn't, for a few chunks.
fn check(name: &str, bytes: &[u8], samples: f64) -> f64 {
    let mut player = Player::new(bytes, samples);
    let opened = player.host.sent();
    let known = player.demuxer.clock();
    println!(
        "{name}: {} bytes, {opened} to open, {known:?}",
        player.host.size
    );
    assert!(opened <= 4 * CHUNK, "{name}: {opened} to open");
    assert!(known.approximate.duration && known.approximate.remaining);
    assert!(!known.approximate.position, "Nothing was guessed yet");
    // The first one may still look at the rest of the file.
    let (sent, away) = player.seek(600.0);
    println!("{name} to 600 s first: {sent} bytes, {away:.2} s off");
    assert!(player.is_guess() && sent <= 6 * CHUNK, "{name}: {sent}");
    let end = player.demuxer.clock().duration.unwrap();
    let mut most = away.abs();
    for part in [0.5, 0.9, 0.2, 0.75, 0.05, 0.35, 0.98] {
        let (sent, away) = player.seek(end * part);
        println!(
            "{name} to {:.0} s: {sent} bytes, {away:.2} s off",
            end * part
        );
        assert!(sent <= 4 * CHUNK, "{name}: {sent}");
        assert!(player.is_guess(), "{name} at {part}");
        most = most.max(away.abs());
    }
    most
}

#[test]
fn a_far_seek_in_adts_fetches_little_and_says_that_it_is_a_guess() {
    let speech = check("ADTS speech", &adts_passages(&[(1_800.0, 64)]), AAC);
    assert!(speech < 30.0, "{speech}");
    check("ADTS music and speech", &adts_passages(&MUSIC), AAC);
}

/// The first look sees one bitrate, which used to be taken for all of the file.
#[test]
fn a_constant_start_does_not_make_an_untagged_mp3_constant() {
    let start = constant(20.0, 64, 0);
    let frames = (20.0 * RATE / FRAME) as u32;
    let mixed = [start.clone(), constant(1_780.0, 128, frames)].concat();
    let before = (mixed.len() - start.len()) as f64 / 8_000.0 - 1_780.0;
    let most = check("MP3, 64 then 128 kbps", &mixed, FRAME);
    println!("As constant it was up to {before:.0} s off, now {most:.1} s");
    assert!(before > 1_700.0 && most < 250.0, "{most}");
    check("MP3 music and speech", &passages(&MUSIC), FRAME);
    // An advert between two samples can't be seen, so the same bitrate in all of them
    // is no proof either.
    let hidden = [
        constant(700.0, 64, 0),
        constant(60.0, 128, 26_796),
        constant(1_040.0, 64, 26_796 + 2_296),
    ]
    .concat();
    let most = check("MP3 with a hidden advert", &hidden, FRAME);
    assert!(most > 30.0, "{most}: too easy");

    // No rate sample saw the advert. The cached player counts through it.
    let mut cached = Player::cached(&hidden, FRAME);
    cached.allow_full_scan();
    for _ in 0..2 {
        let (sent, error) = cached.seek(900.);
        println!("MP3 cached hidden advert {sent} bytes, {error} s off");
        assert!(cached.is_guess() || error.abs() < EXACT);
    }
    assert!(!cached.is_guess());
}

/// A bitrate that is the same all through still leads to the right frame.
#[test]
fn a_constant_mp3_is_found_exactly_and_only_a_tag_makes_that_sure() {
    let audio = constant(1_800.0, 64, 0);
    assert!(check("MP3, 64 kbps", &audio, FRAME) < EXACT);
}

/// The table is a few seconds off at most, but it isn't exact.
#[test]
fn a_seek_by_a_table_says_that_it_is_a_guess() {
    let audio = passages(&MUSIC);
    let mut player = Player::new(&with_xing(&audio), FRAME);
    player.delay = DELAY;
    let known = player.demuxer.clock();
    assert_eq!(known.approximate, Approximate::default());
    let (sent, _) = player.seek(900.0);
    assert!(sent <= 3 * CHUNK);
    let clock = player.demuxer.clock();
    assert_eq!(clock.duration, known.duration, "The tag has that");
    let guess = Approximate {
        position: true,
        duration: false,
        remaining: true,
    };
    assert_eq!(clock.approximate, guess);
    // From the first frame again.
    player.seek(3.0);
    assert_eq!(player.demuxer.clock(), known);
}

/// Going back to what was heard isn't another guess: each time of the clock keeps its
/// audio, and none of it is fetched again.
#[test]
fn repeated_seeks_agree_with_each_other() {
    for (name, bytes, samples) in [
        ("ADTS", adts_passages(&MUSIC), AAC),
        ("MP3", passages(&MUSIC), FRAME),
    ] {
        let mut player = Player::new(&bytes, samples);
        let (_, away) = player.seek(1_000.0);
        player.play(60.0);
        // The host counts each range before replying, but tallies bytes after writing.
        let before = player.host.count();
        for target in [1_045.0, 1_030.0, 1_001.0, 1_045.0, 1_040.0] {
            let (_, again) = player.seek(target);
            assert!((again - away).abs() < EXACT, "{name}: {again}, not {away}");
            assert!(player.is_guess());
        }
        assert_eq!(player.host.count(), before, "{name}");
        // The first seconds were never guessed, however often they are left.
        for _ in 0..3 {
            player.seek(2.0);
            assert!(!player.is_guess(), "{name}");
            let (sent, _) = player.seek(1_400.0);
            assert!(player.is_guess() && sent <= 4 * CHUNK, "{name}: {sent}");
        }
    }
}

/// Audio that was played or loaded was counted, so −15 s and +30 s stay exact.
#[test]
fn short_seeks_from_an_exact_position_stay_exact() {
    for (name, bytes, samples) in [
        ("ADTS", adts_passages(&MUSIC), AAC),
        ("MP3", passages(&MUSIC), FRAME),
    ] {
        let mut player = Player::cached(&bytes, samples);
        let (mut clock, _) = player.play(400.0);
        for skip in [-15.0, -15.0, 30.0, 30.0, -300.0] {
            if skip > 0.0 {
                // As it does while playing.
                let arrival = player.demuxer.arrival.clone().unwrap();
                let at = player.demuxer.layout.as_ref().unwrap().now.byte;
                until("audio ahead", || arrival.holds(at..at + 14 * CHUNK));
            }
            player.seek(clock + skip);
            assert!(!player.is_guess(), "{name} by {skip}");
            clock = player.play(1.0).0;
        }
    }
}

/// Near the end what is left is counted, though the clock stays a guess.
#[test]
fn what_is_left_is_exact_once_it_is_here() {
    for (name, bytes, samples) in [
        ("ADTS", adts_passages(&MUSIC), AAC),
        ("MP3", passages(&MUSIC), FRAME),
        ("MP3 with a table", with_xing(&passages(&MUSIC)), FRAME),
    ] {
        let mut player = Player::new(&bytes, samples);
        let end = player.demuxer.clock().duration.unwrap();
        player.seek(end - 60.0);
        assert!(player.demuxer.clock().approximate.remaining, "{name}");
        let mut learned = false;
        let (mut left, mut packets) = (0.0, 0);
        while let Some((clock, _)) = player.next() {
            player.demuxer.learn();
            let now = player.demuxer.clock();
            learned |= !now.approximate.remaining;
            if learned && packets == 0 {
                assert!(now.approximate.position && now.approximate.duration);
                left = now.duration.unwrap() - clock;
            }
            packets += u32::from(learned && left > 0.0);
        }
        let heard = f64::from(packets) * samples / RATE;
        println!("{name}: {left:.3} s left, and {heard:.3} s came");
        assert!(left > 1.0 && (left - heard).abs() < 0.03, "{name}");
        // That was about another clock.
        player.seek(end / 2.0);
        assert!(player.demuxer.clock().approximate.remaining, "{name}");
    }
}

/// Played from its first frame, the end makes everything exact, and it stays so.
#[test]
fn an_end_that_is_reached_from_the_start_is_the_duration() {
    let bytes = adts_passages(&[(20.0, 160), (100.0, 64)]);
    let mut player = Player::cached(&bytes, AAC);
    player.play(1.0);
    until("the end", || player.demuxer.learn());
    let clock = player.demuxer.clock();
    assert_eq!(clock.approximate, Approximate::default());
    let frames = (20.0 * RATE / AAC).floor() + (100.0 * RATE / AAC).floor();
    assert_eq!(clock.duration, Some(frames * AAC / RATE));
    // All of it is here, so nothing is a guess any more.
    for target in [110.0, 40.0, 90.0] {
        player.seek(target);
        assert_eq!(player.demuxer.clock(), clock);
    }
    assert!(player.demuxer.seek(clock.duration.unwrap() + 1.0).is_err());
}

/// The audio can be longer than the guess, so that alone must not end it. A position far
/// past it is from another file.
#[test]
fn a_position_past_a_guessed_end_goes_before_it() {
    let bytes = adts_passages(&MUSIC);
    let mut player = Player::new(&bytes, AAC);
    let end = player.demuxer.clock().duration.unwrap();
    let landed = player.demuxer.seek(end + 200.0).unwrap();
    assert!((end - 31.0..end - 20.0).contains(&landed), "{landed}");
    assert!(player.is_guess() && player.next().is_some());
    let error = player.demuxer.seek(end * 2.0).unwrap_err();
    assert!(error.seek_refused());
    player.seek(end / 2.0);
}

/// Bytes between the frames, such as a picture, don't end up in an exact time.
#[test]
fn junk_between_frames_does_not_move_the_clock() {
    let audio = adts_passages(&[(600.0, 64)]);
    let middle = audio.len() / 40;
    let (skip, _) = frames::find(&audio[middle..], None).unwrap();
    let (before, after) = audio.split_at(middle + skip);
    let bytes = [before, &[0; 30_000], after].concat();
    let mut player = Player::cached(&bytes, AAC);
    let (clock, real) = player.play(200.0);
    assert!((clock - real).abs() < EXACT);
    for target in [190.0, 14.0, 16.0, 100.0, 150.0] {
        player.seek(target);
        assert!(!player.is_guess(), "{target}");
    }
}

/// A file from a host without ranges is counted as it arrives.
#[test]
fn a_file_that_arrives_whole_is_exact() {
    let bytes = adts_passages(&[(20.0, 160), (100.0, 64)]);
    let host = Host::new(&bytes, Answer::Length, None);
    host.allow(bytes.len() / 2);
    let mut player = Player {
        demuxer: Demuxer::open(host.uncached()).unwrap(),
        host,
        samples: AAC,
        delay: 0.0,
        _dir: None,
    };
    assert!(player.demuxer.clock().approximate.duration);
    assert!(!player.demuxer.learn(), "Not all here");
    player.host.allow_all();
    until("the end", || player.demuxer.learn());
    let clock = player.demuxer.clock();
    assert_eq!(clock.approximate, Approximate::default());
    player.seek(100.0);
    assert_eq!(player.demuxer.clock(), clock);
}

/// Another opening of the same stream has what the first one loaded.
#[test]
fn a_stream_that_is_opened_again_counts_what_is_here() {
    let bytes = adts_passages(&[(20.0, 160), (400.0, 64)]);
    let host = Host::new(&bytes, Answer::Ranges, None);
    let dir = Dir::new();
    let cache = StreamCache::with_free_space(dir.path(), |_| Some(10 << 30));
    let input = || AudioInput::Stream {
        request: StreamRequest::new(host.url.clone(), None, None, cache.clone()),
        hint: None,
    };
    let mut first = Demuxer::open(input()).unwrap();
    while first.next().unwrap().is_some() {}
    let sent = host.sent();
    let mut player = Player {
        demuxer: Demuxer::open(input()).unwrap(),
        host,
        samples: AAC,
        delay: 0.0,
        _dir: Some(dir),
    };
    player.seek(300.0);
    assert!(!player.is_guess());
    // The host is only asked whether it still has that file.
    assert!(player.host.sent() - sent <= 8 * CHUNK);
    cache.close();
}

#[test]
fn reopening_a_cached_recording_keeps_only_counted_positions() {
    let parts = [(40., 160), (170., 64), (30., 160)];
    for (bytes, samples) in [(passages(&parts), FRAME), (adts_passages(&parts), AAC)] {
        let mut player = Player::cached(&bytes, samples);
        player.play(145.);
        let dir = player._dir.as_ref().unwrap();
        let (input, _) = player.host.cached(dir);
        // Drop the decoder and its byte cache before opening another one.
        let Player {
            host,
            demuxer,
            samples,
            delay,
            _dir,
        } = player;
        drop(demuxer);
        let mut reopened = Player {
            host,
            demuxer: Demuxer::open(input).unwrap(),
            samples,
            delay,
            _dir,
        };
        assert!(
            reopened
                .demuxer
                .source
                .media()
                .index
                .as_ref()
                .unwrap()
                .before(4000)
                .is_some()
        );
        let (sent, error) = reopened.seek(110.);
        assert!(!reopened.is_guess());
        assert!(error.abs() < EXACT && sent <= 5 * CHUNK, "{error} {sent}");
    }
}

#[test]
fn an_expired_scan_leaves_the_jump_approximate() {
    let bytes = passages(&[(120., 160), (1200., 64), (210., 160)]);
    let mut player = Player::cached(&bytes, FRAME);
    player.play(90.);
    player.demuxer.arrival.as_mut().unwrap().scan_budget = Duration::ZERO;
    player.seek(760.);
    assert!(player.is_guess());

    player.allow_full_scan();
    let (_, error) = player.seek(760.);
    assert!(!player.is_guess() && error.abs() < EXACT);
}

#[test]
fn a_far_jump_counts_the_gap_and_reuses_it() {
    let parts = [(120., 160), (1200., 64), (210., 160)];
    for (bytes, samples) in [(passages(&parts), FRAME), (adts_passages(&parts), AAC)] {
        let mut player = Player::cached(&bytes, samples);
        player.play(90.);
        player.allow_full_scan();
        let began = std::time::Instant::now();
        let (sent, error) = player.seek(760.);
        println!(
            "{samples} first {sent} bytes, {error} s off in {:?}",
            began.elapsed()
        );
        assert!(!player.is_guess() && error.abs() < EXACT);
        assert!(sent <= 168 * CHUNK, "{sent}");
        let (sent, error) = player.seek(760.);
        println!("{samples} repeat {sent} bytes, {error} s off");
        assert!(!player.is_guess() && error.abs() < EXACT);
        assert!(sent <= 40 * CHUNK, "{sent}");
        let Player {
            host,
            demuxer,
            samples,
            delay,
            _dir,
        } = player;
        drop(demuxer);
        let (input, _) = host.cached(_dir.as_ref().unwrap());
        let mut reopened = Player {
            host,
            demuxer: Demuxer::open(input).unwrap(),
            samples,
            delay,
            _dir,
        };
        let (sent, error) = reopened.seek(760.);
        println!("{samples} reopened {sent} bytes, {error} s off");
        assert!(!reopened.is_guess() && error.abs() < EXACT);
        // Unlike an unbuffered request, the app can fetch 32 chunks ahead
        // plus a batch already in flight on the old read position.
        assert!(sent <= 40 * CHUNK, "{sent}");
    }
}

#[test]
fn a_stalled_gap_never_becomes_an_anchor() {
    let bytes = constant(1600., 64, 0);
    let mut player = Player::cached(&bytes, FRAME);
    player.host.allow(48 * CHUNK as usize);
    let arrival = player.demuxer.arrival.as_ref().unwrap();
    until("the first 2,000 frames", || arrival.holds(0..8 * CHUNK));
    let began = std::time::Instant::now();
    {
        let mut reader = player.demuxer.source.media();
        let index = reader.index.as_mut().unwrap();
        arrival.extend_index(index, 30_000);
        assert!(index.before(30_000).is_none());
        assert!(index.before(2_000).is_some());
    }
    player.host.allow_all();
    assert!(began.elapsed() < std::time::Duration::from_secs(1));
    player.allow_full_scan();
    let (_, error) = player.seek(760.);
    assert!(!player.is_guess() && error.abs() < EXACT);
}

#[test]
fn another_jump_can_replace_an_earlier_estimate() {
    for (bytes, samples) in [(passages(&MUSIC), FRAME), (adts_passages(&MUSIC), AAC)] {
        let mut player = Player::cached(&bytes, samples);
        // More than one scan budget from the beginning in both encodings.
        player.allow_full_scan();
        let (sent, error) = player.seek(1100.);
        println!("{samples} beyond budget {sent} bytes, {error} s off");
        assert!(player.is_guess());
        // Count through the gap even when a relative time already exists.
        for _ in 0..3 {
            let (sent, error) = player.seek(1100.);
            println!("{samples} retry {sent} bytes, {error} s off");
            if !player.is_guess() {
                assert!(error.abs() < EXACT);
                break;
            }
        }
        assert!(!player.is_guess());
        let (_, error) = player.seek(600.);
        assert!(!player.is_guess() && error.abs() < EXACT);
    }
}
