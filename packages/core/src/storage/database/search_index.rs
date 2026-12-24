//! Builds the search index of the Episodes that wait for it.
//!
//! FTS5 indexes one Episode after another on one thread, and merges what it wrote again and
//! again. Most of a large Library waits at the same time, after its first import. So threads read
//! the text and collect the trigrams, and one connection writes them as finished FTS5 segments,
//! to the tables where FTS5 keeps its own. The result is an ordinary index: FTS5 searches it,
//! updates it and merges it, and earlier versions of this app and other clients can too.
//!
//! - **A run** is made of consecutive Episodes, as many as fit in its memory.
//! - **A segment** holds the runs of up to a few seconds, because a search takes longer the more
//!   segments there are. Until then they wait in a file without a name, which goes when the process does.
//!   The segment's pages are written first, a few at a time, and mean nothing to anyone yet. One
//!   last transaction adds the segment to the index and takes its Episodes off the waiting list.
//!   If the process is killed, only the segment it was working on is lost.
//! - **Changes meanwhile:** triggers count every change to the text of an Episode that waits. The
//!   threads read that count with the text. If it is another one when the segment is added, that
//!   is dropped and made again.
//! - **One at a time:** starting takes over `episode_search_build`. Whoever had it before finds out
//!   in its next transaction and stops.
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
use spill::{Part, Spill};
use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread;
use std::time::{Duration, Instant};

/// Episodes that FTS5 indexes in one transaction. An edit may have to wait for one.
const SMALL_BATCH: u32 = 64;
/// Episodes that a thread reads at once.
const CHUNK: i64 = 128;
/// Rows of the index's tables written in one transaction.
const BLOCKS: usize = 256;
/// Runs that may wait for the merge. FTS5 stops at 64 levels, and each run has its own.
const MOST_WAITING_RUNS: usize = 40;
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
    /// Memory for the lists of one run.
    run_bytes: usize,
    /// Episodes in one run, given how many runs were made before.
    run_rows: fn(u32) -> usize,
    /// Runs that searches may have to look in.
    runs: usize,
    /// How long runs may wait in a file for others to share a segment with, given the time spent
    /// so far. A search takes longer the more segments there are, but a kill costs one.
    wait: fn(Duration) -> Duration,
}

const LIMITS: Limits = Limits {
    fewest: 2_000,
    run_bytes: 16 << 20,
    // Few at first, so that a process that is always killed at once gets on too. Not too many
    // when the lists are short, so that stopping is quick.
    run_rows: |made| 1_024 << made.min(4),
    runs: 4,
    // No more than was spent before, so that a process that is always killed soon gets on too.
    wait: |spent| spent.min(Duration::from_secs(5)),
};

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
    /// Episodes that waited.
    waiting: usize,
    /// `None` if FTS5 has to index these.
    chunk: Option<Chunk>,
}

fn changes(conn: &Connection) -> rusqlite::Result<i64> {
    conn.prepare_cached("SELECT changes FROM episode_search_build")?
        .query_row([], |r| r.get(0))
}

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
         WHERE p.episode_rowid > ? AND p.episode_rowid <= ? ORDER BY p.episode_rowid",
    )?;
    let mut rows = stmt.query([after, last])?;
    let (mut waiting, mut known) = (0, true);
    while let Some(row) = rows.next()? {
        waiting += 1;
        let (title, notes) = (row.get_ref(1)?, row.get_ref(2)?);
        if title == rusqlite::types::ValueRef::Null {
            continue; // The Episode is gone.
        }
        let rowid = row.get(0)?;
        match (title.as_str(), notes.as_str()) {
            // No client gives an Episode a rowid below 1, and differences between them could overflow.
            (Ok(title), Ok(notes)) if known && rowid > 0 => trigrams.add(rowid, [title, notes]),
            // FTS5 has its own way to read what isn't UTF-8.
            _ => known = false,
        }
    }
    let chunk = trigrams.finish();
    Ok(Read {
        changes,
        waiting,
        chunk: known.then_some(chunk),
    })
}

/// A thread with its own connection. It answers in the order it is asked.
struct Reader {
    ask: SyncSender<Range>,
    answer: Receiver<rusqlite::Result<Read>>,
}

/// Ranges that wait at each reader.
const AHEAD: usize = 2;

impl Reader {
    fn start<'scope>(
        scope: &'scope thread::Scope<'scope, '_>,
        path: &str,
    ) -> std::io::Result<Self> {
        let (ask, asked) = sync_channel::<Range>(AHEAD);
        let (answers, answer) = sync_channel(AHEAD);
        let path = path.to_owned();
        thread::Builder::new()
            .name("podlist-index".into())
            .spawn_scoped(scope, move || {
                let conn = connect(&path);
                let mut trigrams = Trigrams::new();
                for range in asked {
                    let read = match &conn {
                        Ok(conn) => read(conn, range, &mut trigrams),
                        Err(e) => Err(rusqlite::Error::UserFunctionError(e.to_string().into())),
                    };
                    if answers.send(read).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self { ask, answer })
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
    path: String,
    owner: i64,
    started: Instant,
    /// For the next segment.
    next: i64,
    progress: Progress<'a>,
    limits: Limits,
    stopping: bool,
}

impl LocalDatabase {
    /// Index every Episode that waits, until `progress` returns false. What was indexed by then
    /// stays, and the next call goes on from there. Other connections can write meanwhile.
    pub fn index_search(&mut self, progress: Progress<'_>) -> Result<(), StorageError> {
        #[cfg(feature = "sync")]
        if !self.restore_native_indexes(progress)? {
            return Ok(());
        }
        match self.index_waiting(&mut *progress, LIMITS) {
            Ok(()) => {}
            Err(End::Stopped) => return Ok(()),
            Err(End::Failed(e)) => return Err(e),
        }
        #[cfg(feature = "sync")]
        self.index_lengths(progress)?;
        Ok(())
    }

    fn index_waiting(&mut self, progress: Progress<'_>, limits: Limits) -> Result<(), End> {
        if let Some(db) = self.indexable()? {
            let many = |db: &Self| {
                db.conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM episode_search_pending LIMIT 1 OFFSET ?)",
                    [limits.fewest - 1],
                    |r| r.get::<_, bool>(0),
                )
            };
            if many(self)? || needs_care(&self.conn, limits)? {
                let mut build = Build::start(db, &mut *progress, limits)?;
                build.clean()?;
                while many(self)? {
                    if let Some(last) = build.add_runs()? {
                        self.index_small(last, &mut *build.progress)?;
                    }
                }
                build.merge_runs(limits.runs)?;
                build.settle()?;
            }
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
        db.conn.execute_batch("PRAGMA wal_autocheckpoint = 4096;")?;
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
            db,
            path,
            owner,
            started: Instant::now(),
            progress,
            limits,
            stopping: false,
        })
    }

    fn report(&mut self, indexed: usize) {
        self.stopping |= !(self.progress)(indexed);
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
            self.report(0);
        }
        Ok(())
    }

    /// The end of the range of waiting Episodes that starts after this rowid.
    fn range(&self, after: i64) -> rusqlite::Result<Option<i64>> {
        self.db
            .conn
            .prepare_cached(
                "SELECT max(episode_rowid) FROM (SELECT episode_rowid FROM episode_search_pending
                 WHERE episode_rowid > ? ORDER BY episode_rowid LIMIT ?)",
            )?
            .query_row([after, CHUNK], |r| r.get(0))
    }

    /// Index what waits in runs. Returns early with the last rowid of Episodes that FTS5 has to
    /// index first: their text isn't UTF-8, or keeps changing.
    fn add_runs(&mut self) -> Result<Option<i64>, End> {
        thread::scope(|scope| {
            let path = self.path.clone();
            let readers: Vec<Reader> = (0..threads())
                .map(|_| Reader::start(scope, &path))
                .collect::<Result<_, _>>()?;
            self.read_runs(&readers)
        })
    }

    fn read_runs(&mut self, readers: &[Reader]) -> Result<Option<i64>, End> {
        let mut turns = (0..readers.len()).cycle();
        let mut asked: VecDeque<(&Reader, Range)> = VecDeque::new();
        // The run holds what waits after `start`, and more is asked for after `next`.
        let mut start = i64::MIN;
        let mut next = Some(start);
        let (mut run, mut waiting, mut changes) = (Run::default(), 0, 0);
        // Runs before it that go into the same segment.
        let (mut spill, mut began, mut spills) = (Spill::default(), Instant::now(), true);
        let (mut made, mut dropped) = (0, 0);
        loop {
            while asked.len() < readers.len() * AHEAD
                && let Some(after) = next
            {
                next = self.range(after)?;
                if let (Some(last), Some(turn)) = (next, turns.next()) {
                    let reader = &readers[turn];
                    // A reader only ends early if this end hangs up.
                    let _ = reader.ask.send((after, last));
                    asked.push_back((reader, (after, last)));
                }
            }
            let Some((reader, (after, last))) = asked.pop_front() else {
                break;
            };
            let read = reader
                .answer
                .recv()
                .map_err(|_| unknown("end of a thread"))??;
            if waiting == 0 && spill.parts.is_empty() {
                (changes, began) = (read.changes, Instant::now());
            }
            let mut kept = read.changes == changes;
            let indexable = read.chunk.is_some();
            if let Some(chunk) = read.chunk.filter(|_| kept) {
                run.add(&chunk);
                waiting += read.waiting;
                self.report(0);
            }
            if self.stopping && !spill.parts.is_empty() {
                // All of it would take too long, but nothing would never get done.
                if kept {
                    self.add_spilled(&spill, 1, changes, start)?;
                }
                return Err(End::Stopped);
            }
            // Smaller after a change, so that the next one is less likely to come in between.
            let Limits {
                run_bytes,
                run_rows,
                wait,
                ..
            } = self.limits;
            let full = run.size() >= run_bytes >> (2 * dropped)
                || waiting >= run_rows(made) >> (2 * dropped);
            let ends = !indexable || self.stopping || asked.is_empty() && next.is_none();
            if kept && (full || ends) && (waiting > 0 || !spill.parts.is_empty()) {
                made += 1;
                let part = Part {
                    waiting: std::mem::take(&mut waiting),
                    last: if indexable { last } else { after },
                    totals: [run.rows as u64, run.tokens[0], run.tokens[1]],
                };
                let goes_on = spills && !ends && began.elapsed() < wait(began - self.started);
                let spilled = (goes_on || !spill.parts.is_empty())
                    && spill.add(&self.path, &mut run, part)?;
                if !(spilled && goes_on) {
                    kept = if spilled {
                        run = Run::default();
                        let kept = self.add_spilled(&spill, spill.parts.len(), changes, start)?;
                        if self.stopping && kept.is_none() {
                            self.add_spilled(&spill, 1, changes, start)?;
                            return Err(End::Stopped);
                        }
                        spill = Spill::default();
                        kept == Some(true)
                    } else {
                        self.add_run(std::mem::take(&mut run), part, changes, start)?
                    };
                    if kept {
                        (start, dropped) = (part.last, 0);
                    }
                }
            }
            if self.stopping {
                return Err(End::Stopped);
            }
            if kept && !indexable {
                return Ok(Some(last));
            }
            if !kept {
                // Its text may be out of date.
                for (reader, _) in asked.drain(..) {
                    let _ = reader.answer.recv();
                }
                self.clean()?;
                (run, waiting) = (Run::default(), 0);
                // Less is lost if there are more changes.
                (spill, spills) = (Spill::default(), false);
                (next, dropped) = (Some(start), dropped + 1);
                if dropped > 3 {
                    return Ok(self.range(start)?);
                }
            }
        }
        Ok(None)
    }

    /// Returns whether it was still up to date.
    fn add_run(
        &mut self,
        mut run: Run,
        part: Part,
        expected: i64,
        after: i64,
    ) -> Result<bool, End> {
        let mut writer = self.new_segment()?;
        let id = self.next - 1;
        for (key, first, pieces) in run.lists() {
            writer.term(postings::text(key).as_bytes());
            let mut added = writer.rowids(first, &[]);
            for deltas in pieces {
                added = added.and_then(|()| writer.deltas(deltas));
            }
            added.ok_or_else(|| unknown("order of Episodes"))?;
            self.store(&mut writer, id, BLOCKS)?;
        }
        drop(run);
        self.add_segment(writer, id, part, expected, after)
    }

    /// Add the first runs that wait in the file as one segment. `None` if it was told to stop
    /// before that was done, and there is more than one.
    fn add_spilled(
        &mut self,
        spill: &Spill,
        count: usize,
        expected: i64,
        after: i64,
    ) -> Result<Option<bool>, End> {
        let mut writer = self.new_segment()?;
        let id = self.next - 1;
        let mut lists = spill.lists(0..count)?;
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
            if self.stopping && count > 1 {
                return Ok(None);
            }
        }
        let parts = &spill.parts[..count];
        let whole = Part {
            waiting: parts.iter().map(|p| p.waiting).sum(),
            last: parts[count - 1].last,
            totals: [0, 1, 2].map(|i| parts.iter().map(|p| p.totals[i]).sum()),
        };
        self.add_segment(writer, id, whole, expected, after)
            .map(Some)
    }

    /// Make a segment part of the index, unless the text of its Episodes changed meanwhile.
    fn add_segment(
        &mut self,
        mut writer: SegmentWriter,
        id: i64,
        part: Part,
        expected: i64,
        after: i64,
    ) -> Result<bool, End> {
        let pages = writer.finish();
        self.store(&mut writer, id, 1)?;
        let added = self.write(|conn| {
            let range = [after, part.last];
            let (still, others): (i64, bool) = conn.query_row(
                "SELECT (SELECT count(*) FROM episode_search_pending
                         WHERE episode_rowid > ?1 AND episode_rowid <= ?2),
                    EXISTS (SELECT 1 FROM episode_search_pending WHERE episode_rowid <= ?1)
                    OR EXISTS (SELECT 1 FROM episode_search_pending WHERE episode_rowid > ?2)",
                range,
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            if still != part.waiting as i64 || changes(conn)? != expected {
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
            add_totals(conn, part.totals)?;
            Ok(true)
        })?;
        if added {
            self.report(part.waiting);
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
