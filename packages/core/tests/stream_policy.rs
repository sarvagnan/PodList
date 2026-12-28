#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use podlist_core::domain::stream_policy::*;
use std::time::Duration;

const MB: u64 = 1024 * 1024;

fn range(start: u64, end: u64) -> ByteRange {
    ByteRange::new(start, end).unwrap()
}

fn spans(ranges: Vec<ByteRange>) -> Vec<(u64, u64)> {
    ranges.iter().map(|r| (r.start(), r.length())).collect()
}

fn part<'a>(content_range: &'a str, etag: &'a str) -> ResponseFacts<'a> {
    ResponseFacts {
        status: 206,
        content_range: Some(content_range),
        etag: Some(etag),
        ..Default::default()
    }
}

fn whole(length: Option<u64>) -> ResponseFacts<'static> {
    ResponseFacts {
        status: 200,
        content_length: length,
        ..Default::default()
    }
}

#[test]
fn cache_limits_stay_bounded() {
    assert_eq!(disk_cache_limit(64_000 * MB), 200 * MB);
    assert_eq!(disk_cache_limit(1_000 * MB), 50 * MB);
    assert_eq!(disk_cache_limit(0), 0);
    assert!(may_write_cache(300 * MB));
    assert!(!may_write_cache(300 * MB - 1));
}

#[test]
fn eviction_drops_the_farthest_chunk_whatever_the_order() {
    assert_eq!(chunk_to_evict([0, 1].into_iter(), 1, 3), None);
    assert_eq!(chunk_to_evict([7, 0, 8].into_iter(), 9, 3), Some(0));
    assert_eq!(chunk_to_evict([7, 0, 8].into_iter(), 1, 3), Some(8));
    assert_eq!(chunk_to_evict([4, 6].into_iter(), 5, 2), Some(4));
    assert_eq!(chunk_to_evict([6, 4].into_iter(), 5, 2), Some(4));
}

#[test]
fn ranges_stay_inside_the_file_and_never_overflow() {
    assert_eq!(ByteRange::chunk(0, 10, None), Some(range(0, 9)));
    assert_eq!(ByteRange::chunk(2, 10, Some(25)), Some(range(20, 24)));
    assert_eq!(ByteRange::chunk(3, 10, Some(30)), None);
    assert_eq!(ByteRange::chunk(4, 10, Some(30)), None);
    assert_eq!(ByteRange::chunk(u64::MAX, 10, None), None);
    assert_eq!(ByteRange::with_length(0, 0), None);
    assert_eq!(ByteRange::with_length(u64::MAX, 2), None);
    assert_eq!(ByteRange::new(0, u64::MAX), None);
    assert_eq!(ByteRange::new(5, 4), None);
    assert_eq!(range(5, 9).header(), "bytes=5-9");
    assert_eq!(range(5, 9).after(3), Some(range(8, 9)));
    assert_eq!(range(5, 9).after(5), None);
}

#[test]
fn identity_uses_strong_validators_and_the_whole_length() {
    let of = |etag, last_modified, content_range, content_length| {
        SourceIdentity::of(&ResponseFacts {
            status: 206,
            etag,
            last_modified,
            content_range,
            content_length,
        })
        .map(|i| (i.validator, i.total))
    };
    assert_eq!(
        of(Some("\"a\""), Some("Mon"), Some("bytes 5-9/900"), Some(5)),
        Some((Some("\"a\"".into()), Some(900)))
    );
    assert_eq!(
        of(Some("W/\"a\""), Some("Mon"), None, Some(900)),
        Some((Some("Mon".into()), Some(900)))
    );
    // A part's own length is not the file's.
    assert_eq!(of(None, None, Some("bytes 5-9/*"), Some(5)), None);
    assert_eq!(of(None, None, None, None), None);
}

#[test]
fn responses_are_used_only_when_their_bytes_are_known() {
    use ResponseAction::*;
    let asked = Some(range(10, 19));
    let known = SourceIdentity::of(&part("bytes 0-9/100", "\"a\"")).unwrap();
    let act = |facts: ResponseFacts| response_action(asked, Some(&known), &facts);

    assert_eq!(
        act(part("bytes 10-19/100", "\"a\"")),
        UsePart(range(10, 19))
    );
    assert_eq!(
        act(part("bytes 10-12/100", "\"a\"")),
        UsePart(range(10, 12))
    );
    assert_eq!(
        act(part("bytes 10-99/100", "\"a\"")),
        UsePart(range(10, 19))
    );
    assert_eq!(act(part("bytes 0-9/100", "\"a\"")), RequestWhole);
    assert_eq!(act(part("bytes 10-19/100", "\"b\"")), RequestWhole);
    assert_eq!(act(part("bytes 10-19/101", "\"a\"")), Changed);
    for unusable in [
        "bytes 10-19/*",
        "bytes 10-19/15",
        "bytes 19-10/100",
        "bytes */*",
        "items 10-19/100",
        "",
        "bytes 10-99999999999999999999/100",
    ] {
        assert_eq!(act(part(unusable, "\"a\"")), RequestWhole, "{unusable}");
    }

    // An ignored range holds the file from its start, never the chunk asked for.
    assert_eq!(act(whole(Some(100))), UseWhole);
    assert_eq!(act(whole(None)), UseWhole);
    assert_eq!(act(whole(Some(99))), Changed);
    let status = |status, content_range| {
        act(ResponseFacts {
            status,
            content_range,
            ..Default::default()
        })
    };
    assert_eq!(status(416, Some("bytes */15")), Changed);
    assert_eq!(status(416, None), RequestWhole);
    for refused in [204, 304, 403, 404, 503] {
        assert_eq!(
            status(refused, None),
            Failed(StreamFailure::Status(refused))
        );
    }
}

#[test]
fn files_too_large_for_memory_are_not_requested_whole() {
    let big = MAX_WHOLE_BYTES + 1;
    let known = SourceIdentity {
        validator: Some("\"a\"".into()),
        total: Some(big),
    };
    let asked = Some(range(0, 9));
    let other = format!("bytes 0-9/{big}");
    for (known, facts) in [
        (Some(&known), part(&other, "\"b\"")),
        (Some(&known), whole(None)),
        (None, whole(Some(big))),
    ] {
        assert_eq!(
            response_action(asked, known, &facts),
            ResponseAction::TooLarge
        );
    }
    assert_eq!(
        response_action(None, None, &whole(Some(MAX_WHOLE_BYTES))),
        ResponseAction::UseWhole
    );
}

#[test]
fn retries_are_few_slow_down_and_respect_the_host() {
    let now = Duration::ZERO;
    let mut recovery = Recovery::default();
    let mut retry = |failure| recovery.retry(failure, now, None);
    assert_eq!(
        retry(StreamFailure::Connection),
        Some(Duration::from_millis(250))
    );
    assert_eq!(
        retry(StreamFailure::Truncated),
        Some(Duration::from_secs(1))
    );
    assert_eq!(retry(StreamFailure::Status(503)), None);

    let first = |failure, elapsed, after| Recovery::default().retry(failure, elapsed, after);
    for permanent in [400, 401, 403, 404, 410, 501] {
        assert_eq!(first(StreamFailure::Status(permanent), now, None), None);
    }
    let busy = StreamFailure::Status(429);
    let seconds = |n| Some(Duration::from_secs(n));
    assert_eq!(first(busy, now, seconds(5)), seconds(5));
    assert_eq!(first(busy, now, seconds(3600)), None);
    assert_eq!(first(busy, now, seconds(u64::MAX)), None);
    assert_eq!(first(StreamFailure::Connection, READ_BUDGET, None), None);

    let mut recovery = Recovery::default();
    assert_eq!(
        (0..100).filter(|_| recovery.may_request()).count(),
        MAX_REQUESTS as usize
    );
}

#[test]
fn prefetch_waits_for_the_end_and_for_loaded_audio() {
    use PrefetchDecision::*;
    let facts = PrefetchFacts {
        position: 3500.0,
        duration: Some(3600.0),
        buffered_to: 3600.0,
        speed: 1.0,
        skip_outro: 0.0,
        playing: true,
        buffering: false,
        metered: false,
        sleep: None,
    };
    let sleeping = |sleep| PrefetchFacts {
        sleep: Some(sleep),
        ..facts
    };
    let at = |position, buffered_to| PrefetchFacts {
        position,
        buffered_to,
        ..facts
    };
    for (case, expected) in [
        (facts, Fetch),
        (at(3500.0, 3530.0), Fetch),
        (at(3500.0, 3510.0), Wait),
        (at(3000.0, 3600.0), Wait),
        (
            PrefetchFacts {
                speed: 2.0,
                ..at(3300.0, 3400.0)
            },
            Fetch,
        ),
        (
            PrefetchFacts {
                skip_outro: 200.0,
                ..at(3300.0, 3400.0)
            },
            Fetch,
        ),
        (
            PrefetchFacts {
                duration: None,
                ..facts
            },
            Wait,
        ),
        (
            PrefetchFacts {
                duration: Some(f64::NAN),
                ..facts
            },
            Wait,
        ),
        (
            PrefetchFacts {
                speed: 0.0,
                ..facts
            },
            Wait,
        ),
        (
            PrefetchFacts {
                playing: false,
                ..facts
            },
            Wait,
        ),
        (
            PrefetchFacts {
                buffering: true,
                ..facts
            },
            Cancel,
        ),
        (
            PrefetchFacts {
                metered: true,
                ..facts
            },
            Cancel,
        ),
        (sleeping(SleepStop::BeforeNextEpisode), Cancel),
        (sleeping(SleepStop::After(60.0)), Cancel),
        (sleeping(SleepStop::After(300.0)), Fetch),
    ] {
        assert_eq!(prefetch_decision(&case), expected, "{case:?}");
    }
}

#[test]
fn prefetch_reads_the_start_or_the_header_and_position() {
    assert_eq!(spans(prefetch_ranges(0.0, Some(60.0), None)), [(0, 2 * MB)]);
    assert_eq!(spans(prefetch_ranges(0.0, Some(60.0), Some(MB))), [(0, MB)]);
    assert_eq!(
        spans(prefetch_ranges(30.0, Some(60.0), Some(6 * MB))),
        [(0, MB / 2), (3 * MB - MB / 8, 2 * MB)]
    );
    // Without a length there is nowhere to aim.
    assert_eq!(prefetch_ranges(30.0, Some(60.0), None).len(), 1);
    assert_eq!(prefetch_ranges(90.0, Some(60.0), Some(6 * MB)).len(), 1);
    assert!(prefetch_ranges(0.0, None, Some(0)).is_empty());
    for total in [1, MB / 2, MB, 6 * MB, u64::MAX] {
        for start in [0.0, 1.0, 30.0, 59.9, f64::NAN] {
            for span in prefetch_ranges(start, Some(60.0), Some(total)) {
                assert!(span.end() < total, "{start} of {total}: {span:?}");
            }
        }
    }
}

#[test]
fn only_http_audio_is_prefetched() {
    assert!(can_prefetch("https://host.example/a.mp3"));
    assert!(can_prefetch("HTTP://host.example/a.mp3"));
    for local in ["file:///a.mp3", "/a.mp3", "content://media/1", ""] {
        assert!(!can_prefetch(local), "{local}");
    }
}

#[cfg(feature = "playback")]
#[path = "support/stream.rs"]
mod stream;

/// The desktop stream against scripted hosts on this machine only.
#[cfg(feature = "playback")]
mod loopback {
    use super::stream::{audio, read_at};
    use super::*;
    use podlist_core::playback::stream::{HttpRangeSource, StreamCache, StreamRequest};
    use std::io::{BufRead, BufReader, ErrorKind, Read, Seek, SeekFrom, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};
    use std::thread;

    const CHUNK: usize = 64 * 1024;

    #[derive(Clone, Default)]
    struct Request {
        range: Option<(usize, usize)>,
        authorization: Option<String>,
    }

    /// A status line with headers, and the body to send.
    type Reply = (String, Vec<u8>);
    type Script = Box<dyn Fn(usize, &Request) -> Reply + Send>;

    struct Host {
        url: String,
        script: Arc<Mutex<Script>>,
        requests: Arc<Mutex<Vec<Request>>>,
    }

    impl Host {
        /// `script` gets the number of earlier requests.
        fn new(script: impl Fn(usize, &Request) -> Reply + Send + 'static) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/episode.mp3", listener.local_addr().unwrap());
            let script: Arc<Mutex<Script>> = Arc::new(Mutex::new(Box::new(script)));
            let requests = Arc::new(Mutex::new(Vec::new()));
            let (answers, seen) = (script.clone(), requests.clone());
            thread::spawn(move || {
                for stream in listener.incoming() {
                    let mut stream = stream.unwrap();
                    let mut request = Request::default();
                    let mut complete = false;
                    for line in BufReader::new(&stream).lines().map_while(Result::ok) {
                        if line.is_empty() {
                            complete = true;
                            break;
                        }
                        let Some((name, value)) = line.split_once(": ") else {
                            continue;
                        };
                        match name.to_ascii_lowercase().as_str() {
                            "range" => {
                                let (from, to) = value["bytes=".len()..].split_once('-').unwrap();
                                request.range = Some((from.parse().unwrap(), to.parse().unwrap()));
                            }
                            "authorization" => request.authorization = Some(value.into()),
                            "accept-encoding" => assert_eq!(value, "identity"),
                            _ => {}
                        }
                    }
                    // Going elsewhere can drop a connection before it asked for anything.
                    if !complete {
                        continue;
                    }
                    let mut seen = seen.lock().unwrap();
                    let (head, body) = answers.lock().unwrap()(seen.len(), &request);
                    seen.push(request);
                    drop(seen);
                    // The client may stop reading early.
                    let _ = write!(stream, "HTTP/1.1 {head}\r\nConnection: close\r\n\r\n");
                    let _ = stream.write_all(&body);
                }
            });
            Self {
                url,
                script,
                requests,
            }
        }

        fn answer(&self, script: impl Fn(usize, &Request) -> Reply + Send + 'static) {
            *self.script.lock().unwrap() = Box::new(script);
        }

        fn open(&self) -> HttpRangeSource {
            HttpRangeSource::open(self.url.clone(), None).unwrap()
        }

        fn count(&self) -> usize {
            self.requests.lock().unwrap().len()
        }

        fn starts(&self) -> Vec<Option<usize>> {
            let requests = self.requests.lock().unwrap();
            requests.iter().map(|r| r.range.map(|r| r.0)).collect()
        }
    }

    fn ranged(audio: &[u8], etag: &str, request: &Request) -> Reply {
        let Some((from, to)) = request.range else {
            return full(audio);
        };
        let to = to.min(audio.len() - 1);
        let head = format!(
            "206 Partial Content\r\nContent-Range: bytes {from}-{to}/{}\r\nContent-Length: {}\r\nETag: \"{etag}\"",
            audio.len(),
            to - from + 1
        );
        (head, audio[from..=to].to_vec())
    }

    fn full(audio: &[u8]) -> Reply {
        (
            format!("200 OK\r\nContent-Length: {}", audio.len()),
            audio.to_vec(),
        )
    }

    fn status(line: &str) -> Reply {
        (format!("{line}\r\nContent-Length: 0"), Vec::new())
    }

    fn serve(audio: &[u8], etag: &'static str) -> impl Fn(usize, &Request) -> Reply + 'static {
        let audio = audio.to_vec();
        move |_, request| ranged(&audio, etag, request)
    }

    #[test]
    fn a_ranged_file_is_read_whole_and_once() {
        let audio = audio(CHUNK * 3 + 17, 0);
        let host = Host::new(serve(&audio, "a"));
        let mut out = Vec::new();
        host.open().read_to_end(&mut out).unwrap();
        assert!(out == audio);
        assert_eq!(host.starts(), [0, 1, 2, 3].map(|chunk| Some(chunk * CHUNK)));
    }

    #[test]
    fn seeking_back_reuses_audio_and_works_when_the_host_is_gone() {
        let audio = audio(CHUNK * 4, 0);
        let host = Host::new(serve(&audio, "a"));
        let mut source = host.open();
        read_at(&mut source, 0, CHUNK * 2).unwrap();
        host.answer(|_, _| status("404 Not Found"));
        let before = host.count();
        assert!(read_at(&mut source, 100, CHUNK).unwrap() == audio[100..100 + CHUNK]);
        assert_eq!(host.count(), before);
        // A failed seek forward leaves what was already streamed.
        read_at(&mut source, CHUNK * 3, 10).unwrap_err();
        assert!(read_at(&mut source, 5, 10).unwrap() == audio[5..15]);
        host.answer(serve(&audio, "a"));
        assert!(read_at(&mut source, CHUNK * 3, 10).unwrap() == audio[CHUNK * 3..CHUNK * 3 + 10]);
        assert!(source.seek(SeekFrom::Current(i64::MIN)).is_err());
    }

    #[test]
    fn the_window_is_bounded_and_dropped_audio_is_fetched_again() {
        let audio = audio(CHUNK * 66, 0);
        let host = Host::new(serve(&audio, "a"));
        let mut source = host.open();
        read_at(&mut source, 0, audio.len()).unwrap();
        assert_eq!(host.count(), 66);
        read_at(&mut source, CHUNK * 2, CHUNK).unwrap();
        assert_eq!(host.count(), 66, "Still in the window");
        assert!(read_at(&mut source, 0, CHUNK).unwrap() == audio[..CHUNK]);
        assert_eq!(host.count(), 67, "Dropped from the window");
    }

    #[test]
    fn hosts_that_ignore_or_refuse_ranges_are_read_whole() {
        let audio = audio(CHUNK * 2 + 9, 0);
        let refusals: [(&str, usize); 3] = [
            ("200", 1),
            ("416 Range Not Satisfiable", 2),
            ("206 Partial Content\r\nContent-Range: bytes 0-65535/*", 2),
        ];
        for (refusal, requests) in refusals {
            let body = audio.clone();
            let host = Host::new(move |_, request| match request.range {
                Some(_) if refusal != "200" => status(refusal),
                _ => full(&body),
            });
            let mut source = host.open();
            assert!(read_at(&mut source, CHUNK * 2, 9).unwrap() == audio[CHUNK * 2..]);
            assert!(read_at(&mut source, 3, 9).unwrap() == audio[3..12]);
            assert_eq!(host.count(), requests, "{refusal}");
        }
    }

    #[test]
    fn a_range_ignored_midway_is_not_taken_for_the_chunk() {
        let audio = audio(CHUNK * 3, 0);
        let host = Host::new(serve(&audio, "a"));
        let mut source = host.open();
        let body = audio.clone();
        host.answer(move |_, _| full(&body));
        assert!(read_at(&mut source, CHUNK + 5, 20).unwrap() == audio[CHUNK + 5..CHUNK + 25]);
        assert!(read_at(&mut source, 0, audio.len()).unwrap() == audio);
        assert_eq!(host.count(), 2);
    }

    #[test]
    fn a_changed_file_fails_once_then_plays_the_new_version() {
        let (old, new) = (audio(CHUNK * 3, 0), audio(CHUNK * 3 + 500, 9));
        let host = Host::new(serve(&old, "a"));
        let mut source = host.open();
        host.answer(serve(&new, "b"));
        let error = read_at(&mut source, CHUNK, 10).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidData);
        // Nothing of the old version is left, even where it had been held.
        assert!(read_at(&mut source, 0, new.len()).unwrap() == new);
        assert_eq!(source.seek(SeekFrom::End(0)).unwrap(), new.len() as u64);
    }

    #[test]
    fn a_new_version_that_is_shorter_is_not_the_end() {
        let host = Host::new(serve(&audio(CHUNK * 4, 0), "a"));
        let mut source = host.open();
        let new = audio(CHUNK, 9);
        let mut buf = [0; 8];
        source.seek(SeekFrom::Start(CHUNK as u64 * 3)).unwrap();
        // The host has nothing here to give, so it can only answer in full.
        let body = new.clone();
        host.answer(move |_, _| full(&body));
        for _ in 0..3 {
            assert!(source.read(&mut buf).is_err());
        }
        assert!(read_at(&mut source, 0, CHUNK).unwrap() == new);
    }

    #[test]
    fn a_new_validator_for_the_same_length_is_read_from_one_response() {
        let (old, new) = (audio(CHUNK * 3, 0), audio(CHUNK * 3, 9));
        let host = Host::new(serve(&old, "a"));
        let mut source = host.open();
        host.answer(serve(&new, "b"));
        assert!(read_at(&mut source, CHUNK, 10).unwrap() == new[CHUNK..CHUNK + 10]);
        assert!(read_at(&mut source, 0, new.len()).unwrap() == new);
        assert_eq!(host.starts(), [Some(0), Some(CHUNK), None]);
    }

    #[test]
    fn a_file_that_keeps_changing_ends_up_in_one_response() {
        let host = Host::new(|seen, request| ranged(&audio(CHUNK * 3 + seen, seen), "a", request));
        let mut source = host.open();
        read_at(&mut source, CHUNK, 1).unwrap_err();
        read_at(&mut source, CHUNK, 1).unwrap();
        read_at(&mut source, 0, 1).unwrap_err();
        let version = host.count();
        let expected = audio(CHUNK * 3 + version, version);
        assert!(read_at(&mut source, 0, expected.len()).unwrap() == expected);
        assert_eq!(host.count(), version + 1);
    }

    /// Reads on from `at` with a new opening each time, as a player does after a change.
    /// Everything that one opening gave, with the failures before the last.
    fn reopened(request: &StreamRequest, at: usize) -> (Vec<u8>, Vec<u8>, Vec<String>) {
        let mut failures = Vec::new();
        loop {
            let mut source = request.clone().open().unwrap();
            let read = read_at(&mut source, 0, 100).and_then(|start| {
                source.seek(SeekFrom::Start(at as u64))?;
                let mut rest = Vec::new();
                source.read_to_end(&mut rest)?;
                Ok((start, rest))
            });
            match read {
                Ok((start, rest)) => return (start, rest, failures),
                Err(error) => {
                    assert_eq!(error.kind(), ErrorKind::InvalidData);
                    failures.push(error.to_string());
                    assert!(failures.len() < 5, "{failures:?}");
                }
            }
        }
    }

    /// Past the 512 KiB of one request.
    const FAR: usize = CHUNK * 20;

    #[test]
    fn reopening_a_host_that_always_changes_ends_up_in_one_response() {
        // Another length each time, or only another validator.
        for grows in [1, 0] {
            let version = move |seen: usize| audio(CHUNK * 30 + seen * grows, seen * 7);
            let host =
                Host::new(move |seen, request| ranged(&version(seen), &seen.to_string(), request));
            let dir = std::env::temp_dir().join(format!("podlist-policy-{}", uuid::Uuid::new_v4()));
            let cache = StreamCache::with_free_space(&dir, |_| Some(10 << 30));
            let request = StreamRequest::new(host.url.clone(), None, None, cache.clone());
            let (start, rest, failures) = reopened(&request, FAR);
            assert_eq!(failures.len(), 2, "{failures:?}");
            // The start and the rest are of the same version, to its end.
            let one = (0..host.count())
                .map(version)
                .any(|audio| start == audio[..100] && rest == audio[FAR..]);
            assert!(one, "{grows}: two versions were joined");
            assert_eq!(host.starts().last(), Some(&None));
            assert!(host.count() <= 10, "{}", host.count());
            // Another request for the same audio starts afresh.
            let before = host.count();
            let again = StreamRequest::new(host.url.clone(), None, None, cache.clone());
            drop(again.open().unwrap());
            assert!(host.starts()[before].is_some());
            cache.close();
        }
    }

    #[test]
    fn a_new_validator_goes_on_only_with_the_audio_that_was_played() {
        // After 65 chunks the intro has fallen out of the rolling window.
        for (played, changes) in [(1, false), (1, true), (65, false), (65, true)] {
            let at = played * CHUNK;
            let old = audio(at + 2 * CHUNK, 0);
            let mut new = old.clone();
            if changes {
                new[0] ^= 1;
                new[at] ^= 1;
            }
            let host = Host::new(serve(&old, "a"));
            let mut source = host.open();
            assert!(read_at(&mut source, 0, at).unwrap() == old[..at]);
            host.answer(serve(&new, "b"));
            let next = read_at(&mut source, at, CHUNK);
            // Only an intact window can prove that a renewed validator is harmless.
            if changes || played > 64 {
                assert_eq!(next.unwrap_err().kind(), ErrorKind::InvalidData);
            } else {
                assert!(next.unwrap() == old[at..at + CHUNK]);
            }
            assert!(read_at(&mut source, 0, new.len()).unwrap() == new);
        }
    }

    #[test]
    fn seeking_back_waits_for_the_replacement_to_match_later_audio() {
        let mut audio = audio(3 * CHUNK + 1, 0);
        let host = Host::new(serve(&audio, "a"));
        let mut source = host.open();
        assert!(read_at(&mut source, 3 * CHUNK, 1).unwrap() == audio[3 * CHUNK..]);
        audio[CHUNK] ^= 1;
        audio[3 * CHUNK] ^= 1;
        host.answer(serve(&audio, "b"));
        let error = read_at(&mut source, CHUNK, 1).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidData);
    }

    #[test]
    fn a_changing_file_too_large_for_memory_is_never_asked_for_whole() {
        let host = Host::new(|seen, request| {
            let (from, to) = request.range.unwrap();
            let total = 130 * 1024 * 1024 + seen;
            let head = format!(
                "206 Partial Content\r\nContent-Range: bytes {from}-{to}/{total}\r\nContent-Length: {}",
                to - from + 1
            );
            (head, vec![0; to - from + 1])
        });
        let dir = std::env::temp_dir().join(format!("podlist-policy-{}", uuid::Uuid::new_v4()));
        let cache = StreamCache::with_free_space(&dir, |_| Some(10 << 30));
        let request = StreamRequest::new(host.url.clone(), None, None, cache.clone());
        for (opening, says) in ["Press Play", "too large", "too large"].iter().enumerate() {
            let mut source = request.clone().open().unwrap();
            let error = read_at(&mut source, FAR, 1).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::InvalidData);
            assert!(error.to_string().contains(says), "{opening}: {error}");
        }
        cache.close();
    }

    #[test]
    fn short_and_cut_parts_are_continued_where_they_stopped() {
        let audio = audio(CHUNK * 2, 0);
        let body = audio.clone();
        let host = Host::new(move |seen, request| {
            let (from, to) = request.range.unwrap();
            match seen {
                // Fewer bytes than asked for, and honest about it.
                0 => ranged(
                    &body,
                    "a",
                    &Request {
                        range: Some((from, from + 999)),
                        ..Default::default()
                    },
                ),
                // Promises everything, then drops the connection.
                1 => {
                    let (head, mut bytes) = ranged(&body, "a", request);
                    assert_eq!(bytes.len(), to - from + 1);
                    bytes.truncate(2000);
                    (head, bytes)
                }
                _ => ranged(&body, "a", request),
            }
        });
        let mut source = host.open();
        assert!(read_at(&mut source, 0, audio.len()).unwrap() == audio);
        assert_eq!(
            host.starts(),
            [Some(0), Some(1000), Some(3000), Some(CHUNK)]
        );
    }

    #[test]
    fn endless_tiny_parts_stop_at_the_request_limit() {
        let audio = audio(CHUNK * 2, 0);
        let host = Host::new(move |_, request| {
            let from = request.range.unwrap().0;
            let range = Some((from, from));
            ranged(
                &audio,
                "a",
                &Request {
                    range,
                    ..Default::default()
                },
            )
        });
        assert!(HttpRangeSource::open(host.url.clone(), None).is_err());
        assert_eq!(host.count(), MAX_REQUESTS as usize);
    }

    #[test]
    fn failures_are_retried_a_little_and_never_look_like_the_end() {
        let audio = audio(CHUNK * 3, 0);
        let host = Host::new(serve(&audio, "a"));
        let mut source = host.open();
        let failing: [(&'static str, usize); 3] = [
            ("503 Service Unavailable", MAX_FAILURES as usize),
            ("503 Service Unavailable\r\nRetry-After: 3600", 1),
            ("403 Forbidden", 1),
        ];
        for (line, requests) in failing {
            host.answer(move |_, _| status(line));
            let before = host.count();
            source.seek(SeekFrom::Start(CHUNK as u64)).unwrap();
            let error = source.read(&mut [0; 8]).unwrap_err();
            assert_ne!(error.kind(), ErrorKind::UnexpectedEof);
            assert_eq!(host.count() - before, requests, "{line}");
        }
        // A cut body is a failure too, however often it happens.
        let body = audio.clone();
        host.answer(move |_, request| (ranged(&body, "a", request).0, Vec::new()));
        let before = host.count();
        let error = source.read(&mut [0; 8]).unwrap_err();
        assert_ne!(error.kind(), ErrorKind::UnexpectedEof);
        assert_eq!(host.count() - before, MAX_FAILURES as usize);
        // One temporary failure is not noticed.
        let failed_at = host.count();
        let body = audio.clone();
        host.answer(move |seen, request| {
            if seen == failed_at {
                status("502 Bad Gateway")
            } else {
                ranged(&body, "a", request)
            }
        });
        assert!(read_at(&mut source, CHUNK, 10).unwrap() == audio[CHUNK..CHUNK + 10]);
    }

    #[test]
    fn the_credential_never_follows_a_redirect() {
        let audio = audio(CHUNK * 2, 0);
        let publisher = Host::new(serve(&audio, "a"));
        let target = publisher.url.clone();
        let server = Host::new(move |_, _| status(&format!("302 Found\r\nLocation: {target}")));
        let mut source =
            HttpRangeSource::open(server.url.clone(), Some("Bearer synthetic".into())).unwrap();
        assert!(read_at(&mut source, 0, audio.len()).unwrap() == audio);
        let sent = |host: &Host| {
            let requests = host.requests.lock().unwrap();
            requests
                .iter()
                .map(|r| r.authorization.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(sent(&server), vec![Some("Bearer synthetic".into()); 2]);
        assert_eq!(sent(&publisher), vec![None; 2]);
    }
}
