#![allow(clippy::unwrap_used)]
use super::segment::{SegmentWriter, first_id, put_varint};
use super::*;
use crate::storage::EpisodeListQuery;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

const SMALL: Limits = Limits {
    fewest: 1,
    threads: usize::MAX,
    run_bytes: 200_000,
    run_rows: |_| i64::MAX,
    runs: 1,
    log: MOST_LOG,
    wait: |_| Duration::ZERO,
};
/// A run for every chunk, and none are merged at the end.
const TINY: Limits = Limits {
    run_bytes: 1,
    runs: 100,
    ..SMALL
};

/// Every run waits in the file until all are read.
const SPILLED: Limits = Limits {
    wait: |_| Duration::MAX,
    ..SMALL
};

struct Library(PathBuf);
impl Drop for Library {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Library {
    /// `count` Episodes that wait, after the first `indexed`, which FTS5 has indexed.
    fn new(indexed: usize, count: usize) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = (std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let dir = std::env::temp_dir().join(format!("podlist-index-{}-{}", name.0, name.1));
        let library = Self(dir);
        let db = library.open();
        db.conn
            .execute_batch(
                "INSERT INTO subscription(id,feed_url,title,title_folded,subscribed_at)
                 VALUES ('s','url','Podcast','podcast',0)",
            )
            .unwrap();
        add(&db.conn, 0..indexed, false);
        add(&db.conn, indexed..indexed + count, true);
        library
    }

    fn open(&self) -> LocalDatabase {
        LocalDatabase::open(self.0.join("library.sqlite")).unwrap()
    }
}

fn add(conn: &Connection, episodes: std::ops::Range<usize>, waits: bool) {
    let tx = conn.unchecked_transaction().unwrap();
    if waits {
        tx.execute("INSERT INTO sync_meta VALUES ('deferSearch','1')", [])
            .unwrap();
    }
    for n in episodes {
        tx.execute(
            "INSERT INTO episode(id,subscription_id,guid,title,title_folded,description,
                description_folded,published,audio_url) VALUES (?1,'s',?1,'',?2,'',?3,?4,'')",
            params![
                format!("{n:07}"),
                format!("episode {n}"),
                notes(n),
                n as i64
            ],
        )
        .unwrap();
    }
    tx.execute("DELETE FROM sync_meta WHERE key='deferSearch'", [])
        .unwrap();
    tx.commit().unwrap();
}

/// Common and rare words, and every character of the first two planes, some of them not folded.
fn notes(n: usize) -> String {
    const WORDS: [&str; 12] = [
        "railways",
        "Tramlines",
        "the",
        "and",
        "über",
        "ночь",
        "猫犬鳥魚",
        "🍏🍎",
        "a\"b",
        "\0x\0\0y",
        "ΑΣ",
        "x",
    ];
    let mut text = String::new();
    let mut seed = n as u64 + 1;
    for _ in 0..n % 40 {
        seed = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(23);
        text.push_str(WORDS[seed as usize % 12]);
        text.push_str(["", " ", ", "][seed as usize % 3]);
    }
    let from = n as u32 * 64;
    text.extend((from..from + 64).filter_map(char::from_u32));
    text
}

fn all(db: &mut LocalDatabase, limits: Limits) -> usize {
    let mut indexed = 0;
    let done = db.index_waiting(
        &mut |n| {
            indexed += n;
            true
        },
        limits,
    );
    assert!(done.is_ok());
    indexed
}

/// FTS5 reads the text again and compares. Nothing may be left over either.
fn check(db: &LocalDatabase) {
    let waiting: i64 = db
        .conn
        .query_row("SELECT count(*) FROM episode_search_pending", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(waiting, 0);
    db.conn
        .execute_batch(
            "INSERT INTO episode_search(episode_search,rank) VALUES ('integrity-check',1)",
        )
        .unwrap();
    assert_eq!(leftover(&db.conn).unwrap(), None);
    let stray: i64 = db
        .conn
        .query_row(
            "SELECT count(*) FROM episode_search_idx WHERE segid NOT IN
                (SELECT id >> 37 FROM episode_search_data)",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(stray, 0);
}

/// What a search lists, and what it lists without the index.
fn found(db: &LocalDatabase, text: &str) -> [Vec<String>; 2] {
    let query = EpisodeListQuery::Search { query: text.into() };
    let input = query.view_input().unwrap().0;
    [true, false].map(|index| db.query_view_ids(&input, 0, index).unwrap())
}

const TEXTS: [&str; 9] = [
    "railways",
    "tramlines",
    "über",
    "ночь",
    "猫犬鳥",
    "🍏🍎🍏",
    "a\"b",
    "episode 77",
    "nowhere",
];

fn same_results(db: &LocalDatabase) {
    for text in TEXTS {
        let [indexed, scanned] = found(db, text);
        assert_eq!(indexed, scanned, "{text}");
    }
}

/// Everything in the one segment of an index: blocks by page, and where the pages split.
type Contents = (Vec<(i64, Vec<u8>)>, Vec<(Vec<u8>, i64)>);

fn contents(conn: &Connection, table: &str) -> Contents {
    let query = |sql: String| {
        let mut stmt = conn.prepare(&sql).unwrap();
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)?)));
        rows.unwrap()
            .map(Result::unwrap)
            .collect::<Vec<(i64, Vec<u8>, i64)>>()
    };
    let blocks = query(format!(
        "SELECT id & ((1 << 37) - 1), block, id >> 37 FROM {table}_data WHERE id > 10 ORDER BY id"
    ));
    let ids: std::collections::BTreeSet<i64> = blocks.iter().map(|b| b.2).collect();
    assert_eq!(ids.len(), 1, "{ids:?}");
    let splits = query(format!(
        "SELECT segid, CAST(term AS BLOB), pgno FROM {table}_idx ORDER BY term"
    ));
    (
        blocks.into_iter().map(|b| (b.0, b.1)).collect(),
        splits.into_iter().map(|s| (s.1, s.2)).collect(),
    )
}

fn totals(db: &LocalDatabase) -> Vec<u8> {
    let sql = "SELECT block FROM episode_search_data WHERE id = 1";
    db.conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn the_index_is_the_same_as_the_one_fts5_makes() {
    let theirs = Library::new(3_000, 0).open();
    theirs
        .conn
        .execute_batch("INSERT INTO episode_search(episode_search) VALUES ('optimize')")
        .unwrap();
    let expected = contents(&theirs.conn, "episode_search");
    assert!(expected.0.len() > 300);

    let one_run = Limits {
        run_bytes: usize::MAX,
        ..SMALL
    };
    for limits in [one_run, SMALL, SPILLED] {
        let library = Library::new(0, 3_000);
        let mut db = library.open();
        assert_eq!(all(&mut db, limits), 3_000);
        check(&db);
        same_results(&db);
        assert!(contents(&db.conn, "episode_search") == expected);
        assert_eq!(totals(&db), totals(&theirs));
    }
}

/// With rowids this far apart the index of one list needs a second level.
#[test]
fn long_lists_are_the_same_as_those_of_fts5() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(
        "CREATE VIRTUAL TABLE ft USING fts5(x, tokenize='trigram', detail=none, columnsize=0);
         BEGIN;
         WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<320000)
         INSERT INTO ft(rowid, x) SELECT i << 42, iif(i % 90000 = 0, 'aabccc', 'abc') FROM n;
         COMMIT;
         INSERT INTO ft(ft) VALUES ('optimize');",
    )
    .unwrap();
    let mut writer = SegmentWriter::new(7);
    for (term, step) in [
        ("aab", 90_000),
        ("abc", 1),
        ("bcc", 90_000),
        ("ccc", 90_000),
    ] {
        writer.term(term.as_bytes());
        // In two parts, as a merge adds them.
        let rowids: Vec<i64> = (1..=320_000 / step).map(|i| (i * step) << 42).collect();
        let (first, rest) = rowids.split_at(rowids.len().div_ceil(3));
        for part in [first, rest] {
            let mut deltas = Vec::new();
            for pair in part.windows(2) {
                put_varint(&mut deltas, (pair[1] - pair[0]) as u64);
            }
            writer.rowids(part[0], &deltas).unwrap();
        }
    }
    writer.finish();
    let mut blocks: Vec<_> = std::mem::take(&mut writer.blocks)
        .into_iter()
        .map(|(id, block)| (id - first_id(7), block))
        .collect();
    blocks.sort();
    let expected = contents(&conn, "ft");
    let second_level = |b: &&(i64, Vec<u8>)| b.0 >> 31 == 0b10_0001;
    assert_eq!(expected.0.iter().filter(second_level).count(), 1);
    assert!(blocks == expected.0);
    assert!(writer.splits == expected.1);
}

/// Everything a client can do to an Episode while it waits, is being indexed, or was.
fn disturb(db: &LocalDatabase, step: usize) {
    let sql = match step % 6 {
        0 => "UPDATE episode SET description_folded='changed railways' WHERE rowid IN (3,700,1500)",
        1 => "DELETE FROM episode WHERE rowid IN (5,701,1501)",
        // The next Episode gets the same rowid.
        2 => "DELETE FROM episode WHERE rowid=(SELECT max(rowid) FROM episode)",
        3 => "UPDATE episode SET description_folded='tramlines '||rowid WHERE rowid%97=1",
        4 => "UPDATE episode SET duration=1",
        _ => "UPDATE episode SET title_folded='night '||rowid WHERE rowid%1000=7",
    };
    db.conn.execute_batch(sql).unwrap();
    add(
        &db.conn,
        10_000 + step..10_001 + step,
        step.is_multiple_of(4),
    );
}

#[test]
fn changes_meanwhile_are_kept() {
    for limits in [SMALL, TINY, SPILLED] {
        let library = Library::new(100, 2_400);
        let mut db = library.open();
        let other = library.open();
        let mut step = 0;
        let done = db.index_waiting(
            &mut |_| {
                step += 1;
                if step % 3 == 0 && step < 80 {
                    disturb(&other, step / 3);
                    same_results(&other);
                }
                true
            },
            limits,
        );
        assert!(done.is_ok() && step > 6);
        all(&mut db, limits);
        check(&db);
        same_results(&db);
        assert!(!found(&other, "changed")[0].is_empty());
    }
}

/// Text that changes all the time must not keep the index from growing.
#[test]
fn steady_changes_do_not_stop_the_build() {
    let library = Library::new(0, 2_000);
    let mut db = library.open();
    let other = library.open();
    let mut step = 0;
    let done = db.index_waiting(
        &mut |_| {
            step += 1;
            let change = "UPDATE episode SET title_folded='step '||?1 WHERE rowid=
                (SELECT max(episode_rowid) FROM episode_search_pending)";
            other.conn.execute(change, [step]).unwrap();
            true
        },
        SMALL,
    );
    assert!(done.is_ok());
    check(&db);
    same_results(&db);
}

#[test]
fn a_build_can_stop_anywhere_and_go_on_later() {
    for limits in [SMALL, TINY, SPILLED] {
        let (mut stops, mut partly) = (0, false);
        // It reports less often until it writes a segment.
        let often = if (limits.wait)(Duration::MAX).is_zero() {
            5
        } else {
            1
        };
        for after in (1..).step_by(often) {
            let library = Library::new(50, 2_000);
            let (mut step, mut indexed) = (0, 0);
            let mut db = library.open();
            let end = db.index_waiting(
                &mut |n| {
                    step += 1;
                    indexed += n;
                    step < after
                },
                limits,
            );
            drop(db);
            let mut db = library.open();
            same_results(&db);
            disturb(&db, after);
            all(&mut db, limits);
            check(&db);
            same_results(&db);
            if end.is_ok() {
                assert_eq!(indexed, 2_000);
                break;
            }
            stops += 1;
            partly |= indexed > 0;
        }
        assert!(stops > 2 && partly);
    }
}

/// The build looks for more each time it reports, so an import saves its pages there.
#[test]
fn an_import_is_indexed_while_it_goes_on() {
    const PAGE: usize = 150;
    for (limits, changes) in [(SMALL, false), (SPILLED, false), (TINY, true)] {
        let limits = Limits {
            fewest: 100,
            run_rows: |_| 400,
            ..limits
        };
        let library = Library::new(0, 0);
        let (mut db, other) = (library.open(), library.open());
        let import = Importing::default();
        let (mut step, mut saved, mut indexed, mut idle) = (0, 0, 0, 0);
        let done = db.follow_import(
            &import,
            &mut |n| {
                step += 1;
                indexed += n;
                if saved < 3_000 {
                    add(&other.conn, saved..saved + PAGE, true);
                    saved += PAGE;
                } else {
                    // It gets time to take all that it may.
                    idle = if n == 0 { idle + 1 } else { 0 };
                    if idle > 60 {
                        import.done();
                    }
                }
                if changes && step % 5 == 0 && step < 80 {
                    disturb(&other, step / 5);
                }
                assert!(
                    other.search_pending().unwrap(),
                    "native clients take it back"
                );
                if n > 0 || step % 40 == 0 {
                    same_results(&other);
                }
                true
            },
            limits,
        );
        assert!(done.is_ok());
        if !changes {
            // All but the end that isn't a whole run.
            assert_eq!(indexed, 2_800);
        }
        assert!(indexed > 0);
        all(&mut db, limits);
        check(&db);
        same_results(&db);
    }
}

/// SQLite starts again with an index when another connection wants to write, so nothing may be
/// written while an import makes its own. There is no reason to stop collecting, though.
#[test]
fn an_import_makes_its_indexes_undisturbed() {
    let limits = Limits {
        fewest: 100,
        run_rows: |_| 200,
        ..SMALL
    };
    let library = Library::new(0, 1_000);
    let (mut db, other) = (library.open(), library.open());
    // Changes when any other connection has written.
    let version = || -> i64 {
        let sql = "PRAGMA data_version";
        other.conn.query_row(sql, [], |r| r.get(0)).unwrap()
    };
    let import = Importing::default();
    let (mut alone, mut before, mut quiet) = (None, 0, 0);
    let (mut indexed, mut at_once) = (0, 0);
    let done = db.follow_import(
        &import,
        &mut |n| {
            indexed += n;
            if quiet == 0 {
                // Refused while it writes itself, as it does when it says that it indexed some.
                alone = import.try_alone().filter(|_| indexed >= 800);
                if alone.is_some() {
                    add(&other.conn, 1_000..2_000, true);
                    before = version();
                    quiet = 1;
                }
            } else if alone.is_some() {
                quiet += 1;
                assert_eq!((n, version()), (0, before));
                if quiet > 100 {
                    alone = None;
                }
            } else {
                at_once = at_once.max(n);
                if indexed == 1_800 {
                    import.done();
                }
            }
            true
        },
        limits,
    );
    assert!(done.is_ok());
    // What it collected meanwhile became one segment.
    assert_eq!((indexed, at_once), (1_800, 1_000));
    all(&mut db, limits);
    check(&db);
    same_results(&db);
}

/// A thread that is behind reads one part after another, and an app may be reading too. SQLite
/// would then add to its log for as long as the import goes on.
#[test]
fn the_log_does_not_grow_with_an_import() {
    const LOG: i64 = 1 << 20;
    let limits = Limits {
        fewest: 100,
        run_rows: |_| 200,
        log: LOG,
        ..SMALL
    };
    let library = Library::new(0, 0);
    let (mut db, other) = (library.open(), library.open());
    let import = Importing::default();
    let done = AtomicBool::new(false);
    let log = thread::scope(|scope| {
        // Whoever starts to read does so before the last one ends.
        scope.spawn(|| {
            let [one, next] = [(); 2].map(|()| library.open());
            let (mut one, mut next) = (&one.conn, &next.conn);
            let read = "BEGIN; SELECT count(*) FROM sync_meta;";
            one.execute_batch(read).unwrap();
            while !done.load(Ordering::Acquire) {
                thread::sleep(Duration::from_millis(5));
                next.execute_batch(read).unwrap();
                one.execute_batch("COMMIT").unwrap();
                std::mem::swap(&mut one, &mut next);
            }
        });
        let mut saved = 0;
        let end = db.follow_import(
            &import,
            &mut |_| {
                if saved < 15_000 {
                    add(&other.conn, saved..saved + 150, true);
                    saved += 150;
                } else {
                    import.done();
                }
                true
            },
            limits,
        );
        done.store(true, Ordering::Release);
        assert!(end.is_ok());
        std::fs::metadata(library.0.join("library.sqlite-wal"))
            .unwrap()
            .len()
    });
    // It only grows. What is written while it starts again comes on top.
    assert!(log < 6 * LOG as u64, "{log} bytes");
    all(&mut db, limits);
    check(&db);
    same_results(&db);
}

/// It stops every thread for a moment, so once has to be enough.
#[test]
fn the_log_starts_again_once() {
    const LOG: i64 = 1 << 20;
    let library = Library::new(0, 0);
    let db = library.open();
    db.conn
        .pragma_update(None, "wal_autocheckpoint", 0)
        .unwrap();
    let mut log = Log::open(&db.conn, db.conn.path().unwrap(), LOG).unwrap();
    let mut keep = || log.keep_short(&RwLock::default()).unwrap();
    let mut at = 0;
    let mut save = |count| {
        add(&db.conn, at..at + count, true);
        at += count;
    };
    for _ in 0..2 {
        assert!(!keep());
        save(2_000);
        assert!(keep());
        assert!(!keep(), "nothing was written since");
        save(1);
        assert!(!keep(), "it is short again");
    }
    // While somebody else reads it can't, so it waits for more before it holds anyone up again.
    let other = library.open();
    let read = "BEGIN; SELECT count(*) FROM episode;";
    other.conn.execute_batch(read).unwrap();
    save(2_000);
    assert!(keep());
    save(1);
    assert!(!keep());
}

/// Killed, stopped or without its server, an import goes on later, and so does its index.
#[test]
fn an_import_can_end_anywhere() {
    let limits = Limits {
        fewest: 100,
        run_rows: |_| 200,
        ..SPILLED
    };
    let mut indexed = [0, 0];
    for after in (1..60).step_by(4) {
        let library = Library::new(0, 1_500);
        let mut db = library.open();
        let mut step = 0;
        let end = db.follow_import(
            &Importing::default(),
            &mut |n| {
                step += 1;
                indexed[usize::from(step > after)] += n;
                step < after
            },
            limits,
        );
        assert!(matches!(end, Err(End::Stopped)));
        drop(db);
        let mut db = library.open();
        same_results(&db);
        add(&db.conn, 1_500..1_900, true);
        all(&mut db, SMALL);
        check(&db);
        same_results(&db);
    }
    assert!(indexed[0] + indexed[1] > 0);
}

/// The thread that writes only merges, so what it gets has to be complete and in order.
#[test]
fn threads_make_whole_runs() {
    const ALL: i64 = 4 * CHUNK + 7;
    let library = Library::new(0, ALL as usize);
    let db = library.open();
    let path = db.conn.path().unwrap();
    let orders = Arc::<Orders>::default();
    // Every part of a range: its last Episode, and how many it has.
    let runs = |collector: &Collector, range: Range| {
        let round = orders.round.load(Ordering::Relaxed);
        collector.ask.send((round, range)).unwrap();
        let mut runs = Vec::new();
        loop {
            match collector.told.recv().unwrap() {
                Told::Reading => {}
                Told::Part(part) => {
                    assert_eq!(part.totals[0], part.waiting as u64);
                    assert!(
                        Lists::of(std::slice::from_ref(&part))
                            .unwrap()
                            .next(|_, _, _| ())
                            .unwrap()
                    );
                    runs.push((part.last, part.waiting as i64));
                }
                told => return (runs, matches!(told, Told::Done)),
            }
        }
    };
    thread::scope(|scope| {
        let start = |bytes| Collector::start(scope, path, bytes, &orders).unwrap();
        let (small, large) = (start(1), start(usize::MAX));
        assert_eq!(runs(&large, (0, ALL)), (vec![(ALL, ALL)], true));
        let chunks = (1..=4).map(|n| (n * CHUNK, CHUNK));
        let chunks = chunks.chain([(ALL, 7)]).collect();
        assert_eq!(runs(&small, (0, ALL)), (chunks, true));
        assert_eq!(runs(&small, (ALL - 3, ALL)), (vec![(ALL, 3)], true));
        // What it has when it is told to stop is a run too.
        orders.stop.store(true, Ordering::Relaxed);
        assert_eq!(runs(&large, (0, ALL)), (vec![(CHUNK, CHUNK)], true));
        // Nothing more of a range that isn't wanted any more.
        orders.round.fetch_add(1, Ordering::Relaxed);
        large.ask.send((0, (0, ALL))).unwrap();
        assert!(matches!(large.told.recv(), Ok(Told::Changed)));
    });
}

#[test]
fn a_build_keeps_a_little_soon_and_more_later() {
    let library = Library::new(0, 9_000);
    let mut db = library.open();
    let mut kept = Vec::new();
    let limits = Limits {
        run_bytes: usize::MAX,
        wait: |_| Duration::ZERO,
        ..LIMITS
    };
    let done = db.index_waiting(
        &mut |n| {
            kept.extend((n > 0).then_some(n));
            true
        },
        limits,
    );
    assert!(done.is_ok());
    assert_eq!(kept, [1_024, 2_048, 4_096, 1_832]);
    check(&db);
    same_results(&db);
}

#[test]
fn a_second_build_takes_over() {
    for at in [1, 4, 8, 12] {
        let library = Library::new(0, 2_500);
        let (mut db, mut other) = (library.open(), library.open());
        let mut step = 0;
        let end = db.index_waiting(
            &mut |_| {
                step += 1;
                if step == at {
                    all(&mut other, SMALL);
                    check(&other);
                }
                true
            },
            SMALL,
        );
        assert!(matches!(end, Err(End::Stopped) | Ok(())));
        check(&db);
        same_results(&db);
    }
}

#[test]
fn fts5_updates_and_merges_what_was_built() {
    let library = Library::new(200, 3_000);
    let mut db = library.open();
    all(&mut db, TINY);
    let index = structure(&db.conn).unwrap();
    let ours = index.segments().filter(|s| OURS.contains(&s.id)).count();
    assert_eq!(ours, 3_000_usize.div_ceil(CHUNK as usize));
    check(&db);
    // Runs that are only a few pages are merged with what FTS5 adds.
    let steps = [
        "UPDATE episode SET description_folded='tramlines '||description_folded WHERE rowid%3=0",
        "INSERT INTO episode_search(episode_search,rank) VALUES ('merge',-20)",
        "INSERT INTO episode_search(episode_search,rank) VALUES ('merge',20)",
        "DELETE FROM episode WHERE rowid%7=0",
        "INSERT INTO episode_search(episode_search,rank) VALUES ('merge',50)",
    ];
    for (i, sql) in steps.iter().enumerate() {
        db.conn.execute_batch(sql).unwrap();
        check(&db);
        add(&db.conn, 20_000 + i * 600..20_600 + i * 600, true);
        all(&mut db, if i % 2 == 0 { TINY } else { SMALL });
        check(&db);
        same_results(&db);
    }
    db.conn
        .execute_batch("INSERT INTO episode_search(episode_search) VALUES ('optimize')")
        .unwrap();
    check(&db);
    same_results(&db);
}

#[test]
fn unusual_text_and_rowids_are_left_to_fts5() {
    let library = Library::new(0, 1_800);
    let mut db = library.open();
    db.conn
        .execute_batch(
            "UPDATE episode SET description_folded=CAST(x'61ff626364c3' AS TEXT) WHERE rowid IN (600,1700);
             INSERT INTO episode_search_pending VALUES (-5), (99999);
             PRAGMA foreign_keys=OFF; DELETE FROM episode WHERE rowid=1;
             UPDATE episode SET rowid=-9 WHERE rowid=5;
             INSERT OR IGNORE INTO episode_search_pending VALUES (-9);
             INSERT OR IGNORE INTO episode_search_pending VALUES (1);",
        )
        .unwrap();
    all(&mut db, SMALL);
    check(&db);
}

#[test]
fn an_older_index_is_extended_in_its_own_shape() {
    let library = Library::new(0, 0);
    let db = library.open();
    db.conn
        .execute_batch(
            "DROP TABLE episode_search;
             CREATE VIRTUAL TABLE episode_search USING fts5(title_folded, description_folded,
                content='episode', content_rowid='rowid', tokenize='trigram');",
        )
        .unwrap();
    add(&db.conn, 0..300, false);
    add(&db.conn, 300..900, true);
    drop(db);
    let mut db = library.open();
    assert!(db.indexable().unwrap().is_none());
    assert_eq!(all(&mut db, SMALL), 600);
    check(&db);
    same_results(&db);
}

/// Merging must not leave more and more levels, or copy a large segment for a small one.
#[test]
fn levels_and_merges_follow_the_size_of_segments() {
    let segment = |id, last| Segment { id, first: 1, last };
    let mut index = Structure::parse(&[0, 0, 0, 0, 2, 1, 0, 0, 0, 0, 1, 3, 1, 9]).unwrap();
    assert_eq!(Structure::parse(&index.record()).as_ref(), Some(&index));
    for (id, pages) in [(1_001, 90_000), (1_002, 8_000), (1_003, 8_000)] {
        index.add_newest(&OURS, segment(id, pages));
    }
    assert_eq!(index.levels.len(), 6);
    assert_eq!(index.to_merge(&OURS, 1).map(|all| all.len()), Some(3));
    let sizes = |group: Vec<Segment>| group.iter().map(Segment::pages).collect::<Vec<_>>();
    assert_eq!(index.to_merge(&OURS, 3), None);
    assert_eq!(
        index.to_merge(&OURS, 2).map(sizes),
        Some(vec![8_000, 8_000])
    );
    let parts = index.to_merge(&OURS, 2).unwrap();
    assert!(index.replace(&OURS, &parts, segment(1_004, 16_000)));
    assert!(!index.replace(&OURS, &parts, segment(1_005, 16_000)));
    // Not all at once.
    let mut many = Structure::parse(&[0; 7]).unwrap();
    for (id, pages) in (1_001..).zip([50, 9, 9, 1, 2, 3, 4, 9]) {
        many.add_newest(&OURS, segment(id, pages));
    }
    let first = many.to_merge(&OURS, 1).map(sizes).unwrap();
    assert_eq!((first.len(), first.iter().sum::<i64>()), (4, 10));
    let index = index.settled(&OURS).unwrap();
    assert_eq!(index.settled(&OURS), None);
    let at = |id| {
        index
            .levels
            .iter()
            .position(|l| l.segments.iter().any(|s| s.id == id))
    };
    assert_eq!((at(1_004), at(1_001), at(3)), (Some(3), Some(5), Some(7)));
    assert_eq!(Structure::parse(&index.record()).as_ref(), Some(&index));
}
