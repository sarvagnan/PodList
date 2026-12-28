//! The bytes of one stream: a rolling window in memory, the Library's cache on disk
//! and a thread that fetches the rest.
//!
//! The player only ever waits here, never on a socket, so [`Loader::close`] releases
//! it at once whatever the host does.

use super::cache::{StreamCache, StreamKey};
use super::host::{AudioHost, FetchError, Mode, PIECE, Request, Sink};
use super::{CHUNK_SIZE, History, Loaded, StreamRequest, changed, stopped};
use crate::domain::stream_policy::{
    ByteRange, MAX_WHOLE_BYTES, READ_BUDGET, SourceIdentity, chunk_to_evict,
};
use std::collections::{HashMap, HashSet};
use std::io;
use std::ops::Range;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

const MAX_CACHED_CHUNKS: usize = 64; // ~4 MiB rolling window
/// Chunks loaded past the one being read: 2 MiB, or two minutes at 128 kbps. Half the
/// window, so what was just played stays in memory too.
pub(super) const AHEAD: u64 = 32;
/// Chunks per request when loading ahead. Publishers see one request per 512 KiB.
pub(super) const BATCH: u64 = 8;
/// How long audio from the cache may wait to hear that its host still has that file.
const CONFIRM_BUDGET: Duration = Duration::from_secs(5);
const FIRST_PAUSE: Duration = Duration::from_secs(5);
const LONGEST_PAUSE: Duration = Duration::from_secs(60);
/// A whole file that got no further for this long may never do so. The next reader asks
/// for it again instead of waiting for the rest.
const STILL_ARRIVING: Duration = Duration::from_secs(2);

pub(super) type Bytes = Arc<Vec<u8>>;

/// Some of the file, and where in it the position asked for is.
pub(super) struct Part {
    pub bytes: Bytes,
    pub offset: usize,
    /// The file turned out to end here or before.
    pub ended: bool,
}

/// A file from a host without usable ranges, in memory from its start. The host won't
/// send any of it twice without all that comes before, so nothing is dropped.
/// `MAX_WHOLE_BYTES` limits it.
#[derive(Default)]
struct Whole {
    pieces: Vec<Bytes>,
    total: Option<u64>,
    /// Without a length, only play this after the end has arrived: the player was told
    /// another length before.
    hold: bool,
    ended: bool,
    /// Nothing said that this is the end, so it may have been cut there.
    unsure: bool,
    /// What the player had from ranges of a file as long as this one. A host that only
    /// changed its validator can go on; one that changed the audio can't.
    before: HashMap<u64, Bytes>,
}

impl Whole {
    /// Whether piece `index` is what the player already had there.
    fn continues(&mut self, index: usize, bytes: &[u8]) -> bool {
        let start = (index * PIECE) as u64;
        let chunk = start / CHUNK_SIZE;
        let Some(before) = self.before.get(&chunk) else {
            return true;
        };
        let from = (start % CHUNK_SIZE) as usize;
        let to = from + bytes.len();
        let same = before.get(from..to) == Some(bytes);
        if same && to >= before.len() {
            self.before.remove(&chunk);
        }
        same
    }

    fn received(&self) -> u64 {
        let full = (self.pieces.len() * PIECE) as u64;
        self.total.map_or(full, |total| full.min(total))
    }

    fn part(&self, position: u64) -> Option<Part> {
        // A backwards seek may ask for bytes before the last chunk already played.
        if !self.before.is_empty() || (self.hold && self.total.is_none()) {
            return None;
        }
        let end = || Part {
            bytes: Bytes::default(),
            offset: 0,
            ended: true,
        };
        if self.ended && self.total.is_some_and(|total| position >= total) {
            return Some(end());
        }
        let piece = usize::try_from(position / PIECE as u64).ok()?;
        self.pieces.get(piece).map(|bytes| Part {
            bytes: bytes.clone(),
            offset: (position % PIECE as u64) as usize,
            ended: false,
        })
    }
}

pub(super) struct Loader {
    url: String,
    bearer: Option<String>,
    cache: Option<(StreamCache, StreamKey)>,
    ahead: u64,
    history: Arc<History>,
    /// Held by every thread that may be in a request.
    threads: Weak<()>,
    state: Mutex<State>,
    changed: Condvar,
}

struct State {
    /// The file that `window` belongs to. None before the first response, after a
    /// change and once `whole` takes over.
    identity: Option<SourceIdentity>,
    length: u64,
    window: HashMap<u64, Bytes>,
    whole: Option<Whole>,
    /// Only the reader with this number is served.
    reader: u64,
    /// Ranges already used by playback.
    played: HashSet<u64>,
    /// The decoder reads and saves seek anchors under this opening's validator.
    indexed: bool,
    /// Where the player reads.
    position: u64,
    /// The chunk the player waits for, and why it won't come.
    needed: Option<u64>,
    failure: Option<io::Error>,
    /// `identity` is only what the cache remembers. The host may have changed the file
    /// since, so nothing is played before it was asked for this chunk.
    unconfirmed: Option<u64>,
    /// Chunks the current thread is about to get.
    in_flight: Range<u64>,
    /// Only the thread with this number counts. The player moves on from a request for
    /// audio it no longer wants without waiting for its socket.
    turn: u64,
    /// The turn of the thread that is running, if any.
    running: Option<u64>,
    /// What that thread asks.
    host: Option<AudioHost>,
    /// Loading ahead failed: when to try again, or None for when the player next has to.
    paused: Option<Option<Instant>>,
    pause: Duration,
    /// When the host last sent something of use.
    heard: Instant,
    waiting: bool,
    closed: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Purpose {
    Confirm,
    Needed,
    Ahead,
}

struct Job {
    chunks: Range<u64>,
    purpose: Purpose,
    mode: Mode,
    known: Option<SourceIdentity>,
}

impl State {
    /// One past the last chunk, when the length is known.
    fn end(&self) -> Option<u64> {
        self.identity
            .as_ref()
            .map(|_| self.length.div_ceil(CHUNK_SIZE))
    }

    fn reading(&self) -> u64 {
        self.position / CHUNK_SIZE
    }

    /// Nothing but its end tells how long the file is, and that isn't here yet.
    fn is_endless(&self) -> bool {
        self.whole
            .as_ref()
            .is_some_and(|whole| whole.total.is_none() && !whole.hold)
    }

    fn next_turn(&mut self) {
        self.turn += 1;
        self.in_flight = 0..0;
        if let Some(host) = self.host.take() {
            host.stop();
        }
    }

    fn insert(&mut self, index: u64, bytes: Bytes) {
        let near = self.needed.unwrap_or_else(|| self.reading());
        if !self.window.contains_key(&index)
            && let Some(evicted) =
                chunk_to_evict(self.window.keys().copied(), near, MAX_CACHED_CHUNKS)
        {
            self.window.remove(&evicted);
        }
        self.window.insert(index, bytes);
    }

    fn drop_version(&mut self) {
        self.window.clear();
        self.played.clear();
        self.whole = None;
        self.identity = None;
        self.unconfirmed = None;
        self.paused = None;
    }

    fn pause_ahead(&mut self, again: Option<Duration>) {
        self.paused = Some(again.map(|asked| Instant::now() + self.pause.max(asked)));
        self.pause = (self.pause * 2).min(LONGEST_PAUSE);
    }
}

impl Loader {
    pub(super) fn bind_index(&self) -> Option<super::super::seek_index::Key> {
        let (cache, key) = self.cache.as_ref()?;
        let mut state = self.state();
        let id = state.identity.as_ref()?;
        if state.unconfirmed.is_some() || id.total? != state.length {
            return None;
        }
        let key = super::super::seek_index::Key::remote(
            cache.root(),
            &key.url,
            key.updated_at,
            self.bearer.as_deref(),
            id.validator.as_deref()?,
        )?;
        state.indexed = true;
        Some(key)
    }

    pub fn new(request: StreamRequest) -> Arc<Self> {
        let held = request
            .cache
            .as_ref()
            // One response for all of it can't go on from what an earlier one left.
            .filter(|_| !request.needs_whole())
            .and_then(|cache| cache.held(&request.key));
        let (identity, length, unconfirmed) = match held {
            Some(held) => (Some(held.identity), held.length, held.missing),
            None => (None, 0, None),
        };
        Arc::new(Self {
            url: request.key.url.clone(),
            bearer: request.bearer,
            cache: request.cache.map(|cache| (cache, request.key)),
            ahead: request.ahead,
            history: request.history,
            threads: request.reader.threads,
            state: Mutex::new(State {
                identity,
                length,
                window: HashMap::new(),
                whole: None,
                reader: 0,
                played: HashSet::new(),
                indexed: false,
                position: 0,
                needed: None,
                failure: None,
                unconfirmed,
                in_flight: 0..0,
                turn: 0,
                running: None,
                host: None,
                paused: None,
                pause: FIRST_PAUSE,
                heard: Instant::now(),
                waiting: false,
                closed: false,
            }),
            changed: Condvar::new(),
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait<'a>(&'a self, state: MutexGuard<'a, State>, limit: Duration) -> MutexGuard<'a, State> {
        self.changed
            .wait_timeout(state, limit)
            .unwrap_or_else(PoisonError::into_inner)
            .0
    }

    pub fn close(&self) {
        self.close_for(None);
    }

    /// [`Self::close`], unless another reader took over.
    pub fn leave(&self, reader: u64) {
        self.close_for(Some(reader));
    }

    fn close_for(&self, reader: Option<u64>) {
        {
            let mut state = self.state();
            // Under one lock, so that no other reader takes over in between.
            if reader.is_some_and(|reader| reader != state.reader) {
                return;
            }
            state.closed = true;
            // The thread may be connecting for a while yet. It needs none of this.
            state.drop_version();
            state.next_turn();
        }
        self.changed.notify_all();
    }

    /// Release the reader, and number the one that takes over. Only for a file that comes
    /// from its start and is still coming: opening that again would lose all of it.
    pub fn hand_over(&self) -> Option<u64> {
        let reader = {
            let mut state = self.state();
            let arriving = state
                .whole
                .as_ref()
                .is_some_and(|whole| whole.ended || state.heard.elapsed() < STILL_ARRIVING);
            if state.closed || !arriving {
                return None;
            }
            state.reader += 1;
            state.needed = None;
            state.failure = None;
            state.waiting = false;
            state.reader
        };
        self.changed.notify_all();
        Some(reader)
    }

    /// None while the end is all that can tell, and once such a file was replaced.
    pub fn length(&self) -> Option<u64> {
        let state = self.state();
        let undescribed = state.length == 0 && state.whole.is_none() && state.identity.is_none();
        (!undescribed && !state.is_endless()).then_some(state.length)
    }

    /// [`Self::length`], after waiting for the end if it takes that.
    pub fn whole_length(self: &Arc<Self>, reader: u64) -> io::Result<u64> {
        if let Some(length) = self.length() {
            return Ok(length);
        }
        // No file gets that far, so this is there when the end is.
        self.part(MAX_WHOLE_BYTES, reader, false)?;
        Ok(self.state().length)
    }

    pub fn is_arriving(&self) -> bool {
        self.state().whole.as_ref().is_some_and(|w| !w.ended)
    }

    pub fn may_be_cut(&self) -> bool {
        self.state().whole.as_ref().is_some_and(|w| w.unsure)
    }

    /// Whether chunk `index` can be read without the host.
    fn has(&self, state: &State, index: u64) -> bool {
        state.window.contains_key(&index)
            || self
                .cache
                .as_ref()
                .zip(state.identity.as_ref())
                .is_some_and(|((cache, key), identity)| cache.has(key, identity, index))
    }

    /// Let the ordinary read-ahead worker fill the next hole for an index.
    /// Never make it a required read: a stall, version change or exhausted
    /// budget must leave the reader free to jump straight to the estimate.
    pub(super) fn for_index(&self, position: u64, deadline: Instant) -> Option<Bytes> {
        let (cache, key) = self.cache.as_ref()?;
        let index = position / CHUNK_SIZE;
        let mut state = self.state();
        loop {
            let left = deadline.checked_duration_since(Instant::now())?;
            if state.closed
                || state.unconfirmed.is_some()
                || state.whole.is_some()
                || position >= state.length
                || state.needed.is_some()
            {
                return None;
            }
            if let Some(chunk) = state.window.get(&index) {
                return Some(chunk.clone());
            }
            let identity = state.identity.as_ref()?;
            if cache.has(key, identity, index) {
                let identity = identity.clone();
                drop(state);
                return cache.read(key, &identity, index).map(Arc::new);
            }
            if cache.is_closed()
                || state.paused.is_some()
                || state.running.is_none()
                || self.ahead == 0
            {
                return None;
            }
            state.position = position;
            self.changed.notify_all();
            state = self.wait(state, left);
        }
    }

    /// Whether these bytes can be read without the host, as far as the file has them.
    pub fn holds(&self, bytes: Range<u64>) -> bool {
        let state = self.state();
        if let Some(whole) = &state.whole {
            return whole.received() >= whole.total.map_or(bytes.end, |n| n.min(bytes.end));
        }
        if state.closed || state.identity.is_none() || state.unconfirmed.is_some() {
            return false;
        }
        let end = bytes.end.min(state.length).div_ceil(CHUNK_SIZE);
        (bytes.start / CHUNK_SIZE..end).all(|index| self.has(&state, index))
    }

    pub fn loaded(&self) -> Option<Loaded> {
        let state = self.state();
        if state.closed {
            return None;
        }
        if let Some(whole) = &state.whole {
            return Some(Loaded {
                ahead: whole.received().saturating_sub(state.position),
                total: whole.total?,
                waiting: state.waiting,
            });
        }
        let end = state.end()?;
        let mut index = state.reading();
        while index < end && self.has(&state, index) {
            index += 1;
        }
        let to = (index * CHUNK_SIZE).min(state.length);
        Some(Loaded {
            ahead: to.saturating_sub(state.position),
            total: state.length,
            waiting: state.waiting,
        })
    }

    /// The bytes at `position`, which must be inside the file as far as it is known.
    /// Waits for the host when they aren't held, for as long as it keeps sending. `play`
    /// says that they are passed on.
    pub fn part(self: &Arc<Self>, position: u64, reader: u64, play: bool) -> io::Result<Part> {
        let index = position / CHUNK_SIZE;
        let entered = Instant::now();
        let mut making_way = None;
        let mut state = self.state();
        if state.closed || state.reader != reader {
            return Err(stopped());
        }
        // After a change only a new decoder can open the index for the new version.
        if state.indexed && state.identity.is_none() {
            return Err(changed());
        }
        // There may be room to load further ahead.
        let advanced = state.reading() != index;
        // Without a length, nothing says yet whether this is inside the file.
        let endless = state.is_endless();
        state.position = position;
        state.failure = None;
        let result = loop {
            if state.closed || state.reader != reader {
                // Nothing here is about this reader any more.
                return Err(stopped());
            }
            let described = match &state.whole {
                Some(whole) => whole.total.is_some(),
                None => state.identity.is_some(),
            };
            let past_end = position > 0 && position >= state.length;
            if described && state.unconfirmed.is_none() && past_end && !endless {
                // Only a new, shorter version ends before a position that was inside the file.
                break Err(changed());
            }
            if let Some(part) = state.whole.as_ref().and_then(|whole| whole.part(position)) {
                break Ok(part);
            }
            if state.unconfirmed.is_none() {
                if let Some(bytes) = state.window.get(&index).cloned() {
                    // One more than the window already rules out a complete comparison.
                    if play && !state.indexed && state.played.len() <= MAX_CACHED_CHUNKS {
                        state.played.insert(index);
                    }
                    break Ok(Part {
                        bytes,
                        offset: (position % CHUNK_SIZE) as usize,
                        ended: false,
                    });
                }
                if let Some((cache, key)) = &self.cache
                    && let Some(identity) = state.identity.clone()
                {
                    drop(state);
                    let bytes = cache.read(key, &identity, index);
                    state = self.state();
                    if state.identity.as_ref() != Some(&identity) {
                        continue;
                    }
                    if let Some(bytes) = bytes {
                        state.insert(index, Arc::new(bytes));
                        continue;
                    }
                    // The thread may have delivered it, or been closed, meanwhile.
                    if state.closed || state.reader != reader || state.window.contains_key(&index) {
                        continue;
                    }
                }
                if let Some(error) = state.failure.take() {
                    break Err(error);
                }
                if state.needed != Some(index) {
                    state.needed = Some(index);
                    // On its way to somewhere else. Don't wait for that, unless it is a
                    // file that only comes from its start.
                    if state.whole.is_none()
                        && !state.in_flight.is_empty()
                        && !state.in_flight.contains(&index)
                    {
                        state.next_turn();
                    }
                }
            }
            if let Err(error) = self.ensure_thread(&mut state) {
                break Err(error);
            }
            self.changed.notify_all();
            // Covers a request that began just before this and then every retry.
            let deadline = entered.max(state.heard) + 2 * READ_BUDGET;
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                // Never expected: the thread reports within its own limits.
                state.next_turn();
                break Err(io::Error::other("Audio host did not answer in time"));
            }
            state.waiting = true;
            if making_way.is_none() {
                making_way = self.cache.as_ref().map(|(cache, _)| cache.wait_for_host());
            }
            state = self.wait(state, left);
        };
        state.waiting = false;
        state.needed = None;
        drop(state);
        if advanced {
            self.changed.notify_all();
        }
        result
    }

    fn ensure_thread(self: &Arc<Self>, state: &mut State) -> io::Result<()> {
        let turn = state.turn;
        if state.running == Some(turn) {
            return Ok(());
        }
        let loader = self.clone();
        // One each, because stopping it is for good.
        let host = AudioHost::new(self.url.clone(), self.bearer.clone());
        let (asked, alive) = (host.clone(), self.threads.upgrade());
        std::thread::Builder::new()
            .name("podlist-stream".into())
            .spawn(move || {
                let _alive = alive;
                loader.run(turn, &asked);
            })?;
        state.running = Some(turn);
        state.host = Some(host);
        Ok(())
    }

    fn run(self: Arc<Self>, turn: u64, host: &AudioHost) {
        loop {
            let mut state = self.state();
            let job = loop {
                if state.closed || state.turn != turn {
                    return;
                }
                if let Some(job) = self.next_job(&state) {
                    break job;
                }
                let limit = match state.paused {
                    Some(Some(until)) => until.saturating_duration_since(Instant::now()),
                    _ => LONGEST_PAUSE,
                };
                state = self.wait(state, limit.max(Duration::from_millis(1)));
            };
            state.in_flight = job.chunks.clone();
            let length = state.end().map(|_| state.length);
            drop(state);

            let result = match span(&job.chunks, length) {
                Some(range) => host.fetch(
                    Request {
                        range,
                        mode: job.mode,
                        known: job.known.as_ref(),
                        once: (job.purpose == Purpose::Confirm).then_some(CONFIRM_BUDGET),
                    },
                    &mut Delivery {
                        loader: &self,
                        turn,
                    },
                ),
                None => Err(FetchError::Failed {
                    error: io::Error::other("Invalid stream position"),
                    again: None,
                }),
            };

            let mut state = self.state();
            if state.closed || state.turn != turn {
                return;
            }
            state.in_flight = 0..0;
            let stale = self.finish(&mut state, &job, result);
            drop(state);
            if stale && let Some((cache, key)) = &self.cache {
                cache.forget(key);
            }
            self.changed.notify_all();
        }
    }

    fn next_job(&self, state: &State) -> Option<Job> {
        if let Some(whole) = &state.whole {
            // Every request fetches all of it again, so only make one for the player.
            let first = state.needed.filter(|_| !whole.ended)?;
            return Some(Job {
                chunks: first..first + 1,
                purpose: Purpose::Needed,
                mode: Mode::Whole,
                known: whole.total.map(|total| SourceIdentity {
                    validator: None,
                    total: Some(total),
                }),
            });
        }
        let end = state.end();
        let batch = |first: u64| {
            let limit = first + if self.ahead > 0 { BATCH } else { 1 };
            let limit = end.map_or(limit, |end| limit.min(end));
            first
                ..(first + 1..limit)
                    .find(|&index| self.has(state, index))
                    .unwrap_or(limit)
        };
        let known = state.identity.clone();
        if let Some(first) = state.unconfirmed {
            return Some(Job {
                chunks: batch(first),
                purpose: Purpose::Confirm,
                mode: Mode::Ranges,
                known,
            });
        }
        if let Some(first) = state.needed {
            return Some(Job {
                chunks: batch(first),
                purpose: Purpose::Needed,
                // A host that changes the file again and again is only consistent within
                // one response.
                mode: if state.indexed {
                    Mode::Indexed
                } else if self.history.needs_whole() {
                    Mode::Whole
                } else {
                    Mode::RangesOrWhole
                },
                known,
            });
        }
        match state.paused {
            Some(None) => return None,
            Some(Some(until)) if until > Instant::now() => return None,
            _ => {}
        }
        let end = end.filter(|_| self.ahead > 0)?;
        let reading = state.reading();
        let limit = end.min(reading + 1 + self.ahead);
        let first = (reading..limit).find(|&index| !self.has(state, index))?;
        // Wait until a request is worth making, except for the end of the file.
        (first + BATCH <= limit || limit == end).then(|| Job {
            chunks: batch(first),
            purpose: Purpose::Ahead,
            mode: Mode::Ranges,
            known,
        })
    }

    /// Apply what a request led to. True when the cache holds a file that is gone.
    fn finish(&self, state: &mut State, job: &Job, result: Result<(), FetchError>) -> bool {
        // A request made for the player goes on to load ahead once it has what it needs.
        let needed = job.purpose == Purpose::Needed && state.needed.is_some();
        match result {
            Ok(()) => {
                state.unconfirmed = None;
                state.paused = None;
                state.pause = FIRST_PAUSE;
                false
            }
            Err(FetchError::Stopped) => false,
            Err(FetchError::Changed | FetchError::NeedsWhole) if state.unconfirmed.is_some() => {
                // Nothing was played yet, so the new version can simply be opened.
                state.drop_version();
                state.length = 0;
                true
            }
            Err(FetchError::Changed) if needed => {
                state.drop_version();
                state.needed = None;
                state.failure = Some(self.history.add_change(state.length));
                true
            }
            Err(FetchError::Changed | FetchError::NeedsWhole) => {
                // What is held is still one version of the file. Play that, and find out
                // again when the player gets to the gap.
                state.paused = Some(None);
                false
            }
            Err(FetchError::Failed { error, again }) => {
                state.unconfirmed = None;
                state.pause_ahead(again);
                let whole = state.whole.is_some();
                if job.purpose != Purpose::Confirm
                    && let Some(index) = state.needed
                    && (whole || job.chunks.contains(&index))
                {
                    state.needed = None;
                    state.failure = Some(error);
                }
                // None of it could be played, so it isn't worth its memory.
                if state
                    .whole
                    .as_ref()
                    .is_some_and(|w| w.total.is_none() && (w.hold || w.pieces.is_empty()))
                {
                    state.whole = None;
                }
                false
            }
        }
    }
}

fn span(chunks: &Range<u64>, length: Option<u64>) -> Option<ByteRange> {
    let start = chunks.start.checked_mul(CHUNK_SIZE)?;
    let end = chunks.end.checked_mul(CHUNK_SIZE)?;
    let end = length.map_or(end, |length| end.min(length));
    ByteRange::with_length(start, end.checked_sub(start)?)
}

struct Delivery<'a> {
    loader: &'a Loader,
    turn: u64,
}

impl Sink for Delivery<'_> {
    fn wanted(&self) -> bool {
        let state = self.loader.state();
        !state.closed && state.turn == self.turn
    }

    fn chunk(&mut self, index: u64, bytes: Vec<u8>, identity: &SourceIdentity) {
        let bytes = Arc::new(bytes);
        {
            let mut state = self.loader.state();
            if state.closed || state.turn != self.turn {
                return;
            }
            state.length = identity.total.unwrap_or(state.length);
            state.identity = Some(identity.clone());
            state.unconfirmed = None;
            state.insert(index, bytes.clone());
            state.in_flight.start = index + 1;
            state.heard = Instant::now();
            if state.needed == Some(index) {
                state.needed = None;
                state.paused = None;
                state.pause = FIRST_PAUSE;
            }
        }
        // The player doesn't wait for the disk.
        self.loader.changed.notify_all();
        if let Some((cache, key)) = &self.loader.cache {
            cache.put(key, identity, index, &bytes);
        }
    }

    fn piece(&mut self, index: usize, bytes: Vec<u8>, total: Option<u64>) -> bool {
        let first = {
            let mut state = self.loader.state();
            if state.closed || state.turn != self.turn {
                // `wanted` ends it.
                return true;
            }
            let first = state.whole.is_none();
            if first {
                // The decoder may have bound its index while this request was in flight.
                if state.indexed {
                    return false;
                }
                // Never accept a replacement if we can no longer compare a chunk.
                let mut before = HashMap::new();
                for &index in &state.played {
                    let Some(chunk) = state.window.get(&index) else {
                        return false;
                    };
                    before.insert(index, chunk.clone());
                }
                // Of an earlier version or the one before a host stopped taking ranges.
                let hold = state.length > 0;
                state.drop_version();
                state.whole = Some(Whole {
                    before,
                    hold,
                    ..Default::default()
                });
            }
            let whole = state.whole.get_or_insert_default();
            if !whole.continues(index, &bytes) {
                return false;
            }
            match whole.pieces.get(index) {
                // All that is held is compared before anything is added, so what plays
                // is always one complete response.
                Some(held) if **held != bytes => return false,
                Some(_) => {}
                None => whole.pieces.push(Arc::new(bytes)),
            }
            whole.total = whole.total.or(total);
            state.length = whole.total.unwrap_or(state.length);
            state.heard = Instant::now();
            first
        };
        self.loader.changed.notify_all();
        if first && let Some((cache, key)) = &self.loader.cache {
            cache.forget(key);
        }
        true
    }

    fn whole(&mut self, length: u64, unsure: bool) -> bool {
        let mut state = self.loader.state();
        if state.closed || state.turn != self.turn {
            return true;
        }
        let whole = state.whole.get_or_insert_default();
        // How far the last piece goes was compared with the piece itself.
        let more = whole.pieces.len() as u64 > length.div_ceil(PIECE as u64);
        if more || !whole.before.is_empty() || whole.total.is_some_and(|total| total != length) {
            return false;
        }
        whole.total = Some(length);
        whole.ended = true;
        whole.unsure = unsure;
        state.length = length;
        true
    }
}
