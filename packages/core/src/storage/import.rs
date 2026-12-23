//! The first import of a catalogue, which may be a million Episodes.
//!
//! Later syncs save one page at a time through [`LocalDatabase::commit_catalogue_page`]. Doing
//! that for a whole catalogue rewrites the same index pages for every 500 Episodes and copies the
//! notes twice. This saves the same rows with less work:
//!
//! - After the first page, which is shown at once, a transaction takes pages for as long as they
//!   keep coming, up to a limit. It ends early when another connection wants to write. The resume
//!   point is saved with the last page in it.
//! - Rows that are new skip the triggers, whose work is then done once for all of them. A row that
//!   is already there, after an interrupted import for example, is saved as a later sync would.
//! - A Library that has no Episodes yet stops storing a second copy of notes that only differ in
//!   ASCII case. See [`compact_notes`].

use super::database::{LocalDatabase, StorageError, turns};
use crate::domain::mentions;
use crate::domain::types::{Episode, Subscription};
use rusqlite::config::DbConfig;
use rusqlite::types::ToSqlOutput;
use rusqlite::{Connection, params};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// An Episode with what is worked out from it before it is saved, so that other threads can.
pub(crate) struct CatalogueRow {
    pub episode: Episode,
    pub derived: Derived,
}

pub(crate) struct Derived {
    pub title_folded: String,
    pub notes: FoldedNotes,
    pub chapters: String,
}

/// Notes as search compares them.
pub(crate) enum FoldedNotes {
    /// What SQLite's `lower()` makes of them.
    Lower,
    Other(String),
}

impl CatalogueRow {
    pub fn new(episode: Episode) -> Result<Self, StorageError> {
        Ok(Self {
            derived: Derived::of(&episode)?,
            episode,
        })
    }
}

impl Derived {
    pub fn of(episode: &Episode) -> Result<Self, StorageError> {
        Ok(Self {
            title_folded: mentions::fold(&episode.title),
            notes: FoldedNotes::of(&episode.description),
            chapters: serde_json::to_string(&episode.chapters)?,
        })
    }
}

impl FoldedNotes {
    fn of(notes: &str) -> Self {
        // `lower()` changes ASCII letters only, and folding also drops NUL.
        if notes.bytes().all(|b| b != 0 && b < 0x80) {
            return Self::Lower;
        }
        let folded = mentions::fold(notes);
        let lower = notes.bytes().map(|b| b.to_ascii_lowercase());
        if folded.len() == notes.len() && folded.bytes().eq(lower) {
            Self::Lower
        } else {
            Self::Other(folded)
        }
    }
}

/// Where a Library keeps [`FoldedNotes`].
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum NotesColumn {
    /// `description_folded` holds all of them.
    Every,
    /// `notes_folded` holds those that `lower()` can't make, and `description_folded` is computed.
    Exceptions,
}

impl NotesColumn {
    pub fn of(conn: &Connection) -> rusqlite::Result<Self> {
        let compact = conn
            .prepare_cached(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_xinfo('episode') WHERE name='notes_folded')",
            )?
            .query_row([], |r| r.get(0))?;
        Ok(if compact {
            Self::Exceptions
        } else {
            Self::Every
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Every => "description_folded",
            Self::Exceptions => "notes_folded",
        }
    }

    pub fn value<'a>(self, episode: &Episode, folded: &'a FoldedNotes) -> ToSqlOutput<'a> {
        match (self, folded) {
            (_, FoldedNotes::Other(folded)) => ToSqlOutput::from(folded.as_str()),
            (Self::Exceptions, FoldedNotes::Lower) => ToSqlOutput::from(rusqlite::types::Null),
            (Self::Every, FoldedNotes::Lower) => {
                ToSqlOutput::from(episode.description.to_ascii_lowercase())
            }
        }
    }
}

/// Folded notes are mostly the notes in lower case, and half of a large Library. Compute them
/// where `lower()` is enough, and keep only the others. `description_folded` reads as before, for
/// every query and trigger, but can't be written.
///
/// Only for a Library that Rust made and that has no Episodes yet. The native clients write the
/// column themselves and take their Libraries back. True if it was changed.
fn compact_notes(conn: &Connection) -> rusqlite::Result<bool> {
    const WATCHED: &str = "UPDATE OF title_folded, description_folded ON";
    let empty = conn.query_row(
        "SELECT NOT EXISTS(SELECT 1 FROM episode) AND NOT EXISTS(SELECT 1 FROM sqlite_schema
            WHERE name IN ('apple_migration', 'android_migration', 'local_operation'))",
        [],
        |r| r.get::<_, bool>(0),
    )?;
    if !empty || NotesColumn::of(conn)? == NotesColumn::Exceptions {
        return Ok(false);
    }
    // A column that a trigger names can't be dropped, so put the triggers back afterwards.
    let triggers: Vec<(String, String)> = conn
        .prepare("SELECT name, sql FROM sqlite_schema WHERE type='trigger' AND tbl_name='episode'")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (name, _) in &triggers {
        conn.execute_batch(&format!("DROP TRIGGER \"{name}\""))?;
    }
    conn.execute_batch(
        "ALTER TABLE episode DROP COLUMN description_folded;
         ALTER TABLE episode ADD COLUMN notes_folded TEXT;
         ALTER TABLE episode ADD COLUMN description_folded TEXT
            GENERATED ALWAYS AS (coalesce(notes_folded, lower(description))) VIRTUAL;",
    )?;
    for (_, sql) in &triggers {
        // An update names the columns it sets, never a computed one.
        conn.execute_batch(&sql.replace(
            WATCHED,
            "UPDATE OF title_folded, description, notes_folded ON",
        ))?;
    }
    Ok(true)
}

/// Some pages of the catalogue, whose Episodes all have their Subscription.
pub(crate) struct CatalogueBatch {
    pub subscriptions: Vec<Subscription>,
    pub rows: Vec<CatalogueRow>,
    /// Where to go on from once these are saved. `None` while Episodes before it are missing.
    pub cursor: Option<i64>,
}

/// What an import can save next in the same transaction.
pub(crate) enum More {
    Batch(CatalogueBatch),
    NotYet,
    Nothing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Imported {
    /// The saved resume point.
    pub cursor: i64,
    pub rows: usize,
}

/// The triggers that [`NewRows`] stands in for, as `schema.rs` defines them.
const REPLACED: [(&str, &str); 2] = [
    (
        "episode_search_insert",
        "CREATE TRIGGER episode_search_insert AFTER INSERT ON episode BEGIN
                INSERT INTO episode_search_pending SELECT new.rowid
                    WHERE EXISTS (SELECT 1 FROM sync_meta WHERE key='deferSearch');
                INSERT INTO episode_search(rowid,title_folded,description_folded)
                    SELECT new.rowid,new.title_folded,new.description_folded
                    WHERE NOT EXISTS (SELECT 1 FROM episode_search_pending WHERE episode_rowid=new.rowid);
            END",
    ),
    (
        "episode_total_insert",
        "CREATE TRIGGER episode_total_insert AFTER INSERT ON episode BEGIN
                INSERT INTO episode_totals VALUES(new.subscription_id, 1)
                ON CONFLICT(subscription_id) DO UPDATE SET episodes=episodes+1;
            END",
    ),
];

/// Whether inserting an Episode sets off those triggers and no others. Otherwise they all run.
fn known_triggers(conn: &Connection) -> rusqlite::Result<bool> {
    let words = |sql: &str| -> Vec<String> { sql.split_whitespace().map(str::to_owned).collect() };
    let mut stmt = conn.prepare(
        "SELECT name, sql FROM sqlite_schema WHERE type='trigger' AND tbl_name='episode'",
    )?;
    let mut rows = stmt.query([])?;
    let mut found = 0;
    while let Some(row) = rows.next()? {
        let (name, sql): (String, String) = (row.get(0)?, row.get(1)?);
        let sql = words(&sql);
        let on_insert = sql
            .iter()
            .take_while(|w| *w != "BEGIN")
            .any(|w| w == "INSERT");
        if on_insert
            && !REPLACED
                .iter()
                .any(|(n, text)| *n == name && words(text) == sql)
        {
            return Ok(false);
        }
        found += usize::from(on_insert);
    }
    Ok(found == REPLACED.len())
}

/// Turns triggers back on however the import ends. They are off for this connection only.
struct WithoutTriggers<'a>(&'a Connection);

impl<'a> WithoutTriggers<'a> {
    fn new(conn: &'a Connection) -> rusqlite::Result<Self> {
        conn.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_TRIGGER, false)?;
        Ok(Self(conn))
    }
}

impl Drop for WithoutTriggers<'_> {
    fn drop(&mut self) {
        let on = self
            .0
            .set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_TRIGGER, true);
        debug_assert!(on.is_ok());
    }
}

/// Inserts rows until one of them is already there. How many it inserted.
fn insert_new(
    conn: &Connection,
    rows: &[CatalogueRow],
    column: NotesColumn,
    totals: &mut BTreeMap<String, i64>,
) -> Result<usize, StorageError> {
    let _off = WithoutTriggers::new(conn)?;
    let last: i64 = conn.query_row("SELECT coalesce(max(rowid), 0) FROM episode", [], |r| {
        r.get(0)
    })?;
    let mut inserted = 0;
    {
        let mut insert = conn.prepare_cached(&format!(
            "INSERT INTO episode (id, subscription_id, guid, title, title_folded, description, {},
                published, duration, audio_url, website_url, artwork_url, chapters, audio_updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT(id) DO NOTHING",
            column.name()
        ))?;
        for row in rows {
            let e = &row.episode;
            let new = insert.execute(params![
                e.id,
                e.subscription_id,
                e.guid,
                e.title,
                row.derived.title_folded,
                e.description,
                column.value(e, &row.derived.notes),
                e.published,
                e.duration,
                e.audio_url,
                e.website_url_str(),
                e.artwork.as_ref().map(|a| a.url.as_str()),
                row.derived.chapters,
                e.audio_updated_at,
            ])?;
            if new == 0 {
                break;
            }
            inserted += 1;
            match totals.get_mut(&e.subscription_id) {
                Some(total) => *total += 1,
                None => _ = totals.insert(e.subscription_id.clone(), 1),
            }
        }
    }
    // Rowids follow on from the last, so these are the rows inserted here.
    conn.prepare_cached(
        "INSERT INTO episode_search_pending SELECT rowid FROM episode WHERE rowid > ?",
    )?
    .execute([last])?;
    Ok(inserted)
}

fn add_totals(conn: &Connection, totals: BTreeMap<String, i64>) -> rusqlite::Result<()> {
    let mut add = conn.prepare_cached(
        "INSERT INTO episode_totals VALUES (?, ?)
         ON CONFLICT(subscription_id) DO UPDATE SET episodes = episodes + excluded.episodes",
    )?;
    for (id, more) in totals {
        add.execute(params![id, more])?;
    }
    Ok(())
}

impl LocalDatabase {
    /// Save `first` and what `more` adds within `turn`, with the place to go on from, and leave
    /// them waiting for the search index. `more` may wait for as long as it is told. The start of
    /// the catalogue is saved by itself.
    ///
    /// `None`, with nothing saved, when the resume point is no longer `since`, as in
    /// [`Self::commit_catalogue_page`].
    pub(crate) fn import_catalogue(
        &mut self,
        since: i64,
        first: CatalogueBatch,
        turn: Duration,
        more: &mut dyn FnMut(Duration) -> More,
    ) -> Result<Option<Imported>, StorageError> {
        turns::give_way();
        let started = Instant::now();
        let imported = self.write(|conn| {
            if self.library_cursor()? != since {
                return Ok(None);
            }
            if since == 0 {
                compact_notes(conn)?;
            }
            let column = NotesColumn::of(conn)?;
            let skip_triggers = known_triggers(conn)?;
            let mut totals = BTreeMap::new();
            let (mut cursor, mut rows) = (None, 0);
            let mut next = Some(first);
            while let Some(batch) = next {
                if !batch.subscriptions.is_empty() {
                    Self::write_subscriptions(conn, &batch.subscriptions)?;
                }
                let new = if skip_triggers {
                    insert_new(conn, &batch.rows, column, &mut totals)?
                } else {
                    0
                };
                let known = &batch.rows[new..];
                if !known.is_empty() {
                    Self::deferring_search(conn, |conn| Self::write_rows(conn, known))?;
                }
                rows += batch.rows.len();
                cursor = batch.cursor.or(cursor);
                // Rows without a resume point may only be the last ones here.
                next = None;
                while since > 0
                    && batch.cursor.is_some()
                    && started.elapsed() < turn
                    && !turns::asked()
                {
                    match more(Duration::from_millis(5)) {
                        More::Batch(batch) => next = Some(batch),
                        More::NotYet => continue,
                        More::Nothing => {}
                    }
                    break;
                }
            }
            add_totals(conn, totals)?;
            if let Some(cursor) = cursor {
                Self::save_library_cursor(conn, cursor)?;
            }
            Ok(Some(Imported {
                cursor: cursor.unwrap_or(since),
                rows,
            }))
        })?;
        if imported.is_some() {
            self.bump_revision();
        }
        Ok(imported)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;
    use rusqlite::types::Value;
    use std::path::PathBuf;

    const TURN: Duration = Duration::from_secs(60);
    const NOTES: [&str; 7] = [
        "Plain Notes in ASCII",
        "Curly ’quotes’ — and an emoji 🎧 STAY",
        "Straße, Café and İstanbul",
        "한글 notes",
        "A NUL\0 In The Middle",
        "",
        "ÀÉ",
    ];

    fn subscription(n: usize) -> Subscription {
        serde_json::from_value(serde_json::json!({
            "id": format!("pod-{n}"), "feedUrl": format!("https://example.test/{n}"),
            "title": format!("Podcast {n}"), "subscribedAt": 1,
        }))
        .unwrap()
    }

    fn episode(n: usize) -> Episode {
        let chapters: &[serde_json::Value] = match n % 5 {
            0 => &[serde_json::json!({ "start": 0, "title": "Start" })],
            _ => &[],
        };
        serde_json::from_value(serde_json::json!({
            "id": format!("ep-{:03}", n * 37 % 1000), "subscriptionId": format!("pod-{}", n % 3),
            "guid": format!("g-{n}"), "title": format!("Épisode {n}"),
            "description": NOTES[n % NOTES.len()], "published": 1_000 - (n / 2) as i64,
            "duration": (n % 4 > 0).then_some(n), "audioUrl": "https://example.test/a.mp3",
            "websiteUrl": (n % 2 == 0).then_some("https://example.test/"), "chapters": chapters,
        }))
        .unwrap()
    }

    fn batch(numbers: std::ops::Range<usize>) -> CatalogueBatch {
        CatalogueBatch {
            subscriptions: (0..3).map(subscription).collect(),
            cursor: Some(numbers.end as i64),
            rows: numbers
                .map(|n| CatalogueRow::new(episode(n)).unwrap())
                .collect(),
        }
    }

    /// Everything that a reader of the Library could see.
    fn contents(db: &LocalDatabase) -> Vec<Vec<Value>> {
        let conn = db.connection();
        let mut all = Vec::new();
        for sql in [
            "SELECT rowid, id, subscription_id, guid, title, title_folded, description,
                description_folded, published, duration, audio_url, website_url, artwork_url,
                chapters, chapters_fetched_at, audio_updated_at FROM episode ORDER BY rowid",
            "SELECT id, title FROM subscription ORDER BY id",
            "SELECT * FROM episode_totals ORDER BY 1",
            "SELECT * FROM episode_search_pending ORDER BY 1",
            "SELECT * FROM sync_meta ORDER BY 1",
            "PRAGMA integrity_check",
        ] {
            let mut stmt = conn.prepare(sql).unwrap();
            let columns = stmt.column_count();
            let rows = stmt.query_map([], |r| (0..columns).map(|i| r.get(i)).collect());
            all.extend(rows.unwrap().map(Result::unwrap));
        }
        all
    }

    fn import(db: &mut LocalDatabase, since: i64, first: CatalogueBatch) -> Option<Imported> {
        db.import_catalogue(since, first, TURN, &mut |_| More::Nothing)
            .unwrap()
    }

    /// Saved a page at a time, as a later sync does.
    fn in_pages(pages: &[[usize; 2]]) -> LocalDatabase {
        let mut db = LocalDatabase::open_in_memory().unwrap();
        for &[from, to] in pages {
            let since = db.library_cursor().unwrap();
            assert!(
                db.commit_catalogue_page(&batch(from..to), since, true)
                    .unwrap()
            );
        }
        db
    }

    #[test]
    fn a_first_import_saves_what_single_pages_would() {
        let expected = in_pages(&[[0, 40], [40, 90], [90, 100]]);
        let mut db = LocalDatabase::open_in_memory().unwrap();
        let mut later = vec![batch(90..100), batch(40..90), batch(0..40)];
        let mut more = |_| match later.pop() {
            Some(batch) => More::Batch(batch),
            None => More::Nothing,
        };
        // The first page by itself, and then the others together.
        for (since, cursor, rows) in [(0, 40, 40), (40, 100, 60)] {
            let More::Batch(first) = more(TURN) else {
                panic!("nothing left");
            };
            let done = db.import_catalogue(since, first, TURN, &mut more);
            assert_eq!(done.unwrap(), Some(Imported { cursor, rows }));
        }
        assert!(contents(&db) == contents(&expected));

        // Only notes that `lower()` can't fold are kept twice.
        let kept: i64 = db
            .connection()
            .query_row(
                "SELECT count(DISTINCT notes_folded) FROM episode",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(kept, 4);
        assert_eq!(import(&mut db, 40, batch(0..10)), None, "an older page");
        assert!(contents(&db) == contents(&expected));
    }

    #[test]
    fn rows_that_an_earlier_import_saved_are_updated() {
        // The second page holds known rows, new ones, and known ones again.
        let expected = in_pages(&[[0, 40], [20, 60], [10, 15]]);
        let mut db = LocalDatabase::open_in_memory().unwrap();
        import(&mut db, 0, batch(0..40)).unwrap();
        import(&mut db, 40, batch(20..60)).unwrap();
        import(&mut db, 60, batch(10..15)).unwrap();
        assert!(contents(&db) == contents(&expected));
    }

    #[test]
    fn triggers_work_again_after_an_import() {
        let mut db = LocalDatabase::open_in_memory().unwrap();
        import(&mut db, 0, batch(0..20)).unwrap();
        while db.index_pending_episodes(7).unwrap() > 0 {}
        let found = |db: &LocalDatabase, word: &str| -> Vec<String> {
            db.connection()
                .prepare(
                    "SELECT id FROM episode WHERE rowid IN
                        (SELECT rowid FROM episode_search WHERE episode_search MATCH ?)
                     ORDER BY id",
                )
                .unwrap()
                .query_map([word], |r| r.get(0))
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap()
        };
        let mut changed = episode(1);
        assert!(found(&db, "quo").contains(&changed.id));
        changed.description = "Now about Zebras".into();
        let mut added = episode(500);
        added.description = "Also ZEBRAS, in the Größe of a pony".into();
        db.upsert_episodes(&[changed.clone(), added.clone()])
            .unwrap();
        assert!(!found(&db, "quo").contains(&changed.id));
        let mut both = vec![changed.id, added.id];
        both.sort();
        assert_eq!(found(&db, "zeb"), both);
        let (total, check): (i64, String) = db
            .connection()
            .query_row(
                "SELECT (SELECT sum(episodes) FROM episode_totals),
                    (SELECT integrity_check FROM pragma_integrity_check)",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((total, check.as_str()), (21, "ok"));
    }

    #[test]
    fn a_new_library_needs_no_triggers_to_import() {
        let db = LocalDatabase::open_in_memory().unwrap();
        // If this fails, a migration changed what inserting an Episode does. Change `insert_new`
        // and `REPLACED` with it. Imports are right without that, only much slower.
        assert!(known_triggers(db.connection()).unwrap());
        assert!(compact_notes(db.connection()).unwrap());
        assert!(known_triggers(db.connection()).unwrap());
        assert!(!compact_notes(db.connection()).unwrap());

        // A trigger it doesn't know has to run.
        let mut db = LocalDatabase::open_in_memory().unwrap();
        db.connection()
            .execute_batch(
                "CREATE TABLE seen (id TEXT);
                 CREATE TRIGGER other AFTER INSERT ON episode BEGIN
                    INSERT INTO seen VALUES (new.id); END;",
            )
            .unwrap();
        import(&mut db, 0, batch(0..10)).unwrap();
        let expected = in_pages(&[[0, 10]]);
        assert!(contents(&db) == contents(&expected));
        let count = |sql| {
            db.connection()
                .query_row(sql, [], |r| r.get::<_, i64>(0))
                .unwrap()
        };
        assert_eq!(count("SELECT count(*) FROM seen"), 10);
    }

    #[test]
    fn a_native_or_older_library_keeps_its_columns() {
        for sql in [
            "CREATE TABLE apple_migration (id)",
            "CREATE TABLE android_migration (id)",
        ] {
            let mut db = LocalDatabase::open_in_memory().unwrap();
            db.connection().execute_batch(sql).unwrap();
            import(&mut db, 0, batch(0..20)).unwrap();
            assert!(NotesColumn::of(db.connection()).unwrap() == NotesColumn::Every);
            assert!(contents(&db) == contents(&in_pages(&[[0, 20]])));
        }
        // An import that an older version began.
        let mut db = in_pages(&[[0, 20]]);
        import(&mut db, 20, batch(20..50)).unwrap();
        assert!(NotesColumn::of(db.connection()).unwrap() == NotesColumn::Every);
        assert!(contents(&db) == contents(&in_pages(&[[0, 20], [20, 50]])));
    }

    #[test]
    fn a_failed_import_leaves_nothing_and_triggers_on() {
        let mut db = LocalDatabase::open_in_memory().unwrap();
        import(&mut db, 0, batch(0..10)).unwrap();
        let before = contents(&db);
        let mut bad = batch(10..20);
        bad.rows[9].episode.subscription_id = "nobody".into();
        assert!(
            db.import_catalogue(10, bad, TURN, &mut |_| More::Nothing)
                .is_err()
        );
        assert!(contents(&db) == before);
        db.upsert_episodes(&[episode(10)]).unwrap();
        assert!(contents(&db) != before);
        let total: i64 = db
            .connection()
            .query_row("SELECT sum(episodes) FROM episode_totals", [], |r| r.get(0))
            .unwrap();
        assert_eq!(total, 11);
    }

    #[test]
    fn an_edit_from_another_connection_ends_the_transaction() {
        let path: PathBuf =
            std::env::temp_dir().join(format!("podlist-turn-{}.sqlite", std::process::id()));
        let mut db = LocalDatabase::open(&path).unwrap();
        import(&mut db, 0, batch(0..10)).unwrap();
        std::thread::scope(|scope| {
            let (mut at, mut other) = (20, None);
            let done = db.import_catalogue(10, batch(10..20), TURN, &mut |_| {
                let path = &path;
                other.get_or_insert_with(|| {
                    scope.spawn(move || LocalDatabase::open(path).unwrap().set_meta("edit", "1"))
                });
                while !turns::asked() {
                    std::thread::yield_now();
                }
                at += 10;
                More::Batch(batch(at - 10..at))
            });
            // The page that was already here is saved, and no other.
            assert_eq!(done.unwrap().unwrap().rows, 20);
            other.unwrap().join().unwrap().unwrap();
        });
        assert_eq!(db.library_cursor().unwrap(), 30);
        assert_eq!(db.get_meta("edit").unwrap().as_deref(), Some("1"));
        drop(db);
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
    }
}
