//! Builds the search index of the Episodes that wait for it.
//!
//! FTS5 indexes one Episode after another on one thread, and merges what it wrote again and
//! again. Most of a large Library waits at the same time, after its first import. So threads read
//! the text, collect the trigrams and sort them, and one connection merges and writes them as
//! finished FTS5 segments, to the tables where FTS5 keeps its own. The result is an ordinary
//! index: FTS5 searches it, updates it and merges it, and earlier versions of this app and other
//! clients can too.
//!
//! - **A run** is made of consecutive Episodes by one thread, as many as fit in its memory.
//! - **A segment** holds the runs of up to a few seconds, because a search takes longer the more
//!   segments there are. Until then they wait in a file without a name, which goes when the process
//!   does. The segment's pages are written first, a few at a time, and mean nothing to anyone yet. One
//!   last transaction adds the segment to the index and takes its Episodes off the waiting list.
//!   If the process is killed, only the segment it was working on is lost.
//! - **Changes meanwhile:** triggers count every change to the text of an Episode that waits. The
//!   threads read that count with the text. If it is another one when the segment is added, that
//!   is dropped and made again.
//! - **One at a time:** starting takes over `episode_search_build`. Whoever had it before finds out
//!   in its next transaction and stops.
//! - **During a first import** the same happens beside it, with what it has saved so far. The text is
//!   then still in memory, and only the newest Episodes are left for later. While the import makes
//!   its own indexes, threads still collect, but nothing is written.
//! - **Runs are merged** at the end if there are too many, since a search has to look in each. The
//!   same rules apply: until the merged segment takes their place in one transaction, it means nothing.

mod postings;
mod segment;
mod spill;
#[cfg(test)]
mod tests;

use super::{LocalDatabase, StorageError, turns};
use postings::{Chunk, Run, Trigrams};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use segment::{Item, Segment, SegmentReader, SegmentWriter, Structure, first_id};
use spill::{Lists, Part, Spill};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock, TryLockError};
use std::thread;
use std::time::{Duration, Instant};

/// Episodes that FTS5 indexes in one transaction. An edit may have to wait for one.
const SMALL_BATCH: u32 = 64;
/// Episodes that a thread reads at once.
const CHUNK: i64 = 128;
/// Rows of the index's tables written in one transaction.
const BLOCKS: usize = 256;
/// Past this size the log has to start from the beginning again. SQLite only does that when nobody
/// reads from it, and a thread that is behind reads all the time.
const MOST_LOG: i64 = 64 << 20;
/// How long edits may wait for that.
const MOMENT: Duration = Duration::from_millis(100);
/// Runs that may wait for the merge. FTS5 stops at 64 levels, and each run has its own.
const MOST_WAITING_RUNS: usize = 40;
/// Runs that go into one segment. Each takes some memory while they are merged.
const MOST_PARTS: usize = 256;
/// FTS5 numbers its segments from 1 and allows 2,000, so these stay out of its way.
const OURS: std::ops::RangeInclusive<i64> = 1_001..=2_000;
/// The only index whose segments [`segment`] can write.
const SHAPE: &str = "usingfts5(title_folded,description_folded,content='episode',\
    content_rowid='rowid',tokenize='trigram',detail=none,columnsize=0)";

/// Tests use smaller ones.
#[derive(Clone, Copy)]
struct Limits {
    /// Below this many waiting Episodes FTS5 itself is quick enough.
    fewest: i64,
    /// The most threads that collect trigrams. See [`threads`].
    threads: usize,
    /// Memory for the lists of one run. Each thread makes one at a time.
    run_bytes: usize,
    /// The most Episodes in one run, given how many were begun before.
    run_rows: fn(u32) -> i64,
    /// Runs that searches may have to look in.
    runs: usize,
    /// See [`MOST_LOG`].
    log: i64,
    /// How long runs may wait in a file for others to share a segment with, given the time spent
    /// so far. A search takes longer the more segments there are, but a kill or a change to their
    /// text costs one.
    wait: fn(Duration) -> Duration,
}

const LIMITS: Limits = Limits {
    fewest: 2_000,
    threads: usize::MAX,
    run_bytes: 4 << 20,
    // Few at first, so that a process that is always killed at once gets on too. Not too many
    // when the lists are short, so that stopping is quick.
    run_rows: |made| 1_024 << made.min(4),
    runs: 4,
    log: MOST_LOG,
    // No more than was spent before, so that a process that is always killed soon gets on too.
    wait: |spent| spent.min(Duration::from_secs(5)),
};

/// While an import goes on. Fewer and larger segments leave less to merge after it. Four threads
/// were hardly quicker than two and took 50 MB more.
#[cfg(feature = "sync")]
const WHILE_IMPORTING: Limits = Limits {
    threads: 2,
    wait: |spent| spent.min(Duration::from_secs(60)),
    ..LIMITS
};
/// The same through the connection of a phone, which has less memory to spare. One thread keeps up
/// with what is saved there.
#[cfg(feature = "sync")]
const WHILE_SHARING: Limits = Limits {
    threads: 1,
    run_bytes: 3 << 20,
    ..WHILE_IMPORTING
};
/// How often to look whether an import has saved enough for another run.
const POLL: Duration = Duration::from_millis(20);

/// What an import tells the build that follows it.
#[derive(Default)]
pub(crate) struct Importing {
    done: AtomicBool,
    writes: Mutex<()>,
}

impl Importing {
    /// The import needs the build no more. It writes what it has and ends.
    pub fn done(&self) {
        self.done.store(true, Ordering::Release);
    }

    fn is_done(&self) -> bool {
        self.done.load(Ordering::Acquire)
    }

    /// Until this is dropped, only its holder writes. The import makes its own indexes meanwhile,
    /// and starts again with one if somebody else wants to write. The build still collects.
    pub fn alone(&self) -> MutexGuard<'_, ()> {
        self.writes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The same, if nobody has it.
    fn try_alone(&self) -> Option<MutexGuard<'_, ()>> {
        match self.writes.try_lock() {
            Ok(alone) => Some(alone),
            Err(TryLockError::Poisoned(e)) => Some(e.into_inner()),
            Err(TryLockError::WouldBlock) => None,
        }
    }
}

/// Keeps the write-ahead log from growing as long as a build goes on.
struct Log {
    /// Not the one that writes, because this one doesn't wait long.
    conn: Connection,
    page: i64,
    most: i64,
    /// It is left alone up to this size. More than `most` after it was told to start again, which
    /// it does with the next write, or if somebody else was reading then.
    next: i64,
}

impl Log {
    fn open(writer: &Connection, path: &str, most: i64) -> rusqlite::Result<Self> {
        let number = |name: &str| writer.pragma_query_value(None, name, |r| r.get::<_, i64>(0));
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        conn.pragma_update(None, "synchronous", number("synchronous")?)?;
        conn.busy_timeout(MOMENT)?;
        Ok(Self {
            conn,
            page: number("page_size")?,
            most,
            next: most,
        })
    }

    /// Whether it was held up, and the bytes in the log.
    fn checkpoint(&self, how: &str) -> rusqlite::Result<(bool, i64)> {
        self.conn
            .query_row(&format!("PRAGMA wal_checkpoint({how})"), [], |r| {
                Ok((r.get(0)?, r.get::<_, i64>(1)?.max(0) * self.page))
            })
    }

    /// Returns whether it had to do something.
    fn keep_short(&mut self, reading: &RwLock<()>) -> rusqlite::Result<bool> {
        // This only looks.
        let (_, bytes) = self.checkpoint("NOOP")?;
        if bytes <= self.most {
            self.next = self.most;
        }
        if bytes <= self.next {
            return Ok(false);
        }
        // This holds up nobody, and leaves little to do for the one that does.
        self.checkpoint("PASSIVE")?;
        turns::give_way();
        let _nobody = reading.write().unwrap_or_else(PoisonError::into_inner);
        let (busy, bytes) = self.checkpoint("RESTART")?;
        self.next = if busy { bytes + self.most / 4 } else { bytes };
        Ok(true)
    }
}

/// Why a build ends before all is indexed.
enum End {
    /// By the caller, or because another build took over.
    Stopped,
    Failed(StorageError),
}

impl<E: Into<StorageError>> From<E> for End {
    fn from(e: E) -> Self {
        Self::Failed(e.into())
    }
}

/// The index isn't in a state that this code leaves or knows.
fn unknown(what: &str) -> StorageError {
    let what = format!("Search index: unexpected {what}");
    rusqlite::Error::UserFunctionError(what.into()).into()
}

/// The waiting Episodes after the first rowid, up to and including the second.
type Range = (i64, i64);

/// What a thread read, all from one state of the Library.
struct Read {
    changes: i64,
    /// Episodes that waited, and the last of them.
    waiting: usize,
    last: i64,
    /// `None` if FTS5 has to index these.
    chunk: Option<Chunk>,
}

fn changes(conn: &Connection) -> rusqlite::Result<i64> {
    conn.prepare_cached("SELECT changes FROM episode_search_build")?
        .query_row([], |r| r.get(0))
}

/// The next Episodes in this range, at most [`CHUNK`].
fn read(
    conn: &Connection,
    (after, last): Range,
    trigrams: &mut Trigrams,
) -> rusqlite::Result<Read> {
    let snapshot = conn.unchecked_transaction()?;
    let changes = changes(&snapshot)?;
    let mut stmt = snapshot.prepare_cached(
        "SELECT p.episode_rowid, e.title_folded, e.description_folded
         FROM episode_search_pending p LEFT JOIN episode e ON e.rowid = p.episode_rowid
         WHERE p.episode_rowid > ? AND p.episode_rowid <= ? ORDER BY p.episode_rowid LIMIT ?",
    )?;
    let mut rows = stmt.query([after, last, CHUNK])?;
    let (mut waiting, mut known, mut read) = (0, true, after);
    while let Some(row) = rows.next()? {
        waiting += 1;
        read = row.get(0)?;
        let (title, notes) = (row.get_ref(1)?, row.get_ref(2)?);
        if title == rusqlite::types::ValueRef::Null {
            continue; // The Episode is gone.
        }
        match (title.as_str(), notes.as_str()) {
            // No client gives an Episode a rowid below 1, and differences between them could overflow.
            (Ok(title), Ok(notes)) if known && read > 0 => trigrams.add(read, [title, notes]),
            // FTS5 has its own way to read what isn't UTF-8.
            _ => known = false,
        }
    }
    let chunk = trigrams.finish();
    Ok(Read {
        changes,
        waiting,
        last: read,
        chunk: known.then_some(chunk),
    })
}

/// What a thread says about a range, ending with one that isn't the first two.
enum Told {
    /// It got on.
    Reading,
    Part(Part),
    /// All of it is in the parts, or as much as there was time for.
    Done,
    /// The text changed since the thread began with the range, or nobody wants it any more.
    Changed,
    /// FTS5 has to index the Episodes after the last part, up to this rowid.
    Unusual(i64),
    Failed(StorageError),
}

/// What the build tells its threads.
#[derive(Default)]
struct Orders {
    /// Finish the run as it is.
    stop: AtomicBool,
    /// Ranges asked for in an earlier round aren't wanted any more.
    round: AtomicU32,
    /// Shared by the threads while they read from the Library.
    reading: RwLock<()>,
}

/// A thread with its own connection. It makes runs of the ranges in the order it is asked.
struct Collector {
    ask: Sender<(u32, Range)>,
    told: Receiver<Told>,
}

/// Ranges that wait at each collector, or were made into runs while a segment was written.
const AHEAD: usize = 4;

impl Collector {
    fn start<'scope>(
        scope: &'scope thread::Scope<'scope, '_>,
        path: &str,
        run_bytes: usize,
        orders: &Arc<Orders>,
    ) -> std::io::Result<Self> {
        let (ask, asked) = channel::<(u32, Range)>();
        let (tell, told) = channel();
        let (path, orders) = (path.to_owned(), Arc::clone(orders));
        thread::Builder::new()
            .name("podlist-index".into())
            .spawn_scoped(scope, move || {
                let conn = connect(&path);
                let mut runs = Runs::new(&path, run_bytes);
                for (round, range) in asked {
                    let end = match &conn {
                        Ok(conn) => {
                            runs.collect(conn, range, &orders, round, &mut |part| tell.send(part))
                        }
                        Err(e) => Err(unknown(&e.to_string())),
                    };
                    if tell.send(end.unwrap_or_else(Told::Failed)).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self { ask, told })
    }
}

/// Makes runs of Episodes that are added in order.
struct Runs {
    trigrams: Trigrams,
    run: Run,
    /// Episodes in the run that waited.
    waiting: usize,
    most: usize,
    spill: Spill,
}

impl Runs {
    fn new(library: &str, most: usize) -> Self {
        Self {
            trigrams: Trigrams::new(),
            run: Run::default(),
            waiting: 0,
            most,
            spill: Spill::new(library),
        }
    }

    fn collect(
        &mut self,
        conn: &Connection,
        (mut after, last): Range,
        orders: &Orders,
        round: u32,
        tell: &mut dyn FnMut(Told) -> Result<(), std::sync::mpsc::SendError<Told>>,
    ) -> Result<Told, StorageError> {
        self.run.clear();
        self.waiting = 0;
        let mut changes = None;
        loop {
            if orders.round.load(Ordering::Relaxed) != round {
                return Ok(Told::Changed);
            }
            let read = {
                let _reading = orders
                    .reading
                    .read()
                    .unwrap_or_else(PoisonError::into_inner);
                read(conn, (after, last), &mut self.trigrams)?
            };
            if *changes.get_or_insert(read.changes) != read.changes {
                return Ok(Told::Changed);
            }
            let Some(chunk) = read.chunk else {
                if self.waiting > 0 {
                    let _ = tell(Told::Part(self.finish(after, read.changes)?));
                }
                return Ok(Told::Unusual(read.last));
            };
            self.run.add(&chunk);
            self.waiting += read.waiting;
            let all = read.waiting < CHUNK as usize || read.last == last;
            after = if all { last } else { read.last };
            let ends = all || orders.stop.load(Ordering::Relaxed);
            if self.waiting > 0 && (ends || self.run.size() >= self.most) {
                let _ = tell(Told::Part(self.finish(after, read.changes)?));
            }
            // If nobody listens any more, the round has changed.
            let _ = tell(Told::Reading);
            if ends {
                return Ok(Told::Done);
            }
        }
    }

    /// Store the run, which has everything up to `last`, and begin another one.
    fn finish(&mut self, last: i64, changes: i64) -> std::io::Result<Part> {
        let waiting = std::mem::take(&mut self.waiting);
        self.spill.add(&mut self.run, waiting, last, changes)
    }
}

fn connect(path: &str) -> rusqlite::Result<Connection> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    // Everything is read once and in order, so a cache doesn't help.
    conn.execute_batch("PRAGMA busy_timeout = 5000; PRAGMA cache_size = -256;")?;
    Ok(conn)
}

/// Half the cores, and fewer where a screen must stay smooth on a small battery.
fn threads() -> usize {
    let most = if cfg!(any(target_os = "ios", target_os = "android")) {
        2
    } else {
        4
    };
    thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, most))
}

/// Told how many Episodes were indexed since the last call, often 0. Returns whether to go on.
type Progress<'a> = &'a mut dyn FnMut(usize) -> bool;

struct Build<'a> {
    /// A connection of its own. FTS5 notices that another connection changed its tables, but
    /// not that its own did.
    db: LocalDatabase,
    /// Reads the pages of runs that are merged.
    pages: Connection,
    log: Log,
    path: String,
    owner: i64,
    started: Instant,
    /// For the next segment.
    next: i64,
    progress: Progress<'a>,
    limits: Limits,
    stopping: bool,
    orders: Arc<Orders>,
    /// The import that this follows.
    import: Option<&'a Importing>,
}

/// What a build that follows an import can ask for next.
enum Next {
    Range(i64),
    /// Too few wait so far.
    NotYet,
    Nothing,
}

impl LocalDatabase {
    /// Index every Episode that waits, until `progress` returns false. What was indexed by then
    /// stays, and the next call goes on from there. Other connections can write meanwhile.
    pub fn index_search(&mut self, progress: Progress<'_>) -> Result<(), StorageError> {
        #[cfg(feature = "sync")]
        if !self.restore_native_indexes(progress)? {
            return Ok(());
        }
        match self.index_waiting(progress, LIMITS) {
            Ok(()) | Err(End::Stopped) => Ok(()),
            Err(End::Failed(e)) => Err(e),
        }
    }

    /// Index what an import saves while it goes on, until that is done. The text was just
    /// written, so the system still has it in memory. Reading all of it again afterwards takes about
    /// as long as the import.
    ///
    /// `shared` if the import uses the connection of an app that browses and edits with it.
    ///
    /// The newest Episodes are left to [`Self::index_search`], so there is always one that waits:
    /// native clients take a Library back as soon as none does.
    #[cfg(feature = "sync")]
    pub(crate) fn index_import(
        &mut self,
        import: &Importing,
        shared: bool,
        progress: Progress<'_>,
    ) -> Result<(), StorageError> {
        let limits = if shared {
            WHILE_SHARING
        } else {
            WHILE_IMPORTING
        };
        match self.follow_import(import, progress, limits) {
            Ok(()) | Err(End::Stopped) => Ok(()),
            Err(End::Failed(e)) => Err(e),
        }
    }

    #[cfg(feature = "sync")]
    fn follow_import(
        &mut self,
        import: &Importing,
        progress: Progress<'_>,
        limits: Limits,
    ) -> Result<(), End> {
        // This one only counts what waits.
        self.conn.pragma_update(None, "cache_size", -256)?;
        while !import.is_done() {
            if !progress(0) {
                return Err(End::Stopped);
            }
            if !self.waits(limits.fewest)? {
                thread::sleep(POLL);
                continue;
            }
            // The table exists since the Library was made, so this is the same for all of the import.
            let Some(db) = self.indexable()? else {
                return Ok(());
            };
            let alone = import.alone();
            let mut build = Build::start(db, &mut *progress, limits)?;
            build.import = Some(import);
            build.clean()?;
            drop(alone);
            while let Some(last) = build.add_runs()? {
                let _alone = import.alone();
                self.index_small(last, &mut *build.progress)?;
            }
        }
        Ok(())
    }

    /// Whether at least this many Episodes wait.
    fn waits(&self, fewest: i64) -> rusqlite::Result<bool> {
        self.conn
            .prepare_cached("SELECT EXISTS(SELECT 1 FROM episode_search_pending LIMIT 1 OFFSET ?)")?
            .query_row([fewest - 1], |r| r.get(0))
    }

    fn index_waiting(&mut self, progress: Progress<'_>, limits: Limits) -> Result<(), End> {
        if let Some(db) = self.indexable()?
            && (self.waits(limits.fewest)? || needs_care(&self.conn, limits)?)
        {
            let mut build = Build::start(db, &mut *progress, limits)?;
            build.clean()?;
            while self.waits(limits.fewest)? {
                if let Some(last) = build.add_runs()? {
                    self.index_small(last, &mut *build.progress)?;
                }
            }
            build.merge_runs(limits.runs)?;
            build.settle()?;
        }
        self.index_small(i64::MAX, progress)
    }

    /// With FTS5, up to and including the Episode at rowid `last`.
    fn index_small(&mut self, last: i64, progress: Progress<'_>) -> Result<(), End> {
        loop {
            let first: Option<i64> = self.conn.query_row(
                "SELECT min(episode_rowid) FROM episode_search_pending",
                [],
                |r| r.get(0),
            )?;
            if first.is_none_or(|first| first > last) {
                return Ok(());
            }
            if !progress(self.index_pending_episodes(SMALL_BATCH)?) {
                return Err(End::Stopped);
            }
            thread::yield_now();
        }
    }

    /// Another connection to this Library, if its index has the shape that this code can write.
    fn indexable(&self) -> Result<Option<Self>, StorageError> {
        let sql: Option<String> = self
            .conn
            .query_row(
                "SELECT sql FROM sqlite_schema WHERE name = 'episode_search' AND NOT EXISTS (
                    SELECT 1 FROM episode_search_config
                    WHERE k = 'secure-delete' OR (k = 'version' AND v <> 4))",
                [],
                |r| r.get(0),
            )
            .optional()?;
        let shape = |sql: String| sql.split_whitespace().collect::<String>().to_lowercase();
        match sql.map(shape) {
            Some(shape) if shape.ends_with(SHAPE) => self.reopen(),
            _ => Ok(None),
        }
    }
}

fn structure(conn: &Connection) -> Result<Structure, StorageError> {
    let record: Vec<u8> = conn
        .prepare_cached("SELECT block FROM episode_search_data WHERE id = 10")?
        .query_row([], |r| r.get(0))?;
    Structure::parse(&record).ok_or_else(|| unknown("list of segments"))
}

fn save_structure(conn: &Connection, structure: &Structure) -> rusqlite::Result<()> {
    conn.prepare_cached("UPDATE episode_search_data SET block = ? WHERE id = 10")?
        .execute([structure.record()])?;
    Ok(())
}

/// Episodes in the index, and trigrams of each column.
fn add_totals(conn: &Connection, new: [u64; 3]) -> Result<(), StorageError> {
    let record: Vec<u8> = conn
        .prepare_cached("SELECT block FROM episode_search_data WHERE id = 1")?
        .query_row([], |r| r.get(0))?;
    let (mut rest, mut out) = (record.as_slice(), Vec::new());
    for new in new {
        let mut total = 0;
        // It is empty until something is indexed.
        if !rest.is_empty() {
            let (value, len) = segment::varint(rest).ok_or_else(|| unknown("totals"))?;
            (total, rest) = (value, &rest[len..]);
        }
        segment::put_varint(&mut out, total + new);
    }
    conn.prepare_cached("UPDATE episode_search_data SET block = ? WHERE id = 1")?
        .execute([out])?;
    Ok(())
}

/// A segment of ours that has rows but isn't part of the index: an unfinished one, or one that
/// was merged.
fn leftover(conn: &Connection) -> Result<Option<i64>, StorageError> {
    let index = structure(conn)?;
    let mut next = conn.prepare_cached(
        "SELECT id >> 37 FROM episode_search_data WHERE id >= ? AND id < ? ORDER BY id LIMIT 1",
    )?;
    let mut from = *OURS.start();
    loop {
        let found: Option<i64> = next
            .query_row([first_id(from), first_id(OURS.end() + 1)], |r| r.get(0))
            .optional()?;
        match found {
            Some(id) if index.segments().any(|s| s.id == id) => from = id + 1,
            found => return Ok(found),
        }
    }
}

/// Whether an earlier build left something to do besides waiting Episodes.
fn needs_care(conn: &Connection, limits: Limits) -> Result<bool, StorageError> {
    let index = structure(conn)?;
    Ok(index.to_merge(&OURS, limits.runs).is_some()
        || index.settled(&OURS).is_some()
        || leftover(conn)?.is_some())
}

impl<'a> Build<'a> {
    fn start(db: LocalDatabase, progress: Progress<'a>, limits: Limits) -> Result<Self, End> {
        // It only ever adds rows at the end, so a cache is of little use.
        db.conn
            .execute_batch("PRAGMA wal_autocheckpoint = 4096; PRAGMA cache_size = -256;")?;
        let path = db.conn.path().unwrap_or_default().to_owned();
        let owner = db.write(|conn| {
            Ok(conn.query_row(
                "UPDATE episode_search_build SET owner = owner + 1 RETURNING owner",
                [],
                |r| r.get(0),
            )?)
        })?;
        let newest = structure(&db.conn)?
            .segments()
            .map(|s| s.id)
            .filter(|id| OURS.contains(id))
            .max();
        Ok(Self {
            next: newest.map_or(*OURS.start(), |id| id + 1),
            pages: connect(&path)?,
            log: Log::open(&db.conn, &path, limits.log)?,
            db,
            path,
            owner,
            started: Instant::now(),
            progress,
            limits,
            stopping: false,
            orders: Arc::default(),
            import: None,
        })
    }

    fn report(&mut self, indexed: usize) {
        self.stopping |= !(self.progress)(indexed);
        self.orders.stop.store(self.stopping, Ordering::Relaxed);
    }

    /// One short transaction, if no other build took over.
    fn write<T>(
        &self,
        work: impl FnOnce(&Connection) -> Result<T, StorageError>,
    ) -> Result<T, End> {
        turns::give_way();
        let done = self.db.write(|conn| {
            let owner: i64 = conn
                .prepare_cached("SELECT owner FROM episode_search_build")?
                .query_row([], |r| r.get(0))?;
            (owner == self.owner).then(|| work(conn)).transpose()
        })?;
        done.ok_or(End::Stopped)
    }

    /// Delete the rows of segments that aren't part of the index.
    fn clean(&mut self) -> Result<(), End> {
        while let Some(id) = leftover(&self.db.conn)? {
            // The pages last, because `leftover` looks for them.
            for sql in [
                "DELETE FROM episode_search_idx WHERE (segid, term) IN
                    (SELECT segid, term FROM episode_search_idx WHERE segid = ?1 LIMIT 1024)
                    AND ?2 > 0 AND ?3 > 0",
                "DELETE FROM episode_search_data WHERE id IN
                    (SELECT id FROM episode_search_data WHERE id >= ?2 AND id < ?3 LIMIT 1024)
                    AND ?1 > 0",
            ] {
                let rows = params![id, first_id(id), first_id(id + 1)];
                while self.write(|conn| Ok(conn.prepare_cached(sql)?.execute(rows)?))? > 0 {
                    self.report(0);
                    if self.stopping {
                        return Err(End::Stopped);
                    }
                }
            }
        }
        Ok(())
    }

    /// An id that no row uses, given that [`Self::clean`] ran since anything was given up.
    fn new_segment(&mut self) -> Result<SegmentWriter, End> {
        let index = structure(&self.db.conn)?;
        let used = |id| index.segments().any(|s| s.id == id);
        if !OURS.contains(&self.next) || used(self.next) {
            self.next = OURS
                .into_iter()
                .find(|&id| !used(id))
                .ok_or_else(|| unknown("number of segments"))?;
        }
        self.next += 1;
        Ok(SegmentWriter::new(self.next - 1))
    }

    /// Write the finished rows of a segment, if there are at least `fewest` pages.
    fn store(&mut self, segment: &mut SegmentWriter, id: i64, fewest: usize) -> Result<(), End> {
        while segment.blocks.len() >= fewest.max(1) {
            let rest = segment.blocks.split_off(segment.blocks.len().min(BLOCKS));
            let blocks = std::mem::replace(&mut segment.blocks, rest);
            let splits = std::mem::take(&mut segment.splits);
            self.write(|conn| {
                let mut add = conn
                    .prepare_cached("INSERT INTO episode_search_data(id, block) VALUES (?, ?)")?;
                for (id, block) in &blocks {
                    add.execute(params![id, block])?;
                }
                let mut add = conn.prepare_cached(
                    "INSERT INTO episode_search_idx(segid, term, pgno) VALUES (?, ?, ?)",
                )?;
                for (term, page) in &splits {
                    add.execute(params![id, term, page])?;
                }
                Ok(())
            })?;
            self.log.keep_short(&self.orders.reading)?;
            self.report(0);
        }
        Ok(())
    }

    /// The end of the range of at most `rows` waiting Episodes that starts after this rowid.
    fn range(&self, after: i64, rows: i64) -> rusqlite::Result<Option<i64>> {
        self.db
            .conn
            .prepare_cached(
                "SELECT max(episode_rowid) FROM (SELECT episode_rowid FROM episode_search_pending
                 WHERE episode_rowid > ? ORDER BY episode_rowid LIMIT ?)",
            )?
            .query_row([after, rows], |r| r.get(0))
    }

    /// The end of the next range after this rowid.
    fn next(&self, after: i64, rows: i64) -> rusqlite::Result<Next> {
        let Some(import) = self.import else {
            return Ok(self.range(after, rows)?.map_or(Next::Nothing, Next::Range));
        };
        if import.is_done() {
            return Ok(Next::Nothing);
        }
        // Only whole runs, and never the last Episode.
        let beyond: Option<i64> = self
            .db
            .conn
            .prepare_cached(
                "SELECT episode_rowid FROM episode_search_pending
                 WHERE episode_rowid > ? ORDER BY episode_rowid LIMIT 1 OFFSET ?",
            )?
            .query_row([after, rows], |r| r.get(0))
            .optional()?;
        Ok(beyond.map_or(Next::NotYet, |beyond| Next::Range(beyond - 1)))
    }

    /// Index what waits in runs. Returns early with the last rowid of Episodes that FTS5 has to
    /// index first: their text isn't UTF-8, or keeps changing.
    fn add_runs(&mut self) -> Result<Option<i64>, End> {
        thread::scope(|scope| {
            let threads = threads().min(self.limits.threads);
            let collectors: Vec<Collector> = (0..threads)
                .map(|_| Collector::start(scope, &self.path, self.limits.run_bytes, &self.orders))
                .collect::<Result<_, _>>()?;
            let done = self.add_parts(&collectors);
            // Whatever they still do isn't needed.
            self.orders.round.fetch_add(1, Ordering::Relaxed);
            done
        })
    }

    fn add_parts(&mut self, collectors: &[Collector]) -> Result<Option<i64>, End> {
        let mut turns = collectors.iter().cycle();
        let mut asked: VecDeque<&Collector> = VecDeque::new();
        // The parts hold what waits after `start`, and more is asked for after `next`.
        let mut start = i64::MIN;
        let mut next = Some(start);
        let (mut parts, mut began, mut shorter) = (Vec::<Part>::new(), Instant::now(), 1_u32);
        let (mut made, mut dropped) = (0, 0);
        loop {
            while asked.len() < collectors.len() * AHEAD
                && let Some(after) = next
            {
                // Smaller after a change, so that the next one is less likely to come in between.
                let rows = ((self.limits.run_rows)(made) >> (2 * dropped)).max(1);
                next = match self.next(after, rows)? {
                    Next::Range(last) => Some(last),
                    Next::Nothing => None,
                    Next::NotYet => break,
                };
                if let (Some(last), Some(collector)) = (next, turns.next()) {
                    let round = self.orders.round.load(Ordering::Relaxed);
                    // A collector only ends early if this end hangs up.
                    let _ = collector.ask.send((round, (after, last)));
                    asked.push_back(collector);
                    made += 1;
                }
            }
            let idle = asked.is_empty();
            let told = match asked.front() {
                Some(collector) => collector.told.recv(),
                None if next.is_none() && parts.is_empty() => return Ok(None),
                None => Ok(Told::Reading),
            };
            let mut unusual = None;
            let mut kept = true;
            match told.map_err(|_| unknown("end of a thread"))? {
                Told::Reading => {
                    if idle && next.is_some() {
                        // The import has yet to save enough.
                        thread::sleep(POLL);
                    }
                    let alone = self.import.map(Importing::try_alone);
                    if !matches!(alone, Some(None)) {
                        self.log.keep_short(&self.orders.reading)?;
                    }
                    drop(alone);
                    self.report(0);
                    if !self.stopping && !idle {
                        continue;
                    }
                }
                Told::Part(part) => {
                    kept = parts.first().is_none_or(|p| p.changes == part.changes);
                    parts.push(part);
                }
                Told::Done => _ = asked.pop_front(),
                Told::Changed => {
                    asked.pop_front();
                    kept = false;
                }
                Told::Unusual(last) => {
                    asked.pop_front();
                    unusual = Some(last);
                }
                Told::Failed(e) => return Err(e.into()),
            }
            let all = asked.is_empty() && (next.is_none() || self.stopping);
            let wait = (self.limits.wait)(began - self.started) / shorter;
            let full = began.elapsed() >= wait || parts.len() >= MOST_PARTS;
            let must = all || self.stopping || unusual.is_some();
            // If only the time has come, there is still more to collect until it can write.
            let alone = match self.import {
                Some(import) if must => Some(import.alone()),
                Some(import) => import.try_alone(),
                None => None,
            };
            let can = alone.is_some() || self.import.is_none();
            if kept && !parts.is_empty() && (must || full && can) {
                // All of it would take too long when stopping, but nothing would never get done.
                let few = if self.stopping { 1 } else { parts.len() };
                let mut added = self.add_segment_of(&parts[..few], start)?;
                if added.is_none() {
                    added = self.add_segment_of(&parts[..1], start)?;
                }
                kept = added == Some(true);
                if kept {
                    (start, dropped) = (parts[parts.len() - 1].last, 0);
                    parts.clear();
                    began = Instant::now();
                }
                if self.stopping {
                    return Err(End::Stopped);
                }
            }
            if self.stopping && (!kept || all || unusual.is_some()) {
                return Err(End::Stopped);
            }
            if kept && unusual.is_some() {
                return Ok(unusual);
            }
            if !kept {
                // Their text may be out of date.
                self.orders.round.fetch_add(1, Ordering::Relaxed);
                for collector in asked.drain(..) {
                    while let Ok(Told::Reading | Told::Part(_)) = collector.told.recv() {}
                }
                self.clean()?;
                parts.clear();
                // Less is lost if there are more changes.
                shorter = shorter.saturating_mul(8);
                began = Instant::now();
                (next, dropped) = (Some(start), dropped + 1);
                if dropped > 3 {
                    return Ok(match self.next(start, CHUNK)? {
                        Next::Range(last) => Some(last),
                        Next::NotYet | Next::Nothing => None,
                    });
                }
            }
        }
    }

    /// Add these parts as one segment. False if their text has changed. `None` if it was told to
    /// stop before that was done, and there is more than one.
    fn add_segment_of(&mut self, parts: &[Part], after: i64) -> Result<Option<bool>, End> {
        let mut writer = self.new_segment()?;
        let id = self.next - 1;
        let mut lists = Lists::of(parts)?;
        let (mut term, mut added) = (None, Some(()));
        while lists.next(|key, first, deltas| {
            if term != Some(key) {
                writer.term(postings::text(key).as_bytes());
                term = Some(key);
            }
            added = writer.rowids(first, deltas);
        })? {
            added.ok_or_else(|| unknown("order of Episodes"))?;
            self.store(&mut writer, id, BLOCKS)?;
            if self.stopping && parts.len() > 1 {
                return Ok(None);
            }
        }
        self.add_segment(writer, id, parts, after).map(Some)
    }

    /// Make a segment part of the index, unless the text of its Episodes changed meanwhile.
    fn add_segment(
        &mut self,
        mut writer: SegmentWriter,
        id: i64,
        parts: &[Part],
        after: i64,
    ) -> Result<bool, End> {
        let Some(end) = parts.last() else {
            return Ok(true);
        };
        let waiting: usize = parts.iter().map(|p| p.waiting).sum();
        let pages = writer.finish();
        self.store(&mut writer, id, 1)?;
        let added = self.write(|conn| {
            let range = [after, end.last];
            let (still, others): (i64, bool) = conn.query_row(
                "SELECT (SELECT count(*) FROM episode_search_pending
                         WHERE episode_rowid > ?1 AND episode_rowid <= ?2),
                    EXISTS (SELECT 1 FROM episode_search_pending WHERE episode_rowid <= ?1)
                    OR EXISTS (SELECT 1 FROM episode_search_pending WHERE episode_rowid > ?2)",
                range,
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            if still != waiting as i64 || changes(conn)? != end.changes {
                return Ok(false);
            }
            if others {
                conn.execute(
                    "DELETE FROM episode_search_pending
                     WHERE episode_rowid > ? AND episode_rowid <= ?",
                    range,
                )?;
            } else {
                // SQLite then doesn't look at each row, so edits wait less.
                conn.execute("DELETE FROM episode_search_pending", [])?;
            }
            if pages > 0 {
                let mut index = structure(conn)?;
                index.add_newest(
                    &OURS,
                    Segment {
                        id,
                        first: 1,
                        last: pages,
                    },
                );
                save_structure(conn, &index)?;
            }
            add_totals(
                conn,
                [0, 1, 2].map(|i| parts.iter().map(|p| p.totals[i]).sum()),
            )?;
            Ok(true)
        })?;
        if added {
            self.report(waiting);
            if !self.stopping {
                self.merge_runs(MOST_WAITING_RUNS)?;
            }
        }
        Ok(added)
    }

    /// Merge until at most `most` runs are next to each other.
    fn merge_runs(&mut self, most: usize) -> Result<(), End> {
        while let Some(runs) = structure(&self.db.conn)?.to_merge(&OURS, most) {
            let merged = self.merge(&runs)?;
            self.clean()?;
            if !merged {
                break; // It works without.
            }
        }
        Ok(())
    }

    /// Returns whether one segment took the place of `runs`, which are in order and next to each
    /// other. They stay as they are if FTS5 changed them meanwhile.
    fn merge(&mut self, runs: &[Segment]) -> Result<bool, End> {
        let mut writer = self.new_segment()?;
        let id = self.next - 1;
        let mut cursors: Vec<Cursor> = runs.iter().map(|&run| Cursor::new(run)).collect();
        for cursor in &mut cursors {
            cursor.has_term = matches!(cursor.next(&self.pages)?, Some(Item::Term));
        }
        let mut term = Vec::new();
        loop {
            let terms = cursors.iter().filter(|c| c.has_term);
            let Some(least) = terms.map(|c| c.reader.term()).min() else {
                break;
            };
            term.clear();
            term.extend(least);
            writer.term(&term);
            for cursor in &mut cursors {
                if !cursor.has_term || cursor.reader.term() != term {
                    continue;
                }
                cursor.has_term = loop {
                    match cursor.next(&self.pages)? {
                        Some(Item::Rowids(first, deltas)) => {
                            if writer.rowids(first, deltas).is_none() {
                                return Ok(false);
                            }
                        }
                        Some(Item::Term) => break true,
                        None => break false,
                    }
                };
            }
            self.store(&mut writer, id, BLOCKS)?;
            if self.stopping {
                return Err(End::Stopped);
            }
        }
        if cursors.iter().any(|c| c.torn) {
            return Ok(false);
        }
        let last = writer.finish();
        self.store(&mut writer, id, 1)?;
        self.write(|conn| {
            let mut index = structure(conn)?;
            let merged = index.replace(&OURS, runs, Segment { id, first: 1, last });
            if merged {
                save_structure(conn, &index)?;
            }
            Ok(merged)
        })
    }

    /// Leave the levels as FTS5 would, now that no more runs come.
    fn settle(&mut self) -> Result<(), End> {
        self.write(|conn| {
            if let Some(index) = structure(conn)?.settled(&OURS) {
                save_structure(conn, &index)?;
            }
            Ok(())
        })
    }
}

/// Goes through a run while it is merged.
struct Cursor {
    run: Segment,
    reader: SegmentReader,
    next_page: i64,
    pages: VecDeque<Vec<u8>>,
    has_term: bool,
    /// A page was missing or unreadable, because FTS5 merged the run meanwhile.
    torn: bool,
}

impl Cursor {
    /// Read at once. A longer transaction would keep the log from being reused.
    const PAGES: i64 = 16;

    fn new(run: Segment) -> Self {
        Self {
            run,
            reader: SegmentReader::default(),
            next_page: run.first,
            pages: VecDeque::new(),
            has_term: false,
            torn: false,
        }
    }

    fn next(&mut self, conn: &Connection) -> rusqlite::Result<Option<Item<'_>>> {
        while self.reader.at_end() {
            if self.pages.is_empty() && self.next_page <= self.run.last {
                let last = self.run.last.min(self.next_page + Self::PAGES - 1);
                let first = first_id(self.run.id);
                let mut stmt = conn.prepare_cached(
                    "SELECT block FROM episode_search_data WHERE id BETWEEN ? AND ? ORDER BY id",
                )?;
                let rows = stmt.query_map([first + self.next_page, first + last], |r| r.get(0))?;
                self.pages = rows.collect::<Result<_, _>>()?;
                self.torn |= self.pages.len() as i64 != last - self.next_page + 1;
                self.next_page = last + 1;
            }
            match self.pages.pop_front() {
                Some(page) if !self.torn => self.torn |= self.reader.load(page).is_none(),
                _ => return Ok(None),
            }
        }
        if self.torn {
            return Ok(None);
        }
        let item = self.reader.next();
        self.torn |= item.is_none();
        Ok(item)
    }
}
