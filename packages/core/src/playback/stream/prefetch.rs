//! The start of the next Entry, fetched into the Library's cache before its turn.

use super::cache::{StreamCache, StreamKey};
use super::host::{AudioHost, FetchError, Mode, Request, Sink};
use super::loader::BATCH;
use super::{CHUNK_SIZE, StreamRequest};
use crate::domain::stream_policy::{ByteRange, SourceIdentity, prefetch_ranges};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prefetched {
    Done,
    /// The Episode that plays needs the connection. Worth trying again later.
    Yielded,
    Cancelled,
    /// No room on disk, a host without usable ranges or one that failed. Playback
    /// fetches the Entry itself when its turn comes.
    Skipped,
}

struct Store<'a> {
    cache: &'a StreamCache,
    key: &'a StreamKey,
    cancelled: &'a AtomicBool,
    full: bool,
}

impl Store<'_> {
    fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire) || self.cache.is_closed()
    }
}

impl Sink for Store<'_> {
    fn wanted(&self) -> bool {
        !self.full && !self.cancelled() && !self.cache.playback_waits()
    }

    fn chunk(&mut self, index: u64, bytes: Vec<u8>, identity: &SourceIdentity) {
        self.full = self.cancelled() || !self.cache.put(self.key, identity, index, &bytes);
    }
}

impl StreamRequest {
    /// Whether the host gives this audio, for when [`Self::prefetch`] skipped it. Blocks.
    pub fn answers(&self) -> bool {
        AudioHost::new(self.key.url.clone(), self.bearer.clone()).answers()
    }

    /// Blocks until the audio around `start` seconds is on disk. Asks for nothing that
    /// already is. Setting `cancelled` ends it at the next bytes that arrive.
    pub fn prefetch(
        &self,
        start: f64,
        duration: Option<f64>,
        cancelled: &AtomicBool,
    ) -> Prefetched {
        let key = &self.key;
        let Some(cache) = self.cache.as_ref().filter(|cache| cache.has_room()) else {
            return Prefetched::Skipped;
        };
        let host = AudioHost::new(key.url.clone(), self.bearer.clone());
        let mut store = Store {
            cache,
            key,
            cancelled,
            full: false,
        };
        let mut identity = cache.held(key).map(|held| held.identity);
        let mut restarted = false;
        let mut step = 0;
        loop {
            // The first response supplies the length that locates a resumed Position.
            let total = identity.as_ref().and_then(|identity| identity.total);
            let Some(range) = prefetch_ranges(start, duration, total).get(step).copied() else {
                return Prefetched::Done;
            };
            let first = (range.start() / CHUNK_SIZE..=range.end() / CHUNK_SIZE).find(|&index| {
                !identity
                    .as_ref()
                    .is_some_and(|identity| cache.touch(key, identity, index))
            });
            let Some(first) = first else {
                step += 1;
                continue;
            };
            let last = (first..=range.end() / CHUNK_SIZE)
                .take(BATCH as usize)
                .take_while(|&index| {
                    index == first
                        || !identity
                            .as_ref()
                            .is_some_and(|identity| cache.has(key, identity, index))
                })
                .last()
                .unwrap_or(first);
            let end = ((last + 1) * CHUNK_SIZE).min(total.unwrap_or(u64::MAX));
            let Some(range) = ByteRange::new(first * CHUNK_SIZE, end.saturating_sub(1)) else {
                return Prefetched::Skipped;
            };
            let result = host.fetch(
                Request {
                    range,
                    mode: Mode::Ranges,
                    known: identity.as_ref(),
                    once: None,
                },
                &mut store,
            );
            if store.cancelled() {
                return Prefetched::Cancelled;
            }
            if store.full {
                return Prefetched::Skipped;
            }
            match result {
                Ok(_) => {
                    let held = cache.held(key).map(|held| held.identity);
                    // Dropped again already, so there is too little room to go on.
                    if held.is_none() || !held.as_ref().is_some_and(|i| cache.has(key, i, first)) {
                        return Prefetched::Skipped;
                    }
                    identity = held;
                }
                Err(FetchError::Stopped) => return Prefetched::Yielded,
                Err(FetchError::Changed | FetchError::NeedsWhole)
                    if identity.is_some() && !restarted =>
                {
                    // Held from an earlier version. Nothing plays it, so start over once.
                    cache.forget(key);
                    identity = None;
                    restarted = true;
                    step = 0;
                }
                Err(FetchError::Changed | FetchError::NeedsWhole) => {
                    cache.forget(key);
                    return Prefetched::Skipped;
                }
                Err(FetchError::Failed { .. }) => return Prefetched::Skipped,
            }
        }
    }
}
