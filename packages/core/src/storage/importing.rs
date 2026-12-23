//! What a first import keeps instead of the indexes of `episode`, until every Episode is here.
//!
//! Dates and ids arrive in no order. With an index on them, each page of 500 Episodes changes about
//! as many pages of that index, and SQLite writes each of those twice. So the import takes the
//! indexes away, and [`LocalDatabase::build_indexes`] makes them once at the end.
//!
//! Lists still have to work meanwhile, as they do when the server is lost. `importing_order` has what
//! they need of each Episode. It is in runs, each in order by itself: a page adds one at the end,
//! where nothing has to be rewritten, and [`merge_runs`] keeps them few enough to look in all of
//! them. Rows saved any other way go to run 0, by triggers. Then:
//!
//! - `importing_index` holds the indexes to make, as they were. While it exists the lists read
//!   `importing_brief`, which is a view of all runs. See [`for_lists`].
//! - A Library that had Episodes before is copied a few Podcasts at a time. `importing_copied` has the
//!   last of them until all are there, and only then the indexes go.
//! - The catalogue isn't complete while `importing_run` exists, whatever `librarySyncCompleted` says.
//!
//! Everything here is worked out from `episode` and can be made again. An older build that opens such
//! a Library works too, as its triggers and views are in the file, but its lists are slow.

use super::database::{LocalDatabase, StorageError, turns};
use super::provisional::with_facts;
use super::schema::table_exists;
use rusqlite::{Connection, ErrorCode, OptionalExtension, params};
use std::borrow::Cow;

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
#[cfg(not(test))]
const LARGE_RUN: i64 = 16_384;
#[cfg(test)]
const LARGE_RUN: i64 = 1_000;
/// Smaller runs than this many are left alone, if there are few Episodes in them.
#[cfg(not(test))]
const SMALL_RUNS: usize = 32;
#[cfg(test)]
const SMALL_RUNS: usize = 6;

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

/// Removes all of it.
const NO_TABLES: &str = "
    DROP TRIGGER importing_insert;
    DROP TRIGGER importing_delete;
    DROP TRIGGER importing_update;
    DROP VIEW importing_brief;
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
    /// Text, a scan for text, Played or Starred ones, their number, and those In Progress.
    const ROWS: [&str; 6] = [
        "_folded",
        "NOT INDEXED",
        "\nJOIN episode_state st",
        "\nJOIN effective_state st",
        "e.id = st.episode_id",
        "e.id IN (SELECT x.episode_id",
    ];
    if !sql.contains("episode") || !without_dates(conn)? {
        return Ok(Cow::Borrowed(sql));
    }
    let mut sql = sql
        .replace("episode e2", "importing_brief e2")
        .replace("episode AS e ", "importing_brief AS e ");
    if !ROWS.iter().any(|part| sql.contains(part)) {
        for end in [" ", "\n"] {
            sql = sql.replace(
                &format!("episode e{end}"),
                &format!("importing_brief e{end}"),
            );
        }
    }
    Ok(Cow::Owned(sql))
}

/// Add a run with the rows that `insert_new` inserted without triggers. Their rowids follow `last`.
#[cfg(feature = "sync")]
pub(super) fn add_run(conn: &Connection, rows: &[CatalogueRow], last: i64) -> rusqlite::Result<()> {
    if rows.is_empty() || !unfinished(conn)? {
        return Ok(());
    }
    let run = new_run(conn, rows.len() as i64)?;
    let mut order: Vec<_> = (last + 1..).zip(rows.iter().map(|r| &r.episode)).collect();
    order.sort_unstable_by(|(_, a), (_, b)| {
        let podcast = a.subscription_id.cmp(&b.subscription_id);
        podcast.then_with(|| (b.published, &a.id).cmp(&(a.published, &b.id)))
    });
    let mut add = conn.prepare_cached("INSERT INTO importing_order VALUES (?, ?, ?, ?, ?, ?)")?;
    for (row, e) in order {
        add.execute(params![
            run,
            e.subscription_id,
            e.published,
            e.id,
            e.duration,
            row
        ])?;
    }
    Ok(())
}

fn new_run(conn: &Connection, episodes: i64) -> rusqlite::Result<i64> {
    conn.prepare_cached("INSERT INTO importing_run (episodes) VALUES (?)")?
        .execute([episodes])?;
    Ok(conn.last_insert_rowid())
}

/// Make one run of the small ones, once there are enough of them. Call this after each page, in its
/// transaction.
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
    let runs: Vec<_> = small.iter().map(|(run, _)| run.to_string()).collect();
    let runs = runs.join(",");
    let merged = new_run(conn, 0)?;
    let episodes = conn.execute(
        &format!(
            "INSERT INTO importing_order
             SELECT ?, subscription_id, published, id, duration, episode
             FROM importing_order WHERE run IN ({runs})
             ORDER BY subscription_id, published DESC, id"
        ),
        [merged],
    )?;
    conn.execute_batch(&format!(
        "DELETE FROM importing_order WHERE run IN ({runs});
         DELETE FROM importing_run WHERE run > 0 AND run IN ({runs});
         UPDATE importing_run SET episodes = 0 WHERE run = 0;
         UPDATE importing_run SET episodes = {episodes} WHERE run = {merged};"
    ))
}

/// The indexes that go. A partial one costs nothing for rows that it leaves out.
#[cfg(feature = "sync")]
const SET_ASIDE: &str = "
    FROM sqlite_schema s JOIN pragma_index_list('episode') i ON i.name = s.name
    WHERE s.type = 'index' AND i.origin = 'c' AND NOT i.\"unique\" AND NOT i.partial";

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
             CREATE TABLE importing_index (name TEXT PRIMARY KEY, sql TEXT NOT NULL);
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
    /// wants to write, and tries again. It sorts in temporary files, with as much memory as this
    /// connection has for its cache.
    pub(crate) fn build_indexes(&mut self, stop: &Arc<AtomicBool>) -> Result<bool, StorageError> {
        if !unfinished(self.connection())? {
            return Ok(true);
        }
        let _building = turns::building();
        let mut tries = 0;
        while let Some(sql) = self.next_index()? {
            turns::give_way();
            let (stopped, patient) = (Arc::clone(stop), tries < RETRIES);
            let give_up = move || stopped.load(Ordering::Relaxed) || (patient && turns::asked());
            self.connection_mut()
                .progress_handler(2_000, Some(give_up))?;
            let built = self.write(|conn| Ok(conn.execute_batch(&sql)?));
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
        turns::give_way();
        self.write(|conn| Ok(conn.execute_batch(NO_TABLES)?))?;
        Ok(true)
    }

    /// The same through this connection, which nobody else waits for, on a thread of its own. It
    /// stops when `go_on` returns false.
    pub(crate) fn build_apart(
        mut self,
        go_on: &mut dyn FnMut() -> bool,
    ) -> Result<bool, StorageError> {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = &stop;
        std::thread::scope(|scope| {
            let build = scope.spawn(move || {
                let done = self.build_indexes(stopped)?;
                // Give back the room that this took in the log. Not if someone reads from it or
                // writes now: then it is used again from the beginning later.
                let conn = self.connection();
                conn.busy_timeout(Duration::from_millis(50))?;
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

    fn next_index(&self) -> Result<Option<String>, StorageError> {
        let conn = self.connection();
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
