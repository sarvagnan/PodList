//! One audio host: which bytes to ask for, and what its answers mean.
//!
//! `domain::stream_policy` decides. Error text never holds an address or a
//! credential, because it reaches the player and automation.

use super::{CHUNK_SIZE, connector};
use crate::domain::stream_policy::{
    ByteRange, MAX_WHOLE_BYTES, READ_BUDGET, Recovery, ResponseAction, ResponseFacts,
    SourceIdentity, StreamFailure, response_action,
};
use std::io::{self, Read};
use std::time::{Duration, Instant};
use ureq::config::RedirectAuthHeaders;
use ureq::http::Response;
use ureq::{Agent, Body};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Read from a socket at once, and so how soon a stop is noticed.
pub(super) const PIECE: usize = 16 * 1024;

/// Clones share their connections.
#[derive(Clone)]
pub(super) struct AudioHost {
    url: String,
    bearer: Option<String>,
    agent: Agent,
}

/// What may be fetched when a host's ranges can't be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    /// Nothing. Audio fetched ahead of need isn't worth a whole file.
    Ranges,
    /// The reader needs ranges from the same version as its seek index.
    Indexed,
    RangesOrWhole,
    Whole,
}

pub(super) enum FetchError {
    /// The host has a different file now.
    Changed,
    NeedsWhole,
    /// [`Sink::wanted`] said so.
    Stopped,
    Failed {
        error: io::Error,
        /// How long the host wants to be left alone. None when asking again won't help.
        again: Option<Duration>,
    },
}

/// Takes chunks as they arrive, so a slow host's audio plays before the request ends.
pub(super) trait Sink {
    fn wanted(&self) -> bool;
    fn chunk(&mut self, index: u64, bytes: Vec<u8>, identity: &SourceIdentity);

    /// [`PIECE`] number `index` of a file that its host only sends from the start. All
    /// but the last are full. A response that was cut starts again at the first piece.
    /// False when an earlier response had other bytes here.
    fn piece(&mut self, _index: usize, _bytes: Vec<u8>, _total: Option<u64>) -> bool {
        false
    }

    /// Such a file has ended. False when an earlier response went on. `unsure` when the
    /// host just stopped, without having said how much or that this was all.
    fn whole(&mut self, _length: u64, _unsure: bool) -> bool {
        false
    }
}

pub(super) struct Request<'a> {
    /// Whole chunks, or up to the end of the file.
    pub range: ByteRange,
    pub mode: Mode,
    /// The file that bytes already held came from.
    pub known: Option<&'a SourceIdentity>,
    /// Try once and give up after this long, instead of the usual recovery.
    pub once: Option<Duration>,
}

fn failed(message: impl Into<String>, again: Option<Duration>) -> FetchError {
    FetchError::Failed {
        error: io::Error::other(message.into()),
        again,
    }
}

fn too_large() -> FetchError {
    failed(
        "Audio is too large to stream from a host without byte ranges. Download it instead",
        None,
    )
}

/// Some of ureq's own messages repeat the address.
fn describe(error: &ureq::Error) -> String {
    match error {
        ureq::Error::Timeout(_) => "Audio host did not answer in time".into(),
        ureq::Error::HostNotFound => "Audio host was not found".into(),
        ureq::Error::Io(error) => format!("Could not reach the audio host: {}", error.kind()),
        ureq::Error::Tls(_) | ureq::Error::Rustls(_) => {
            "Could not connect securely to the audio host".into()
        }
        _ => "Could not reach the audio host".into(),
    }
}

fn header<'a>(resp: &'a Response<Body>, name: &str) -> Option<&'a str> {
    resp.headers().get(name).and_then(|v| v.to_str().ok())
}

fn facts(resp: &Response<Body>) -> ResponseFacts<'_> {
    ResponseFacts {
        status: resp.status().as_u16(),
        content_range: header(resp, "content-range"),
        content_length: header(resp, "content-length").and_then(|v| v.trim().parse().ok()),
        etag: header(resp, "etag"),
        last_modified: header(resp, "last-modified"),
    }
}

enum Ended {
    /// `limit` bytes arrived, or the body ended before them.
    Read(u64),
    Broken,
    Stopped,
}

/// Hand up to `limit` bytes to `take`, a piece at a time, for as long as `until`.
fn read_pieces(
    resp: Response<Body>,
    limit: u64,
    until: Instant,
    sink: &mut dyn Sink,
    mut take: impl FnMut(&[u8], &mut dyn Sink),
) -> Ended {
    let mut reader = resp.into_body().into_reader();
    let mut piece = vec![0; PIECE];
    let mut read = 0;
    while read < limit {
        if !sink.wanted() {
            return Ended::Stopped;
        }
        if Instant::now() >= until {
            return Ended::Broken;
        }
        let room = (limit - read).min(PIECE as u64) as usize;
        match reader.read(&mut piece[..room]) {
            Ok(0) => break,
            Ok(n) => {
                read += n as u64;
                take(&piece[..n], sink);
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return Ended::Broken,
        }
    }
    Ended::Read(read)
}

/// Hand a whole file to `sink` as it arrives. It may take any time in total, but every
/// piece has to follow the last within [`READ_BUDGET`]. `heard` is when that was. True
/// at the end of the file, and false when the host stopped before it.
fn read_whole(
    resp: Response<Body>,
    total: Option<u64>,
    heard: &mut Instant,
    sink: &mut dyn Sink,
) -> Result<bool, FetchError> {
    let chunked = header(&resp, "transfer-encoding")
        .is_some_and(|coding| coding.to_ascii_lowercase().contains("chunked"));
    let mut reader = resp.into_body().into_reader();
    let mut index = 0;
    let mut piece = Vec::with_capacity(PIECE);
    loop {
        if !sink.wanted() {
            return Err(FetchError::Stopped);
        }
        if heard.elapsed() >= READ_BUDGET {
            return Ok(false);
        }
        let held = piece.len();
        piece.resize(PIECE, 0);
        let read = match reader.read(&mut piece[held..]) {
            Ok(read) => read,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {
                piece.truncate(held);
                continue;
            }
            Err(_) => return Ok(false),
        };
        piece.truncate(held + read);
        let received = (index * PIECE + piece.len()) as u64;
        let ended = read == 0;
        if total.is_some_and(|total| received > total || (ended && received < total)) {
            return Err(FetchError::Changed);
        }
        if received > MAX_WHOLE_BYTES {
            return Err(too_large());
        }
        if piece.len() == PIECE || (ended && !piece.is_empty()) {
            let full = std::mem::replace(&mut piece, Vec::with_capacity(PIECE));
            if !sink.piece(index, full, total) {
                return Err(FetchError::Changed);
            }
            index += 1;
            *heard = Instant::now();
        }
        if ended {
            return if sink.whole(received, total.is_none() && !chunked) {
                Ok(true)
            } else {
                Err(FetchError::Changed)
            };
        }
    }
}

impl AudioHost {
    pub fn new(url: String, bearer: Option<String>) -> Self {
        let config = Agent::config_builder()
            .tls_config(crate::http::tls_config())
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .http_status_as_error(false)
            // The credential is for the host in `url` alone, never where it redirects.
            .redirect_auth_headers(RedirectAuthHeaders::Never)
            .build();
        let agent = if cfg!(windows) {
            connector::agent(config)
        } else {
            config.into()
        };
        Self { url, bearer, agent }
    }

    /// End its requests on every thread, and refuse new ones. One that is still looking
    /// up the host or connecting ends once that does, within its own limits.
    pub fn stop(self) {
        self.agent.shutdown();
    }

    /// Whether it gives this audio at all.
    pub fn answers(&self) -> bool {
        self.send(ByteRange::new(0, 0), Mode::Ranges, READ_BUDGET)
            .is_ok_and(|answer| answer.status().is_success())
    }

    fn send(
        &self,
        range: Option<ByteRange>,
        mode: Mode,
        timeout: Duration,
    ) -> Result<Response<Body>, ureq::Error> {
        let mut req = self
            .agent
            .get(&self.url)
            .header("User-Agent", "PodList Desktop")
            // Ranges count the bytes on the wire, so they must be the file's own.
            .header("Accept-Encoding", "identity");
        if let Some(range) = range {
            req = req.header("Range", range.header());
        }
        if let Some(auth) = &self.bearer {
            req = req.header("Authorization", auth);
        }
        let config = req.config();
        let config = if mode == Mode::Ranges {
            config.timeout_global(Some(timeout))
        } else {
            // The answer may be a whole file. How long that takes in total says nothing
            // about its host, so only the silence in it is limited.
            config
                .timeout_resolve(Some(timeout))
                .timeout_connect(Some(timeout.min(CONNECT_TIMEOUT)))
                .timeout_send_request(Some(timeout))
                .timeout_recv_response(Some(timeout))
                .timeout_per_read(Some(READ_BUDGET))
        };
        config.build().call()
    }

    /// Give `sink` every chunk of `request.range`, or the whole file from its start when
    /// the host's ranges can't be used. Retry limits start again with each chunk, so a
    /// host that is slow but steady is never given up on. A whole file has only its time
    /// limit start again, because every retry fetches all of it.
    pub fn fetch(&self, request: Request, sink: &mut dyn Sink) -> Result<(), FetchError> {
        let wanted = request.range;
        let budget = request.once.unwrap_or(READ_BUDGET);
        let mut started = Instant::now();
        let mut recovery = Recovery::default();
        let mut identity = request.known.cloned();
        let mut range = (request.mode != Mode::Whole).then_some(wanted);
        // The start of the chunk being filled, and what it has so far.
        let mut offset = wanted.start();
        let mut held: Vec<u8> = Vec::new();
        loop {
            if !sink.wanted() {
                return Err(FetchError::Stopped);
            }
            if !recovery.may_request() {
                return Err(failed("Audio host sent too little per request", None));
            }
            let timeout = budget.saturating_sub(started.elapsed());
            let until = Instant::now() + timeout;
            let (failure, message, retry_after) = match self.send(range, request.mode, timeout) {
                Err(e) => (StreamFailure::Connection, describe(&e), None),
                Ok(resp) => {
                    let facts = facts(&resp);
                    match response_action(range, identity.as_ref(), &facts) {
                        ResponseAction::UsePart(part) => {
                            let file = match identity.take().or_else(|| SourceIdentity::of(&facts))
                            {
                                Some(file) => &*identity.insert(file),
                                None => return Err(FetchError::NeedsWhole),
                            };
                            let body =
                                read_pieces(resp, part.length(), until, sink, |piece, sink| {
                                    held.extend_from_slice(piece);
                                    while held.len() as u64 >= CHUNK_SIZE {
                                        let rest = held.split_off(CHUNK_SIZE as usize);
                                        let full = std::mem::replace(&mut held, rest);
                                        sink.chunk(offset / CHUNK_SIZE, full, file);
                                        offset += CHUNK_SIZE;
                                        started = Instant::now();
                                        recovery = Recovery::default();
                                    }
                                });
                            let at = offset + held.len() as u64;
                            range = ByteRange::new(at, wanted.end());
                            if range.is_none() || file.total.is_some_and(|total| at >= total) {
                                if !held.is_empty() {
                                    sink.chunk(offset / CHUNK_SIZE, held, file);
                                }
                                return Ok(());
                            }
                            // Bytes that did arrive are kept. Only the rest is asked for again.
                            match body {
                                Ended::Stopped => return Err(FetchError::Stopped),
                                Ended::Read(read) if read == part.length() => continue,
                                Ended::Read(_) | Ended::Broken => {}
                            }
                            (
                                StreamFailure::Truncated,
                                "Audio host stopped sending early".into(),
                                None,
                            )
                        }
                        ResponseAction::UseWhole | ResponseAction::RequestWhole
                            if request.mode == Mode::Ranges =>
                        {
                            return Err(FetchError::NeedsWhole);
                        }
                        ResponseAction::UseWhole | ResponseAction::RequestWhole
                            if request.mode == Mode::Indexed =>
                        {
                            return Err(FetchError::Changed);
                        }
                        ResponseAction::UseWhole => {
                            // Should it be cut, only another whole response can be
                            // compared with this one, and only at the same length.
                            range = None;
                            identity = identity.or_else(|| SourceIdentity::of(&facts));
                            let total = identity.as_ref().and_then(|identity| identity.total);
                            if read_whole(resp, total, &mut started, sink)? {
                                return Ok(());
                            }
                            (
                                StreamFailure::Truncated,
                                "Audio host stopped sending early".into(),
                                None,
                            )
                        }
                        ResponseAction::RequestWhole => {
                            range = None;
                            continue;
                        }
                        ResponseAction::Changed => return Err(FetchError::Changed),
                        ResponseAction::TooLarge => return Err(too_large()),
                        ResponseAction::Failed(failure) => (
                            failure,
                            format!("Audio host returned HTTP {}", facts.status),
                            header(&resp, "retry-after")
                                .and_then(|seconds| seconds.trim().parse().ok())
                                .map(Duration::from_secs),
                        ),
                    }
                }
            };
            let delay = match request.once {
                Some(_) => None,
                None => recovery.retry(failure, started.elapsed(), retry_after),
            };
            let Some(delay) = delay else {
                let temporary = Recovery::default()
                    .retry(failure, Duration::ZERO, None)
                    .is_some();
                return Err(failed(
                    message,
                    temporary.then(|| retry_after.unwrap_or_default()),
                ));
            };
            let resume = Instant::now() + delay;
            while let left = resume.saturating_duration_since(Instant::now())
                && !left.is_zero()
            {
                if !sink.wanted() {
                    return Err(FetchError::Stopped);
                }
                std::thread::sleep(left.min(Duration::from_millis(50)));
            }
        }
    }
}
