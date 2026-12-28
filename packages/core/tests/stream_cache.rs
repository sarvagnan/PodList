//! Streaming through a Library's cache, against slow and failing hosts on this
//! machine only.
#![cfg(feature = "playback")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "support/stream.rs"]
mod stream;
#[path = "support/stream_dir.rs"]
mod stream_dir;
#[path = "support/wait.rs"]
mod wait;

use podlist_core::domain::types::{EnhanceSpeech, ResolvedAudioSettings, TrimSilence};
use podlist_core::playback::stream::{
    HttpRangeSource, Prefetched, StreamCache, StreamControl, StreamRequest,
};
use podlist_core::playback::{AudioDecoder, AudioInput};
use std::io::{BufRead, BufReader, ErrorKind, Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use stream::{audio, read_at};
use stream_dir::Dir;
use wait::until;

const DIR_PREFIX: &str = "podlist-stream";
const PATIENCE: Duration = Duration::from_secs(60);
const CHUNK: usize = 64 * 1024;
const MB: usize = 1024 * 1024;
/// A player that waited for a silent host would take the 30 seconds a request may last.
/// Anything much shorter shows it didn't, on a busy computer too.
const WITHOUT_WAITING: Duration = Duration::from_secs(15);

#[derive(Clone, Debug, PartialEq)]
struct Seen {
    range: Option<(usize, usize)>,
    authorization: Option<String>,
}

#[derive(Clone)]
struct Serving {
    audio: Arc<Vec<u8>>,
    etag: &'static str,
    ranges: bool,
    refuse: bool,
    /// Bytes per second. Zero is as fast as it goes.
    rate: usize,
    /// Before every answer.
    delay: Duration,
    /// Requests that begin here get no answer.
    stall_from: Option<usize>,
}

struct Host {
    url: String,
    serving: Arc<Mutex<Serving>>,
    seen: Arc<Mutex<Vec<Seen>>>,
    sent: Arc<AtomicU64>,
    connections: Arc<AtomicUsize>,
}

impl Host {
    fn new(audio: Vec<u8>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!(
            "http://{}/private-feed-token/episode.mp3?key=secret",
            listener.local_addr().unwrap()
        );
        let host = Self {
            url,
            serving: Arc::new(Mutex::new(Serving {
                audio: Arc::new(audio),
                etag: "a",
                ranges: true,
                refuse: false,
                rate: 0,
                delay: Duration::ZERO,
                stall_from: None,
            })),
            seen: Arc::default(),
            sent: Arc::default(),
            connections: Arc::default(),
        };
        let (serving, seen) = (host.serving.clone(), host.seen.clone());
        let (sent, connections) = (host.sent.clone(), host.connections.clone());
        thread::spawn(move || {
            for stream in listener.incoming() {
                connections.fetch_add(1, SeqCst);
                let (serving, seen, sent) = (serving.clone(), seen.clone(), sent.clone());
                thread::spawn(move || answer(stream.unwrap(), &serving, &seen, &sent));
            }
        });
        host
    }

    fn set(&self, change: impl FnOnce(&mut Serving)) {
        change(&mut self.serving.lock().unwrap());
    }

    fn count(&self) -> usize {
        self.seen.lock().unwrap().len()
    }

    fn starts(&self) -> Vec<Option<usize>> {
        let seen = self.seen.lock().unwrap();
        seen.iter().map(|r| r.range.map(|r| r.0)).collect()
    }

    fn sent(&self) -> usize {
        self.sent.load(SeqCst) as usize
    }

    fn request(&self, cache: &StreamCache) -> StreamRequest {
        StreamRequest::new(self.url.clone(), None, None, cache.clone())
    }
}

/// Answers requests on one connection until the client leaves.
fn answer(
    mut stream: TcpStream,
    serving: &Mutex<Serving>,
    seen: &Mutex<Vec<Seen>>,
    sent: &AtomicU64,
) {
    let mut lines = BufReader::new(stream.try_clone().unwrap());
    loop {
        let mut request = Seen {
            range: None,
            authorization: None,
        };
        let mut first = true;
        loop {
            let mut line = String::new();
            if lines.read_line(&mut line).unwrap_or(0) == 0 {
                return;
            }
            let line = line.trim_end();
            if line.is_empty() {
                break;
            }
            if !std::mem::take(&mut first)
                && let Some((name, value)) = line.split_once(": ")
            {
                match name.to_ascii_lowercase().as_str() {
                    "range" => {
                        let (from, to) = value["bytes=".len()..].split_once('-').unwrap();
                        request.range = Some((from.parse().unwrap(), to.parse().unwrap()));
                    }
                    "authorization" => request.authorization = Some(value.into()),
                    _ => {}
                }
            }
        }
        let now = serving.lock().unwrap().clone();
        let range = request.range;
        seen.lock().unwrap().push(request);
        if now.stall_from.is_some() && now.stall_from == range.map(|r| r.0) {
            // Until the client hangs up.
            let _ = lines.read_line(&mut String::new());
            return;
        }
        thread::sleep(now.delay);
        let total = now.audio.len();
        let (head, from, to) = match range {
            _ if now.refuse => ("404 Not Found\r\nContent-Length: 0".into(), 0, 0),
            Some((from, _)) if now.ranges && from >= total => (
                format!("416 No\r\nContent-Range: bytes */{total}\r\nContent-Length: 0"),
                0,
                0,
            ),
            Some((from, to)) if now.ranges => {
                let to = (to + 1).min(total);
                (
                    format!(
                        "206 Partial Content\r\nContent-Range: bytes {from}-{}/{total}\r\nContent-Length: {}\r\nETag: \"{}\"",
                        to - 1,
                        to - from,
                        now.etag
                    ),
                    from,
                    to,
                )
            }
            _ => (format!("200 OK\r\nContent-Length: {total}"), 0, total),
        };
        if write!(stream, "HTTP/1.1 {head}\r\n\r\n").is_err() {
            return;
        }
        for piece in now.audio[from..to].chunks(8 * 1024) {
            if now.rate > 0 {
                thread::sleep(Duration::from_secs_f64(
                    piece.len() as f64 / now.rate as f64,
                ));
            }
            if stream.write_all(piece).is_err() {
                return;
            }
            sent.fetch_add(piece.len() as u64, SeqCst);
        }
    }
}

impl Dir {
    fn cache(&self, free: usize) -> StreamCache {
        StreamCache::with_free_space(self.0.join("streams"), move |_| Some(free as u64))
    }
}

const PLENTY: usize = 10_000 * MB;

fn open(request: StreamRequest) -> (HttpRangeSource, StreamControl) {
    let control = request.control();
    (request.open().unwrap(), control)
}

/// Longer than a stopped stream needs to notice, on a busy computer too.
fn settle() {
    thread::sleep(Duration::from_millis(400));
}

fn never() -> AtomicBool {
    AtomicBool::new(false)
}

#[test]
fn a_slow_host_is_read_to_its_end_in_few_requests_without_waiting_per_chunk() {
    let bytes = audio(3 * MB + 12_345, 0);
    let host = Host::new(bytes.clone());
    host.set(|s| s.rate = 4 * MB);
    let dir = Dir::new();
    let (mut source, _) = open(host.request(&dir.cache(PLENTY)));
    let mut out = Vec::new();
    source.read_to_end(&mut out).unwrap();
    assert!(out == bytes);
    // Seven batches of 512 KiB, on one connection.
    assert!(host.count() <= 8, "{:?}", host.starts());
    assert_eq!(host.sent(), bytes.len());
    assert_eq!(host.connections.load(SeqCst), 1);
}

#[test]
fn audio_is_loaded_ahead_only_so_far() {
    let host = Host::new(audio(12 * MB, 0));
    let dir = Dir::new();
    let (mut source, control) = open(host.request(&dir.cache(PLENTY)));
    until("the audio ahead", || {
        control.loaded().unwrap().ahead >= (3 * MB / 2) as u64
    });
    settle();
    let sent = host.sent();
    assert!(sent <= 2 * MB + CHUNK, "{sent}");
    // Playing on makes room for more, and only for as much.
    read_at(&mut source, MB, CHUNK).unwrap();
    until("more", || host.sent() > sent);
    settle();
    assert!(host.sent() <= 3 * MB + 2 * CHUNK, "{}", host.sent());
    let loaded = control.loaded().unwrap();
    assert_eq!((loaded.total, loaded.waiting), (12 * MB as u64, false));
    drop(source);
    assert_eq!(control.loaded(), None);
}

#[test]
fn going_back_far_beyond_memory_works_without_the_host() {
    let bytes = audio(8 * MB, 0);
    let host = Host::new(bytes.clone());
    let dir = Dir::new();
    let (mut source, _) = open(host.request(&dir.cache(PLENTY)));
    assert!(read_at(&mut source, 0, bytes.len()).unwrap() == bytes);
    host.set(|s| s.refuse = true);
    let before = host.count();
    assert!(read_at(&mut source, 10, MB).unwrap() == bytes[10..10 + MB]);
    assert_eq!(host.count(), before);
}

#[test]
fn without_room_on_disk_audio_streams_from_memory() {
    let bytes = audio(8 * MB, 0);
    let host = Host::new(bytes.clone());
    let dir = Dir::new();
    let cache = dir.cache(299 * MB);
    let (mut source, _) = open(host.request(&cache));
    assert!(read_at(&mut source, 0, bytes.len()).unwrap() == bytes);
    assert!(!dir.0.join("streams").exists());
    let before = host.count();
    assert!(read_at(&mut source, 0, CHUNK).unwrap() == bytes[..CHUNK]);
    assert!(host.count() > before, "Fetched again");
    assert_eq!(cache.bytes(), 0);
}

#[test]
fn a_cache_smaller_than_the_file_still_plays_all_of_it() {
    let bytes = audio(20 * MB, 0);
    let host = Host::new(bytes.clone());
    let dir = Dir::new();
    // A twentieth is 15 MB.
    let cache = dir.cache(300 * MB);
    let (mut source, _) = open(host.request(&cache));
    assert!(read_at(&mut source, 0, bytes.len()).unwrap() == bytes);
    assert!(cache.bytes() <= 15 * MB as u64, "{}", cache.bytes());
    assert!(read_at(&mut source, 0, MB).unwrap() == bytes[..MB]);
}

#[test]
fn a_file_held_whole_reopens_without_the_host() {
    let bytes = audio(MB + 77, 0);
    let host = Host::new(bytes.clone());
    let dir = Dir::new();
    let cache = dir.cache(PLENTY);
    let (mut source, _) = open(host.request(&cache));
    source.read_to_end(&mut Vec::new()).unwrap();
    settle();
    assert_eq!(cache.bytes(), bytes.len() as u64);
    drop(source);
    host.set(|s| s.refuse = true);
    let before = host.count();
    let (mut source, _) = open(host.request(&cache));
    let mut out = Vec::new();
    source.read_to_end(&mut out).unwrap();
    assert!(out == bytes);
    assert_eq!(host.count(), before);
}

/// How long a host may take to say that audio in the cache is still its own.
const CONFIRM: Duration = Duration::from_secs(5);

/// The start of `old` is in the cache, and the host has `new` by now.
fn changed_since_prefetch(old: &[u8], new: &[u8], cache: &StreamCache) -> Host {
    let host = Host::new(old.to_vec());
    assert_eq!(
        host.request(cache).prefetch(0.0, None, &never()),
        Prefetched::Done
    );
    host.set(|s| {
        s.audio = Arc::new(new.to_vec());
        s.etag = "b";
    });
    host
}

#[test]
fn reopening_audio_that_changed_plays_only_the_new_version() {
    // The same length and a different one.
    for length in [6 * MB, 6 * MB + 5] {
        let (old, new) = (audio(6 * MB, 0), audio(length, 9));
        let in_time = (0..5).any(|_| {
            let dir = Dir::new();
            let cache = dir.cache(PLENTY);
            let host = changed_since_prefetch(&old, &new, &cache);
            let sent = host.sent();
            let started = Instant::now();
            let (mut source, _) = open(host.request(&cache));
            if started.elapsed() >= CONFIRM {
                // This computer was too busy to answer. The next test is about that.
                return false;
            }
            assert!(read_at(&mut source, 0, new.len()).unwrap() == new);
            // The question alone, and not a whole file to answer it.
            assert!(
                host.sent() - sent <= new.len() + MB,
                "{}",
                host.sent() - sent
            );
            true
        });
        assert!(in_time);
    }
}

#[test]
fn a_change_the_host_reports_too_late_is_an_error_and_never_a_join() {
    let (old, new) = (audio(6 * MB, 0), audio(6 * MB + 5, 9));
    let dir = Dir::new();
    let cache = dir.cache(PLENTY);
    let host = changed_since_prefetch(&old, &new, &cache);
    host.set(|s| s.delay = CONFIRM + Duration::from_secs(1));
    let (mut source, _) = open(host.request(&cache));
    host.set(|s| s.delay = Duration::ZERO);
    assert!(read_at(&mut source, 0, 2 * MB).unwrap() == old[..2 * MB]);
    let error = source.read(&mut [0; 8]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::InvalidData);
    // Going on is up to the listener, and gets the new version alone.
    assert!(read_at(&mut source, 0, new.len()).unwrap() == new);
}

#[test]
fn held_audio_plays_when_the_host_cannot_be_asked() {
    let bytes = audio(6 * MB, 0);
    let host = Host::new(bytes.clone());
    let dir = Dir::new();
    let cache = dir.cache(PLENTY);
    host.request(&cache).prefetch(0.0, None, &never());
    host.set(|s| s.refuse = true);
    let (mut source, _) = open(host.request(&cache));
    assert!(read_at(&mut source, 0, 2 * MB).unwrap() == bytes[..2 * MB]);
    let error = source.read(&mut [0; 8]).unwrap_err();
    assert_ne!(error.kind(), ErrorKind::UnexpectedEof);
}

#[test]
fn a_change_found_while_loading_ahead_waits_for_the_gap() {
    let (old, new) = (audio(8 * MB, 0), audio(7 * MB, 9));
    let host = Host::new(old.clone());
    let dir = Dir::new();
    let (mut source, control) = open(host.request(&dir.cache(PLENTY)));
    until("the audio ahead", || {
        control.loaded().unwrap().ahead >= (3 * MB / 2) as u64
    });
    settle();
    host.set(|s| {
        s.audio = Arc::new(new.clone());
        s.etag = "b";
    });
    let mut out = Vec::new();
    let mut buf = vec![0; 32 * 1024];
    let error = loop {
        match source.read(&mut buf) {
            Ok(0) => panic!("took a change for the end"),
            Ok(n) => out.extend_from_slice(&buf[..n]),
            Err(error) => break error,
        }
    };
    assert_eq!(error.kind(), ErrorKind::InvalidData);
    assert!(out.len() >= 3 * MB / 2);
    assert!(out == old[..out.len()], "one version up to the failure");
    // Nothing of the old version is left, in memory or on disk.
    assert!(read_at(&mut source, 0, new.len()).unwrap() == new);
}

#[test]
fn a_new_version_that_ends_right_here_is_not_the_end() {
    let host = Host::new(audio(4 * CHUNK, 0));
    let mut source = HttpRangeSource::open(host.url.clone(), None).unwrap();
    host.set(|s| {
        s.audio = Arc::new(audio(3 * CHUNK, 9));
        s.etag = "b";
    });
    source.seek(SeekFrom::Start(3 * CHUNK as u64)).unwrap();
    for _ in 0..4 {
        source.read(&mut [0; 8]).unwrap_err();
    }
    // After a seek it is one again.
    let mut out = Vec::new();
    source.seek(SeekFrom::Start(0)).unwrap();
    source.read_to_end(&mut out).unwrap();
    assert!(out == audio(3 * CHUNK, 9));
}

#[test]
fn a_seek_does_not_wait_for_audio_it_left_behind() {
    let bytes = audio(8 * MB, 0);
    let host = Host::new(bytes.clone());
    // The first request brings 512 KiB; the one after that never answers.
    host.set(|s| s.stall_from = Some(8 * CHUNK));
    let dir = Dir::new();
    let (mut source, _) = open(host.request(&dir.cache(PLENTY)));
    until("the stalled request", || {
        host.starts().contains(&Some(8 * CHUNK))
    });
    let started = Instant::now();
    assert!(read_at(&mut source, 5 * MB, 100).unwrap() == bytes[5 * MB..5 * MB + 100]);
    assert!(read_at(&mut source, 0, 100).unwrap() == bytes[..100]);
    assert!(started.elapsed() < WITHOUT_WAITING);
}

#[test]
fn cancelling_releases_a_waiting_player_at_once() {
    let host = Host::new(audio(8 * MB, 0));
    host.set(|s| s.stall_from = Some(0));
    let dir = Dir::new();
    let request = host.request(&dir.cache(PLENTY));
    let control = request.control();
    let opening = thread::spawn(move || request.open().err().map(|e| e.kind()));
    until("the request", || host.count() == 1);
    let started = Instant::now();
    control.cancel();
    assert_eq!(opening.join().unwrap(), Some(ErrorKind::Other));
    assert!(started.elapsed() < WITHOUT_WAITING);
    // Before it is opened it makes no request at all.
    let request = host.request(&dir.cache(PLENTY));
    request.control().cancel();
    assert!(request.open().is_err());
    settle();
    assert_eq!(host.count(), 1);
}

#[test]
fn a_prefetched_start_plays_at_once_and_is_fetched_once() {
    let bytes = audio(10 * MB, 0);
    let host = Host::new(bytes.clone());
    let dir = Dir::new();
    let cache = dir.cache(PLENTY);
    let request = host.request(&cache);
    assert_eq!(
        request.prefetch(0.0, Some(600.0), &never()),
        Prefetched::Done
    );
    assert_eq!((host.count(), host.sent()), (4, 2 * MB));
    assert_eq!(
        request.prefetch(0.0, Some(600.0), &never()),
        Prefetched::Done
    );
    assert_eq!(host.count(), 4);
    let (mut source, _) = open(request);
    assert!(read_at(&mut source, 0, 2 * MB).unwrap() == bytes[..2 * MB]);
    let starts = host.starts();
    // Playback asks only for what follows.
    assert!(
        starts[4..].iter().all(|start| *start >= Some(2 * MB)),
        "{starts:?}"
    );
}

#[test]
fn a_resumed_entry_gets_its_header_and_its_position() {
    let host = Host::new(audio(10 * MB, 0));
    let dir = Dir::new();
    let cache = dir.cache(PLENTY);
    let request = host.request(&cache);
    assert_eq!(
        request.prefetch(300.0, Some(600.0), &never()),
        Prefetched::Done
    );
    let starts = host.starts();
    assert_eq!(starts[0], Some(0));
    assert_eq!(starts[1], Some(5 * MB - 2 * CHUNK));
    assert!(host.sent() <= 5 * MB / 2 + 2 * CHUNK, "{}", host.sent());
}

#[test]
fn prefetching_needs_room_and_ranges() {
    let host = Host::new(audio(10 * MB, 0));
    let dir = Dir::new();
    let full = dir.cache(200 * MB);
    assert_eq!(
        host.request(&full).prefetch(0.0, None, &never()),
        Prefetched::Skipped
    );
    assert_eq!(host.count(), 0, "Nothing is asked for that can't be kept");
    host.set(|s| {
        s.ranges = false;
        s.rate = 10 * MB;
    });
    let cache = dir.cache(PLENTY);
    assert_eq!(
        host.request(&cache).prefetch(0.0, None, &never()),
        Prefetched::Skipped
    );
    settle();
    assert_eq!(host.count(), 1);
    assert!(host.sent() < 3 * MB, "Not the whole file: {}", host.sent());
    assert_eq!(cache.bytes(), 0);
}

#[test]
fn a_cancelled_prefetch_stops_its_download() {
    let host = Host::new(audio(10 * MB, 0));
    host.set(|s| s.rate = MB);
    let dir = Dir::new();
    let cache = dir.cache(PLENTY);
    let request = host.request(&cache);
    let cancelled = Arc::new(AtomicBool::new(false));
    let stop = cancelled.clone();
    let fetching = thread::spawn(move || request.prefetch(0.0, None, &stop));
    until("some audio", || cache.bytes() >= CHUNK as u64);
    cancelled.store(true, SeqCst);
    assert_eq!(fetching.join().unwrap(), Prefetched::Cancelled);
    settle();
    let (sent, kept) = (host.sent(), cache.bytes());
    assert!(sent < MB, "{sent}");
    settle();
    assert_eq!((host.sent(), cache.bytes()), (sent, kept));
}

#[test]
fn a_prefetch_makes_way_for_waiting_playback_and_goes_on_later() {
    let (playing, next) = (Host::new(audio(MB, 0)), Host::new(audio(4 * MB, 1)));
    playing.set(|s| s.stall_from = Some(0));
    next.set(|s| s.rate = MB);
    let dir = Dir::new();
    let cache = dir.cache(PLENTY);
    let request = next.request(&cache);
    let fetching = {
        let request = request.clone();
        thread::spawn(move || request.prefetch(0.0, None, &never()))
    };
    until("some audio", || cache.bytes() >= CHUNK as u64);
    let stream = playing.request(&cache);
    let control = stream.control();
    let opening = thread::spawn(move || stream.open().is_ok());
    assert_eq!(fetching.join().unwrap(), Prefetched::Yielded);
    control.cancel();
    assert!(!opening.join().unwrap());
    next.set(|s| s.rate = 0);
    settle();
    let kept = cache.bytes() as usize;
    let before = next.sent();
    assert_eq!(request.prefetch(0.0, None, &never()), Prefetched::Done);
    assert_eq!(next.sent() - before, 2 * MB - kept);
}

#[test]
fn each_library_fetches_with_its_own_credential() {
    let host = Host::new(audio(MB, 0));
    let (first, second) = (Dir::new(), Dir::new());
    let (mine, other) = (first.cache(PLENTY), second.cache(PLENTY));
    let request = |cache: &StreamCache, bearer: Option<&str>| {
        StreamRequest::new(
            host.url.clone(),
            bearer.map(Into::into),
            None,
            cache.clone(),
        )
    };
    let (mut source, _) = open(request(&mine, Some("Bearer one")));
    source.read_to_end(&mut Vec::new()).unwrap();
    let before = host.count();
    // The other Library is refused what the first one could read.
    host.set(|s| s.refuse = true);
    assert!(request(&other, None).open().is_err());
    let seen = host.seen.lock().unwrap().clone();
    assert!(
        seen[..before]
            .iter()
            .all(|r| r.authorization.as_deref() == Some("Bearer one"))
    );
    assert!(seen[before..].iter().all(|r| r.authorization.is_none()));
    // A closed Library gives nothing back, not even to a stream that is still open.
    mine.close();
    assert!(request(&mine, None).open().is_err());
}

#[test]
fn neither_errors_nor_logs_hold_the_address_or_credential() {
    let host = Host::new(audio(MB, 0));
    host.set(|s| s.refuse = true);
    let dir = Dir::new();
    let request = |url: &str| {
        StreamRequest::new(
            url.into(),
            Some("Bearer hidden".into()),
            None,
            dir.cache(PLENTY),
        )
    };
    let mut texts: Vec<String> = [
        host.url.as_str(),
        "secret-without-a-scheme",
        "http://127.0.0.1:1/secret",
        "http:///secret",
    ]
    .iter()
    .map(|url| request(url).open().err().unwrap().to_string())
    .collect();
    texts.push(format!(
        "{:?} {:?}",
        AudioInput::Stream {
            request: request(&host.url),
            hint: Some("mp3".into()),
        },
        AudioInput::RemoteUrl {
            url: host.url.clone(),
            bearer: Some("Bearer hidden".into()),
            hint: None,
        }
    ));
    for text in texts {
        for private in ["secret", "token", "hidden", "127.0.0.1"] {
            assert!(!text.contains(private), "{text}");
        }
    }
}

/// Silent MPEG-1 Layer III at 44.1 kHz, whose frames alternate between bitrates.
fn variable_mp3(frames: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for frame in 0..frames {
        // The second half has five times the bytes of the first.
        let (index, kbps) = if frame < frames / 2 {
            (5, 64)
        } else {
            (14, 320)
        };
        let start = out.len();
        out.extend_from_slice(&[0xFF, 0xFB, index << 4, 0xC4]);
        out.resize(start + 144 * kbps * 1000 / 44_100, 0);
    }
    out
}

#[test]
fn a_reopened_seek_index_cannot_time_a_same_size_replacement() {
    let host = Host::new(variable_mp3(10_000));
    let dir = Dir::new();
    let decoder = |cache: &StreamCache| {
        let input = AudioInput::Stream {
            request: host.request(cache),
            hint: Some("mp3".into()),
        };
        AudioDecoder::open(input, 44_100, 1.0, &ResolvedAudioSettings::default()).unwrap()
    };
    // Count past the eventual seek, then discard the audio cache but keep the index.
    let cache = dir.cache(PLENTY);
    let mut first = decoder(&cache);
    for at in [100., 150., 180., 210.] {
        first.seek(at).unwrap();
    }
    assert!(!first.position_is_approximate());
    drop(first);
    cache.close();

    let cache = dir.cache(PLENTY);
    let mut reopened = decoder(&cache);
    let before = host.count();
    // Beyond the opening read-ahead, replace each 320 kbps frame with two 160 kbps
    // frames. The old anchor still lands on a header, but its time is now wrong.
    let start = 5000 * 208 + 1250 * 1044;
    let end = start + 500 * 1044;
    host.set(|s| {
        s.etag = "b";
        for frame in Arc::make_mut(&mut s.audio)[start..end]
            .as_chunks_mut::<522>()
            .0
        {
            frame[..4].copy_from_slice(&[0xff, 0xfb, 0xa0, 0xc4]);
        }
    });
    for _ in 0..2 {
        let error = reopened.seek(200.0).unwrap_err();
        assert!(error.to_string().contains("Audio changed"), "{error}");
    }
    // A restored anchor allowed the player to jump over the altered passage.
    let starts = host.starts();
    assert!(starts[before..].iter().flatten().any(|&at| at > end));
    assert!(starts[before..].iter().all(Option::is_some));
    cache.close();
}

#[test]
fn variable_bitrate_audio_on_a_slow_host_plays_to_its_last_frame() {
    const FRAMES: usize = 768;
    // 20 seconds, 480 KB.
    let bytes = variable_mp3(FRAMES);
    let host = Host::new(bytes);
    host.set(|s| s.rate = MB);
    let dir = Dir::new();
    let cache = dir.cache(PLENTY);
    let settings = ResolvedAudioSettings {
        trim_silence: TrimSilence::Off,
        normalize_volume: false,
        enhance_speech: EnhanceSpeech::Off,
        mono_audio: false,
        volume_boost: false,
    };
    let play = |from: f64| {
        let input = AudioInput::Stream {
            request: host.request(&cache),
            hint: Some("mp3".into()),
        };
        let mut decoder = AudioDecoder::open(input, 44_100, 1.0, &settings).unwrap();
        if from > 0.0 {
            decoder.seek(from).unwrap();
        }
        let (mut samples, mut out) = (0, Vec::new());
        while decoder.decode_next_into(&mut out).unwrap() {
            samples += out.len() / 2;
            out.clear();
        }
        samples as f64 / 44_100.0
    };
    let whole = FRAMES as f64 * 1152.0 / 44_100.0;
    let cold = play(0.0);
    assert!((cold - whole).abs() < 0.2, "{cold} of {whole}");
    // All of it is held now, so a second time needs no host.
    host.set(|s| s.refuse = true);
    let before = host.count();
    assert_eq!(play(0.0), cold);
    assert!(play(15.0) > 1.0);
    assert_eq!(host.count(), before);
}

/// Takes 40 seconds, more than one request may, so it only runs when asked for.
#[test]
#[ignore = "takes 40 seconds"]
fn a_host_slower_than_the_request_limit_is_not_given_up_on() {
    let bytes = audio(MB / 2, 0);
    let host = Host::new(bytes.clone());
    host.set(|s| s.rate = MB / 2 / 40);
    let dir = Dir::new();
    let (mut source, _) = open(host.request(&dir.cache(PLENTY)));
    let mut out = Vec::new();
    source.read_to_end(&mut out).unwrap();
    assert!(out == bytes);
    assert_eq!(host.count(), 2);
}
