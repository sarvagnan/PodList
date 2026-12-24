//! Times edits, opening and search in a synthetic Library, and digests what they return, so that
//! two builds can be compared on copies of one file. Never shipped to clients, and never to be
//! pointed at a real profile.
//!
//! `make` fills a Library and `index` finishes its search index. The other phases print a line
//! as each step ends and wait for a line on standard input, which lets
//! `scripts/core/library-speed.py` read the process's counters in between.
#![forbid(unsafe_code)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[cfg(not(feature = "sync"))]
fn main() {
    eprintln!("build with --features storage,sync");
    std::process::exit(2);
}

#[cfg(feature = "sync")]
fn main() {
    phases::run();
}

#[cfg(feature = "sync")]
mod fixture {
    //! Rows shaped like those of library_qualification.rs, with what that one leaves out: equal
    //! dates, unknown durations, notes that differ, unsubscribed Podcasts, and as many Played
    //! and Starred Episodes as a Library of this size would have.
    use podlist_core::domain::mentions::fold;
    use rusqlite::{Connection, params};
    use serde_json::json;

    pub const PER_FEED: usize = 350;
    const NEWEST: i64 = 1_790_000_000_000;
    const SUBJECTS: [&str; 6] = [
        "The night sky",
        "Market prices",
        "River traffic",
        "Woodworking",
        "Railways",
        "Coastal weather",
    ];
    const NOTES: &str = "This episode starts in the field and follows the question back to the people who work on it. The host asks how the methods changed over time, and which measurements the team still relies on. The conversation covers the tools, the records, and the details that are easy to miss on a first visit. The episode ends with a short reading list and a few questions for the next conversation. ";

    fn mix(n: usize, kind: u64) -> u64 {
        let mut x = (n as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ kind.wrapping_mul(0xd1b5);
        x ^= x >> 29;
        x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x ^ (x >> 32)
    }

    fn id(kind: u64, n: usize) -> String {
        let hex = format!("{:016x}", mix(n, kind));
        format!("{}-{}-4{}-8000-{n:012}", &hex[..8], &hex[8..12], &hex[13..])
    }

    pub fn podcast_id(n: usize) -> String {
        id(1, n)
    }

    pub fn episode_id(n: usize) -> String {
        id(2, n)
    }

    /// One in 16 words is about equally rare in every Library of the same size.
    fn word(seed: u64) -> String {
        const SYLLABLES: [&str; 16] = [
            "ba", "tor", "mi", "lun", "ke", "sha", "dro", "vel", "pi", "nas", "gu", "fer", "zo",
            "wick", "hy", "cal",
        ];
        (0..2 + seed % 3)
            .map(|i| SYLLABLES[(seed >> (8 + i * 4)) as usize % 16])
            .collect()
    }

    fn notes(n: usize, size: usize) -> String {
        let subject = SUBJECTS[n % SUBJECTS.len()].to_lowercase();
        let mut text = format!("Field notes on {subject}, episode {}. ", n + 1);
        text.push_str(NOTES);
        text.push_str(NOTES);
        let mut seed = mix(n, 7);
        while text.len() < 1_600 {
            seed = mix(seed as usize, 9);
            text.push_str(&word(seed));
            text.push(' ');
        }
        if n % 7 == 3 {
            text.push_str("Interview with the tramway keepers. ");
        }
        if n == size - size / 10 {
            text.push_str("quasarberry");
        }
        text
    }

    /// As `LocalDatabase` writes them, but in larger transactions.
    pub fn fill(conn: &Connection, size: usize) {
        conn.execute_batch(
            "PRAGMA cache_size=-262144; PRAGMA temp_store=MEMORY; PRAGMA wal_autocheckpoint=40000;",
        )
        .unwrap();
        let mut podcast = conn
            .prepare(
                "INSERT INTO subscription(id,feed_url,title,title_folded,subscribed_at,unsubscribed_at)
                 VALUES (?,?,?,?,?,NULL)",
            )
            .unwrap();
        let mut episode = conn
            .prepare(
                "INSERT INTO episode(id,subscription_id,guid,title,title_folded,description,
                    description_folded,published,duration,audio_url,chapters)
                 VALUES (?,?,?,?,?,?,?,?,?,?,'[]')",
            )
            .unwrap();
        for start in (0..size).step_by(20_000) {
            conn.execute_batch(
                "BEGIN IMMEDIATE; INSERT INTO sync_meta VALUES ('deferSearch','1');",
            )
            .unwrap();
            for n in start..size.min(start + 20_000) {
                if n % PER_FEED == 0 {
                    let feed = n / PER_FEED;
                    let title = format!("Synthetic Podcast {}", feed + 1);
                    podcast
                        .execute(params![
                            podcast_id(feed),
                            format!("http://127.0.0.1:9/feed/{feed}.xml"),
                            title,
                            fold(&title),
                            NEWEST
                        ])
                        .unwrap();
                }
                let title = format!("{} — Episode {}", SUBJECTS[n % SUBJECTS.len()], n + 1);
                let notes = notes(n, size);
                // Every fourth Episode shares its date with the one before.
                let day = n - usize::from(n % 4 == 1);
                episode
                    .execute(params![
                        episode_id(n),
                        podcast_id(n / PER_FEED),
                        format!("bench-{n}"),
                        title,
                        fold(&title),
                        notes,
                        fold(&notes),
                        NEWEST - (day as i64 * 315_360_000 / size as i64) * 1000,
                        (n % 11 != 5).then_some((180 + (n % 4800 * 193) % 4800) as f64),
                        format!("http://127.0.0.1:18999/{n}.mp3"),
                    ])
                    .unwrap();
            }
            conn.execute_batch("DELETE FROM sync_meta WHERE key='deferSearch'; COMMIT;")
                .unwrap();
        }
    }

    /// One in 30 Played and one in 100 Starred, all over the Library, and two Playlists. The
    /// State is JSON so that this needs only what both builds have.
    pub fn state(size: usize) -> serde_json::Value {
        let mut states = serde_json::Map::new();
        for n in 0..size {
            let (played, starred) = (mix(n, 3).is_multiple_of(30), mix(n, 4).is_multiple_of(100));
            if played || starred {
                let id = episode_id(n);
                let source = match n % 2 {
                    0 => json!({"_tag": "User"}),
                    _ => json!({"_tag": "Playback", "playlistId": "default"}),
                };
                let played = played.then(|| json!({"at": NEWEST + n as i64, "source": source}));
                states.insert(
                    id.clone(),
                    json!({"episodeId": id, "played": played, "starred": starred}),
                );
            }
        }
        let playlist = |id: &str, name: &str, offset: usize| {
            let entries: Vec<_> = (0..200)
                .map(|i| {
                    json!({"episodeId": episode_id((i * 37 + offset) % size),
                        "position": (i % 5 * 60) as f64, "positionAt": NEWEST + i as i64})
                })
                .collect();
            let history: Vec<_> = (0..100)
                .map(|i| json!({"episodeId": episode_id((i * 53 + offset) % size), "finishedAt": NEWEST - i as i64}))
                .collect();
            let timeline: Vec<_> = (0..500)
                .map(|i| json!({"at": NEWEST - 100_000_000 + i as i64 * 70_000, "episodeId": episode_id((i / 9 * 37 + offset) % size), "position": i as f64}))
                .collect();
            json!({"id": id, "name": name, "isDefault": id == "default", "clearOnPlayed": id != "default",
                "entries": entries, "cursor": episode_id(offset + 37), "history": history, "timeline": timeline})
        };
        json!({
            "playlists": [playlist("default", "Default", 5), playlist("walks", "Walks", 11)],
            "activePlaylistId": "default",
            "episodeStates": states,
            "views": [{"id": "unplayed", "name": "Unplayed", "filter": {"played": "unplayed"}, "sort": "publishedDesc", "limit": null}],
            "downloadRules": [],
            "playbackSettings": {"speed": 1.0, "skipIntro": 0.0, "skipOutro": 0.0, "volumeBoost": false},
        })
    }
}

#[cfg(feature = "sync")]
mod phases {
    use super::fixture::{self, PER_FEED, episode_id, podcast_id};
    use podlist_core::domain::types::{Change, State};
    use podlist_core::domain::view_query::ViewQueryInput;
    use podlist_core::storage::{
        BLOCK_SIZE, EpisodeListQuery, EpisodeOrder, FirstPage, LocalDatabase,
    };
    use podlist_core::sync::{Edit, SyncClient, SyncError, SyncTransport};
    use rusqlite::Connection;
    use serde_json::{Value, json};
    use sha2::{Digest, Sha256};
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    const NOW: i64 = 1_790_000_100_000;

    struct NoServer;
    impl SyncTransport for NoServer {
        fn request(&self, _: &str, _: &str, _: Option<&str>) -> Result<String, SyncError> {
            Err(SyncError::Network("offline".into()))
        }
    }
    type Client = SyncClient<NoServer>;

    pub fn run() {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        match args.as_slice() {
            ["make", db, size] => make(Path::new(db), size.parse().unwrap()),
            ["index", db] => index(Path::new(db)),
            ["mixed", db, size] => mixed(Path::new(db), size.parse().unwrap()),
            ["edits", db, size, mode, rounds] => edits(
                Path::new(db),
                size.parse().unwrap(),
                *mode == "standalone",
                rounds.parse().unwrap(),
            ),
            ["busy", db, size, mode, rounds] => busy(
                Path::new(db),
                size.parse().unwrap(),
                *mode == "standalone",
                rounds.parse().unwrap(),
            ),
            ["open", db] => open(Path::new(db)),
            ["loop", db, text] => {
                let db = LocalDatabase::open_read_only(Path::new(db)).unwrap();
                let query = EpisodeListQuery::Search {
                    query: (*text).into(),
                };
                let clock = Instant::now();
                let mut n = 0;
                while clock.elapsed().as_secs() < 8 {
                    db.list_episode_ids(&query).unwrap();
                    n += 1;
                }
                println!("{n}");
            }
            ["repeat", db, text] => repeat(Path::new(db), text),
            ["search", db, text] => search(Path::new(db), text),
            ["sorted", db, sort] => sorted(Path::new(db), sort),
            ["lists", db, size] => lists(Path::new(db), size.parse().unwrap()),
            ["state", db] => println!("{}", tables(Path::new(db))),
            _ => panic!("see the match in phases::run for the arguments"),
        }
    }

    /// Report a step, and wait until its costs are read.
    fn step(name: &str, more: Value) {
        println!("{}", json!({"step": name, "more": more}));
        let mut line = String::new();
        let _ = std::io::stdin().read_line(&mut line);
    }

    fn make(path: &Path, size: usize) {
        let mut db = LocalDatabase::open(path).unwrap();
        fixture::fill(db.connection(), size);
        let state: State = serde_json::from_value(fixture::state(size)).unwrap();
        db.save_state(&state).unwrap();
        for (key, value) in [
            ("libraryCursor", "1"),
            ("librarySyncCompleted", "true"),
            ("serverProtocolVersion", "12"),
            ("userCursor", "1"),
            ("deviceId", "bench"),
        ] {
            db.set_meta(key, value).unwrap();
        }
        empty_log(&db);
    }

    fn empty_log(db: &LocalDatabase) {
        db.connection()
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| {
                assert_eq!(r.get::<_, i64>(0)?, 0);
                Ok(())
            })
            .unwrap();
    }

    fn index(path: &Path) {
        let mut db = LocalDatabase::open(path).unwrap();
        db.connection()
            .execute_batch("PRAGMA temp_store=MEMORY; PRAGMA cache_size=-196608; PRAGMA wal_autocheckpoint=40000;")
            .unwrap();
        while db.index_pending_episodes(2_000).unwrap() > 0 {}
        empty_log(&db);
    }

    /// One in 40 Podcasts unsubscribed. Their Starred and queued Episodes stay listed.
    fn mixed(path: &Path, size: usize) {
        let db = LocalDatabase::open(path).unwrap();
        for feed in (0..size.div_ceil(PER_FEED)).step_by(40) {
            db.connection()
                .execute(
                    "UPDATE subscription SET unsubscribed_at = 5 WHERE id = ?",
                    [podcast_id(feed)],
                )
                .unwrap();
        }
        empty_log(&db);
    }

    fn change(value: Value) -> Change {
        serde_json::from_value(value).unwrap()
    }

    fn edits(path: &Path, size: usize, standalone: bool, rounds: usize) {
        let mut db = LocalDatabase::open(path).unwrap();
        db.connection()
            .execute_batch("PRAGMA wal_autocheckpoint=16384")
            .unwrap();
        step("open", Value::Null);
        let entry = |i: usize| episode_id((i * 37 + 5) % size);
        let far = |i: usize| episode_id((i * 7_919 + 101) % size);
        let star = |i| json!({"_tag": "SetStar", "episodeId": far(i), "starred": true});
        let played =
            |id: String| json!({"_tag": "MarkPlayed", "episodeId": id, "source": {"_tag": "User"}});
        let mut at = NOW;
        let mut one = |db: &mut LocalDatabase, value: Value| {
            at += 1;
            Client::record_edit(db, "bench", change(value), at, standalone).unwrap();
        };
        // Told apart, because nothing is cached for it.
        one(&mut db, star(9_999));
        step("first star", json!(1));
        type Make<'a> = Box<dyn Fn(usize) -> Value + 'a>;
        let kinds: Vec<(&str, Make)> = vec![
            ("star", Box::new(star)),
            ("played", Box::new(|i| played(far(i + 500)))),
            (
                "unplayed",
                Box::new(|i| json!({"_tag": "MarkUnplayed", "episodeId": far(i + 500)})),
            ),
            ("played, queued", Box::new(|i| played(entry(i + 150)))),
            (
                "add last",
                Box::new(
                    |i| json!({"_tag": "AddEntry", "playlistId": "default", "episodeId": far(i + 900), "placement": "last"}),
                ),
            ),
            (
                "add next",
                Box::new(
                    |i| json!({"_tag": "AddEntry", "playlistId": "default", "episodeId": far(i + 1_300), "placement": "next"}),
                ),
            ),
            (
                "move",
                Box::new(
                    |i| json!({"_tag": "MoveEntry", "playlistId": "default", "episodeId": far(i + 900), "after": null}),
                ),
            ),
            (
                "remove",
                Box::new(
                    |i| json!({"_tag": "RemoveEntry", "playlistId": "default", "episodeId": far(i + 900)}),
                ),
            ),
            (
                "position",
                Box::new(|i| {
                    json!({"_tag": "ReportPosition", "playlistId": "default", "episodeId": entry(3), "position": 700 + i,
                "listenedAt": NOW + i as i64 * 61_000, "listening": [{"day": "2026-12-01", "subscriptionId": podcast_id(0), "seconds": 5.0}]})
                }),
            ),
            (
                "rewind",
                Box::new(
                    |i| json!({"_tag": "Rewind", "playlistId": "walks", "to": 1_789_999_930_000_i64 - i as i64 * 700_000}),
                ),
            ),
            (
                "podcast played",
                Box::new(
                    |i| json!({"_tag": "MarkSubscriptionPlayed", "subscriptionId": podcast_id(i * 3 + 1)}),
                ),
            ),
            (
                "view",
                Box::new(
                    |i| json!({"_tag": "SaveView", "view": {"id": "new", "name": format!("View {i}"), "filter": {}, "sort": "publishedDesc", "limit": null}}),
                ),
            ),
        ];
        for (name, make) in kinds {
            let clock = Instant::now();
            for i in 0..rounds {
                one(&mut db, make(i));
            }
            let ms = clock.elapsed().as_secs_f64() * 1e3;
            step(name, json!({"times": rounds, "ms": ms}));
        }

        // Steps with an undo, as Apple and Android make them.
        let whole = |feed: usize| -> Vec<Value> {
            (feed * PER_FEED..size.min((feed + 1) * PER_FEED))
                .map(|n| played(episode_id(n)))
                .collect()
        };
        type Steps<'a> = Box<dyn Fn(usize) -> Vec<Value> + 'a>;
        let steps: Vec<(&str, Steps, usize)> = vec![
            ("star", Box::new(|i| vec![star(i + 2_000)]), rounds),
            (
                "played, queued",
                Box::new(|i| vec![played(entry(i + 100))]),
                rounds,
            ),
            (
                "rewind",
                Box::new(|i| {
                    vec![
                        json!({"_tag": "Rewind", "playlistId": "default", "to": 1_789_999_930_000_i64 - i as i64 * 700_000}),
                    ]
                }),
                rounds.min(5),
            ),
            ("mark all", Box::new(|i| whole(i * 5 + 2)), rounds.min(5)),
        ];
        let mut now = NOW + 10_000_000;
        let mut serial = 0;
        for (name, make, times) in steps {
            let mut undo = Vec::new();
            let clock = Instant::now();
            for i in 0..times {
                now += 1;
                let edits = make(i).into_iter().map(|c| {
                    serial += 1;
                    Edit {
                        change: change(c),
                        id: Some(format!("step-{serial}")),
                        at: None,
                    }
                });
                let done =
                    Client::record_reversible(&mut db, "bench", edits.collect(), now, standalone);
                undo.push(done.unwrap().undo);
            }
            let ms = clock.elapsed().as_secs_f64() * 1e3;
            step(&format!("step: {name}"), json!({"times": times, "ms": ms}));
            for what in ["undo", "redo"] {
                let clock = Instant::now();
                let mut other = Vec::new();
                for changes in undo.into_iter().rev() {
                    now += 1;
                    let edits = changes.into_iter().map(|(change, at)| {
                        serial += 1;
                        Edit {
                            change,
                            id: Some(format!("step-{serial}")),
                            at,
                        }
                    });
                    let done =
                        Client::undo_reversible(&mut db, "bench", edits.collect(), now, standalone);
                    other.push(done.unwrap().undo);
                }
                undo = other;
                let ms = clock.elapsed().as_secs_f64() * 1e3;
                step(
                    &format!("{what}: {name}"),
                    json!({"times": times, "ms": ms}),
                );
            }
        }
    }

    /// Star an Episode every 50 ms while another connection builds the search index in the
    /// batches that the desktop session uses.
    fn busy(path: &Path, size: usize, standalone: bool, rounds: usize) {
        let mut db = LocalDatabase::open(path).unwrap();
        step("open", Value::Null);
        let done = AtomicBool::new(false);
        let indexed = AtomicUsize::new(0);
        let mut waits = Vec::new();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let mut db = LocalDatabase::open(path).unwrap();
                while !done.load(Ordering::Relaxed) {
                    let rows = db.index_pending_episodes(256).unwrap();
                    assert!(rows > 0, "nothing left to index beside the edits");
                    indexed.fetch_add(rows, Ordering::Relaxed);
                }
            });
            for i in 0..rounds {
                std::thread::sleep(Duration::from_millis(50));
                let star = json!({"_tag": "SetStar", "episodeId": episode_id((i * 7_919 + 101) % size), "starred": true});
                let clock = Instant::now();
                Client::record_edit(&mut db, "bench", change(star), NOW + i as i64, standalone)
                    .unwrap();
                waits.push(clock.elapsed().as_secs_f64() * 1e3);
            }
            done.store(true, Ordering::Relaxed);
        });
        waits.sort_by(f64::total_cmp);
        step(
            "stars while indexing",
            json!({"ms": waits[rounds / 2], "longest": waits[rounds - 1], "indexed": indexed.into_inner()}),
        );
    }

    fn hex(hash: Sha256) -> String {
        hash.finalize()[..8]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    fn of<'a>(items: impl IntoIterator<Item = &'a String>) -> Value {
        let mut hash = Sha256::new();
        let mut n = 0;
        for item in items {
            hash.update(item.as_bytes());
            hash.update([0]);
            n += 1;
        }
        json!(format!("{n}:{}", hex(hash)))
    }

    fn rows(conn: &Connection, sql: &str) -> Value {
        let mut stmt = conn.prepare(sql).unwrap();
        let columns = stmt.column_count();
        let rows: Vec<String> = stmt
            .query_map([], |r| {
                Ok((0..columns)
                    .map(|i| format!("{:?}|", r.get_ref(i).unwrap()))
                    .collect())
            })
            .unwrap()
            .map(Result::unwrap)
            .collect();
        of(&rows)
    }

    /// Everything that edits write. Random Operation ids are left out.
    fn tables(path: &Path) -> Value {
        let db = LocalDatabase::open_read_only(path).unwrap();
        let conn = db.connection();
        let mut all = json!({});
        for (name, sql) in [
            (
                "playlist",
                "SELECT id, doc, ordinal FROM playlist ORDER BY ordinal",
            ),
            (
                "entry_index",
                "SELECT * FROM entry_index ORDER BY playlist_id, ordinal",
            ),
            ("view", "SELECT id, doc, ordinal FROM view ORDER BY ordinal"),
            (
                "episode_state",
                "SELECT * FROM episode_state ORDER BY episode_id",
            ),
            ("setting", "SELECT * FROM setting ORDER BY key"),
            ("rules", "SELECT * FROM download_rule ORDER BY ordinal"),
            (
                "outbox",
                "SELECT seq, json_remove(operation, '$.id') FROM outbox ORDER BY seq",
            ),
            (
                "meta",
                "SELECT * FROM sync_meta WHERE key <> 'confirmedState' AND key <> 'playlistLogBase' ORDER BY key",
            ),
        ] {
            all[name] = rows(conn, sql);
        }
        all["state"] = of(&[serde_json::to_value(db.load_state().unwrap())
            .unwrap()
            .to_string()]);
        all
    }

    fn everything() -> ViewQueryInput {
        let all = EpisodeListQuery::Search {
            query: String::new(),
        };
        all.view_input().unwrap().0
    }

    fn open(path: &Path) {
        let clock = Instant::now();
        let mut db = LocalDatabase::open(path).unwrap();
        step("open", json!({"ms": clock.elapsed().as_secs_f64() * 1e3}));
        for round in ["cold", "warm"] {
            let clock = Instant::now();
            let first = FirstPage::read(&mut db, &everything(), 0, 0, false).unwrap();
            let ms = clock.elapsed().as_secs_f64() * 1e3;
            step(
                &format!("first rows, {round}"),
                json!({"ms": ms, "total": first.total}),
            );
            let query = EpisodeListQuery::Search {
                query: String::new(),
            };
            let clock = Instant::now();
            let order = EpisodeOrder::build(&db, query, 1).unwrap();
            let ms = clock.elapsed().as_secs_f64() * 1e3;
            step(
                &format!("order, {round}"),
                json!({"ms": ms, "rows": order.count(), "digest": of(&order.ids)}),
            );
        }
        let clock = Instant::now();
        for i in 0..100 {
            let at = i * 7_919 % 100 * (first_total(&db) - BLOCK_SIZE) / 100;
            assert_eq!(
                db.page_view_ids(&everything(), 0, 64, at).unwrap().len(),
                64
            );
        }
        step(
            "100 blocks by offset",
            json!({"ms": clock.elapsed().as_secs_f64() * 1e3}),
        );
    }

    /// The complete order of the whole Library by another sort.
    fn sorted(path: &Path, sort: &str) {
        let db = LocalDatabase::open_read_only(path).unwrap();
        let input = ViewQueryInput {
            sort: serde_json::from_value(json!(sort)).unwrap(),
            ..everything()
        };
        step("open", Value::Null);
        for round in ["cold", "warm"] {
            let clock = Instant::now();
            let ids = db.query_view_ids(&input, 0, true).unwrap();
            let ms = clock.elapsed().as_secs_f64() * 1e3;
            step(
                &format!("{sort}, {round}"),
                json!({"ms": ms, "rows": ids.len(), "digest": of(&ids)}),
            );
        }
    }

    fn first_total(db: &LocalDatabase) -> usize {
        db.catalogue_size().unwrap()
    }

    fn search(path: &Path, text: &str) {
        let mut db = LocalDatabase::open_read_only(path).unwrap();
        let query = EpisodeListQuery::Search { query: text.into() };
        let input = query.view_input().unwrap().0;
        step("open", Value::Null);
        for round in ["cold", "warm"] {
            let clock = Instant::now();
            let first = FirstPage::read(&mut db, &input, 0, 0, true).map_or(0, |p| p.rows.len());
            let ms = clock.elapsed().as_secs_f64() * 1e3;
            step(
                &format!("first matches, {round}"),
                json!({"ms": ms, "rows": first}),
            );
            let clock = Instant::now();
            let ids = db.list_episode_ids(&query).unwrap();
            let ms = clock.elapsed().as_secs_f64() * 1e3;
            step(
                &format!("complete, {round}"),
                json!({"ms": ms, "rows": ids.len(), "digest": of(&ids)}),
            );
        }
    }

    /// The same search for some seconds, for a profiler.
    fn repeat(path: &Path, text: &str) {
        let db = LocalDatabase::open_read_only(path).unwrap();
        let query = EpisodeListQuery::Search { query: text.into() };
        let (clock, mut times) = (Instant::now(), 0);
        while clock.elapsed() < Duration::from_secs(5) {
            db.list_episode_ids(&query).unwrap();
            times += 1;
        }
        println!("{times} times");
    }

    /// Every kind of list, with its count and a few of its blocks. How it starts has to agree.
    fn lists(path: &Path, size: usize) {
        let mut db = LocalDatabase::open_read_only(path).unwrap();
        let ids = |feeds: &[usize]| feeds.iter().map(|&f| podcast_id(f)).collect::<Vec<_>>();
        let mut filters = vec![
            json!({}),
            json!({"played": "unplayed"}),
            json!({"played": "played"}),
            json!({"played": "inProgress"}),
            json!({"starred": true}),
            json!({"starred": false}),
            json!({"notInAnyPlaylist": true}),
            json!({"played": "unplayed", "starred": true}),
            json!({"minDuration": 600.0, "maxDuration": 2400.0}),
            json!({"published": {"_tag": "LastDays", "days": 400}}),
            json!({"published": {"_tag": "Between", "from": NOW - 90_000_000_000_i64, "to": NOW - 30_000_000_000_i64}}),
            json!({"podcasts": {"mode": "include", "subscriptionIds": ids(&[0, 1, 5])}}),
            json!({"podcasts": {"mode": "exclude", "subscriptionIds": ids(&[0, 1, 5])}}),
            json!({"podcasts": {"mode": "include", "subscriptionIds": ids(&[2])}, "played": "unplayed"}),
        ];
        let words = [
            "railways",
            "tramway",
            "quasarberry",
            "nowherefound",
            "sky",
            "ra",
            "e",
            "podcast 7",
            "synthetic",
            "railways tramway",
            "episode 77",
            "wickhy",
            "Railways —",
            "100%",
            "a_b",
            "\"tram\"",
            "questions for the next",
            "tram wa",
            "Podcast 11 tramway",
            "ſky",
        ];
        for text in words {
            filters.push(json!({"text": text}));
        }
        filters.push(json!({"text": "tramway", "played": "unplayed"}));
        filters.push(json!({"text": "tramway", "starred": true}));
        filters.push(json!({"text": "railways", "podcasts": {"mode": "include", "subscriptionIds": ids(&[0, 3])}}));
        for filter in &filters {
            for sort in [
                "publishedDesc",
                "publishedAsc",
                "durationAsc",
                "durationDesc",
            ] {
                for limit in [None, Some(100)] {
                    let plain = sort == "publishedDesc" && limit.is_none();
                    if filter.get("text").is_some() && !plain && size > 200_000 {
                        continue;
                    }
                    let input = ViewQueryInput {
                        filter: serde_json::from_value(filter.clone()).unwrap(),
                        sort: serde_json::from_value(json!(sort)).unwrap(),
                        limit,
                    };
                    let all = db.query_view_ids(&input, NOW, true).unwrap();
                    let count = db.query_view_count(&input, NOW, true).unwrap();
                    let pages: Vec<String> = [0, 64, all.len() / 2, all.len().saturating_sub(10)]
                        .into_iter()
                        .flat_map(|at| db.page_view_ids(&input, NOW, 64, at).unwrap())
                        .collect();
                    let first = FirstPage::read(&mut db, &input, NOW, 0, true).map(|p| {
                        (
                            p.total,
                            p.title_preview,
                            of(&p.rows.iter().map(|r| format!("{r:?}")).collect::<Vec<_>>()),
                        )
                    });
                    let view = json!({"id": "v", "name": "v", "filter": filter, "sort": sort, "limit": limit});
                    let query = EpisodeListQuery::View {
                        view: serde_json::from_value(view).unwrap(),
                        now: NOW,
                        search: None,
                    };
                    if let Some(start) = db.list_start(&query, 200).unwrap() {
                        assert_eq!(start.total, all.len(), "{filter} {sort} {limit:?}");
                        assert!(start.ids == all[..all.len().min(200)], "{filter} {sort}");
                    }
                    println!(
                        "{filter} {sort} {limit:?}: {} count {count} pages {} first {first:?}",
                        of(&all),
                        of(&pages)
                    );
                }
            }
        }
        let mut lists = vec![
            EpisodeListQuery::Playlist {
                playlist_id: "default".into(),
                search: None,
            },
            EpisodeListQuery::Playlist {
                playlist_id: "walks".into(),
                search: Some("railways".into()),
            },
            EpisodeListQuery::History {
                playlist_id: "default".into(),
            },
            EpisodeListQuery::RetainedPodcast {
                subscription_id: podcast_id(0),
            },
        ];
        for text in ["", "tramway"] {
            lists.push(EpisodeListQuery::Podcast {
                subscription_id: podcast_id(0),
                search: text.into(),
            });
        }
        for text in words {
            lists.push(EpisodeListQuery::Search { query: text.into() });
        }
        for list in lists {
            println!("{list:?}: {}", of(&db.list_episode_ids(&list).unwrap()));
        }
        let mut counts: Vec<String> = db
            .count_podcasts()
            .unwrap()
            .into_iter()
            .map(|c| format!("{c:?}"))
            .collect();
        counts.sort();
        println!("podcast counts: {}", of(&counts));
    }
}
