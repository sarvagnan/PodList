//! Reads that go through much of a large Library, shared by several connections.
//!
//! One connection waits for each page before it asks for the next, and compares one row at a
//! time. These connections take parts of the same read in turn. All of them see one version of
//! the Library, and their rows are put in the order that one query would have given.
//!
//! A read that can't be shared, or fails for another reason than being stopped, is left to the
//! caller's own connection.

use super::database::{LocalDatabase, StorageError};
use super::importing;
use super::order::EpisodeListQuery;
use super::provisional;
use crate::domain::mentions;
use crate::domain::types::{PlayedFilter, PodcastFilterMode, ViewSort};
use crate::domain::view_query::{
    self, CompileOptions, ViewQueryInput, episode_candidates, fragments,
};
use memchr::memmem::Finder;
use rusqlite::types::Value as SqlValue;
use rusqlite::{Connection, OpenFlags, Row, Statement, params_from_iter};
use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

const READERS: usize = 8;
const MOST_READERS: usize = 32;
/// Reading takes less if the pages are in memory.
const PATIENCE: Duration = Duration::from_millis(40);
/// Rows below which one connection is done before the others have started.
#[cfg(not(test))]
const LARGE: i64 = 20_000;
#[cfg(test)]
const LARGE: i64 = 3_000;
/// The same, for matches that have to be read to check them.
#[cfg(not(test))]
const COMMON: i64 = 2_000;
#[cfg(test)]
const COMMON: i64 = 300;
/// Rows that one reader takes at a time to look for text.
const PART: i64 = 2_048;
/// Rows after which a reader leaves the rest of its dates to whoever is free.
const SLICE: usize = 8_192;
const SLICES: i64 = 64;

/// An Episode that belongs in a list, in the order of the list. There can be one for each in the
/// Library, so it holds no more than that takes.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Listed {
    place: u64,
    id: String,
}

impl Listed {
    /// From a query that selects `id, published, duration` first.
    fn read(row: &Row, sort: ViewSort) -> rusqlite::Result<Self> {
        const SIGN: u64 = 1 << 63;
        let published = || Ok::<_, rusqlite::Error>(row.get::<_, i64>(1)? as u64 ^ SIGN);
        let duration = || {
            Ok::<_, rusqlite::Error>(row.get::<_, Option<f64>>(2)?.map(|seconds| {
                // The bits of a negative number go the other way. 0 is also -0.
                let bits = (seconds + 0.0).to_bits();
                if bits & SIGN == 0 { bits | SIGN } else { !bits }
            }))
        };
        // Unknown durations are last either way.
        let place = match sort {
            ViewSort::PublishedDesc => !published()?,
            ViewSort::PublishedAsc => published()?,
            ViewSort::DurationAsc => duration()?.unwrap_or(u64::MAX),
            ViewSort::DurationDesc => duration()?.map_or(u64::MAX, |place| !place),
        };
        Ok(Self {
            place,
            id: row.get(0)?,
        })
    }
}

/// What the readers have found, put together while they read. Otherwise the parts and the whole
/// would be in memory at the same time.
struct Found(Mutex<Vec<Listed>>);

impl Found {
    fn add(&self, some: &mut Vec<Listed>) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.append(some);
    }

    fn all(self) -> Vec<Listed> {
        self.0.into_inner().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The same for a list by date, whose parts only have to follow each other. The newest is first.
struct Newest(Mutex<Parts>);

struct Parts {
    ids: Vec<String>,
    /// Dates after this one are in `ids`.
    next: i64,
    /// By their newest date, parts that have to wait for a newer one, and their oldest date.
    early: HashMap<i64, (i64, Vec<String>)>,
}

impl Newest {
    /// Memory that `most` ids would need isn't used before they are there. To grow without it
    /// would take twice as much for a moment.
    fn new(newest: i64, most: usize) -> Self {
        Self(Mutex::new(Parts {
            ids: Vec::with_capacity(most),
            next: newest,
            early: HashMap::new(),
        }))
    }

    fn add(&self, (oldest, newest): (i64, i64), ids: Vec<String>) {
        let mut parts = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let parts = &mut *parts;
        parts.early.insert(newest, (oldest, ids));
        while let Some((oldest, mut ids)) = parts.early.remove(&parts.next) {
            parts.ids.append(&mut ids);
            parts.next = oldest.saturating_sub(1);
        }
    }

    fn all(self) -> Vec<String> {
        let parts = self.0.into_inner().unwrap_or_else(PoisonError::into_inner);
        debug_assert!(parts.early.is_empty());
        parts.ids
    }
}

/// Run `work` on every reader until all have returned. `None` if this read can't be shared.
/// `prepare` runs on the caller's connection, and sees the version that the readers do.
fn on_readers<P: Sync, T: Send>(
    conn: &Connection,
    prepare: impl Fn(&Connection) -> rusqlite::Result<P>,
    work: impl Fn(&P, &Connection, &Stop) -> rusqlite::Result<T> + Sync,
) -> rusqlite::Result<Option<(P, Vec<T>)>> {
    // A database in memory has no path. In a transaction, only this connection knows what has
    // changed, or it may be reading an older version.
    let Some(path) = conn
        .path()
        .filter(|p| !p.is_empty() && conn.is_autocommit())
    else {
        return Ok(None);
    };
    let open = || {
        let reader = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        // Pages are mostly read once and in order, and there are many readers.
        reader.execute_batch("PRAGMA busy_timeout = 1000; PRAGMA cache_size = -128;")?;
        Ok(reader)
    };
    let begin =
        |reader: &Connection| reader.execute_batch("BEGIN; SELECT 1 FROM sqlite_master LIMIT 1;");
    // On a connection of its own: a statement on the caller's would forget an interrupt.
    let Ok(observer) = open() else {
        return Ok(None);
    };
    let version = || observer.query_row("PRAGMA data_version", [], |r| r.get::<_, i64>(0));
    let Ok(mut readers) = (0..READERS)
        .map(|_| open())
        .collect::<rusqlite::Result<Vec<_>>>()
    else {
        return Ok(None);
    };
    let mut prepared = None;
    // Nothing was committed between two equal versions, so all began with the same one.
    for _ in 0..3 {
        let Ok(before) = version() else {
            return Ok(None);
        };
        let ready = prepare(conn)?;
        if readers.iter().try_for_each(begin).is_err() {
            return Ok(None);
        }
        if version().is_ok_and(|now| now == before) {
            prepared = Some((ready, before));
            break;
        }
        for reader in &readers {
            reader.execute_batch("ROLLBACK")?;
        }
    }
    let Some((prepared, begun)) = prepared else {
        return Ok(None);
    };

    let stop = Stop::default();
    let clock = Instant::now();
    let (mut done, mut failed, mut interrupted) = (Vec::new(), false, false);
    std::thread::scope(|scope| {
        let (send, receive) = mpsc::channel();
        let start = |mut reader: Connection| {
            let (send, stop, prepared, work) = (send.clone(), &stop, &prepared, &work);
            // Without a thread, the others take its parts.
            std::thread::Builder::new()
                .name("podlist-reader".into())
                .stack_size(512 * 1024)
                .spawn_scoped(scope, move || {
                    let flag = stop.0.clone();
                    let run = AssertUnwindSafe(|| {
                        reader
                            .progress_handler(1_000, Some(move || flag.load(Ordering::Relaxed)))
                            .and_then(|()| work(prepared, &reader, stop))
                    });
                    // Always answer, or the caller would wait for ever.
                    let result = catch_unwind(run).unwrap_or(Err(rusqlite::Error::InvalidQuery));
                    let _ = send.send(result);
                })
                .is_ok()
        };
        let mut started = readers.drain(..).map(start).filter(|&s| s).count();
        let mut finished = 0;
        while finished < started {
            match receive.recv_timeout(Duration::from_millis(2)) {
                Ok(result) => {
                    finished += 1;
                    match result {
                        Ok(result) => done.push(result),
                        Err(_) => {
                            failed = true;
                            stop.now();
                        }
                    }
                }
                Err(_) => {
                    // Nothing runs on this connection meanwhile, so an interrupt stays set.
                    if conn.is_interrupted() {
                        interrupted = true;
                        stop.now();
                    }
                }
            }
            // This long, and they are waiting for the disk. It reads faster for more of them.
            let slow = clock.elapsed() > PATIENCE && finished == 0 && !stop.asked();
            if slow && started < MOST_READERS {
                for _ in 0..4 {
                    let more = open().and_then(|r| begin(&r).map(|()| r));
                    match (more, version()) {
                        (Ok(reader), Ok(now)) if now == begun => {
                            started += usize::from(start(reader));
                        }
                        _ => break,
                    }
                }
            }
        }
    });
    if interrupted {
        let code = rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_INTERRUPT);
        return Err(rusqlite::Error::SqliteFailure(code, None));
    }
    Ok((!failed && !done.is_empty()).then_some((prepared, done)))
}

/// Tells the readers that their rows aren't wanted any more.
#[derive(Default)]
struct Stop(Arc<AtomicBool>);

impl Stop {
    fn now(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    fn asked(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Dates that no reader has started on, first and last included.
struct Dates {
    waiting: Mutex<(Vec<(i64, i64)>, usize)>,
    changed: Condvar,
}

impl Dates {
    fn new(oldest: i64, newest: i64) -> Self {
        let dates = Self {
            waiting: Mutex::new((Vec::new(), 0)),
            changed: Condvar::new(),
        };
        dates.add(oldest, newest, SLICES);
        dates
    }

    fn add(&self, oldest: i64, newest: i64, slices: i64) {
        let step = (newest.saturating_sub(oldest) / slices).max(1);
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        let mut from = oldest;
        for slice in 1..=slices {
            let to = match slice {
                last if last == slices => newest,
                _ => from.saturating_add(step - 1).min(newest),
            };
            waiting.0.push((from, to));
            if to >= newest {
                break;
            }
            from = to + 1;
        }
        self.changed.notify_all();
    }

    /// Waits while other readers may still leave some of theirs.
    fn take(&self, stop: &Stop) -> Option<(i64, i64)> {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            if stop.asked() {
                return None;
            }
            if let Some(dates) = waiting.0.pop() {
                waiting.1 += 1;
                return Some(dates);
            }
            if waiting.1 == 0 {
                return None;
            }
            // A reader that fails says so with `stop`, not here.
            waiting = self
                .changed
                .wait_timeout(waiting, Duration::from_millis(2))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    fn finish(&self) {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.1 -= 1;
        self.changed.notify_all();
    }
}

fn large(conn: &Connection) -> rusqlite::Result<Option<i64>> {
    let last: Option<i64> = conn.query_row("SELECT max(rowid) FROM episode", [], |r| r.get(0))?;
    Ok(last.filter(|&last| last >= LARGE))
}

/// The complete order of a list without text, by the dates of its Episodes.
fn by_date(
    db: &LocalDatabase,
    input: &ViewQueryInput,
    now: i64,
) -> Result<Option<Vec<String>>, StorageError> {
    // One connection stops at the limit.
    let limited = input.limit.is_some_and(|limit| limit >= 0);
    if limited || narrow(input) || importing::without_dates(db.connection())? {
        return Ok(None);
    }
    let Some(last) = large(db.connection())? else {
        return Ok(None);
    };
    let by_duration = matches!(input.sort, ViewSort::DurationAsc | ViewSort::DurationDesc);
    let read = on_readers(
        db.connection(),
        |conn| {
            let end = |order: &str| {
                conn.query_row(
                    &format!("SELECT published FROM episode ORDER BY published {order} LIMIT 1"),
                    [],
                    |r| r.get::<_, i64>(0),
                )
            };
            let query = view_query::compile_dates(
                input,
                now,
                &CompileOptions {
                    use_fts5: true,
                    all_subscribed: db.all_subscribed_now()?,
                },
            );
            let sql = provisional::with_facts(conn, &query.sql)?.into_owned();
            let params = super::database::to_rusqlite_params(&query.params);
            let (oldest, newest) = (end("ASC")?, end("DESC")?);
            Ok(Listing {
                dates: Dates::new(oldest, newest),
                newest: Newest::new(newest, if by_duration { 0 } else { last as usize }),
                found: Found(Mutex::default()),
                sql,
                params,
            })
        },
        |list, conn, stop| {
            let mut stmt = conn.prepare(&list.sql)?;
            while let Some((mut oldest, newest)) = list.dates.take(stop) {
                let bounds = [SqlValue::Integer(oldest), SqlValue::Integer(newest)];
                let mut rows = stmt.query(params_from_iter(list.params.iter().chain(&bounds)))?;
                let (mut count, mut last) = (0, None);
                let (mut ids, mut found) = (Vec::new(), Vec::new());
                // Where the Episodes of each date begin.
                let mut starts = Vec::new();
                while let Some(row) = rows.next()? {
                    let published: i64 = row.get(1)?;
                    if last != Some(published) {
                        // The newest come first. Equal dates stay together.
                        if count >= SLICE {
                            list.dates.add(oldest, published, READERS as i64);
                            oldest = published + 1;
                            break;
                        }
                        last = Some(published);
                        if input.sort == ViewSort::PublishedAsc {
                            starts.push(count);
                        }
                    }
                    count += 1;
                    if by_duration {
                        found.push(Listed::read(row, input.sort)?);
                    } else {
                        ids.push(row.get(0)?);
                    }
                }
                list.dates.finish();
                if by_duration {
                    list.found.add(&mut found);
                } else {
                    turn_dates(&mut ids, &starts);
                    list.newest.add((oldest, newest), ids);
                }
            }
            Ok(())
        },
    )?;
    let Some((list, _)) = read else {
        return Ok(None);
    };
    if by_duration {
        return Ok(Some(in_order(list.found.all(), input)));
    }
    let mut ids = list.newest.all();
    if input.sort == ViewSort::PublishedAsc {
        ids.reverse();
    }
    Ok(Some(ids))
}

/// What the readers of a list by date share.
struct Listing {
    dates: Dates,
    newest: Newest,
    found: Found,
    sql: String,
    params: Vec<SqlValue>,
}

/// Turn the Episodes of each date round, so that they are in order again when the list is.
fn turn_dates(ids: &mut [String], starts: &[usize]) {
    let ends = starts.iter().skip(1).copied().chain([ids.len()]);
    for (&start, end) in starts.iter().zip(ends) {
        ids[start..end].reverse();
    }
}

/// A set of rowids from 0 to the last one.
#[derive(Clone)]
struct Rows(Vec<u64>);

impl Rows {
    fn none(last: i64) -> Self {
        Self(vec![0; last as usize / 64 + 1])
    }

    fn all(last: i64) -> Self {
        Self(vec![u64::MAX; last as usize / 64 + 1])
    }

    fn add(&mut self, row: i64) {
        if let Some(bits) = self.0.get_mut(row as usize / 64) {
            *bits |= 1 << (row % 64);
        }
    }

    fn remove(&mut self, other: &Self) {
        for (a, b) in self.0.iter_mut().zip(&other.0) {
            *a &= !b;
        }
    }

    fn has(&self, row: i64) -> bool {
        let bits = self.0.get(row as usize / 64);
        bits.is_some_and(|bits| bits & (1 << (row % 64)) != 0)
    }

    fn keep(&mut self, other: &Self) {
        for (a, b) in self.0.iter_mut().zip(&other.0) {
            *a &= b;
        }
    }

    fn merge(&mut self, other: &Self) {
        for (a, b) in self.0.iter_mut().zip(&other.0) {
            *a |= b;
        }
    }

    fn part(&self, start: i64) -> impl Iterator<Item = i64> {
        let words = self.0.iter().enumerate();
        let words = words.skip(start as usize / 64).take(PART as usize / 64);
        words.flat_map(|(at, &bits)| {
            let bits = std::iter::successors(Some(bits), |b| Some(b & b.wrapping_sub(1)));
            bits.take_while(|&b| b != 0)
                .map(move |b| at as i64 * 64 + i64::from(b.trailing_zeros()))
        })
    }
}

struct Word {
    text: Finder<'static>,
    folded: String,
    /// Podcasts with the word in their name.
    podcasts: HashSet<String>,
}

impl Word {
    /// The index has no shorter ones.
    fn indexed(&self) -> bool {
        self.folded.chars().count() >= 3
    }
}

/// A search, as whoever reads for it needs it.
struct Search {
    sort: ViewSort,
    words: Vec<Word>,
    by_row: String,
    by_part: String,
    of_podcast: String,
    rows_of_podcast: String,
    facts: Vec<SqlValue>,
}

fn json(rows: impl Iterator<Item = i64>) -> SqlValue {
    let rows: Vec<_> = rows.map(|row| row.to_string()).collect();
    SqlValue::Text(format!("[{}]", rows.join(",")))
}

/// A few Podcasts for each job, as the rows it finds take memory for the whole Library.
fn parts<'a>(podcasts: impl Iterator<Item = &'a String>) -> impl Iterator<Item = Vec<String>> {
    let podcasts: Vec<_> = podcasts.cloned().collect();
    let size = podcasts.len() / (4 * READERS) + 1;
    let parts: Vec<_> = podcasts.chunks(size).map(<[_]>::to_vec).collect();
    parts.into_iter()
}

/// What a reader does before the rows can be checked.
enum Job {
    /// Find the rows that have three characters of a word, by the number of the word.
    Fragment(usize, String),
    /// Find the rows of this range that the index doesn't have yet.
    Pending(i64, i64),
    /// Find the rows of Podcasts that have the word with this number in their name.
    Named(usize, Vec<String>),
    /// Take the Episodes of Podcasts that have every word in their name. Their notes don't matter.
    Whole(Vec<String>),
}

struct Narrowing {
    jobs: Vec<Job>,
    running: usize,
    /// By word. `None` while every row could have it.
    words: Vec<Option<Rows>>,
    pending: Rows,
    /// By word, Episodes of Podcasts with the word in their name.
    named: Vec<Rows>,
    /// Rows that are in the list already.
    whole: Rows,
}

/// What the readers share.
struct Shared {
    search: Search,
    last: i64,
    narrowing: Mutex<Narrowing>,
    changed: Condvar,
    /// The rows to check, once the jobs are done.
    candidates: OnceLock<Rows>,
    next: AtomicI64,
    found: Found,
}

impl Search {
    /// `None` if checking a row would take more than reading it.
    fn new(
        conn: &Connection,
        input: &ViewQueryInput,
        now: i64,
        all_subscribed: bool,
    ) -> rusqlite::Result<Option<Self>> {
        let facts = view_query::compile_facts(input, now, all_subscribed);
        if matches!(
            provisional::with_facts(conn, &facts.sql)?,
            std::borrow::Cow::Owned(_)
        ) {
            return Ok(None);
        }
        let mut words: Vec<Word> = (input.filter.text.iter())
            .flat_map(|text| text.split_whitespace())
            .map(|word| {
                let folded = mentions::fold(word);
                Word {
                    text: Finder::new(folded.as_bytes()).into_owned(),
                    folded,
                    podcasts: HashSet::new(),
                }
            })
            .collect();
        let mut stmt = conn.prepare("SELECT id, title_folded FROM subscription")?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let name = row.get_ref(1)?.as_bytes()?;
            for word in &mut words {
                if word.text.find(name).is_some() {
                    word.podcasts.insert(row.get(0)?);
                }
            }
        }
        let select = |rows: &str| {
            format!(
                "SELECT e.id, e.published, e.duration, e.rowid, e.subscription_id,
                    e.title_folded, e.description_folded {} WHERE {rows}{}",
                facts.sql, facts.and
            )
        };
        Ok(Some(Self {
            sort: input.sort,
            words,
            // One statement for many rows keeps its memory. To allocate any, every connection
            // in the process waits for the same lock.
            by_row: select("e.rowid = j.value").replacen(
                "FROM episode e",
                "FROM json_each(?) j CROSS JOIN episode e",
                1,
            ),
            by_part: select("e.rowid BETWEEN ? AND ?"),
            of_podcast: importing::for_lists(
                conn,
                &format!(
                    "SELECT e.id, e.published, e.duration, e.rowid {}
                     WHERE e.subscription_id = ?{}",
                    facts.sql.replace(" NOT INDEXED", ""),
                    facts.and
                ),
            )?
            .into_owned(),
            rows_of_podcast: importing::for_lists(
                conn,
                "SELECT e.rowid FROM episode e WHERE e.subscription_id = ?",
            )?
            .into_owned(),
            facts: super::database::to_rusqlite_params(&facts.params),
        }))
    }

    /// The matches, if there are few enough to read here.
    fn few(&self, conn: &Connection) -> rusqlite::Result<Option<Vec<Listed>>> {
        let Some(matching) = self.unnamed() else {
            return Ok(None);
        };
        let ids = |sql: &str, params: &[&dyn rusqlite::ToSql]| {
            conn.prepare(sql)?
                .query_map(params, |r| r.get(0))?
                .collect::<rusqlite::Result<Vec<i64>>>()
        };
        let pending = ids(
            "SELECT episode_rowid FROM episode_search_pending LIMIT ?",
            &[&COMMON],
        )?;
        if pending.len() as i64 == COMMON {
            return Ok(None);
        }
        let mut rows = ids(
            "SELECT rowid FROM episode_search WHERE episode_search MATCH ? LIMIT ?",
            &[&matching, &COMMON],
        )?;
        if rows.len() as i64 == COMMON {
            return Ok(None);
        }
        rows.extend(pending);
        rows.sort_unstable();
        rows.dedup();
        let mut found = Vec::new();
        let mut stmt = conn.prepare(&self.by_row)?;
        self.check(&mut stmt, &[json(rows.into_iter())], None, &mut found)?;
        Ok(Some(found))
    }

    /// What the index has to match for the words that are in no Podcast's name.
    fn unnamed(&self) -> Option<String> {
        let words = self.words.iter();
        let words: Vec<_> = words
            .filter(|w| w.indexed() && w.podcasts.is_empty())
            .map(|w| episode_candidates(&w.folded))
            .collect();
        (!words.is_empty()).then(|| words.join(" AND "))
    }

    /// What the readers need to begin with.
    fn share(self, conn: &Connection) -> rusqlite::Result<Shared> {
        let last = conn.query_row("SELECT COALESCE(max(rowid), 0) FROM episode", [], |r| {
            r.get(0)
        })?;
        let podcasts: i64 =
            conn.query_row("SELECT count(*) FROM subscription", [], |r| r.get(0))?;
        let mut jobs = Vec::new();
        let step = last / READERS as i64 + 1;
        jobs.extend(
            (0..=last)
                .step_by(step as usize)
                .map(|at| Job::Pending(at, at + step - 1)),
        );
        let whole = |podcast: &String| self.words.iter().all(|w| w.podcasts.contains(podcast));
        for (at, word) in self.words.iter().enumerate() {
            // A word that every Podcast has doesn't narrow anything down.
            if !word.indexed() || word.podcasts.len() as i64 >= podcasts {
                continue;
            }
            jobs.extend(fragments(&word.folded).map(|f| Job::Fragment(at, f)));
            let named = word.podcasts.iter().filter(|p| !whole(p));
            jobs.extend(parts(named).map(|podcasts| Job::Named(at, podcasts)));
        }
        if let Some(first) = self.words.first() {
            let podcasts = first.podcasts.iter().filter(|p| whole(p));
            jobs.extend(parts(podcasts).map(Job::Whole));
        }
        Ok(Shared {
            last,
            narrowing: Mutex::new(Narrowing {
                jobs,
                running: 0,
                words: vec![None; self.words.len()],
                pending: Rows::none(last),
                named: vec![Rows::none(last); self.words.len()],
                whole: Rows::none(last),
            }),
            changed: Condvar::new(),
            candidates: OnceLock::new(),
            next: AtomicI64::new(0),
            found: Found(Mutex::default()),
            search: self,
        })
    }

    /// Add the rows that have every word.
    fn check(
        &self,
        stmt: &mut Statement,
        rows: &[SqlValue],
        candidates: Option<&Rows>,
        found: &mut Vec<Listed>,
    ) -> rusqlite::Result<()> {
        let mut rows = stmt.query(params_from_iter(rows.iter().chain(&self.facts)))?;
        while let Some(row) = rows.next()? {
            if let Some(candidates) = candidates
                && !candidates.has(row.get(3)?)
            {
                continue;
            }
            let podcast = row.get_ref(4)?.as_str()?;
            let (title, notes) = (row.get_ref(5)?, row.get_ref(6)?);
            let (title, notes) = (title.as_bytes()?, notes.as_bytes()?);
            let has = |w: &Word| {
                w.text.find(title).is_some()
                    || w.podcasts.contains(podcast)
                    || w.text.find(notes).is_some()
            };
            if self.words.iter().all(has) {
                found.push(Listed::read(row, self.sort)?);
            }
        }
        Ok(())
    }
}

impl Shared {
    fn run(&self, conn: &Connection, stop: &Stop) -> rusqlite::Result<()> {
        let mut found = Vec::new();
        let Some(candidates) = self.narrow_down(conn, stop)? else {
            return Ok(());
        };
        let mut by_row = conn.prepare(&self.search.by_row)?;
        let mut by_part = conn.prepare(&self.search.by_part)?;
        while !stop.asked() {
            let start = self.next.fetch_add(PART, Ordering::Relaxed);
            if start > self.last {
                break;
            }
            let count = candidates.part(start).count() as i64;
            if count == 0 {
                continue;
            }
            // Rows are in the file in this order, so many of them are read as one run.
            if count > PART / 3 {
                let range = [start, start + PART - 1].map(SqlValue::Integer);
                (self.search).check(&mut by_part, &range, Some(candidates), &mut found)?;
            } else {
                let rows = [json(candidates.part(start))];
                self.search.check(&mut by_row, &rows, None, &mut found)?;
            }
            self.found.add(&mut found);
        }
        Ok(())
    }

    /// Do some of the jobs, and wait for the others. `None` if the rows aren't wanted any more.
    fn narrow_down(&self, conn: &Connection, stop: &Stop) -> rusqlite::Result<Option<&Rows>> {
        let mut state = self.lock();
        loop {
            if stop.asked() {
                return Ok(None);
            }
            if let Some(job) = state.jobs.pop() {
                state.running += 1;
                drop(state);
                let rows = self.find(conn, &job)?;
                state = self.lock();
                state.running -= 1;
                match (job, rows) {
                    (Job::Pending(..), Some(rows)) => state.pending.merge(&rows),
                    (Job::Named(word, _), Some(rows)) => state.named[word].merge(&rows),
                    (Job::Whole(_), Some(rows)) => state.whole.merge(&rows),
                    (Job::Fragment(word, _), Some(rows)) => match &mut state.words[word] {
                        Some(word) => word.keep(&rows),
                        word => *word = Some(rows),
                    },
                    (_, None) => {}
                }
                if state.jobs.is_empty() && state.running == 0 {
                    let _ = self.candidates.set(self.combine(&state));
                    self.changed.notify_all();
                }
                continue;
            }
            if let Some(candidates) = self.candidates.get() {
                return Ok(Some(candidates));
            }
            // A reader that fails says so with `stop`, not here.
            state = self
                .changed
                .wait_timeout(state, Duration::from_millis(2))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Narrowing> {
        self.narrowing
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// `None` if nearly every row has the fragment, so reading on would rule nothing out. The
    /// rows are checked anyway.
    fn find(&self, conn: &Connection, job: &Job) -> rusqlite::Result<Option<Rows>> {
        let mut found = Rows::none(self.last);
        match job {
            Job::Pending(first, last) => {
                let mut stmt = conn.prepare_cached(
                    "SELECT episode_rowid FROM episode_search_pending
                     WHERE episode_rowid BETWEEN ? AND ?",
                )?;
                let mut rows = stmt.query([first, last])?;
                while let Some(row) = rows.next()? {
                    found.add(row.get(0)?);
                }
            }
            Job::Named(_, podcasts) => {
                let mut stmt = conn.prepare(&self.search.rows_of_podcast)?;
                for podcast in podcasts {
                    let mut rows = stmt.query([podcast])?;
                    while let Some(row) = rows.next()? {
                        found.add(row.get(0)?);
                    }
                }
            }
            Job::Whole(podcasts) => {
                let mut stmt = conn.prepare(&self.search.of_podcast)?;
                let mut some = Vec::new();
                for podcast in podcasts {
                    let podcast = std::iter::once(SqlValue::Text(podcast.clone()));
                    let params = podcast.chain(self.search.facts.iter().cloned());
                    let mut rows = stmt.query(params_from_iter(params))?;
                    while let Some(row) = rows.next()? {
                        some.push(Listed::read(row, self.search.sort)?);
                        found.add(row.get(3)?);
                    }
                    self.found.add(&mut some);
                }
            }
            // The index can only read a fragment from its first row on, so one reader reads all.
            Job::Fragment(_, fragment) => {
                let mut stmt = conn.prepare_cached(
                    "SELECT rowid FROM episode_search WHERE episode_search MATCH ?",
                )?;
                let mut rows = stmt.query([fragment])?;
                let mut count = 0;
                while let Some(row) = rows.next()? {
                    let row: i64 = row.get(0)?;
                    found.add(row);
                    count += 1;
                    if count % PART == 0 && row > self.last / 4 && count > row / 20 * 19 {
                        return Ok(None);
                    }
                }
            }
        }
        Ok(Some(found))
    }

    fn combine(&self, found: &Narrowing) -> Rows {
        let mut candidates = Rows::all(self.last);
        for (rows, named) in found.words.iter().zip(&found.named) {
            if let Some(rows) = rows {
                let mut rows = rows.clone();
                rows.merge(&found.pending);
                rows.merge(named);
                candidates.keep(&rows);
            }
        }
        candidates.remove(&found.whole);
        candidates
    }
}

/// The complete order of a search.
fn by_text(
    db: &LocalDatabase,
    input: &ViewQueryInput,
    now: i64,
) -> Result<Option<Vec<String>>, StorageError> {
    let conn = db.connection();
    if narrow(input) || large(conn)?.is_none() {
        return Ok(None);
    }
    let search = |conn: &Connection| Search::new(conn, input, now, db.all_subscribed_now()?);
    {
        let _snapshot = db.snapshot()?;
        let Some(search) = search(conn)? else {
            return Ok(None);
        };
        if let Some(found) = search.few(conn)? {
            return Ok(Some(in_order(found, input)));
        }
    }
    let shared = on_readers(
        conn,
        |conn| search(conn)?.map(|s| s.share(conn)).transpose(),
        |shared, conn, stop| match shared {
            Some(shared) => shared.run(conn, stop),
            None => Ok(()),
        },
    )?;
    let Some((Some(shared), _)) = shared else {
        return Ok(None);
    };
    Ok(Some(in_order(shared.found.all(), input)))
}

fn in_order(mut found: Vec<Listed>, input: &ViewQueryInput) -> Vec<String> {
    found.sort_unstable();
    // As in SQL, a negative limit is none.
    if let Some(limit) = input.limit.and_then(|limit| usize::try_from(limit).ok()) {
        found.truncate(limit);
    }
    found.into_iter().map(|e| e.id).collect()
}

/// Whether this reads a small part of the Library, which another index finds.
fn narrow(input: &ViewQueryInput) -> bool {
    let f = &input.filter;
    f.starred == Some(true)
        || matches!(
            f.played,
            Some(PlayedFilter::Played | PlayedFilter::InProgress)
        )
        || (f.podcasts.as_ref()).is_some_and(|p| p.mode == PodcastFilterMode::Include)
}

/// Rows above which the complete order costs no more than the start of it.
const START: usize = 5_000;

/// The first Episodes of a list, and the length of the complete list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListStart {
    pub ids: Vec<String>,
    pub total: usize,
}

impl LocalDatabase {
    /// What [`Self::list_episode_ids`] begins with, for a caller that shows no more than `limit`
    /// rows. `None` if only the complete order can tell, or is as fast to read.
    pub fn list_start(
        &self,
        query: &EpisodeListQuery,
        limit: usize,
    ) -> Result<Option<ListStart>, StorageError> {
        match query.view_input() {
            Some((input, now)) => self.start_of(&input, now, limit),
            None => Ok(None),
        }
    }

    fn start_of(
        &self,
        input: &ViewQueryInput,
        now: i64,
        limit: usize,
    ) -> Result<Option<ListStart>, StorageError> {
        // As in SQL, a negative limit is none.
        let own = input.limit.and_then(|limit| usize::try_from(limit).ok());
        let most = own.map_or(limit, |own| own.min(limit));
        let _snapshot = self.snapshot()?;
        // The first import has no indexes to begin with.
        if most > START || importing::without_dates(self.connection())? {
            return Ok(None);
        }
        let searching = (input.filter.text.as_ref()).is_some_and(|text| !text.trim().is_empty());
        if searching {
            let found = self.few_matches(input, now)?;
            return Ok(found.map(|mut ids| {
                let total = ids.len();
                ids.truncate(most);
                ListStart { ids, total }
            }));
        }
        // Without that index, the first rows cost a read of all Episodes with their notes.
        let by_length = matches!(input.sort, ViewSort::DurationAsc | ViewSort::DurationDesc);
        if by_length && !importing::with_lengths(self.connection())? {
            return Ok(None);
        }
        let ids = match most {
            0 => Vec::new(),
            _ => self.page_view_ids(input, now, most, 0)?,
        };
        let total = if ids.len() < most {
            ids.len()
        } else {
            self.query_view_count(input, now, true)?.max(0) as usize
        };
        Ok(Some(ListStart { ids, total }))
    }

    /// The complete order of a search, if it's quick to read. Call it in a snapshot.
    fn few_matches(
        &self,
        input: &ViewQueryInput,
        now: i64,
    ) -> Result<Option<Vec<String>>, StorageError> {
        let conn = self.connection();
        if narrow(input) || large(conn)?.is_none() {
            return Ok(None);
        }
        let Some(search) = Search::new(conn, input, now, self.all_subscribed_now()?)? else {
            return Ok(None);
        };
        Ok(search.few(conn)?.map(|found| in_order(found, input)))
    }

    /// The complete order of a large list. `None` if one connection should read it.
    pub(super) fn view_ids_together(
        &self,
        input: &ViewQueryInput,
        now: i64,
    ) -> Result<Option<Vec<String>>, StorageError> {
        match &input.filter.text {
            Some(text) if !text.trim().is_empty() => by_text(self, input, now),
            _ => by_date(self, input, now),
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::domain::types::{PodcastFilter, PublishedFilter, ViewFilter};
    use rusqlite::params;

    const EPISODES: i64 = 6_000;
    const SORTS: [ViewSort; 4] = [
        ViewSort::PublishedDesc,
        ViewSort::PublishedAsc,
        ViewSort::DurationAsc,
        ViewSort::DurationDesc,
    ];

    struct Dir(std::path::PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// 20 Podcasts, the last two unsubscribed. "railways" is in every sixth title, "tramlines"
    /// in every fifth description, and "quasarberry" in one. "ramlines lin tram nes" only looks
    /// like "tramlines". A third of the dates are shared, and most of the rest are close.
    fn library() -> (Dir, LocalDatabase) {
        static NEXT: AtomicI64 = AtomicI64::new(0);
        let name = (std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let dir = Dir(std::env::temp_dir().join(format!("podlist-together-{}-{}", name.0, name.1)));
        let db = LocalDatabase::open(dir.0.join("library.sqlite")).unwrap();
        let conn = db.connection();
        conn.execute_batch("BEGIN").unwrap();
        for n in 0..20 {
            let name = ["garden radio", "railways weekly", "night garden"][n % 3];
            conn.execute(
                "INSERT INTO subscription(id,feed_url,title,title_folded,subscribed_at,unsubscribed_at)
                 VALUES (?1,?1,?2,?2,0,?3)",
                params![format!("p{n}"), format!("{name} {n}"), (n >= 18).then_some(5)],
            )
            .unwrap();
        }
        for n in 1..=EPISODES {
            let title = if n % 6 == 0 { "railways" } else { "harbours" };
            let mut notes = "a long walk along the coast ".repeat(8);
            notes.push_str(match n % 5 {
                0 => "tramlines",
                1 => "ramlines lin tram nes",
                _ => "nothing else",
            });
            if n == 4_321 {
                notes.push_str(" quasarberry");
            }
            let published = match n % 7 {
                0 | 1 => n / 40,
                2 => 1_700_000_000_000 + n / 3,
                _ => 1_600_000_000_000 + n * 1_000 - n % 3 * 1_000,
            };
            let id = format!("{:03}-{n}", n * 7_919 % 1_000);
            conn.execute(
                "INSERT INTO episode(id,subscription_id,guid,title,title_folded,description,
                    description_folded,published,duration,audio_url)
                 VALUES (?1,?2,?1,?3,?3,?4,?4,?5,?6,'')",
                params![
                    id,
                    format!("p{}", n * 20 / (EPISODES + 1)),
                    format!("{title} {n}"),
                    notes,
                    published,
                    (n % 9 != 0).then_some((n % 50) as f64 * 60.0)
                ],
            )
            .unwrap();
            if n % 11 == 0 {
                let played = (n % 2 == 0).then_some(n);
                conn.execute(
                    "INSERT INTO episode_state VALUES (?, ?, NULL, ?)",
                    params![id, played, n % 3 == 0],
                )
                .unwrap();
            }
            if n % 100 == 1 {
                conn.execute(
                    "INSERT INTO entry_index VALUES ('default', ?, ?, ?)",
                    params![id, n, (n % 3) as f64],
                )
                .unwrap();
            }
        }
        conn.execute_batch(
            "CREATE INDEX episode_length ON episode (duration, id, subscription_id, published); COMMIT",
        )
        .unwrap();
        (dir, db)
    }

    fn list(filter: ViewFilter, sort: ViewSort, limit: Option<i64>) -> ViewQueryInput {
        ViewQueryInput {
            filter,
            sort,
            limit,
        }
    }

    fn text(text: &str) -> ViewQueryInput {
        let filter = ViewFilter {
            text: Some(text.into()),
            ..Default::default()
        };
        list(filter, ViewSort::PublishedDesc, None)
    }

    /// What one query returns.
    fn alone(db: &LocalDatabase, input: &ViewQueryInput) -> Vec<String> {
        let options = CompileOptions {
            use_fts5: true,
            all_subscribed: db.all_subscribed().unwrap(),
        };
        db.read_view_ids(view_query::compile_ids(input, NOW, &options))
            .unwrap()
    }

    const NOW: i64 = 1_700_000_001_000;

    fn assert_same(db: &LocalDatabase, input: &ViewQueryInput) -> usize {
        let expected = alone(db, input);
        let shared = db.view_ids_together(input, NOW).unwrap();
        assert!(shared.as_ref() == Some(&expected), "{input:?}");
        let count = db.query_view_count(input, NOW, true).unwrap();
        assert_eq!(count, expected.len() as i64, "{input:?}");
        assert_starts(db, input, &expected);
        expected.len()
    }

    /// Only a search with many matches has no start.
    fn assert_starts(db: &LocalDatabase, input: &ViewQueryInput, expected: &[String]) {
        for limit in [0, 1, 200, START + 1] {
            let Some(start) = db.start_of(input, NOW, limit).unwrap() else {
                let text = input.filter.text.as_ref().filter(|t| !t.trim().is_empty());
                assert!(text.is_some() || limit > START, "{input:?}");
                continue;
            };
            assert_eq!(start.total, expected.len(), "{limit} of {input:?}");
            assert!(start.ids == expected[..limit.min(expected.len())]);
        }
    }

    #[test]
    fn lists_are_as_one_query_orders_them() {
        let (_dir, db) = library();
        let podcasts = |mode, ids: &[&str]| {
            Some(PodcastFilter {
                mode,
                subscription_ids: ids.iter().map(|&id| id.into()).collect(),
            })
        };
        let filters = [
            ViewFilter::default(),
            ViewFilter {
                text: Some("  ".into()),
                played: Some(PlayedFilter::Unplayed),
                ..Default::default()
            },
            ViewFilter {
                starred: Some(false),
                not_in_any_playlist: Some(true),
                ..Default::default()
            },
            ViewFilter {
                podcasts: podcasts(PodcastFilterMode::Exclude, &["p1", "p18"]),
                ..Default::default()
            },
            ViewFilter {
                published: Some(PublishedFilter::LastDays { days: 1_000 }),
                max_duration: Some(1_200.0),
                ..Default::default()
            },
        ];
        for all_subscribed in [false, true] {
            if all_subscribed {
                db.connection()
                    .execute_batch("UPDATE subscription SET unsubscribed_at = NULL")
                    .unwrap();
            }
            for filter in &filters {
                for sort in SORTS {
                    let count = assert_same(&db, &list(filter.clone(), sort, None));
                    assert!(count > 100, "{filter:?}");
                }
            }
        }
        // These are left to one query.
        for filter in [
            ViewFilter {
                starred: Some(true),
                ..Default::default()
            },
            ViewFilter {
                podcasts: podcasts(PodcastFilterMode::Include, &["p1", "p18"]),
                ..Default::default()
            },
        ] {
            for sort in SORTS {
                let input = list(filter.clone(), sort, None);
                assert!(db.view_ids_together(&input, NOW).unwrap().is_none());
                assert_starts(&db, &input, &alone(&db, &input));
            }
        }
    }

    #[test]
    fn a_list_by_length_waits_for_its_index() {
        let (_dir, db) = library();
        db.connection()
            .execute_batch("DROP INDEX episode_length")
            .unwrap();
        for sort in SORTS {
            let input = list(ViewFilter::default(), sort, None);
            let by_length = matches!(sort, ViewSort::DurationAsc | ViewSort::DurationDesc);
            let start = db.start_of(&input, NOW, 200).unwrap();
            assert_eq!(start.is_none(), by_length, "{sort:?}");
        }
    }

    #[test]
    fn podcasts_are_counted_from_their_totals() {
        let (_dir, db) = library();
        // All State is only read if the list has far more Episodes.
        let few = |mode, id: &str| {
            let subscription_ids = vec![id.into()];
            let filter = ViewFilter {
                podcasts: Some(PodcastFilter {
                    mode,
                    subscription_ids,
                }),
                ..Default::default()
            };
            db.few_have_state(&list(filter, ViewSort::PublishedDesc, None))
                .unwrap()
        };
        assert!(few(PodcastFilterMode::Exclude, "p1"));
        assert!(!few(PodcastFilterMode::Include, "p1"));
        for mode in [PodcastFilterMode::Include, PodcastFilterMode::Exclude] {
            for limit in [None, Some(-1), Some(0), Some(100), Some(100_000)] {
                for ids in [vec![], vec!["p1"], vec!["p18"], vec!["p1", "p19", "gone"]] {
                    for played in [None, Some(PlayedFilter::Unplayed)] {
                        let filter = ViewFilter {
                            podcasts: Some(PodcastFilter {
                                mode,
                                subscription_ids: ids.iter().map(|&id| id.into()).collect(),
                            }),
                            played,
                            ..Default::default()
                        };
                        let input = list(filter, ViewSort::PublishedDesc, limit);
                        let count = db.query_view_count(&input, NOW, true).unwrap();
                        let expected = alone(&db, &input);
                        assert_eq!(count, expected.len() as i64, "{input:?}");
                        assert_starts(&db, &input, &expected);
                    }
                }
            }
        }
    }

    #[test]
    fn searches_are_as_one_query_orders_them() {
        let (_dir, mut db) = library();
        let unindex = |rows: &str| {
            db.connection().execute_batch(&format!(
                "INSERT INTO episode_search(episode_search,rowid,title_folded,description_folded)
                    SELECT 'delete',rowid,title_folded,description_folded FROM episode
                    WHERE {rows} AND rowid NOT IN (SELECT episode_rowid FROM episode_search_pending);
                 INSERT OR IGNORE INTO episode_search_pending SELECT rowid FROM episode WHERE {rows};"
            ))
            .unwrap();
        };
        let words = [
            ("railways", true),
            ("tramlines", true),
            ("Tramlines  RAILWAYS", true),
            ("garden", true),
            ("garden tramlines", true),
            ("radio garden", true),
            ("night quasarberry", true),
            ("quasarberry", true),
            ("nowherefound", false),
            ("a", true),
            ("zz", false),
            ("al tramlines", true),
            ("walk along the coast", true),
            ("100% a_b", false),
        ];
        // Ever more of the Library waits for indexing, as in an import.
        for rows in ["rowid > 5900", "rowid % 2 = 0", "rowid > 0"] {
            unindex(rows);
            for (words, found) in words {
                assert_eq!(assert_same(&db, &text(words)) > 0, found, "{words}");
            }
        }
        while db.index_pending_episodes(2_000).unwrap() > 0 {}
        for (words, _) in words {
            assert_same(&db, &text(words));
        }
        for sort in SORTS {
            for limit in [None, Some(-1), Some(0), Some(150)] {
                let filter = ViewFilter {
                    text: Some("tramlines".into()),
                    played: Some(PlayedFilter::Unplayed),
                    min_duration: Some(300.0),
                    ..Default::default()
                };
                assert_same(&db, &list(filter, sort, limit));
            }
        }
    }

    #[test]
    fn unusual_dates_are_shared_too() {
        let (_dir, db) = library();
        for dates in [
            "7",
            "CASE WHEN rowid = 9 THEN 253402300799000 ELSE rowid % 4 END",
        ] {
            db.connection()
                .execute_batch(&format!("UPDATE episode SET published = {dates}"))
                .unwrap();
            for sort in SORTS {
                assert_same(&db, &list(ViewFilter::default(), sort, None));
            }
        }
        db.connection()
            .execute_batch(
                "UPDATE episode SET published = rowid % 4 - 2, duration = CASE rowid % 8
                    WHEN 0 THEN -0.0 WHEN 1 THEN 0.0 WHEN 2 THEN -1.5 WHEN 3 THEN -7.0
                    WHEN 4 THEN 9e999 WHEN 5 THEN -9e999 WHEN 6 THEN 1e-300 END",
            )
            .unwrap();
        for sort in SORTS {
            assert_same(&db, &list(ViewFilter::default(), sort, None));
            assert_same(&db, &list(text("coast").filter, sort, None));
        }
        let bounds = |dates: &Dates| {
            let mut all = dates.waiting.lock().unwrap().0.clone();
            all.sort_unstable();
            all
        };
        for (first, last) in [(5, 5), (0, 10), (-3, 1_000), (i64::MIN, i64::MAX)] {
            let dates = Dates::new(first, last);
            let all = bounds(&dates);
            assert_eq!((all[0].0, all[all.len() - 1].1), (first, last));
            assert!(all.windows(2).all(|w| w[0].1 + 1 == w[1].0));
        }
    }

    #[test]
    fn readers_see_one_version_while_others_write() {
        let (dir, db) = library();
        let done = AtomicBool::new(false);
        let count = |input: &ViewQueryInput| db.query_view_ids(input, NOW, true).unwrap().len();
        let everything = list(ViewFilter::default(), ViewSort::PublishedDesc, None);
        let before = (count(&everything), count(&text("tramlines")));
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let other = LocalDatabase::open(dir.0.join("library.sqlite")).unwrap();
                // Always both, at the two ends of the Library, or neither.
                while !done.load(Ordering::Relaxed) {
                    other
                        .connection()
                        .execute_batch(
                            "BEGIN IMMEDIATE;
                             INSERT INTO episode(id,subscription_id,guid,title,title_folded,description,
                                description_folded,published,audio_url,rowid)
                             VALUES ('old','p1','old','','','','tramlines',-5,'',-5 + 5),
                                ('new','p1','new','','','','tramlines',1900000000000,'',9000);
                             COMMIT;
                             BEGIN IMMEDIATE; DELETE FROM episode WHERE id IN ('old','new'); COMMIT;",
                        )
                        .unwrap();
                }
            });
            for _ in 0..40 {
                assert_eq!((count(&everything) - before.0) % 2, 0);
                assert_eq!((count(&text("tramlines")) - before.1) % 2, 0);
                let start = db.start_of(&everything, NOW, 1).unwrap().unwrap();
                let added = start.total - before.0;
                assert_eq!((start.ids[0] == "new", added), (added == 2, added / 2 * 2));
            }
            done.store(true, Ordering::Relaxed);
        });
    }

    #[test]
    fn an_interrupt_ends_every_reader() {
        let (_dir, db) = library();
        let handle = db.interrupt_handle();
        let clock = Instant::now();
        let result = std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(30));
                handle.interrupt();
            });
            on_readers(
                db.connection(),
                |_| Ok(()),
                |(), conn, _| {
                    // Would never return.
                    conn.query_row(
                        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n) SELECT count(*) FROM n",
                        [],
                        |r| r.get::<_, i64>(0),
                    )
                },
            )
        });
        let code = result.unwrap_err().sqlite_error_code();
        assert_eq!(code, Some(rusqlite::ErrorCode::OperationInterrupted));
        assert!(clock.elapsed() < Duration::from_secs(20));
        // The next read isn't affected.
        assert_same(&db, &text("railways"));
    }

    #[test]
    fn a_read_that_cannot_be_shared_is_left_to_one_connection() {
        let (_dir, db) = library();
        let failed = on_readers(
            db.connection(),
            |_| Ok(()),
            |(), conn, _| conn.query_row("SELECT 1 WHERE 0", [], |r| r.get::<_, i64>(0)),
        );
        assert!(failed.unwrap().is_none());
        let lost = on_readers(
            db.connection(),
            |_| Ok(vec![0; 0]),
            |none: &Vec<i32>, _, _| Ok(none[0]),
        );
        assert!(lost.unwrap().is_none());
        // Readers don't see what this transaction has changed.
        let railways = db.query_view_ids(&text("railways"), NOW, true).unwrap();
        db.connection()
            .execute_batch("BEGIN; UPDATE episode SET title_folded = 'railways'")
            .unwrap();
        let changed = db.query_view_ids(&text("railways"), NOW, true).unwrap();
        assert!(changed.len() > railways.len());
        db.connection().execute_batch("ROLLBACK").unwrap();
        assert_same(&db, &text("railways"));
    }

    /// `LIKE` ignores the case of ASCII letters, and finding the bytes doesn't.
    #[test]
    fn folded_text_has_no_capitals() {
        for c in ('\0'..=char::MAX).step_by(1) {
            let folded = mentions::fold(&c.to_string());
            assert!(!folded.contains(|c: char| c.is_ascii_uppercase() || c == '\0'));
        }
    }
}
