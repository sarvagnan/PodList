//! Reads the notes of a common word's matches ahead of the search that checks them.
//!
//! The search index only narrows a word down to candidates, so a search has to read every
//! candidate's row. It reads them one at a time, and with an empty page cache each waits for
//! the disk. A few extra connections read the same rows first, so many waits overlap.
//!
//! This only fills the page cache. The search doesn't use anything read here, so stale,
//! missing or failed reads can make it slower but can't change its result.

use super::database::{LocalDatabase, StorageError};
use crate::domain::mentions;
use crate::domain::types::ViewFilter;
use crate::domain::view_query::{SEARCH_WINDOW, episode_candidates};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::time::{Duration, Instant};

const READERS: usize = 8;
/// Parts of the Library that the readers take in turn.
const PARTS: i64 = 512;
const SAMPLES: i64 = 16;
/// Estimated matches, below which starting the readers takes longer than they save.
const FEWEST: i64 = 2_000;
/// Average number of other rows before a match, below which reading in order is faster.
const SPACING: i64 = 1;
/// Average time for one sampled row, above which they aren't in the page cache.
const SLOW: Duration = Duration::from_micros(40);

/// `length` has to load the notes, including the pages they overflow to.
const NOTES: &str = "SELECT length(description_folded) FROM episode WHERE rowid = ?";
const NOTES_OF_PART: &str = "SELECT length(e.description_folded)
    FROM episode_search CROSS JOIN episode e ON e.rowid = episode_search.rowid
    WHERE episode_search MATCH ? AND episode_search.rowid BETWEEN ? AND ?";

/// The candidates for a search of the whole Library. `None` for any other list: other
/// filters can leave far fewer rows to read than the text matches.
fn candidates(filter: &ViewFilter) -> Option<String> {
    let text = filter.text.as_deref()?;
    let text_only = ViewFilter {
        text: filter.text.clone(),
        ..Default::default()
    };
    let words: Vec<_> = text
        .split_whitespace()
        .map(mentions::fold)
        .filter(|word| !word.contains('\0') && word.chars().count() >= 3)
        .map(|word| episode_candidates(&word))
        .collect();
    (*filter == text_only && !words.is_empty()).then(|| words.join(" AND "))
}

/// The last rowid, if there are about `fewest` matches or more, spread out, that take longer
/// than `slow` each to read.
fn worthwhile(
    conn: &Connection,
    matching: &str,
    fewest: i64,
    slow: Duration,
) -> rusqlite::Result<Option<i64>> {
    let last: Option<i64> = conn.query_row("SELECT max(rowid) FROM episode", [], |r| r.get(0))?;
    // The first rows already covered a small Library.
    let Some(last) = last.filter(|&last| last > SEARCH_WINDOW as i64) else {
        return Ok(None);
    };
    let size = last / SAMPLES + 1;
    let mut next = conn.prepare(
        "SELECT rowid FROM episode_search WHERE episode_search MATCH ? AND rowid >= ? LIMIT 1",
    )?;
    let (mut sample, mut skipped, mut missed) = (Vec::new(), 0, 0);
    let mut start = 0;
    while start <= last {
        let row: Option<i64> = next
            .query_row(rusqlite::params![matching, start], |r| r.get(0))
            .optional()?;
        let row = row.unwrap_or(last + 1);
        let parts = (row - start) / size;
        missed += parts;
        // Few matches cost little, and neighbours are already read ahead by the system.
        if missed > SAMPLES / 2 {
            return Ok(None);
        }
        if row <= last {
            skipped += (row - start) % size;
            sample.push(row);
        }
        start += (parts + 1) * size;
    }
    let samples = sample.len() as i64;
    // So are the matches of a word that most Episodes have.
    if skipped < samples * SPACING || last * samples / (skipped + samples) < fewest {
        return Ok(None);
    }
    let mut notes = conn.prepare(NOTES)?;
    let clock = Instant::now();
    for row in &sample {
        notes.query_row([row], |_| Ok(())).optional()?;
    }
    Ok((clock.elapsed() > slow * sample.len() as u32).then_some(last))
}

/// Read parts until none are left or the search is done. Returns the rows read.
fn read_parts(
    path: &str,
    matching: &str,
    last: i64,
    part: &AtomicI64,
    done: &AtomicBool,
) -> rusqlite::Result<usize> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    // The system's cache is the one to fill.
    conn.execute_batch("PRAGMA cache_size = -256;")?;
    let mut notes = conn.prepare(NOTES_OF_PART)?;
    let size = last / PARTS + 1;
    let mut read = 0;
    while !done.load(Ordering::Relaxed) {
        let start = part.fetch_add(1, Ordering::Relaxed) * size;
        if start > last {
            break;
        }
        let mut rows = notes.query(rusqlite::params![matching, start, start + size - 1])?;
        while !done.load(Ordering::Relaxed) && rows.next()?.is_some() {
            read += 1;
        }
    }
    Ok(read)
}

fn with_readers<T>(path: &str, matching: &str, last: i64, search: impl FnOnce() -> T) -> T {
    let (part, done) = (AtomicI64::new(0), AtomicBool::new(false));
    std::thread::scope(|scope| {
        for _ in 0..READERS {
            // Without a thread or a connection the search only takes longer.
            let _ = std::thread::Builder::new()
                .name("podlist-read-ahead".into())
                .spawn_scoped(scope, || read_parts(path, matching, last, &part, &done));
        }
        let result = search();
        done.store(true, Ordering::Relaxed);
        result
    })
}

impl LocalDatabase {
    /// Run `search`, which lists `filter`, with its rows read ahead where that helps.
    pub(super) fn reading_ahead<T>(
        &self,
        filter: &ViewFilter,
        search: impl FnOnce() -> Result<T, StorageError>,
    ) -> Result<T, StorageError> {
        let conn = self.connection();
        // A database in memory has no path.
        let path = conn.path().filter(|path| !path.is_empty());
        let (Some(path), Some(matching)) = (path, candidates(filter)) else {
            return search();
        };
        // An interrupt can land here, so an error has to end the search too.
        match worthwhile(conn, &matching, FEWEST, SLOW)? {
            Some(last) => with_readers(path, &matching, last, search),
            None => search(),
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::domain::types::PlayedFilter;
    use crate::storage::{EpisodeListQuery, database::LocalDatabase};

    const EPISODES: usize = 6_000;

    struct Dir(std::path::PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// "railways" is in every sixth title, "tramlines" in every fifth description, and
    /// "quasarberry" in one description. "ramlines lin tram nes" only looks like "tramlines".
    fn library() -> (Dir, LocalDatabase) {
        static NEXT: AtomicI64 = AtomicI64::new(0);
        let name = (std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let dir = Dir(std::env::temp_dir().join(format!("podlist-ahead-{}-{}", name.0, name.1)));
        let db = LocalDatabase::open(dir.0.join("library.sqlite")).unwrap();
        db.connection()
            .execute_batch(&format!(
                "INSERT INTO subscription(id,feed_url,title,title_folded,subscribed_at)
                    VALUES ('s','url','Podcast','podcast',0);
                 WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<{EPISODES})
                 INSERT INTO episode(id,subscription_id,guid,title,title_folded,description,
                    description_folded,published,audio_url)
                 SELECT printf('%05d',i),'s',i,'',iif(i%6=0,'railways ','other ')||i,'',
                    iif(i%5=0,'tramlines','ramlines lin tram nes')||iif(i=4321,' quasarberry','')
                        ||hex(zeroblob(3000)),
                    i/3,'' FROM n;"
            ))
            .unwrap();
        (dir, db)
    }

    fn matching(text: &str) -> Option<String> {
        candidates(&ViewFilter {
            text: Some(text.into()),
            ..Default::default()
        })
    }

    #[test]
    fn results_are_the_same_with_and_without_readers() {
        let (_dir, mut db) = library();
        let conn = db.connection();
        // A quarter of the Library waits for indexing, as after an interrupted import.
        conn.execute_batch(
            "INSERT INTO episode_search(episode_search,rowid,title_folded,description_folded)
                SELECT 'delete',rowid,title_folded,description_folded FROM episode WHERE rowid>4500;
             INSERT INTO episode_search_pending SELECT rowid FROM episode WHERE rowid>4500;",
        )
        .unwrap();
        for indexed in [false, true] {
            if indexed {
                while db.index_pending_episodes(500).unwrap() > 0 {}
            }
            let path = db.connection().path().unwrap();
            for (text, count) in [
                ("railways", 1000),
                ("tramlines", 1200),
                ("railways tramlines", 200),
                ("podcast railways", 1000),
                ("quasarberry", 1),
                ("nowherefound", 0),
            ] {
                let input = EpisodeListQuery::Search { query: text.into() }
                    .view_input()
                    .unwrap()
                    .0;
                let scanned = db.query_view_ids(&input, 0, false).unwrap();
                assert_eq!(scanned.len(), count, "{text}");
                let read = with_readers(path, &matching(text).unwrap(), EPISODES as i64, || {
                    db.query_view_ids(&input, 0, true).unwrap()
                });
                assert_eq!(read, scanned, "{text}, indexed: {indexed}");
                assert_eq!(db.query_view_ids(&input, 0, true).unwrap(), scanned);
                assert_eq!(db.query_view_count(&input, 0, true).unwrap(), count as i64);
            }
        }
    }

    #[test]
    fn readers_cover_every_candidate_once_and_stop_with_the_search() {
        let (_dir, db) = library();
        let path = db.connection().path().unwrap();
        let matching = matching("railways").unwrap();
        let read = |part: &AtomicI64, done| {
            read_parts(
                path,
                &matching,
                EPISODES as i64,
                part,
                &AtomicBool::new(done),
            )
            .unwrap()
        };
        let part = AtomicI64::new(0);
        let total: usize = std::thread::scope(|scope| {
            let readers: Vec<_> = (0..3).map(|_| scope.spawn(|| read(&part, false))).collect();
            readers.into_iter().map(|r| r.join().unwrap()).sum()
        });
        assert_eq!(total, EPISODES / 6);
        assert_eq!(read(&AtomicI64::new(0), true), 0);
        // A reader that can't open the Library doesn't fail the search.
        assert_eq!(with_readers("/nowhere/at/all", &matching, 9, || 7), 7);
    }

    #[test]
    fn only_a_common_word_that_is_slow_to_read_gets_readers() {
        let (_dir, db) = library();
        let worth = |text: &str, slow| {
            worthwhile(db.connection(), &matching(text).unwrap(), 500, slow).unwrap()
        };
        assert_eq!(worth("railways", Duration::ZERO), Some(EPISODES as i64));
        assert_eq!(worth("railways", Duration::from_secs(60)), None);
        // In every description, so reading them in order is already fast.
        assert_eq!(worth("tram", Duration::ZERO), None);
        assert_eq!(worth("quasarberry", Duration::ZERO), None);
        let railways = matching("railways").unwrap();
        let few = worthwhile(db.connection(), &railways, 2_000, Duration::ZERO);
        assert_eq!(few.unwrap(), None);
        assert_eq!(worth("nowherefound", Duration::ZERO), None);

        assert_eq!(matching("ab c"), None);
        assert_eq!(
            candidates(&ViewFilter {
                text: Some("railways".into()),
                played: Some(PlayedFilter::Unplayed),
                ..Default::default()
            }),
            None
        );
    }
}
