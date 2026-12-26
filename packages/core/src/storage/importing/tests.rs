#![allow(clippy::unwrap_used, clippy::panic)]
use super::*;
use crate::domain::types::{
    Change, Episode, PlayedFilter, PodcastFilter, PodcastFilterMode, PublishedFilter, State,
    Subscription, ViewFilter, ViewSort,
};
use crate::domain::view_query::ViewQueryInput;
use crate::storage::EpisodeListQuery;
use crate::storage::import::{CatalogueBatch, More};
use serde_json::json;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicUsize;

const PODCASTS: usize = 12;
/// Enough for several runs that aren't merged again, and for lists that have several readers.
const EPISODES: usize = 3_600;
const PAGE: usize = 250;

struct Dir(PathBuf);

impl Dir {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let name = (std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let dir = std::env::temp_dir().join(format!("podlist-importing-{}-{}", name.0, name.1));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn library(&self) -> PathBuf {
        self.0.join("library.sqlite")
    }

    /// What a process that starts now finds if the one that has it open is killed.
    fn as_if_killed(&self) -> (Self, LocalDatabase) {
        let copy = Self::new();
        for end in ["", "-wal"] {
            let of = |path: &Path| format!("{}{end}", path.display());
            let _ = std::fs::copy(of(&self.library()), of(&copy.library()));
        }
        let db = LocalDatabase::open(copy.library()).unwrap();
        (copy, db)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Ids and dates in no order, and some dates and lengths shared.
fn id(n: usize) -> String {
    format!("{:04}-{n}", n * 7_919 % 10_007)
}

fn episode(n: usize) -> Episode {
    let published = match n % 7 {
        0 => (n / 40) as i64,
        _ => (n * 7_368_787 % 100_003) as i64,
    };
    serde_json::from_value(json!({
        "id": id(n), "subscriptionId": format!("pod-{:02}", n * 31 % 997 % PODCASTS),
        "guid": format!("g-{n}"),
        "title": format!("{} {n}", if n.is_multiple_of(60) { "Railways" } else { "Harbours" }),
        "description": if n.is_multiple_of(50) { "About tramlines" } else { "A walk along the coast" },
        "published": published, "duration": (!n.is_multiple_of(9)).then_some(n % 50 * 60),
        "audioUrl": "https://example.test/a.mp3", "chapters": [],
    }))
    .unwrap()
}

/// The last Podcast is unsubscribed.
fn podcasts() -> Vec<Subscription> {
    let podcast = |n: usize| {
        serde_json::from_value(json!({
            "id": format!("pod-{n:02}"), "feedUrl": format!("https://example.test/{n}"),
            "title": format!("{} {n}", if n % 5 == 1 { "Railways" } else { "Garden" }),
            "subscribedAt": 1, "unsubscribedAt": (n + 1 == PODCASTS).then_some(5),
        }))
        .unwrap()
    };
    (0..PODCASTS).map(podcast).collect()
}

fn batch(episodes: impl Iterator<Item = Episode>, cursor: usize) -> CatalogueBatch {
    CatalogueBatch {
        subscriptions: podcasts(),
        rows: episodes.map(|e| CatalogueRow::new(e).unwrap()).collect(),
        cursor: Some(cursor as i64),
        more: true,
    }
}

/// Starred, Played, and In Progress in a Playlist.
fn state() -> State {
    let mut state = State::initial(Default::default());
    for n in (0..EPISODES).step_by(11) {
        state.episode_states.insert(
            id(n),
            serde_json::from_value(json!({ "episodeId": id(n), "starred": n % 3 == 0,
                "played": (n % 2 == 0).then(|| json!({ "at": n, "source": { "_tag": "User" } })) }))
            .unwrap(),
        );
    }
    let entry = |n| json!({ "episodeId": id(n), "position": n % 3, "positionAt": 1 });
    let entries = (1..EPISODES).step_by(150).map(entry);
    state.playlists[0].entries = entries
        .map(|e| serde_json::from_value(e).unwrap())
        .collect();
    state
}

/// One page after another, as a later sync saves them.
fn plain(pages: impl Iterator<Item = CatalogueBatch>) -> LocalDatabase {
    let mut db = LocalDatabase::open_in_memory().unwrap();
    for page in pages {
        let since = db.library_cursor().unwrap();
        assert!(db.commit_catalogue_page(&page, since, true).unwrap());
    }
    db.save_state(&state()).unwrap();
    db
}

fn pages(episodes: Range<usize>) -> impl Iterator<Item = CatalogueBatch> {
    episodes.clone().step_by(PAGE).map(move |from| {
        let to = (from + PAGE).min(episodes.end);
        batch((from..to).map(episode), to)
    })
}

fn save(db: &mut LocalDatabase, page: CatalogueBatch) {
    let since = db.library_cursor().unwrap();
    // Whatever `Seen` has, it catches up.
    let mut seen = Seen::default();
    let saved = db.import_catalogue(
        since,
        page,
        Duration::ZERO,
        &mut |_| More::Nothing,
        &mut seen,
    );
    assert!(saved.unwrap().is_some());
}

/// Saves pages in one transaction, unless a test that runs meanwhile asks for a turn.
fn save_together(db: &mut LocalDatabase, mut pages: impl Iterator<Item = CatalogueBatch>) {
    let mut seen = Seen::default();
    while let Some(first) = pages.next() {
        let since = db.library_cursor().unwrap();
        let mut more = |_| pages.next().map_or(More::Nothing, More::Batch);
        let turn = Duration::from_secs(60);
        let saved = db.import_catalogue(since, first, turn, &mut more, &mut seen);
        assert!(saved.unwrap().is_some());
        check_runs(db);
    }
}

fn set_aside(db: &LocalDatabase) {
    while db.set_indexes_aside().unwrap() == Aside::Partly {}
}

fn build(db: &mut LocalDatabase) {
    assert!(db.build_indexes(&Arc::default()).unwrap());
}

/// What a first import begins with.
#[derive(Debug, Clone, Copy, PartialEq)]
enum From {
    /// Episodes that an older build saved, or a native client.
    Older,
    /// Nothing.
    New,
}

const EACH: [From; 2] = [From::Older, From::New];

/// Imported without indexes from the second page on, or from the beginning.
fn importing(path: &Path, from: From, episodes: usize) -> LocalDatabase {
    let mut db = LocalDatabase::open(path).unwrap();
    for (at, page) in pages(0..episodes).enumerate() {
        first_pages(&mut db, from, at, page);
    }
    db.save_state(&state()).unwrap();
    db
}

/// Saves one of the pages of an import that begins with `from`.
fn first_pages(db: &mut LocalDatabase, from: From, at: usize, page: CatalogueBatch) {
    if from == From::Older && at < 2 {
        let since = db.library_cursor().unwrap();
        db.commit_catalogue_page(&page, since, true).unwrap();
        if at == 1 {
            set_aside(db);
        }
    } else {
        save(db, page);
    }
    assert_eq!(ById::now(db.connection()).unwrap().key, from == From::Older);
}

fn names(db: &LocalDatabase) -> std::collections::BTreeSet<String> {
    db.connection()
        .prepare(
            // The triggers differ with how notes are kept.
            "SELECT name || iif(type = 'index', coalesce(sql, ''), '') FROM sqlite_schema
             WHERE type <> 'table' ORDER BY name",
        )
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        // Two keys of the table, or the indexes that do the same.
        .map(|name: rusqlite::Result<String>| {
            let name = name.unwrap();
            match name.as_str() {
                "episode_idCREATE UNIQUE INDEX episode_id ON episode (id)" => {
                    "sqlite_autoindex_episode_1".into()
                }
                "episode_guidCREATE UNIQUE INDEX episode_guid ON episode (subscription_id, guid)" => {
                    "sqlite_autoindex_episode_2".into()
                }
                _ => name,
            }
        })
        .collect::<std::collections::BTreeSet<_>>()
}

/// Everything about Episodes that a client can ask a Library.
fn answers(db: &mut LocalDatabase) -> Vec<(String, String)> {
    let mut all = Vec::new();
    let some = |ids: &[usize]| {
        let ids = ids.iter().map(|n| format!("pod-{n:02}")).collect();
        move |mode| {
            Some(PodcastFilter {
                mode,
                subscription_ids: ids,
            })
        }
    };
    let filter = ViewFilter::default;
    let text = |text: &str| ViewFilter {
        text: Some(text.into()),
        ..filter()
    };
    let filters = [
        filter(),
        ViewFilter {
            podcasts: some(&[1, 4])(PodcastFilterMode::Include),
            ..filter()
        },
        ViewFilter {
            podcasts: some(&[0, 11])(PodcastFilterMode::Exclude),
            ..filter()
        },
        ViewFilter {
            published: Some(PublishedFilter::Between {
                from: Some(500),
                to: Some(60_000),
            }),
            min_duration: Some(300.0),
            ..filter()
        },
        ViewFilter {
            played: Some(PlayedFilter::Unplayed),
            ..filter()
        },
        ViewFilter {
            played: Some(PlayedFilter::Played),
            ..filter()
        },
        ViewFilter {
            played: Some(PlayedFilter::InProgress),
            ..filter()
        },
        ViewFilter {
            starred: Some(true),
            ..filter()
        },
        ViewFilter {
            starred: Some(false),
            not_in_any_playlist: Some(true),
            ..filter()
        },
        ViewFilter {
            starred: Some(true),
            ..text("coast")
        },
        text("tramlines"),
        text("railways"),
        text("railways 1"),
    ];
    let sorts = [
        ViewSort::PublishedDesc,
        ViewSort::PublishedAsc,
        ViewSort::DurationAsc,
        ViewSort::DurationDesc,
    ];
    for (at, filter) in filters.into_iter().enumerate() {
        // The order comes from the same places for all of them.
        let sorts = if at < 2 { &sorts[..] } else { &sorts[..1] };
        for &sort in sorts {
            for limit in [None, Some(70)] {
                let filter = filter.clone();
                let input = ViewQueryInput {
                    filter,
                    sort,
                    limit,
                };
                let ids = db.query_view_ids(&input, 0, true).unwrap();
                let scanned = db.query_view_ids(&input, 0, false).unwrap();
                let count = db.query_view_count(&input, 0, true).unwrap();
                let page = db.page_view_ids(&input, 0, 64, 30).unwrap();
                let recent = db.recent_search_ids(&input, 0, 50).unwrap();
                assert_eq!((count, &scanned), (ids.len() as i64, &ids), "{input:?}");
                assert!(page == ids[30.min(ids.len())..94.min(ids.len())]);
                all.push((format!("list {at} {sort:?} {limit:?}"), ids.join(",")));
                all.push((format!("recent {at} {sort:?}"), recent.join(",")));
            }
        }
    }
    for query in [
        EpisodeListQuery::Playlist {
            playlist_id: "default".into(),
            search: None,
        },
        EpisodeListQuery::Playlist {
            playlist_id: "default".into(),
            search: Some("harbours".into()),
        },
        EpisodeListQuery::RetainedPodcast {
            subscription_id: "pod-11".into(),
        },
    ] {
        let ids = db.list_episode_ids(&query).unwrap();
        assert!(!ids.is_empty());
        all.push((format!("{query:?}"), ids.join(",")));
    }
    let mut counts: Vec<_> = db.count_podcasts().unwrap().into_iter().collect();
    counts.sort_by(|a, b| a.0.cmp(&b.0));
    all.push(("counts".into(), format!("{counts:?}")));
    for (name, answer) in lookups(db) {
        all.push((name.into(), answer));
    }
    all
}

/// What finds single Episodes, or those of a Podcast.
fn lookups(db: &mut LocalDatabase) -> Vec<(&'static str, String)> {
    let ids: Vec<String> = [5, 77, 1_500, 3_599].map(id).into();
    let missing = [ids.clone(), vec!["nobody".into()]].concat();
    let marks = [Change::MarkSubscriptionPlayed {
        subscription_id: "pod-03".into(),
    }];
    let marked = db.state_for(marks.iter()).unwrap();
    vec![
        (
            "detail",
            format!("{:?}", db.episode_detail(&ids[1]).unwrap()),
        ),
        (
            "no detail",
            format!("{:?}", db.episode_detail("nobody").unwrap()),
        ),
        (
            "contains",
            format!("{:?}", db.contains_episode(&ids[2]).unwrap()),
        ),
        (
            "rows",
            format!("{:?}", db.summaries_by_ids(&missing, None).unwrap()),
        ),
        (
            "Entries",
            format!(
                "{:?}",
                db.summaries_by_ids(&missing, Some("default")).unwrap()
            ),
        ),
        ("has all", format!("{:?}", db.lacks_episodes(&ids).unwrap())),
        (
            "lacks",
            format!("{:?}", db.lacks_episodes(&missing).unwrap()),
        ),
        ("Podcast", format!("{:?}", marked.episodes)),
    ]
}

#[track_caller]
fn same(db: &mut LocalDatabase, expected: &[(String, String)], when: &str) {
    for (now, before) in answers(db).iter().zip(expected) {
        assert!(now == before, "{when}: {}", now.0);
    }
}

#[test]
fn lists_and_lookups_are_the_same_at_every_step() {
    let dir = Dir::new();
    let mut expected = plain(pages(0..EPISODES));
    let schema = names(&expected);
    let expected = answers(&mut expected);
    let mut db = LocalDatabase::open(dir.library()).unwrap();
    for page in pages(0..EPISODES) {
        let since = db.library_cursor().unwrap();
        db.commit_catalogue_page(&page, since, true).unwrap();
    }
    db.save_state(&state()).unwrap();
    // Copied in parts, and then without one index after the other.
    let mut steps = 0;
    while db.set_indexes_aside().unwrap() == Aside::Partly {
        steps += 1;
        same(&mut db, &expected, "while it is copied");
    }
    assert!(steps > 6, "{steps}");
    assert!(without_dates(db.connection()).unwrap());
    build(&mut db);
    same(&mut db, &expected, "with indexes again");
    assert_eq!(names(&db), schema);

    // Saved without indexes.
    for from in EACH {
        let other = Dir::new();
        let mut db = importing(&other.library(), from, EPISODES);
        same(&mut db, &expected, "at the end");
        let runs: i64 = db
            .connection()
            .query_row("SELECT count(*) FROM importing_run", [], |r| r.get(0))
            .unwrap();
        assert!((3..=SMALL_RUNS as i64 + 8).contains(&runs), "{runs}");
        // With one index after the other.
        while let Some(sql) = next_index(db.connection()).unwrap() {
            db.connection().execute_batch(&sql).unwrap();
        }
        same(&mut db, &expected, "before the runs are gone");
        build(&mut db);
        same(&mut db, &expected, "when it is built");
        assert_eq!(names(&db), schema);
    }
}

/// An Episode that the server changed after it was sent: another name, date, length and Podcast.
fn changed(n: usize) -> Episode {
    let mut e = episode(n);
    e.title = format!("Changed {n}");
    e.published = 40_000 - n as i64;
    e.duration = Some(n as f64);
    e.subscription_id = format!("pod-{:02}", n % PODCASTS);
    e
}

/// Pages in which some Episodes come again, alone, with new ones around them, and twice.
fn with_changes() -> impl Iterator<Item = CatalogueBatch> {
    let again = [
        batch([3, 700, 1_999].map(changed).into_iter(), 2_001),
        batch(
            (2_000..2_100)
                .map(episode)
                .chain([1_000, 2_050].map(changed))
                .chain((2_100..2_200).map(episode))
                .chain([changed(2_150)]),
            2_200,
        ),
    ];
    pages(0..2_000).chain(again).chain(pages(2_200..3_000))
}

fn rows(db: &LocalDatabase) -> Vec<String> {
    let mut stmt = db
        .connection()
        .prepare(
            "SELECT json_array(e.rowid, e.id, e.subscription_id, guid, title, title_folded, published,
                duration, description_folded) FROM episode e
             UNION ALL SELECT * FROM (SELECT json_array(subscription_id, episodes) FROM episode_totals ORDER BY 1)
             UNION ALL SELECT json_array('waiting', episode_rowid) FROM episode_search_pending",
        )
        .unwrap();
    let rows = stmt.query_map([], |r| r.get(0)).unwrap();
    rows.collect::<rusqlite::Result<_>>().unwrap()
}

/// The runs hold each Episode once, as it is.
fn check_runs(db: &LocalDatabase) {
    let wrong: i64 = db
        .connection()
        .query_row(
            "SELECT (SELECT count(*) FROM importing_order) - (SELECT count(*) FROM episode) + (
                SELECT count(*) FROM episode e LEFT JOIN importing_brief b ON b.rowid = e.rowid
                WHERE b.id IS NOT e.id OR b.subscription_id IS NOT e.subscription_id
                    OR b.published IS NOT e.published OR b.duration IS NOT e.duration)",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(wrong, 0);
    if !ById::now(db.connection()).unwrap().key {
        let wrong: i64 = db
            .connection()
            .query_row(
                "SELECT (SELECT count(*) FROM importing_id) - (SELECT count(*) FROM episode) + (
                    SELECT count(*) FROM importing_by_id k LEFT JOIN episode e ON e.rowid = k.episode
                    WHERE k.id IS NOT e.id)",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(wrong, 0);
    }
}

#[test]
fn an_episode_that_comes_again_replaces_the_one_that_is_there() {
    let expected = rows(&plain(with_changes()));
    for (from, together) in EACH
        .into_iter()
        .flat_map(|from| [(from, false), (from, true)])
    {
        let mut db = LocalDatabase::open_in_memory().unwrap();
        let mut pages = with_changes().enumerate();
        for (at, page) in pages.by_ref().take(if together { 2 } else { usize::MAX }) {
            first_pages(&mut db, from, at, page);
            if at > 1 {
                check_runs(&db);
            }
        }
        save_together(&mut db, pages.map(|(_, page)| page));
        assert!(rows(&db) == expected);
        build(&mut db);
        assert!(rows(&db) == expected);
    }
}

#[test]
fn an_import_killed_at_any_step_goes_on_in_a_new_process() {
    const COUNT: usize = 2_250;
    let expected = rows(&plain(pages(0..COUNT)));
    let schema = names(&plain(pages(0..PAGE)));
    for from in EACH {
        let dir = Dir::new();
        let mut db = LocalDatabase::open(dir.library()).unwrap();
        // Goes on from what a killed process left, and compares.
        let finish = || {
            let (_dir, mut db) = dir.as_if_killed();
            let saved = db.library_cursor().unwrap() as usize;
            for page in pages(saved..COUNT) {
                save(&mut db, page);
                set_aside(&db);
            }
            assert!(!db.catalogue_complete().unwrap());
            build(&mut db);
            db.set_meta("librarySyncCompleted", "true").unwrap();
            assert!(db.catalogue_complete().unwrap());
            assert!(rows(&db) == expected);
            assert_eq!(names(&db), schema);
        };
        for (at, page) in pages(0..COUNT).enumerate() {
            if from == From::New || at >= 5 {
                save(&mut db, page);
                while db.set_indexes_aside().unwrap() == Aside::Partly {
                    finish();
                }
                finish();
            } else {
                let since = db.library_cursor().unwrap();
                db.commit_catalogue_page(&page, since, true).unwrap();
            }
        }
        // Between two builds, and before what stood in for the indexes is gone.
        while let Some(sql) = next_index(db.connection()).unwrap() {
            db.connection().execute_batch(&sql).unwrap();
            finish();
        }
    }
}

#[test]
fn a_library_without_its_indexes_is_never_complete() {
    for from in EACH {
        let mut db = LocalDatabase::open_in_memory().unwrap();
        for (at, page) in pages(0..500).enumerate() {
            first_pages(&mut db, from, at, page);
        }
        // As an older build does, which knows nothing of all this. It also saves with triggers.
        db.set_meta("librarySyncCompleted", "true").unwrap();
        db.upsert_episodes(&[changed(7), episode(900)]).unwrap();
        db.connection()
            .execute("DELETE FROM episode WHERE id = ?", [id(8)])
            .unwrap();
        check_runs(&db);
        assert!(!db.catalogue_complete().unwrap());
        build(&mut db);
        assert!(db.catalogue_complete().unwrap());
    }
}

#[test]
fn a_build_stops_when_it_is_told_to() {
    let dir = Dir::new();
    let mut db = importing(&dir.library(), From::New, 2_000);
    let stop = Arc::new(AtomicBool::new(true));
    assert!(!db.build_indexes(&stop).unwrap());
    let own = db.reopen().unwrap().unwrap();
    assert!(!own.build_apart(&mut || false).unwrap() || !unfinished(db.connection()).unwrap());
    // Whatever was done by then.
    let own = db.reopen().unwrap().unwrap();
    assert!(own.build_apart(&mut || true).unwrap());
    assert!(!unfinished(db.connection()).unwrap());
}

#[test]
fn edits_are_let_in_during_a_build_and_cannot_hold_it_up_for_ever() {
    let dir = Dir::new();
    let mut db = importing(&dir.library(), From::New, EPISODES);
    let (done, ready) = (AtomicBool::new(false), std::sync::Barrier::new(2));
    let edits = std::thread::scope(|scope| {
        let editor = scope.spawn(|| {
            let other = LocalDatabase::open(dir.library()).unwrap();
            turns::wait(0);
            ready.wait();
            let mut edits = 0;
            while !done.load(Ordering::Relaxed) {
                other.set_meta("edit", &edits.to_string()).unwrap();
                edits += 1;
                // As if someone was always waiting.
                turns::wait(0);
            }
            edits
        });
        ready.wait();
        build(&mut db);
        done.store(true, Ordering::Relaxed);
        editor.join().unwrap()
    });
    assert!(edits > 0);
    assert!(!unfinished(db.connection()).unwrap());
}

/// Two syncs of one Library can end together. Whatever one waits to make, the other makes first.
#[test]
fn a_build_goes_on_from_what_another_did_meanwhile() {
    for from in EACH {
        for made in 0.. {
            let dir = Dir::new();
            let mut db = importing(&dir.library(), from, 1_500);
            for _ in 0..made {
                let sql = next_index(db.connection()).unwrap().unwrap();
                db.connection().execute_batch(&sql).unwrap();
            }
            let next = next_index(db.connection()).unwrap();
            let other = Connection::open(dir.library()).unwrap();
            other.execute_batch("BEGIN IMMEDIATE").unwrap();
            std::thread::scope(|scope| {
                let building = scope.spawn(|| build(&mut db));
                // It has seen what is next, and waits to write.
                std::thread::sleep(Duration::from_millis(50));
                other
                    .execute_batch(next.as_deref().unwrap_or(NO_TABLES))
                    .unwrap();
                other.execute_batch("COMMIT").unwrap();
                building.join().unwrap();
            });
            assert!(!unfinished(db.connection()).unwrap());
            if next.is_none() {
                break;
            }
        }
    }
}

/// The apps hold a build open for longer in tests of their own, through the connections they edit with.
#[test]
fn the_connection_that_kotlin_edits_with_is_let_in_too() {
    use crate::storage::SqliteBridge;
    let dir = Dir::new();
    let db = LocalDatabase::open(dir.library()).unwrap();
    db.connection().execute_batch("BEGIN IMMEDIATE").unwrap();
    std::thread::scope(|scope| {
        let edit = scope.spawn(|| {
            let kotlin = SqliteBridge::open(dir.library(), false).unwrap();
            kotlin.execute("INSERT INTO sync_meta VALUES ('edit', '1')", &[])
        });
        while !turns::asked() {
            std::thread::yield_now();
        }
        db.connection().execute_batch("COMMIT").unwrap();
        assert_eq!(edit.join().unwrap().unwrap(), 1);
    });
    // Longer than for any other lock.
    let _building = turns::building();
    assert!(turns::wait(1_000_000));
}

#[test]
fn a_build_without_room_fails_and_goes_on_when_there_is_some() {
    let dir = Dir::new();
    let mut db = importing(&dir.library(), From::New, EPISODES);
    let expected = rows(&db);
    let pages: i64 = db
        .connection()
        .pragma_query_value(None, "page_count", |r| r.get(0))
        .unwrap();
    let most = |db: &LocalDatabase, pages: i64| {
        db.connection()
            .query_row(&format!("PRAGMA max_page_count = {pages}"), [], |_| Ok(()))
            .unwrap();
    };
    // Setting the indexes aside left some room.
    db.connection()
        .execute_batch("CREATE TABLE full (x)")
        .unwrap();
    most(&db, pages + 1);
    while db
        .connection()
        .execute("INSERT INTO full VALUES (zeroblob(9000))", [])
        .is_ok()
    {}
    let full = db.build_indexes(&Arc::default()).unwrap_err();
    let StorageError::Sqlite(full) = full else {
        panic!("{full}");
    };
    assert_eq!(full.sqlite_error_code(), Some(ErrorCode::DiskFull));
    check_runs(&db);
    assert!(rows(&db) == expected);
    most(&db, i64::from(i32::MAX));
    build(&mut db);
    assert!(rows(&db) == expected);
}

#[test]
fn a_native_client_gets_its_library_back_with_its_own_indexes() {
    let dir = Dir::new();
    let db = LocalDatabase::open(dir.library()).unwrap();
    // Kotlin has these besides ours. The last leaves out what an import saves.
    db.connection()
        .execute_batch(
            "CREATE INDEX episode_pub_cov ON episode (published DESC, id, subscription_id, duration);
             CREATE INDEX episode_duration_cov ON episode (duration, id);
             CREATE INDEX episode_chapters_fetched ON episode (id) WHERE chapters_fetched_at IS NOT NULL;
             INSERT INTO sync_meta VALUES ('nativeProfile', 'paired');",
        )
        .unwrap();
    drop(db);
    let mut db = LocalDatabase::open(dir.library()).unwrap();
    let schema = names(&db);
    let tables = |db: &LocalDatabase| -> i64 {
        db.connection()
            .query_row(
                "SELECT count(*) FROM sqlite_schema WHERE type = 'table'",
                [],
                |r| r.get(0),
            )
            .unwrap()
    };
    let before = tables(&db);
    pages(0..1_000).for_each(|page| save(&mut db, page));
    set_aside(&db);
    assert!(names(&db) != schema);
    // The import ends early, and the search index is built all the same. Only after that Kotlin
    // takes the Library back: it refuses while Episodes wait.
    db.index_search(&mut |_| false).unwrap();
    assert!(db.search_pending().unwrap());
    db.index_search(&mut |_| true).unwrap();
    assert!(!db.search_pending().unwrap());
    assert_eq!((names(&db), tables(&db)), (schema, before));
    let check: String = db
        .connection()
        .pragma_query_value(None, "integrity_check", |r| r.get(0))
        .unwrap();
    assert_eq!(check, "ok");
}

/// How SQLite finds the first rows of a list by length.
fn plan_by_length(db: &LocalDatabase) -> String {
    // To explain a query doesn't notice an index that another connection made. To run one does.
    db.catalogue_size().unwrap();
    db.connection()
        .query_row(
            "EXPLAIN QUERY PLAN SELECT id FROM episode ORDER BY duration ASC NULLS LAST, id LIMIT 50",
            [],
            |r| r.get(3),
        )
        .unwrap()
}

#[test]
fn lists_by_length_get_an_index_after_the_first_import() {
    let dir = Dir::new();
    let mut db = importing(&dir.library(), From::New, EPISODES);
    let expected = answers(&mut db);
    build(&mut db);
    db.index_search(&mut |_| true).unwrap();
    assert!(!plan_by_length(&db).contains("episode_length"));

    db.set_meta("librarySyncCompleted", "true").unwrap();
    db.index_search(&mut |_| false).unwrap();
    db.index_search(&mut |_| true).unwrap();
    assert!(plan_by_length(&db).contains("episode_length"));
    same(&mut db, &expected, "with an index by length");
    let schema = names(&db);
    db.index_search(&mut |_| true).unwrap();
    assert_eq!(names(&db), schema);

    // A Library that starts over imports without it, and has it again at the end.
    db.set_meta("librarySyncCompleted", "false").unwrap();
    let since = db.library_cursor().unwrap();
    let page = batch((EPISODES..EPISODES + PAGE).map(episode), EPISODES + PAGE);
    assert!(db.commit_catalogue_page(&page, since, true).unwrap());
    set_aside(&db);
    assert!(!names(&db).iter().any(|n| n.starts_with("episode_length")));
    build(&mut db);
    assert!(names(&db).iter().any(|n| n.starts_with("episode_length")));
}

#[test]
fn a_small_library_or_one_that_has_its_own_gets_no_index_by_length() {
    let mut small = LocalDatabase::open_in_memory().unwrap();
    small.upsert_subscriptions(&podcasts()).unwrap();
    let some: Vec<_> = (0..100).map(episode).collect();
    small.upsert_episodes(&some).unwrap();
    small.index_search(&mut |_| true).unwrap();
    assert!(!plan_by_length(&small).contains("episode_length"));

    // Without a server there is no import to wait for.
    let more: Vec<_> = (100..900).map(episode).collect();
    small.upsert_episodes(&more).unwrap();
    let own =
        "CREATE INDEX episode_duration_asc ON episode (duration, id, subscription_id, published)";
    small.connection().execute_batch(own).unwrap();
    small.index_search(&mut |_| true).unwrap();
    assert!(plan_by_length(&small).contains("episode_duration_asc"));
    small
        .connection()
        .execute_batch("DROP INDEX episode_duration_asc")
        .unwrap();
    small.index_search(&mut |_| true).unwrap();
    assert!(plan_by_length(&small).contains("episode_length"));
}

/// Steps of SQLite's virtual machine that `work` takes.
fn steps(db: &mut LocalDatabase, work: impl FnOnce(&mut LocalDatabase)) -> usize {
    let count = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&count);
    let count_one = move || {
        counted.fetch_add(1, Ordering::Relaxed);
        false
    };
    db.connection_mut()
        .progress_handler(1, Some(count_one))
        .unwrap();
    work(db);
    db.connection_mut()
        .progress_handler(0, None::<fn() -> bool>)
        .unwrap();
    count.load(Ordering::Relaxed)
}

#[test]
fn no_lookup_reads_through_the_library() {
    EACH.into_iter().for_each(no_lookup_reads_through);
}

fn no_lookup_reads_through(from: From) {
    let dir = Dir::new();
    let mut db = importing(&dir.library(), from, EPISODES);
    let scan = steps(&mut db, |db| {
        let count = "SELECT count(*) FROM episode WHERE duration > 0";
        db.connection().query_row(count, [], |_| Ok(())).unwrap();
    });
    assert!(scan > EPISODES);
    let took = steps(&mut db, |db| {
        db.episode_detail(&id(77)).unwrap();
        db.contains_episode(&id(77)).unwrap();
        db.lacks_episodes(&[id(77), id(78)]).unwrap();
        db.summaries_by_ids(&[id(77), id(3_599)], Some("default"))
            .unwrap();
        db.save_fetched_chapters(&id(77), &[], None, Some(1), None, "")
            .unwrap();
        db.list_episode_ids(&EpisodeListQuery::Playlist {
            playlist_id: "default".into(),
            search: None,
        })
        .unwrap();
    });
    assert!(took < scan / 2, "{took} of {scan}");
    let podcast = steps(&mut db, |db| {
        let marks = [Change::MarkSubscriptionPlayed {
            subscription_id: "pod-03".into(),
        }];
        db.state_for(marks.iter()).unwrap();
    });
    // A twelfth of the Episodes, with the State of each.
    assert!(podcast < scan * 2, "{podcast} of {scan}");
}

#[test]
fn only_a_build_that_knows_of_it_opens_a_library_without_keys() {
    let dir = Dir::new();
    let mut db = importing(&dir.library(), From::New, 1_000);
    // `native_profile.rs` tests that others refuse a profile they don't know.
    let profile = |db: &LocalDatabase| db.get_meta("nativeProfile").unwrap();
    assert_eq!(profile(&db).as_deref(), Some("rustImportingWithoutKeys"));
    let other = LocalDatabase::open(dir.library()).unwrap();
    build(&mut db);
    assert_eq!(profile(&db).as_deref(), Some("rustComputedNotes"));
    other.set_meta("other", "1").unwrap();
    LocalDatabase::open(dir.library())
        .unwrap()
        .set_meta("again", "1")
        .unwrap();
}

#[test]
fn a_guid_that_two_episodes_have_is_found_when_its_key_is_made() {
    let mut db = LocalDatabase::open_in_memory().unwrap();
    pages(0..500).for_each(|page| save(&mut db, page));
    let mut twin = episode(600);
    let first = episode(7);
    (twin.guid, twin.subscription_id) = (first.guid.clone(), first.subscription_id.clone());
    save(&mut db, batch([twin.clone()].into_iter(), 501));
    let StorageError::Sqlite(error) = db.build_indexes(&Arc::default()).unwrap_err() else {
        panic!("another error");
    };
    assert_eq!(
        error.sqlite_error_code(),
        Some(ErrorCode::ConstraintViolation)
    );
    assert!(!db.catalogue_complete().unwrap());
    // The server could never have both, so it sends one of them again.
    twin.guid = "another".into();
    save(&mut db, batch([twin].into_iter(), 502));
    build(&mut db);
}

/// Whoever has a GUID now can be in the log before the one that gave it up.
#[test]
fn a_guid_can_go_to_another_episode_before_its_owner_gives_it_up() {
    let mut db = LocalDatabase::open_in_memory().unwrap();
    pages(0..500).for_each(|page| save(&mut db, page));
    build(&mut db);
    let guids = |db: &LocalDatabase, n: [usize; 2]| {
        let guid = "SELECT guid FROM episode WHERE id = ?";
        n.map(|n| {
            db.connection()
                .query_row(guid, [id(n)], |r| r.get::<_, String>(0))
                .unwrap()
        })
    };
    // A new Episode gets one, and then two that are here change theirs with each other.
    for (heir, owner) in [(600, 7), (17, 7)] {
        let [mut heir, mut owner] = [heir, owner].map(episode);
        owner.subscription_id = episode(7).subscription_id;
        heir.subscription_id = owner.subscription_id.clone();
        heir.guid = guids(&db, [7, 7])[0].clone();
        owner.guid = format!("instead of {}", heir.guid);
        let (heirs, given) = (heir.guid.clone(), owner.guid.clone());
        save(&mut db, batch([heir.clone()].into_iter(), 501));
        save(&mut db, batch([owner].into_iter(), 502));
        let n = if heir.id == id(600) { 600 } else { 17 };
        assert_eq!(guids(&db, [n, 7]), [heirs, given]);
    }
}

/// The server never does this. If it did, the counts would have to follow.
#[test]
fn an_episode_that_changes_podcast_counts_in_one() {
    for built in [false, true] {
        let mut db = LocalDatabase::open_in_memory().unwrap();
        pages(0..500).for_each(|page| save(&mut db, page));
        if built {
            build(&mut db);
        }
        let other = podcasts().into_iter().map(|p| p.id);
        let moved = [3, 4, 900].map(|n| {
            let mut episode = episode(n);
            let from = episode.subscription_id.clone();
            episode.subscription_id = other.clone().find(|id| *id != from).unwrap();
            episode
        });
        save(&mut db, batch([episode(900)].into_iter(), 501));
        save(&mut db, batch(moved.into_iter(), 502));
        build(&mut db);
        let wrong = "SELECT count(*) FROM episode_totals t WHERE episodes <>
            (SELECT count(*) FROM episode e WHERE e.subscription_id = t.subscription_id)";
        let wrong: i64 = db.connection().query_row(wrong, [], |r| r.get(0)).unwrap();
        assert_eq!(wrong, 0, "built: {built}");
    }
}

#[test]
fn ids_that_were_seen_are_never_taken_for_new_ones() {
    let mut seen = Seen::default();
    let ids = |from: usize| (from..from + 150_000).map(|n| format!("{n:x}-{}", n * 31));
    let missed = ids(0).filter(|id| !seen.add(id)).count();
    assert!(seen.filters.len() == 2 && missed < 750, "{missed}");
    assert!(ids(0).all(|id| !seen.add(&id)));
}
