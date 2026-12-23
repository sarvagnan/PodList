//! Hosts that ignore `Range` and only send a file from its start, slowly or badly.
//! Every one of them is on this machine.
#![cfg(feature = "playback")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use podlist_core::domain::stream_policy::{MAX_FAILURES, MAX_WHOLE_BYTES, READ_BUDGET};
use podlist_core::domain::types::{EnhanceSpeech, ResolvedAudioSettings, TrimSilence};
use podlist_core::playback::stream::{HttpRangeSource, StreamCache, StreamControl, StreamRequest};
use podlist_core::playback::{AudioDecoder, AudioInput};
use std::io::{self, BufRead, BufReader, ErrorKind, Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use symphonia::core::io::MediaSource;

/// What the player gets at once from a file that is still arriving.
const PIECE: usize = 16 * 1024;
const ALL: u64 = u64::MAX;
/// A player that waited for a silent host would take 30 seconds.
const WITHOUT_WAITING: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, PartialEq)]
enum Framing {
    Length,
    Chunked,
}

#[derive(Clone)]
struct Serving {
    audio: Arc<Vec<u8>>,
    framing: Framing,
    /// In `Content-Length`, when it isn't the audio's own.
    claims: Option<u64>,
    /// Hang up after this much.
    cut: Option<usize>,
    /// Bytes at a time, and the time before each.
    step: usize,
    pace: Duration,
    /// Go on with the audio from its start for as long as anyone listens.
    endless: bool,
}

/// Every answer is `200 OK` with the whole file, whatever was asked for.
struct Host {
    url: String,
    serving: Arc<Mutex<Serving>>,
    /// Responses stop here until this is raised.
    allowed: Arc<AtomicU64>,
    count: Arc<AtomicUsize>,
    sent: Arc<AtomicU64>,
}

impl Host {
    fn new(audio: &[u8]) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let host = Self {
            url: format!("http://{}/episode.mp3", listener.local_addr().unwrap()),
            serving: Arc::new(Mutex::new(Serving {
                audio: Arc::new(audio.to_vec()),
                framing: Framing::Length,
                claims: None,
                cut: None,
                step: 4 * 1024,
                pace: Duration::ZERO,
                endless: false,
            })),
            allowed: Arc::new(AtomicU64::new(ALL)),
            count: Arc::default(),
            sent: Arc::default(),
        };
        let serving = host.serving.clone();
        let (allowed, count, sent) = (host.allowed.clone(), host.count.clone(), host.sent.clone());
        thread::spawn(move || {
            for stream in listener.incoming() {
                let (serving, allowed) = (serving.clone(), allowed.clone());
                let (count, sent) = (count.clone(), sent.clone());
                // The client may leave at any time.
                thread::spawn(move || {
                    let _ = answer(stream.unwrap(), &serving, &allowed, &count, &sent);
                });
            }
        });
        host
    }

    fn set(&self, change: impl FnOnce(&mut Serving)) {
        change(&mut self.serving.lock().unwrap());
    }

    fn allow(&self, bytes: usize) {
        self.allowed.store(bytes as u64, SeqCst);
    }

    fn count(&self) -> usize {
        self.count.load(SeqCst)
    }

    fn sent(&self) -> u64 {
        self.sent.load(SeqCst)
    }

    fn request(&self, dir: &Dir) -> StreamRequest {
        let cache = StreamCache::with_free_space(dir.0.join("streams"), |_| Some(10 << 30));
        StreamRequest::new(self.url.clone(), None, None, cache)
    }

    fn open(&self, dir: &Dir) -> (HttpRangeSource, StreamControl) {
        let request = self.request(dir);
        let control = request.control();
        (request.open().unwrap(), control)
    }
}

fn answer(
    mut stream: TcpStream,
    serving: &Mutex<Serving>,
    allowed: &AtomicU64,
    count: &AtomicUsize,
    sent: &AtomicU64,
) -> io::Result<()> {
    let mut lines = BufReader::new(stream.try_clone()?).lines();
    while !lines.next().ok_or(ErrorKind::UnexpectedEof)??.is_empty() {}
    let now = serving.lock().unwrap().clone();
    count.fetch_add(1, SeqCst);
    let framing = match now.framing {
        Framing::Length => {
            let length = now.claims.unwrap_or(now.audio.len() as u64);
            format!("Content-Length: {length}")
        }
        Framing::Chunked => "Transfer-Encoding: chunked".into(),
    };
    write!(
        stream,
        "HTTP/1.1 200 OK\r\n{framing}\r\nConnection: close\r\n\r\n"
    )?;
    let body = &now.audio[..now.cut.unwrap_or(now.audio.len())];
    let mut at = 0;
    loop {
        for piece in body.chunks(now.step) {
            while at + piece.len() as u64 > allowed.load(SeqCst) {
                thread::sleep(Duration::from_millis(2));
            }
            if !now.pace.is_zero() {
                thread::sleep(now.pace);
            }
            if now.framing == Framing::Chunked {
                write!(stream, "{:x}\r\n", piece.len())?;
                stream.write_all(piece)?;
                stream.write_all(b"\r\n")?;
            } else {
                stream.write_all(piece)?;
            }
            at += piece.len() as u64;
            sent.fetch_add(piece.len() as u64, SeqCst);
        }
        if !now.endless {
            break;
        }
    }
    if now.framing == Framing::Chunked && now.cut.is_none() {
        stream.write_all(b"0\r\n\r\n")?;
    }
    Ok(())
}

struct Dir(PathBuf);

impl Dir {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("podlist-sequential-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn audio(length: usize, seed: usize) -> Vec<u8> {
    (0..length)
        .map(|i| (i * 31 + i / 251 + seed) as u8)
        .collect()
}

fn read_at(source: &mut HttpRangeSource, at: usize, length: usize) -> io::Result<Vec<u8>> {
    source.seek(SeekFrom::Start(at as u64))?;
    let mut out = vec![0; length];
    source.read_exact(&mut out).map(|()| out)
}

/// Everything before the first failure, and that failure. The end is not one.
fn read_to_failure(source: &mut HttpRangeSource) -> (Vec<u8>, io::Error) {
    let (mut out, mut buf) = (Vec::new(), vec![0; 10_000]);
    loop {
        match source.read(&mut buf) {
            Ok(0) => panic!("took a failure for the end after {} bytes", out.len()),
            Ok(n) => out.extend_from_slice(&buf[..n]),
            Err(error) => {
                assert_ne!(error.kind(), ErrorKind::UnexpectedEof);
                return (out, error);
            }
        }
    }
}

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while !done() {
        assert!(Instant::now() < deadline, "waiting for {what}");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn audio_plays_while_the_rest_of_the_file_arrives() {
    let bytes = audio(40 * PIECE + 77, 0);
    let host = Host::new(&bytes);
    host.allow(3 * PIECE);
    let dir = Dir::new();
    let (mut source, control) = host.open(&dir);
    assert!(read_at(&mut source, 0, 3 * PIECE).unwrap() == bytes[..3 * PIECE]);
    // The length is the file's, not what has arrived of it. What is ahead counts from
    // where the last read began.
    let loaded = control.loaded().unwrap();
    assert_eq!((loaded.total, loaded.waiting), (bytes.len() as u64, false));
    assert!(loaded.ahead <= PIECE as u64, "{loaded:?}");
    assert_eq!(host.sent(), 3 * PIECE as u64);
    host.allow(bytes.len());
    let mut rest = Vec::new();
    source.read_to_end(&mut rest).unwrap();
    assert!(rest == bytes[3 * PIECE..]);
    assert_eq!(host.count(), 1);
}

#[test]
fn seeking_back_is_immediate_and_seeking_ahead_waits_for_the_same_response() {
    let bytes = audio(60 * PIECE + 5, 0);
    let host = Host::new(&bytes);
    host.allow(4 * PIECE);
    let dir = Dir::new();
    let (mut source, control) = host.open(&dir);
    read_at(&mut source, 0, 4 * PIECE).unwrap();
    assert!(read_at(&mut source, 9, PIECE).unwrap() == bytes[9..9 + PIECE]);
    thread::scope(|scope| {
        let ahead = scope.spawn(|| read_at(&mut source, 50 * PIECE + 3, 100));
        until("the seek", || control.loaded().is_some_and(|l| l.waiting));
        host.allow(30 * PIECE);
        until("more", || host.sent() == 30 * PIECE as u64);
        assert!(!ahead.is_finished());
        host.allow(bytes.len());
        assert!(ahead.join().unwrap().unwrap() == bytes[50 * PIECE + 3..50 * PIECE + 103]);
    });
    let end = bytes.len() - 7;
    assert!(read_at(&mut source, end, 7).unwrap() == bytes[end..]);
    assert_eq!(source.read(&mut [0; 8]).unwrap(), 0);
    assert!(read_at(&mut source, 0, bytes.len()).unwrap() == bytes);
    assert_eq!(host.count(), 1);
}

#[test]
fn cancelling_releases_a_seek_and_ends_the_download() {
    let host = Host::new(&audio(2000 * PIECE, 0));
    host.allow(2 * PIECE);
    let dir = Dir::new();
    let (mut source, control) = host.open(&dir);
    thread::scope(|scope| {
        let ahead = scope.spawn(|| read_at(&mut source, 1999 * PIECE, 1));
        until("the seek", || control.loaded().is_some_and(|l| l.waiting));
        let started = Instant::now();
        control.cancel();
        assert_eq!(ahead.join().unwrap().unwrap_err().kind(), ErrorKind::Other);
        assert!(started.elapsed() < WITHOUT_WAITING);
    });
    assert_eq!(control.loaded(), None);
    // The next bytes to arrive are the last that are read.
    host.set(|s| s.pace = Duration::from_millis(1));
    host.allow(usize::MAX);
    thread::sleep(Duration::from_millis(500));
    let sent = host.sent();
    thread::sleep(Duration::from_millis(500));
    assert_eq!(host.sent(), sent);
    assert!(sent < 2000 * PIECE as u64);
    assert_eq!(host.count(), 1);
}

#[test]
fn an_interrupted_file_goes_on_from_another_response() {
    let bytes = audio(20 * PIECE + 1, 0);
    let host = Host::new(&bytes);
    host.set(|s| s.cut = Some(5 * PIECE + 99));
    host.allow(5 * PIECE);
    let dir = Dir::new();
    let (mut source, _) = host.open(&dir);
    host.set(|s| s.cut = None);
    host.allow(bytes.len());
    let mut out = Vec::new();
    source.read_to_end(&mut out).unwrap();
    assert!(out == bytes);
    assert_eq!(host.count(), 2);
}

#[test]
fn another_file_after_an_interruption_is_never_joined_to_the_first() {
    let old = audio(20 * PIECE, 0);
    let mut late = old.clone();
    late[4 * PIECE + 1] ^= 1;
    // Different from its start, only just before the cut, and in its length.
    for new in [audio(20 * PIECE, 9), late, audio(21 * PIECE, 0)] {
        let host = Host::new(&old);
        host.set(|s| s.cut = Some(5 * PIECE));
        host.allow(3 * PIECE);
        let dir = Dir::new();
        let (mut source, _) = host.open(&dir);
        host.set(|s| {
            s.audio = Arc::new(new.clone());
            s.cut = None;
        });
        host.allow(usize::MAX);
        let (played, error) = read_to_failure(&mut source);
        assert_eq!(error.kind(), ErrorKind::InvalidData);
        assert!(played == old[..played.len()]);
        assert!(read_at(&mut source, 0, new.len()).unwrap() == new);
    }
}

#[test]
fn a_file_that_is_always_cut_fails_and_keeps_what_it_has() {
    let bytes = audio(20 * PIECE, 0);
    let host = Host::new(&bytes);
    host.set(|s| s.cut = Some(5 * PIECE + 99));
    let dir = Dir::new();
    let (mut source, _) = host.open(&dir);
    let (played, _) = read_to_failure(&mut source);
    assert!(played == bytes[..5 * PIECE]);
    // While loading, and once more when the player got there.
    let limit = 2 * MAX_FAILURES as usize;
    assert!(host.count() <= limit, "{}", host.count());
    // Nothing is asked for again until the player does.
    let before = host.count();
    assert!(read_at(&mut source, 3, 4 * PIECE).unwrap() == bytes[3..4 * PIECE + 3]);
    thread::sleep(Duration::from_millis(300));
    assert_eq!(host.count(), before);
    host.set(|s| s.cut = None);
    assert!(read_at(&mut source, 5 * PIECE, 15 * PIECE).unwrap() == bytes[5 * PIECE..]);
    assert_eq!(host.count(), before + 1);
}

#[test]
fn a_file_too_large_for_memory_is_refused_before_it_is_read() {
    let host = Host::new(&audio(200 * PIECE, 0));
    host.set(|s| {
        s.claims = Some(MAX_WHOLE_BYTES + 1);
        s.endless = true;
        s.pace = Duration::from_millis(1);
    });
    let dir = Dir::new();
    let error = host.request(&dir).open().err().unwrap();
    assert!(error.to_string().contains("too large"), "{error}");
    assert_eq!(host.count(), 1);
    assert!(host.sent() < 100 * PIECE as u64, "{}", host.sent());
}

#[test]
fn a_file_of_unknown_length_plays_as_it_arrives_and_ends_where_it_ends() {
    for length in [0, 100, 8 * PIECE, 8 * PIECE + 100] {
        let bytes = audio(length, 0);
        let host = Host::new(&bytes);
        host.set(|s| s.framing = Framing::Chunked);
        host.allow(length / 2);
        let dir = Dir::new();
        let request = host.request(&dir);
        let control = request.control();
        thread::scope(|scope| {
            let opening = scope.spawn(|| request.open());
            until("the request", || host.count() == 1);
            if length < PIECE {
                host.allow(length);
            }
            let mut source = opening.join().unwrap().unwrap();
            if length > PIECE {
                assert!(read_at(&mut source, 0, 4 * PIECE).unwrap() == bytes[..4 * PIECE]);
                // How much that is of all of it can't be said yet.
                assert_eq!((source.byte_len(), control.loaded()), (None, None));
                let end = scope.spawn(move || {
                    let end = source.seek(SeekFrom::End(0)).unwrap();
                    (source, end)
                });
                thread::sleep(Duration::from_millis(50));
                assert!(!end.is_finished());
                host.allow(length);
                let end = end.join().unwrap();
                source = end.0;
                assert_eq!(end.1, length as u64);
            }
            assert_eq!(source.seek(SeekFrom::End(0)).unwrap(), length as u64);
            assert_eq!(source.byte_len(), Some(length as u64));
            assert!(read_at(&mut source, 0, length).unwrap() == bytes);
            assert_eq!(source.read(&mut [0; 8]).unwrap(), 0);
        });
        assert_eq!(host.count(), 1);
    }
}

#[test]
fn a_cut_file_of_unknown_length_is_not_taken_for_a_short_one() {
    let bytes = audio(8 * PIECE, 0);
    let host = Host::new(&bytes);
    host.set(|s| {
        s.framing = Framing::Chunked;
        s.cut = Some(4 * PIECE);
    });
    let dir = Dir::new();
    let (mut source, _) = host.open(&dir);
    let (played, _) = read_to_failure(&mut source);
    assert!(played == bytes[..4 * PIECE]);
    assert!(
        host.count() <= 2 * MAX_FAILURES as usize,
        "{}",
        host.count()
    );
    // It goes on from there once the host sends all of it.
    host.set(|s| s.cut = None);
    assert!(read_at(&mut source, 4 * PIECE, 4 * PIECE).unwrap() == bytes[4 * PIECE..]);
    assert_eq!(source.read(&mut [0; 8]).unwrap(), 0);
}

#[test]
fn another_file_of_unknown_length_is_never_joined_to_a_cut_one() {
    let old = audio(8 * PIECE, 0);
    for new in [audio(8 * PIECE, 9), audio(2 * PIECE, 0)] {
        let host = Host::new(&old);
        host.set(|s| {
            s.framing = Framing::Chunked;
            s.cut = Some(5 * PIECE);
        });
        host.allow(3 * PIECE);
        let dir = Dir::new();
        let (mut source, _) = host.open(&dir);
        host.set(|s| {
            s.audio = Arc::new(new.clone());
            s.cut = None;
        });
        host.allow(usize::MAX);
        let (played, error) = read_to_failure(&mut source);
        assert_eq!(error.kind(), ErrorKind::InvalidData);
        assert!(played == old[..played.len()]);
        // A shorter one doesn't end where the listener is, and it plays from its start.
        if new.len() < played.len() {
            assert_eq!(
                source.read(&mut [0; 8]).unwrap_err().kind(),
                ErrorKind::InvalidData
            );
        }
        assert!(read_at(&mut source, 0, new.len()).unwrap() == new);
        assert_eq!(source.read(&mut [0; 8]).unwrap(), 0);
    }
}

const SETTINGS: ResolvedAudioSettings = ResolvedAudioSettings {
    trim_silence: TrimSilence::Off,
    normalize_volume: false,
    enhance_speech: EnhanceSpeech::Off,
    mono_audio: false,
    volume_boost: false,
};

/// Silent MPEG-1 Layer III at 44.1 kHz and 128 kbps.
fn mp3(frames: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for _ in 0..frames {
        let start = out.len();
        out.extend_from_slice(&[0xFF, 0xFB, 9 << 4, 0xC4]);
        out.resize(start + 144 * 128_000 / 44_100, 0);
    }
    out
}

#[test]
fn the_decoder_starts_before_the_file_is_complete_and_plays_to_its_end() {
    const FRAMES: usize = 2000;
    let bytes = mp3(FRAMES);
    let host = Host::new(&bytes);
    // An eighth of it. The rest is only sent once audio came out.
    host.allow(bytes.len() / 8);
    let dir = Dir::new();
    let input = AudioInput::Stream {
        request: host.request(&dir),
        hint: Some("mp3".into()),
    };
    let mut decoder = AudioDecoder::open(input, 44_100, 1.0, &SETTINGS).unwrap();
    let whole = FRAMES as f64 * 1152.0 / 44_100.0;
    let duration = decoder.duration_seconds().unwrap();
    assert!((duration - whole).abs() < 0.5, "{duration} of {whole}");
    let (mut samples, mut out) = (0, Vec::new());
    while decoder.decode_next_into(&mut out).unwrap() {
        samples += out.len() / 2;
        out.clear();
        host.allow(usize::MAX);
    }
    let played = samples as f64 / 44_100.0;
    assert!((played - whole).abs() < 0.2, "{played} of {whole}");
    assert_eq!(host.count(), 1);
}

#[test]
#[ignore = "takes 40 seconds"]
fn a_file_that_takes_longer_than_a_read_may_plays_to_its_end() {
    let bytes = audio(80 * PIECE, 0);
    let host = Host::new(&bytes);
    host.set(|s| {
        s.step = PIECE;
        s.pace = Duration::from_millis(500);
    });
    let dir = Dir::new();
    let started = Instant::now();
    let (mut source, _) = host.open(&dir);
    let opened = started.elapsed();
    let mut out = Vec::new();
    source.read_to_end(&mut out).unwrap();
    let took = started.elapsed();
    println!("opened after {opened:?}, read after {took:?}");
    assert!(out == bytes);
    assert!(opened < WITHOUT_WAITING, "{opened:?}");
    assert!(took > READ_BUDGET + Duration::from_secs(5), "{took:?}");
    assert_eq!(host.count(), 1);
}

/// Past even the limit for a request that began just before the read, retries included.
#[test]
#[ignore = "takes 70 seconds"]
fn a_seek_ahead_waits_for_as_long_as_the_host_keeps_sending() {
    let bytes = audio(80 * PIECE, 0);
    let host = Host::new(&bytes);
    host.set(|s| {
        s.step = PIECE;
        s.pace = Duration::from_millis(860);
    });
    let dir = Dir::new();
    let (mut source, _) = host.open(&dir);
    let started = Instant::now();
    assert!(read_at(&mut source, 80 * PIECE - 9, 9).unwrap() == bytes[80 * PIECE - 9..]);
    let took = started.elapsed();
    println!("arrived after {took:?}");
    assert!(took > 2 * READ_BUDGET, "{took:?}");
    assert_eq!(host.count(), 1);
}

#[test]
#[ignore = "takes 30 seconds"]
fn a_host_that_falls_silent_fails_and_can_be_tried_again() {
    let bytes = audio(20 * PIECE, 0);
    let host = Host::new(&bytes);
    host.allow(5 * PIECE);
    let dir = Dir::new();
    let (mut source, _) = host.open(&dir);
    let started = Instant::now();
    let (played, error) = read_to_failure(&mut source);
    let took = started.elapsed();
    println!("failed after {took:?}: {error}");
    assert!(played == bytes[..5 * PIECE]);
    assert!(took < 2 * READ_BUDGET, "{took:?}");
    assert_eq!(host.count(), 1);
    host.allow(usize::MAX);
    assert!(read_at(&mut source, 5 * PIECE, 15 * PIECE).unwrap() == bytes[5 * PIECE..]);
    assert_eq!(host.count(), 2);
}

#[test]
#[ignore = "takes 30 seconds"]
fn a_trickle_too_slow_to_ever_play_is_given_up_on() {
    let host = Host::new(&audio(20 * PIECE, 0));
    host.set(|s| {
        s.step = 1;
        s.pace = Duration::from_millis(200);
    });
    let dir = Dir::new();
    let started = Instant::now();
    let error = host.request(&dir).open().err().unwrap();
    let took = started.elapsed();
    println!("failed after {took:?}: {error}");
    assert_ne!(error.kind(), ErrorKind::UnexpectedEof);
    assert!(took >= READ_BUDGET && took < 2 * READ_BUDGET, "{took:?}");
    assert_eq!(host.count(), 1);
}

#[test]
#[ignore = "moves 128 MB"]
fn a_file_without_an_end_stops_at_the_memory_limit() {
    let host = Host::new(&audio(64 * PIECE, 0));
    host.set(|s| {
        s.framing = Framing::Chunked;
        s.step = 4 * PIECE;
        s.endless = true;
    });
    let dir = Dir::new();
    let (mut source, _) = host.open(&dir);
    // It plays up to there, and then says why it doesn't go on.
    let error = source.seek(SeekFrom::End(0)).unwrap_err();
    assert!(error.to_string().contains("too large"), "{error}");
    assert_eq!(host.count(), 1);
    // What was on its way in the sockets as well.
    let slack = 32 * 1024 * 1024;
    assert!(host.sent() <= MAX_WHOLE_BYTES + slack, "{}", host.sent());
}
