//! Streaming decisions shared by players: cache bounds, byte ranges, source
//! identity, retries and what to prefetch (`StreamCache.kt`, `PlaybackPolicy.kt`).
//!
//! Nothing here performs I/O, reads a clock or sees a credential. Adapters keep
//! their own networking, pass in plain facts and act on the answer.

use std::time::Duration;

const MB: u64 = 1024 * 1024;

/// Free space that streaming must leave for everything else on the device.
pub const RESERVED_DISK_BYTES: u64 = 300 * MB;
/// The largest file held in memory for a host without usable ranges.
pub const MAX_WHOLE_BYTES: u64 = 128 * MB;
/// Requests that may fail before a read does.
pub const MAX_FAILURES: u32 = 3;
/// Requests one range may take, including a host's own shorter parts.
pub const MAX_REQUESTS: u32 = 16;
/// The longest one read may wait, retries included.
pub const READ_BUDGET: Duration = Duration::from_secs(30);

/// At most 200 MB, and never more than a twentieth of the free space.
pub fn disk_cache_limit(free_bytes: u64) -> u64 {
    (free_bytes / 20).min(200 * MB)
}

/// Whether optional audio may be written to disk, by streaming or prefetching.
pub fn may_write_cache(free_bytes: u64) -> bool {
    free_bytes >= RESERVED_DISK_BYTES
}

/// The chunk to drop before adding another to a full window: the farthest from
/// `current`, and the earlier one on a tie because playback moves forward.
pub fn chunk_to_evict(
    cached: impl ExactSizeIterator<Item = u64>,
    current: u64,
    capacity: usize,
) -> Option<u64> {
    if cached.len() < capacity {
        return None;
    }
    cached.max_by_key(|&chunk| (chunk.abs_diff(current), std::cmp::Reverse(chunk)))
}

/// A non-empty span of bytes. `end` is inclusive, as in HTTP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ByteRange {
    start: u64,
    end: u64,
}

impl ByteRange {
    pub fn new(start: u64, end: u64) -> Option<Self> {
        // The full u64 span has no representable length.
        (start <= end && end - start < u64::MAX).then_some(Self { start, end })
    }

    pub fn with_length(start: u64, length: u64) -> Option<Self> {
        Self::new(start, start.checked_add(length.checked_sub(1)?)?)
    }

    /// Chunk `index` of a file, cut at the end of the file when that is known.
    pub fn chunk(index: u64, size: u64, total: Option<u64>) -> Option<Self> {
        let start = index.checked_mul(size)?;
        let left = total.map_or(Some(size), |total| total.checked_sub(start))?;
        Self::with_length(start, size.min(left))
    }

    pub fn start(self) -> u64 {
        self.start
    }

    pub fn end(self) -> u64 {
        self.end
    }

    pub fn length(self) -> u64 {
        self.end - self.start + 1
    }

    /// What is left after the first `received` bytes.
    pub fn after(self, received: u64) -> Option<Self> {
        Self::new(self.start.checked_add(received)?, self.end)
    }

    /// The value of a `Range` header.
    pub fn header(self) -> String {
        format!("bytes={}-{}", self.start, self.end)
    }
}

/// The headers that describe which bytes a response holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ResponseFacts<'a> {
    pub status: u16,
    pub content_range: Option<&'a str>,
    pub content_length: Option<u64>,
    pub etag: Option<&'a str>,
    pub last_modified: Option<&'a str>,
}

/// `(range, total)` from `bytes 0-9/100`. Either may be missing, not both.
fn parse_content_range(header: &str) -> Option<(Option<ByteRange>, Option<u64>)> {
    let (unit, value) = header.trim().split_once(' ')?;
    if !unit.eq_ignore_ascii_case("bytes") {
        return None;
    }
    let (span, total) = value.trim().split_once('/')?;
    let total = match total.trim() {
        "*" => None,
        total => Some(total.parse().ok()?),
    };
    let range = match span.trim() {
        "*" => None,
        span => {
            let (start, end) = span.split_once('-')?;
            Some(ByteRange::new(start.parse().ok()?, end.parse().ok()?)?)
        }
    };
    let inside = match (range, total) {
        (Some(range), Some(total)) => range.end < total,
        (None, None) => false,
        _ => true,
    };
    inside.then_some((range, total))
}

/// Which file a response came from. Bytes with different identities are never joined.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceIdentity {
    pub validator: Option<String>,
    pub total: Option<u64>,
}

impl SourceIdentity {
    /// None when the host gives nothing to compare. A weak ETag doesn't promise equal bytes.
    pub fn of(facts: &ResponseFacts) -> Option<Self> {
        let total = match facts.content_range {
            Some(header) => parse_content_range(header).and_then(|(_, total)| total),
            None => facts.content_length,
        };
        let validator = facts
            .etag
            .filter(|tag| !tag.starts_with("W/"))
            .or(facts.last_modified)
            .map(str::to_owned);
        (total.is_some() || validator.is_some()).then_some(Self { validator, total })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamFailure {
    /// No usable response: refused, reset or timed out.
    Connection,
    /// The body ended before its promised length.
    Truncated,
    Status(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseAction {
    /// Keep these bytes, which start where the request did and may be fewer than it asked for.
    UsePart(ByteRange),
    /// The body is the entire file. Compare earlier ranges before resuming playback.
    UseWhole,
    /// Parts can't be trusted. One request without `Range` gives one consistent file.
    RequestWhole,
    /// A different file. Drop what is held and reopen the source.
    Changed,
    /// The file is needed whole and is larger than [`MAX_WHOLE_BYTES`].
    TooLarge,
    Failed(StreamFailure),
}

/// What to do with a response. `requested` is None for a request without `Range`,
/// and `known` is the identity of the bytes already in use.
pub fn response_action(
    requested: Option<ByteRange>,
    known: Option<&SourceIdentity>,
    facts: &ResponseFacts,
) -> ResponseAction {
    let known_total = known.and_then(|identity| identity.total);
    let request_whole = || match known_total {
        Some(total) if total > MAX_WHOLE_BYTES => ResponseAction::TooLarge,
        _ => ResponseAction::RequestWhole,
    };
    match (facts.status, requested) {
        // One response is consistent in itself, so only its length has to fit what was opened.
        (200 | 203, _) => match (facts.content_length, known_total) {
            (Some(length), Some(total)) if length != total => ResponseAction::Changed,
            (length, total) if length.or(total).is_some_and(|n| n > MAX_WHOLE_BYTES) => {
                ResponseAction::TooLarge
            }
            _ => ResponseAction::UseWhole,
        },
        (206, Some(requested)) => {
            let parsed = facts.content_range.and_then(parse_content_range);
            let Some((Some(range), Some(total))) = parsed else {
                return request_whole();
            };
            if known_total.is_some_and(|known| known != total) {
                return ResponseAction::Changed;
            }
            let identity = SourceIdentity::of(facts);
            if range.start != requested.start
                || known.is_some_and(|known| Some(known) != identity.as_ref())
            {
                return request_whole();
            }
            // Some hosts ignore the requested end. The rest of that body isn't read.
            ResponseAction::UsePart(ByteRange {
                start: range.start,
                end: range.end.min(requested.end),
            })
        }
        (416, Some(_)) => {
            let total = facts
                .content_range
                .and_then(parse_content_range)
                .and_then(|(_, total)| total);
            match (total, known_total) {
                (Some(total), Some(known)) if total != known => ResponseAction::Changed,
                _ => request_whole(),
            }
        }
        (status, _) => ResponseAction::Failed(StreamFailure::Status(status)),
    }
}

/// Limits for one read. A later read or seek starts again with a new one, so a
/// host that recovers is used without reopening the Episode.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Recovery {
    requests: u32,
    failures: u32,
}

impl Recovery {
    /// Counts a request, and says whether it may be sent.
    pub fn may_request(&mut self) -> bool {
        self.requests = self.requests.saturating_add(1);
        self.requests <= MAX_REQUESTS
    }

    /// How long to wait before trying again, or None to give up. `elapsed` is the
    /// time since the read began and `retry_after` is what the host asked for.
    pub fn retry(
        &mut self,
        failure: StreamFailure,
        elapsed: Duration,
        retry_after: Option<Duration>,
    ) -> Option<Duration> {
        self.failures = self.failures.saturating_add(1);
        let temporary = match failure {
            StreamFailure::Connection | StreamFailure::Truncated => true,
            StreamFailure::Status(status) => {
                matches!(status, 408 | 425 | 429 | 500 | 502 | 503 | 504)
            }
        };
        if !temporary || self.failures >= MAX_FAILURES {
            return None;
        }
        let delay = if self.failures == 1 { 250 } else { 1_000 };
        let delay = Duration::from_millis(delay).max(retry_after.unwrap_or_default());
        // Asking sooner than the host allows would only add to its load.
        (elapsed.checked_add(delay)? < READ_BUDGET).then_some(delay)
    }
}

/// When the Sleep timer will stop playback.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SleepStop {
    /// Seconds from now, in real time.
    After(f64),
    /// At the end of this Chapter or Episode.
    BeforeNextEpisode,
}

/// The loaded Episode. Times are in seconds of audio.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrefetchFacts {
    pub position: f64,
    pub duration: Option<f64>,
    /// How far audio is already loaded.
    pub buffered_to: f64,
    pub speed: f64,
    pub skip_outro: f64,
    /// Playback is wanted and has not ended or failed.
    pub playing: bool,
    pub buffering: bool,
    pub metered: bool,
    pub sleep: Option<SleepStop>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrefetchDecision {
    /// The next Entry may be fetched now.
    Fetch,
    /// Start nothing. A fetch that is already running may finish.
    Wait,
    /// Stop a running fetch as well.
    Cancel,
}

/// Fetch within three listening minutes of the end, once 30 seconds or everything
/// left is loaded. Never on a metered network, nor when Sleep comes first.
pub fn prefetch_decision(facts: &PrefetchFacts) -> PrefetchDecision {
    if !facts.playing || facts.buffering || !near_end(facts) {
        // Waiting audio needs the connection, and a Sleep timer may end the need for this.
        return if facts.buffering || facts.sleep.is_some() {
            PrefetchDecision::Cancel
        } else {
            PrefetchDecision::Wait
        };
    }
    if facts.metered {
        PrefetchDecision::Cancel
    } else {
        PrefetchDecision::Fetch
    }
}

fn near_end(facts: &PrefetchFacts) -> bool {
    let Some(duration) = facts.duration else {
        return false;
    };
    let end = duration - facts.skip_outro;
    let left = end - facts.position;
    // Written so that a NaN or a speed of zero is never near the end.
    let near = facts.speed > 0.0 && left <= 180.0 * facts.speed;
    let loaded = facts.buffered_to >= end.min(facts.position + 30.0 * facts.speed) - 1.0;
    near && loaded
        && match facts.sleep {
            None => true,
            Some(SleepStop::After(seconds)) => seconds > left / facts.speed,
            Some(SleepStop::BeforeNextEpisode) => false,
        }
}

/// Only HTTP audio is fetched ahead. A Download or local file is already here.
pub fn can_prefetch(source: &str) -> bool {
    url::Url::parse(source).is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
}

/// Bytes worth having before the next Entry starts at `start` seconds. A resumed
/// Entry needs its header, then the audio around its Position, which is only an
/// estimate from the average bitrate. Ask again once the total is known.
pub fn prefetch_ranges(start: f64, duration: Option<f64>, total: Option<u64>) -> Vec<ByteRange> {
    let whole = total.unwrap_or(u64::MAX);
    if start < 1.0 {
        return ByteRange::with_length(0, whole.min(2 * MB))
            .into_iter()
            .collect();
    }
    let header = whole.min(MB / 2);
    let resumed = total
        .zip(duration.filter(|&duration| duration > start))
        .and_then(|(total, duration)| {
            let near = (total as f64 * (start / duration)) as u64;
            let offset = near.saturating_sub(MB / 8).max(header);
            ByteRange::with_length(offset, total.checked_sub(offset)?.min(2 * MB))
        });
    ByteRange::with_length(0, header)
        .into_iter()
        .chain(resumed)
        .collect()
}
