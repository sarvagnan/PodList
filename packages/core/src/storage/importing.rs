//! What a first import keeps instead of the indexes of `episode`, until every Episode is here.
//!
//! Dates and ids arrive in no order. With an index on them, each page of 500 Episodes changes about
//! as many pages of that index, and SQLite writes each of those twice. So the import takes the
//! indexes away, and [`LocalDatabase::build_indexes`] makes them once at the end.
//!
//! Lists still have to work meanwhile, as they do when the server is lost. `importing_order` has what
//! they need of each Episode. It is in runs, each in order by itself: a transaction adds its own at
//! the end, where nothing has to be rewritten, and [`merge_runs`] keeps them few enough to look in
//! all of them. Rows saved any other way go to run 0, by triggers. Then:
//!
//! - `importing_index` holds the indexes to make, as they were. While it exists the lists read
//!   `importing_brief`, which is a view of all runs. See [`for_lists`].
//! - A Library that had Episodes before is copied a few Podcasts at a time. `importing_copied` has the
//!   last of them until all are there, and only then the indexes go.
//! - The catalogue isn't complete while `importing_run` exists, whatever `librarySyncCompleted` says.
//!
//! A Library that Rust made and that has no Episodes yet also goes without its two keys, the id and
//! the GUID within a Podcast, which cost as much as the indexes by date. SQLite can't take a key from
//! a table, so [`without_keys`] makes the table again. Then `importing_id` has the row of each id, in
//! the same runs, and [`ById`] is how everything finds an Episode. The keys come back as unique
//! indexes, which do the same. Until then only [`Seen`] keeps an Episode from being saved twice, and
//! nothing checks that a GUID is unique before its index is made.
//!
//! Everything here is worked out from `episode` and can be made again. An older build that opens a
//! Library without indexes by date works too, as the triggers are in the file, but its lists are
//! slow. It refuses one without keys, as it couldn't save an Episode there.

use super::database::{LocalDatabase, StorageError, turns};
use super::provisional::with_facts;
use super::schema::table_exists;
use rusqlite::{Connection, ErrorCode, OptionalExtension, params};
use std::borrow::Cow;

#[cfg(feature = "sync")]
use super::database::native::{Own, mark_own};
#[cfg(feature = "sync")]
use super::import::CatalogueRow;
#[cfg(feature = "sync")]
use std::sync::Arc;
#[cfg(feature = "sync")]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(feature = "sync")]
use std::time::Duration;

/// Episodes of a run that isn't merged again. A merge is part of a page's transaction, so this is
/// also what an edit may have to wait for.
#[cfg(all(feature = "sync", not(test)))]
const LARGE_RUN: i64 = 16_384;
#[cfg(all(feature = "sync", test))]
const LARGE_RUN: i64 = 1_000;
/// Smaller runs than this many are left alone, if there are few Episodes in them.
#[cfg(all(feature = "sync", not(test)))]
const SMALL_RUNS: usize = 32;
#[cfg(all(feature = "sync", test))]
const SMALL_RUNS: usize = 6;

#[cfg(feature = "sync")]
const TABLES: &str = "
    CREATE TABLE importing_run (run INTEGER PRIMARY KEY, episodes INTEGER NOT NULL);
    INSERT INTO importing_run VALUES (0, 0);
    CREATE TABLE importing_copied (subscription_id TEXT NOT NULL);
    CREATE TABLE importing_order (
        run INTEGER NOT NULL, subscription_id TEXT NOT NULL, published INTEGER NOT NULL,
        id TEXT NOT NULL, duration REAL, episode INTEGER NOT NULL,
        PRIMARY KEY (run, subscription_id, published DESC, id)
    ) WITHOUT ROWID;
    CREATE VIEW importing_brief AS
        SELECT o.id, o.subscription_id, o.published, o.duration, o.episode AS rowid
        FROM importing_run r CROSS JOIN importing_order o ON o.run = r.run;
    CREATE TRIGGER importing_insert AFTER INSERT ON episode
    WHEN NOT EXISTS (SELECT 1 FROM importing_copied WHERE subscription_id < new.subscription_id) BEGIN
        INSERT INTO importing_order
            VALUES (0, new.subscription_id, new.published, new.id, new.duration, new.rowid);
        UPDATE importing_run SET episodes = episodes + 1 WHERE run = 0;
    END;
    CREATE TRIGGER importing_delete AFTER DELETE ON episode BEGIN
        DELETE FROM importing_order WHERE run IN (SELECT run FROM importing_run)
            AND subscription_id = old.subscription_id AND published = old.published AND id = old.id;
    END;
    CREATE TRIGGER importing_update AFTER UPDATE OF subscription_id, published, duration ON episode
    WHEN old.subscription_id IS NOT new.subscription_id OR old.published IS NOT new.published
        OR old.duration IS NOT new.duration BEGIN
        DELETE FROM importing_order WHERE run IN (SELECT run FROM importing_run)
            AND subscription_id = old.subscription_id AND published = old.published AND id = old.id;
        INSERT INTO importing_order
            SELECT 0, new.subscription_id, new.published, new.id, new.duration, new.rowid
            WHERE NOT EXISTS (SELECT 1 FROM importing_copied WHERE subscription_id < new.subscription_id);
        UPDATE importing_run SET episodes = episodes + 1 WHERE run = 0;
    END;";

/// In addition, for a table without keys.
#[cfg(feature = "sync")]
const ID_TABLES: &str = "
    CREATE TABLE importing_id (
        run INTEGER NOT NULL, id TEXT NOT NULL, episode INTEGER NOT NULL, PRIMARY KEY (run, id)
    ) WITHOUT ROWID;
    CREATE VIEW importing_by_id AS
        SELECT k.id, k.episode FROM importing_run r CROSS JOIN importing_id k ON k.run = r.run;
    CREATE TRIGGER importing_id_insert AFTER INSERT ON episode BEGIN
        INSERT INTO importing_id VALUES (0, new.id, new.rowid);
    END;
    CREATE TRIGGER importing_id_delete AFTER DELETE ON episode BEGIN
        DELETE FROM importing_id WHERE run IN (SELECT run FROM importing_run) AND id = old.id;
    END;";

#[cfg(feature = "sync")]
/// Removes all of it.
const NO_TABLES: &str = "
    DROP TRIGGER importing_insert;
    DROP TRIGGER importing_delete;
    DROP TRIGGER importing_update;
    DROP TRIGGER IF EXISTS importing_id_insert;
    DROP TRIGGER IF EXISTS importing_id_delete;
    DROP VIEW importing_brief;
    DROP VIEW IF EXISTS importing_by_id;
    DROP TABLE IF EXISTS importing_id;
    DROP TABLE importing_order;
    DROP TABLE importing_copied;
    DROP TABLE importing_run;
    DROP TABLE IF EXISTS importing_index;";

/// Whether an import has yet to build indexes.
pub(super) fn unfinished(conn: &Connection) -> rusqlite::Result<bool> {
    table_exists(conn, "importing_run")
}

/// Whether lists can't use the indexes by date.
pub(super) fn without_dates(conn: &Connection) -> rusqlite::Result<bool> {
    table_exists(conn, "importing_index")
}

/// Whether lists have an index by length, which is made after the first import.
pub(super) fn with_lengths(conn: &Connection) -> rusqlite::Result<bool> {
    let sql = "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type = 'index'
        AND name IN ('episode_length', 'episode_duration_asc'))";
    conn.query_row(sql, [], |r| r.get(0))
}

/// How to find an Episode by its id: with the key, or in the runs of an import that has none yet.
/// Ask for this and run the query in one snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ById {
    key: bool,
}

impl ById {
    pub fn now(conn: &Connection) -> rusqlite::Result<Self> {
        Ok(Self {
            key: !table_exists(conn, "importing_id")?,
        })
    }

    /// The condition that the row of `episode` called `e` has this id.
    pub fn is(self, e: &str, id: &str) -> String {
        match self.key {
            true => format!("{e}.id = {id}"),
            false => {
                format!("{e}.rowid = (SELECT k.episode FROM importing_by_id k WHERE k.id = {id})")
            }
        }
    }

    /// The condition that it has one of these ids.
    pub fn is_in(self, e: &str, ids: &str) -> String {
        match self.key {
            true => format!("{e}.id IN ({ids})"),
            false => format!(
                "{e}.rowid IN (SELECT k.episode FROM importing_by_id k WHERE k.id IN ({ids}))"
            ),
        }
    }

    /// The condition that it is of this Podcast.
    pub fn of_podcast(self, e: &str, podcast: &str) -> String {
        match self.key {
            true => format!("{e}.subscription_id = {podcast}"),
            false => format!(
                "{e}.rowid IN (SELECT b.rowid FROM importing_brief b WHERE b.subscription_id = {podcast})"
            ),
        }
    }

    /// What an insert takes as the rowid: that of the Episode with this id, or none if it is new. A
    /// conflict on it stands for one on the id.
    pub fn row(self, id: &str) -> Option<String> {
        (!self.key).then(|| format!("(SELECT k.episode FROM importing_by_id k WHERE k.id = {id})"))
    }
}

/// Have a compiled query read what is there now: the server's facts, as in [`with_facts`], and the
/// runs of an import. Call this and run the query in one snapshot.
pub(super) fn current<'a>(conn: &Connection, sql: &'a str) -> rusqlite::Result<Cow<'a, str>> {
    let sql = with_facts(conn, sql)?;
    Ok(match for_lists(conn, &sql)? {
        Cow::Borrowed(_) => sql,
        Cow::Owned(sql) => Cow::Owned(sql),
    })
}

/// Have a query for a list read the runs instead of `episode`, while there are no indexes for it.
/// One that needs an Episode's text, or begins with a few Episodes, still reads their rows.
pub(super) fn for_lists<'a>(conn: &Connection, sql: &'a str) -> rusqlite::Result<Cow<'a, str>> {
    const STATE: &str = "st ON st.episode_id = e.id";
    const HAS_STATE: &str = "e.id = st.episode_id";
    const IN_PROGRESS: &str =
        "e.id IN (SELECT x.episode_id FROM entry_index x WHERE x.position > 0)";
    if !sql.contains("episode") || !without_dates(conn)? {
        return Ok(Cow::Borrowed(sql));
    }
    let by_id = ById::now(conn)?;
    let mut sql = sql
        .replace("episode e2", "importing_brief e2")
        .replace("episode AS e ", "importing_brief AS e ");
    // Only what has State, so that comes first and the Episode is found by its id.
    let with_state =
        sql.contains("\nJOIN episode_state st") || sql.contains("\nJOIN effective_state st");
    let few = with_state || sql.contains(HAS_STATE) || sql.contains(IN_PROGRESS);
    if few && !by_id.key {
        if with_state {
            let row = by_id.is("e", "st.episode_id");
            sql = sql.replacen(STATE, &format!("{STATE} AND {row}"), 1);
        }
        sql = sql
            .replace(HAS_STATE, &by_id.is("e", "st.episode_id"))
            .replace(
                IN_PROGRESS,
                "e.rowid IN (SELECT k.episode FROM entry_index x
                CROSS JOIN importing_by_id k ON k.id = x.episode_id WHERE x.position > 0)",
            );
    }
    if !few && !sql.contains("_folded") && !sql.contains("NOT INDEXED") {
        for end in [" ", "\n"] {
            sql = sql.replace(
                &format!("episode e{end}"),
                &format!("importing_brief e{end}"),
            );
        }
    }
    Ok(Cow::Owned(sql))
}

/// What a transaction inserted without triggers, until it is saved as a run. One large run costs much
/// less than a small one for each page, which would then be merged. Save it before anything else in
/// the transaction looks for Episodes or changes them, and at the end.
#[cfg(feature = "sync")]
#[derive(Default)]
pub(super) struct NewRun {
    rows: Vec<NewRow>,
    /// The Podcast and the id of each row, which take less memory together than as strings.
    text: String,
    /// Hashes of the ids. Only filled if the table has no keys.
    ids: std::collections::HashSet<u64>,
}

#[cfg(feature = "sync")]
struct NewRow {
    /// Where its Podcast begins in the text, its id, and where that ends.
    text: [usize; 3],
    published: i64,
    duration: Option<f64>,
    row: i64,
}

#[cfg(feature = "sync")]
impl NewRow {
    fn podcast<'a>(&self, text: &'a str) -> &'a str {
        &text[self.text[0]..self.text[1]]
    }

    fn id<'a>(&self, text: &'a str) -> &'a str {
        &text[self.text[1]..self.text[2]]
    }
}

#[cfg(feature = "sync")]
impl NewRun {
    /// Add rows whose rowids follow `last`.
    pub fn add(
        &mut self,
        conn: &Connection,
        rows: &[CatalogueRow],
        last: i64,
    ) -> rusqlite::Result<()> {
        if rows.is_empty() || !unfinished(conn)? {
            return Ok(());
        }
        for (row, CatalogueRow { episode: e, .. }) in (last + 1..).zip(rows) {
            let podcast = self.text.len();
            self.text.push_str(&e.subscription_id);
            let id = self.text.len();
            self.text.push_str(&e.id);
            self.rows.push(NewRow {
                text: [podcast, id, self.text.len()],
                published: e.published,
                duration: e.duration,
                row,
            });
        }
        if self.rows.len() as i64 >= LARGE_RUN {
            self.save(conn)?;
        }
        Ok(())
    }

    pub fn save(&mut self, conn: &Connection) -> rusqlite::Result<()> {
        let Self { rows, text, ids } = self;
        if rows.is_empty() {
            return Ok(());
        }
        let run = new_run(conn, rows.len() as i64)?;
        rows.sort_unstable_by(|a, b| {
            let podcast = a.podcast(text).cmp(b.podcast(text));
            let newest = || b.published.cmp(&a.published);
            podcast
                .then_with(newest)
                .then_with(|| a.id(text).cmp(b.id(text)))
        });
        let mut add =
            conn.prepare_cached("INSERT INTO importing_order VALUES (?, ?, ?, ?, ?, ?)")?;
        for e in rows.iter() {
            add.execute(params![
                run,
                e.podcast(text),
                e.published,
                e.id(text),
                e.duration,
                e.row
            ])?;
        }
        if !ById::now(conn)?.key {
            rows.sort_unstable_by(|a, b| a.id(text).cmp(b.id(text)));
            let mut add = conn.prepare_cached("INSERT INTO importing_id VALUES (?, ?, ?)")?;
            for e in rows.iter() {
                add.execute(params![run, e.id(text), e.row])?;
            }
        }
        rows.clear();
        text.clear();
        ids.clear();
        Ok(())
    }
}

#[cfg(feature = "sync")]
fn new_run(conn: &Connection, episodes: i64) -> rusqlite::Result<i64> {
    conn.prepare_cached("INSERT INTO importing_run (episodes) VALUES (?)")?
        .execute([episodes])?;
    Ok(conn.last_insert_rowid())
}

/// Make one run of the small ones, once there are enough of them. Call this at the end of each
/// transaction that saves pages.
#[cfg(feature = "sync")]
pub(super) fn merge_runs(conn: &Connection) -> rusqlite::Result<()> {
    if !unfinished(conn)? {
        return Ok(());
    }
    let small: Vec<(i64, i64)> = conn
        .prepare_cached("SELECT run, episodes FROM importing_run WHERE run = 0 OR episodes < ?")?
        .query_map([LARGE_RUN], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if small.len() <= SMALL_RUNS
        && small.iter().map(|(_, episodes)| episodes).sum::<i64>() < LARGE_RUN
    {
        return Ok(());
    }
    let runs: Vec<i64> = small.iter().map(|(run, _)| *run).collect();
    let merged = new_run(conn, 0)?;
    let episodes = copy_in_order(
        conn,
        &runs,
        merged,
        "SELECT subscription_id, published, id, duration, episode FROM importing_order
         WHERE run = ? ORDER BY subscription_id, published DESC, id",
        "INSERT INTO importing_order VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    let without_key = !ById::now(conn)?.key;
    if without_key {
        copy_in_order(
            conn,
            &runs,
            merged,
            "SELECT '', 0, id, NULL, episode FROM importing_id WHERE run = ? ORDER BY id",
            "INSERT INTO importing_id VALUES (?1, ?4, ?6)",
        )?;
    }
    let runs: Vec<_> = runs.iter().map(i64::to_string).collect();
    let runs = runs.join(",");
    if without_key {
        conn.execute(
            &format!("DELETE FROM importing_id WHERE run IN ({runs})"),
            [],
        )?;
    }
    conn.execute_batch(&format!(
        "DELETE FROM importing_order WHERE run IN ({runs});
         DELETE FROM importing_run WHERE run > 0 AND run IN ({runs});
         UPDATE importing_run SET episodes = 0 WHERE run = 0;
         UPDATE importing_run SET episodes = {episodes} WHERE run = {merged};"
    ))
}

/// Copy runs, each in order by itself, into one in order. SQLite would sort them again, for which it
/// takes four megabytes. `read` gives a row's Podcast, date, id, duration and rowid.
#[cfg(feature = "sync")]
fn copy_in_order(
    conn: &Connection,
    runs: &[i64],
    merged: i64,
    read: &str,
    write: &str,
) -> rusqlite::Result<usize> {
    use std::cmp::Reverse;
    use std::collections::{BinaryHeap, VecDeque};

    /// Rows to read of a run at a time. Writing to the table makes SQLite look for its place there
    /// again before it reads on.
    const AHEAD: usize = 64;
    type Place = (String, Reverse<i64>, String);
    type Ahead = VecDeque<(Place, Option<f64>, i64)>;
    let fill = |rows: &mut rusqlite::Rows, ahead: &mut Ahead| -> rusqlite::Result<()> {
        while ahead.len() < AHEAD
            && let Some(row) = rows.next()?
        {
            let place = (row.get(0)?, Reverse(row.get(1)?), row.get(2)?);
            ahead.push_back((place, row.get(3)?, row.get(4)?));
        }
        Ok(())
    };
    let mut statements = Vec::with_capacity(runs.len());
    for _ in runs {
        statements.push(conn.prepare(read)?);
    }
    let mut from = Vec::with_capacity(runs.len());
    // The place of the next row of each run, with the first of them on top.
    let mut next = BinaryHeap::with_capacity(runs.len());
    for (at, (statement, run)) in statements.iter_mut().zip(runs).enumerate() {
        let (mut rows, mut ahead) = (statement.query([run])?, Ahead::new());
        fill(&mut rows, &mut ahead)?;
        next.extend(ahead.front().map(|row| Reverse((row.0.clone(), at))));
        from.push((rows, ahead));
    }
    let mut add = conn.prepare_cached(write)?;
    let mut copied = 0;
    while let Some(Reverse((_, at))) = next.pop() {
        let (rows, ahead) = &mut from[at];
        if let Some(((podcast, Reverse(published), id), duration, episode)) = ahead.pop_front() {
            add.execute(params![merged, podcast, published, id, duration, episode])?;
            copied += 1;
        }
        if ahead.is_empty() {
            fill(rows, ahead)?;
        }
        next.extend(ahead.front().map(|row| Reverse((row.0.clone(), at))));
    }
    Ok(copied)
}

/// The indexes that go. A partial one costs nothing for rows that it leaves out.
#[cfg(feature = "sync")]
const SET_ASIDE: &str = "
    FROM sqlite_schema s JOIN pragma_index_list('episode') i ON i.name = s.name
    WHERE s.type = 'index' AND i.origin = 'c' AND NOT i.\"unique\" AND NOT i.partial";

/// Take the keys from `episode`, and its indexes with them. Only for a Library of Rust's own that has
/// no Episodes. False, with nothing changed, if the table isn't as expected.
#[cfg(feature = "sync")]
pub(super) fn without_keys(conn: &Connection) -> rusqlite::Result<bool> {
    const ID: [&str; 2] = ["id TEXT PRIMARY KEY", "id TEXT NOT NULL"];
    const GUID: &str = "UNIQUE (subscription_id, guid)";
    if unfinished(conn)? {
        return Ok(false);
    }
    let sql: String = conn.query_row(
        "SELECT sql FROM sqlite_schema WHERE type = 'table' AND name = 'episode'",
        [],
        |r| r.get(0),
    )?;
    let Some((columns, rest)) = sql.split_once(GUID) else {
        return Ok(false);
    };
    let Some(columns) = columns
        .trim_end()
        .strip_suffix(',')
        .filter(|c| c.contains(ID[0]))
    else {
        return Ok(false);
    };
    let bare = format!("{}{rest}", columns.replacen(ID[0], ID[1], 1));
    let list = |sql: &str| -> rusqlite::Result<Vec<(String, String)>> {
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect()
    };
    let indexes = list(&format!("SELECT s.name, s.sql {SET_ASIDE}"))?;
    let triggers = list(
        "SELECT name, sql FROM sqlite_schema WHERE type = 'trigger' AND tbl_name = 'episode'",
    )?;
    conn.execute_batch("DROP TABLE episode")?;
    conn.execute_batch(&bare)?;
    for (_, trigger) in triggers {
        conn.execute_batch(&trigger)?;
    }
    conn.execute_batch(TABLES)?;
    conn.execute_batch(ID_TABLES)?;
    conn.execute_batch(INDEXES)?;
    let keys = [
        (
            "episode_id",
            "CREATE UNIQUE INDEX episode_id ON episode (id)",
        ),
        (
            "episode_guid",
            "CREATE UNIQUE INDEX episode_guid ON episode (subscription_id, guid)",
        ),
    ];
    let mut add = conn.prepare("INSERT INTO importing_index VALUES (?, ?)")?;
    for (name, sql) in keys {
        add.execute([name, sql])?;
    }
    for (name, sql) in indexes {
        add.execute([name, sql])?;
    }
    mark_own(conn, Own::WithoutKeys)?;
    Ok(true)
}

/// The indexes to make, in this order.
#[cfg(feature = "sync")]
const INDEXES: &str = "CREATE TABLE importing_index (name TEXT PRIMARY KEY, sql TEXT NOT NULL)";

/// Add a run with the next Podcasts of a Library that had Episodes before. After the last of them,
/// lists read the runs.
#[cfg(feature = "sync")]
fn copy_some(conn: &Connection, copied: &str) -> rusqlite::Result<()> {
    let mut next = conn.prepare(
        "SELECT subscription_id, episodes FROM episode_totals WHERE subscription_id > ? ORDER BY 1",
    )?;
    let (mut rows, mut last, mut episodes) = (next.query([copied])?, None::<String>, 0);
    while episodes < LARGE_RUN
        && let Some(row) = rows.next()?
    {
        last = Some(row.get(0)?);
        episodes += row.get::<_, i64>(1)?;
    }
    let Some(last) = last else {
        return conn.execute_batch(&format!(
            "DELETE FROM importing_copied;
             {INDEXES};
             INSERT INTO importing_index SELECT s.name, s.sql {SET_ASIDE};"
        ));
    };
    let run = new_run(conn, episodes)?;
    conn.execute(
        "INSERT INTO importing_order
         SELECT ?, subscription_id, published, id, duration, rowid FROM episode
         WHERE subscription_id > ? AND subscription_id <= ?
         ORDER BY subscription_id, published DESC, id",
        params![run, copied, last],
    )?;
    conn.execute("UPDATE importing_copied SET subscription_id = ?", [last])?;
    Ok(())
}

/// The ids that an import without keys has saved, so that it needn't look for each new one in every
/// run. It may take a new id for one that is there, which is then looked for, but never the other way
/// round. A million take about a megabyte and a half.
#[cfg(feature = "sync")]
#[derive(Default)]
pub(crate) struct Seen {
    /// Each holds twice as many as the one before.
    filters: Vec<Filter>,
    /// The last run whose ids are in here, whoever added it.
    run: i64,
}

#[cfg(feature = "sync")]
struct Filter {
    bits: Vec<u64>,
    room: usize,
}

#[cfg(feature = "sync")]
impl Seen {
    const FIRST: usize = 1 << 16;
    /// For each id. With five of them set, less than one new id in two hundred is looked for.
    const BITS: usize = 12;

    /// Add what others saved, or this import before a failure or a restart. Call this at the
    /// beginning of a transaction, when all it can see is there to stay.
    pub fn catch_up(&mut self, conn: &Connection) -> rusqlite::Result<()> {
        if ById::now(conn)?.key {
            return Ok(());
        }
        let last = conn
            .prepare_cached("SELECT max(run) FROM importing_run")?
            .query_row([], |r| r.get(0))?;
        // Runs only ever get higher numbers, unless someone started the import again.
        if last < self.run {
            *self = Self::default();
        }
        let mut stmt =
            conn.prepare_cached("SELECT id FROM importing_id WHERE run > ? AND run <= ?")?;
        let mut rows = stmt.query([self.run, last])?;
        while let Some(row) = rows.next()? {
            self.add(row.get_ref(0)?.as_str()?);
        }
        self.run = last;
        Ok(())
    }

    /// False if it was there already, or seems to be.
    pub fn add(&mut self, id: &str) -> bool {
        let hash = Self::hash(id);
        if self.filters.iter().any(|f| f.has(hash)) {
            return false;
        }
        if self.filters.last().is_none_or(|f| f.room == 0) {
            let room = Self::FIRST << self.filters.len();
            let bits = vec![0; room * Self::BITS / 64];
            self.filters.push(Filter { bits, room });
        }
        if let Some(filter) = self.filters.last_mut() {
            filter.add(hash);
        }
        true
    }

    fn hash(id: &str) -> u64 {
        use std::hash::{DefaultHasher, Hasher};
        let mut hasher = DefaultHasher::new();
        hasher.write(id.as_bytes());
        hasher.finish()
    }
}

#[cfg(feature = "sync")]
impl Filter {
    fn places(&self, hash: u64) -> impl Iterator<Item = (usize, u64)> + use<> {
        let bits = self.bits.len() as u64 * 64;
        let step = hash >> 32 | 1;
        (0..5).map(move |n| {
            let at = hash.wrapping_add(step.wrapping_mul(n)) % bits;
            ((at / 64) as usize, 1 << (at % 64))
        })
    }

    fn has(&self, hash: u64) -> bool {
        self.places(hash).all(|(at, bit)| self.bits[at] & bit != 0)
    }

    fn add(&mut self, hash: u64) {
        for (at, bit) in self.places(hash) {
            self.bits[at] |= bit;
        }
        self.room -= 1;
    }
}

/// Finds out which of the rows to insert are there already, without a key that would say so.
#[cfg(feature = "sync")]
pub(super) struct NewIds<'a> {
    seen: &'a mut Seen,
    by_id: rusqlite::CachedStatement<'a>,
    /// Whether others saved Episodes that aren't in a run yet, and so aren't in `seen`.
    loose: bool,
    /// Those of the run that isn't saved yet.
    unsaved: &'a mut std::collections::HashSet<u64>,
}

#[cfg(feature = "sync")]
impl<'a> NewIds<'a> {
    /// `None` if the table has its key.
    pub fn start(
        conn: &'a Connection,
        seen: &'a mut Seen,
        run: &'a mut NewRun,
    ) -> rusqlite::Result<Option<Self>> {
        if ById::now(conn)?.key {
            return Ok(None);
        }
        let loose = conn
            .prepare_cached("SELECT EXISTS(SELECT 1 FROM importing_id WHERE run = 0)")?
            .query_row([], |r| r.get(0))?;
        Ok(Some(Self {
            seen,
            by_id: conn.prepare_cached("SELECT 1 FROM importing_by_id WHERE id = ?")?,
            loose,
            unsaved: &mut run.ids,
        }))
    }

    /// It may say no for one that is new, but never the other way round.
    pub fn is_new(&mut self, id: &str) -> rusqlite::Result<bool> {
        let unseen = self.seen.add(id);
        if (!unseen || self.loose) && self.by_id.exists([id])? {
            return Ok(false);
        }
        Ok(self.unsaved.insert(Seen::hash(id)))
    }
}

/// How often a build makes way for someone who wants to write, and starts again. After that they
/// wait until it is done, or steady edits would keep an import from ever ending.
#[cfg(all(feature = "sync", not(test)))]
const RETRIES: usize = 20;
#[cfg(all(feature = "sync", test))]
const RETRIES: usize = 3;

/// How far an import is with setting indexes aside.
#[cfg(feature = "sync")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Aside {
    NotYet,
    Partly,
    Done,
}

#[cfg(feature = "sync")]
impl LocalDatabase {
    /// Do a part of what it takes to import without the indexes by date, in a short transaction.
    /// Lists use them until the runs have every Episode.
    ///
    /// Call it after a page that isn't the last. The native clients take a Library back only when
    /// no Episode waits for the search index, so nothing begins before one does, and
    /// [`Self::index_search`] makes their indexes again first.
    pub(crate) fn set_indexes_aside(&self) -> Result<Aside, StorageError> {
        turns::give_way();
        self.write(|conn| {
            if !unfinished(conn)? {
                if !self.search_pending()? {
                    return Ok(Aside::NotYet);
                }
                conn.execute_batch(TABLES)?;
                conn.execute("INSERT INTO importing_copied VALUES ('')", [])?;
                return Ok(Aside::Partly);
            }
            if let Some(copied) = copied_to(conn)? {
                copy_some(conn, &copied)?;
                return Ok(Aside::Partly);
            }
            let index: Option<String> = conn
                .query_row(&format!("SELECT s.name {SET_ASIDE} LIMIT 1"), [], |r| {
                    r.get(0)
                })
                .optional()?;
            let Some(name) = index else {
                return Ok(Aside::Done);
            };
            conn.execute_batch(&format!("DROP INDEX \"{name}\""))?;
            Ok(Aside::Partly)
        })
    }

    /// Make the indexes that an import set aside, and remove what stood in for them. False if
    /// `stop` was set first. What is done stays done, and the next call goes on from there.
    ///
    /// SQLite makes an index in one transaction. So this gives up as soon as another connection
    /// wants to write, and tries again. It sorts in temporary files, four megabytes at a time, or as
    /// much as this connection has for its cache.
    pub(crate) fn build_indexes(&mut self, stop: &Arc<AtomicBool>) -> Result<bool, StorageError> {
        if !unfinished(self.connection())? {
            return Ok(true);
        }
        let _building = turns::building();
        if !self.make_each(next_index, stop)? {
            return Ok(false);
        }
        turns::give_way();
        self.write(|conn| {
            if !unfinished(conn)? {
                return Ok(());
            }
            let keys = ById::now(conn)?.key;
            conn.execute_batch(NO_TABLES)?;
            if !keys {
                mark_own(conn, Own::ComputedNotes)?;
            }
            Ok(())
        })?;
        Ok(true)
    }

    /// Make indexes until `next` has no more. False if `stop` was set first.
    fn make_each(&mut self, next: NextIndex, stop: &Arc<AtomicBool>) -> Result<bool, StorageError> {
        let _building = turns::building();
        let mut tries = 0;
        while next(self.connection())?.is_some() {
            turns::give_way();
            let (stopped, patient) = (Arc::clone(stop), tries < RETRIES);
            let give_up = move || stopped.load(Ordering::Relaxed) || (patient && turns::asked());
            self.connection_mut()
                .progress_handler(2_000, Some(give_up))?;
            // Another sync may have made one while this waited to write.
            let built = self.write(|conn| match next(conn)? {
                Some(sql) => Ok(conn.execute_batch(&sql)?),
                None => Ok(()),
            });
            self.connection_mut()
                .progress_handler(0, None::<fn() -> bool>)?;
            match built {
                Ok(()) => tries = 0,
                Err(StorageError::Sqlite(e))
                    if e.sqlite_error_code() == Some(ErrorCode::OperationInterrupted) =>
                {
                    tries += 1;
                }
                Err(e) => return Err(e),
            }
            if stop.load(Ordering::Relaxed) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Empty the cache of this connection, which a build on another one has no use for.
    pub(crate) fn release_memory(&self) -> Result<(), StorageError> {
        Ok(self.connection().release_memory()?)
    }

    /// The same through this connection, which nobody else waits for, on a thread of its own. It
    /// stops when `go_on` returns false.
    pub(crate) fn build_apart(self, go_on: &mut dyn FnMut() -> bool) -> Result<bool, StorageError> {
        self.apart(Self::build_indexes, go_on)
    }

    fn apart(
        mut self,
        build: impl FnOnce(&mut Self, &Arc<AtomicBool>) -> Result<bool, StorageError> + Send,
        go_on: &mut dyn FnMut() -> bool,
    ) -> Result<bool, StorageError> {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = &stop;
        std::thread::scope(|scope| {
            let build = scope.spawn(move || {
                // It reads the table once and writes each index from beginning to end.
                self.connection().pragma_update(None, "cache_size", -256)?;
                // Until the log is copied too, as that also locks others out.
                let _building = turns::building();
                let done = build(&mut self, stopped)?;
                // Give back the room that this took in the log. Not if someone reads from it or
                // writes now: then it is used again from the beginning later.
                let conn = self.connection();
                conn.busy_timeout(Duration::from_millis(50))?;
                // This locks nobody out, and leaves the next one little to do.
                conn.query_row("PRAGMA wal_checkpoint(PASSIVE)", [], |_| Ok(()))?;
                conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
                Ok(done)
            });
            while !build.is_finished() {
                if !go_on() {
                    stop.store(true, Ordering::Relaxed);
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            build
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
        })
    }

    /// Before the search index is built for a Library that a native client may take back after
    /// that: give it the indexes it came with. The next import sets them aside again.
    pub(super) fn restore_native_indexes(
        &mut self,
        progress: &mut dyn FnMut(usize) -> bool,
    ) -> Result<bool, StorageError> {
        if self.native_profile()?.is_none() || !unfinished(self.connection())? {
            return Ok(true);
        }
        match self.reopen()? {
            Some(own) => own.build_apart(&mut || progress(0)),
            None => self.build_indexes(&Arc::default()),
        }
    }
}

#[cfg(feature = "sync")]
impl LocalDatabase {
    /// Once the first import is done, make the index for lists by length. Without it the first rows
    /// of one take a look at every Episode. Only here, so that no import has to wait for it. The
    /// clients' own Libraries have others, and don't mind this one if they take a Library back.
    pub(super) fn index_lengths(
        &mut self,
        progress: &mut dyn FnMut(usize) -> bool,
    ) -> Result<(), StorageError> {
        if length_index(self.connection())?.is_none()
            || self.catalogue_size()? < LONG
            || !(self.catalogue_complete()? || self.get_meta("libraryCursor")?.is_none())
        {
            return Ok(());
        }
        let build = |db: &mut Self, stop: &Arc<AtomicBool>| db.make_each(length_index, stop);
        match self.reopen()? {
            Some(own) => own.apart(build, &mut || progress(0))?,
            None => build(self, &Arc::default())?,
        };
        Ok(())
    }
}

/// Episodes that are looked at in a moment.
#[cfg(all(feature = "sync", not(test)))]
const LONG: usize = 5_000;
#[cfg(all(feature = "sync", test))]
const LONG: usize = 500;

/// What makes the next index, if one is missing.
#[cfg(feature = "sync")]
type NextIndex = fn(&Connection) -> Result<Option<String>, StorageError>;

#[cfg(feature = "sync")]
fn length_index(conn: &Connection) -> Result<Option<String>, StorageError> {
    Ok((!with_lengths(conn)? && !unfinished(conn)?).then(|| {
        "CREATE INDEX episode_length ON episode (duration, id, subscription_id, published)".into()
    }))
}

/// What makes the first index that is missing.
fn next_index(conn: &Connection) -> Result<Option<String>, StorageError> {
    if !without_dates(conn)? {
        return Ok(None);
    }
    Ok(conn
        .query_row(
            "SELECT sql FROM importing_index
             WHERE name NOT IN (SELECT name FROM sqlite_schema WHERE type = 'index')
             ORDER BY rowid LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?)
}

/// The last Podcast that was copied, while there are more.
#[cfg(feature = "sync")]
pub(super) fn copied_to(conn: &Connection) -> rusqlite::Result<Option<String>> {
    conn.query_row("SELECT subscription_id FROM importing_copied", [], |r| {
        r.get(0)
    })
    .optional()
}

#[cfg(all(test, feature = "sync"))]
mod tests;
