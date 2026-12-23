//! Qualifies the shared Library storage on synthetic data: matched timings for import, browsing,
//! indexing and search, and whether nothing is lost by crashes, upgrades, offline edits and
//! handover. `scripts/core/qualify-library.sh` runs the phases in order and
//! docs/performance/library-qualification.md records the results. Never shipped to clients.
//!
//! Each phase is its own process, so a script can empty the page cache between them. All paths
//! are created here. Never point this at a real profile.
#![forbid(unsafe_code)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[cfg(not(feature = "sync"))]
fn main() {
    eprintln!("build with --features storage,sync,title-preview");
    std::process::exit(2);
}

#[cfg(feature = "sync")]
fn main() {
    phases::run();
}

#[cfg(feature = "sync")]
mod fixture {
    //! The rows of apps/gpui/bench/server-fixture.mjs, plus one word that occurs only in one
    //! old Episode's notes.
    use podlist_core::domain::types::{
        Entry, Episode, EpisodeState, PlaybackSettings, Played, PlayedFilter, PlayedSource, State,
        Subscription, View, ViewFilter, ViewSort,
    };
    use podlist_core::storage::DownloadRecord;

    pub const PER_FEED: usize = 350;
    /// As the server pages the catalogue.
    pub const PAGE: usize = 500;
    pub const NOTES_ONLY: &str = "quasarberry";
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

    /// Production IDs are random, so spread these over the primary key too.
    fn id(kind: u64, n: usize) -> String {
        let hex = format!(
            "{:016x}",
            (n as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ kind
        );
        format!("{}-{}-4{}-8000-{n:012}", &hex[..8], &hex[8..12], &hex[13..])
    }

    pub fn podcast_id(n: usize) -> String {
        id(1, n)
    }

    pub fn episode_id(n: usize) -> String {
        id(2, n)
    }

    pub fn podcast(n: usize) -> Subscription {
        Subscription {
            id: podcast_id(n),
            feed_url: format!("http://127.0.0.1:9/feed/{n}.xml"),
            website_url: None,
            title: format!("Synthetic Podcast {}", n + 1),
            author: None,
            description: None,
            artwork: None,
            subscribed_at: NEWEST,
            unsubscribed_at: None,
            played_threshold: None,
            playback_settings: Default::default(),
        }
    }

    /// Newest first, spread over ten years.
    pub fn episode(n: usize, size: usize) -> Episode {
        let subject = SUBJECTS[n % SUBJECTS.len()];
        let mut description = format!(
            "Field notes on {}, episode {}. ",
            subject.to_lowercase(),
            n + 1
        );
        for _ in 0..4 {
            description.push_str(NOTES);
        }
        if n == size - size / 10 {
            description.push_str(NOTES_ONLY);
        }
        Episode {
            id: episode_id(n),
            subscription_id: podcast_id(n / PER_FEED),
            guid: format!("bench-{n}"),
            title: format!("{subject} — Episode {}", n + 1),
            description,
            published: NEWEST - (n as i64 * 315_360_000 / size as i64) * 1000,
            duration: Some((180 + (n % 4800 * 193) % 4800) as f64),
            audio_url: format!("http://127.0.0.1:18999/{n}.mp3"),
            website_url: None,
            artwork: None,
            chapters: Vec::new(),
            audio_updated_at: None,
        }
    }

    /// One server page: its Episodes, and the Podcasts that start in it.
    pub fn page(start: usize, size: usize) -> (Vec<Subscription>, Vec<Episode>) {
        let end = size.min(start + PAGE);
        let podcasts = (start.div_ceil(PER_FEED)..end.div_ceil(PER_FEED)).map(podcast);
        (
            podcasts.collect(),
            (start..end).map(|n| episode(n, size)).collect(),
        )
    }

    /// Up to 3,000 Episodes with state, a Playlist and a View, all inside the first pages.
    pub fn state(size: usize) -> State {
        let mut state = State::initial(PlaybackSettings::default());
        for n in (0..(size / 4).min(6_000)).step_by(2) {
            let episode_id = episode_id(n);
            let played = (n % 4 == 0).then(|| Played {
                at: NEWEST + n as i64,
                source: PlayedSource::User {},
            });
            let starred = n % 4 != 0;
            state.episode_states.insert(
                episode_id.clone(),
                EpisodeState {
                    episode_id,
                    played,
                    starred,
                },
            );
        }
        let queue = &mut state.playlists[0];
        for n in (1..200).step_by(2) {
            queue.entries.push(
                serde_json::from_value::<Entry>(serde_json::json!({
                    "episodeId": episode_id(n), "position": n as f64, "positionAt": NEWEST + n as i64
                }))
                .unwrap(),
            );
        }
        queue.cursor = Some(episode_id(5));
        state.views.push(View {
            id: "unplayed".into(),
            name: "Unplayed".into(),
            filter: ViewFilter {
                played: Some(PlayedFilter::Unplayed),
                ..Default::default()
            },
            sort: ViewSort::PublishedDesc,
            limit: None,
        });
        state
    }

    pub fn downloads() -> impl Iterator<Item = DownloadRecord> {
        (0..50).map(|n| DownloadRecord {
            episode_id: episode_id(n * 3),
            manual: n % 2 == 0,
            bytes: 1_000_000 + n as i64,
            saved_at: NEWEST + n as i64,
        })
    }
}

#[cfg(feature = "sync")]
mod title_index {
    //! The candidates for pod-ya2s.7. `none` is the default build, `staged` is the
    //! `title-preview` prototype. `narrow` keeps each folded title in the row that already
    //! says its Episode waits for indexing, so it needs no second index and leaves nothing
    //! behind once indexing ends.
    use podlist_core::domain::mentions::fold;
    use podlist_core::storage::PAGE_SIZE;
    use rusqlite::{Connection, Result};

    #[derive(Clone, Copy, PartialEq)]
    pub enum Variant {
        None,
        Staged,
        Narrow,
    }

    impl Variant {
        pub fn parse(name: &str) -> Self {
            match name {
                "none" => Self::None,
                "staged" => Self::Staged,
                "narrow" => Self::Narrow,
                _ => panic!("expected none, staged or narrow"),
            }
        }

        /// Before the first Episode.
        pub fn install(self, conn: &Connection) -> Result<()> {
            match self {
                Self::None => Ok(()),
                #[cfg(feature = "title-preview")]
                Self::Staged => podlist_core::storage::schema::enable_title_preview(conn),
                #[cfg(not(feature = "title-preview"))]
                Self::Staged => panic!("build with --features title-preview"),
                Self::Narrow => conn.execute_batch(NARROW),
            }
        }
    }

    const NARROW: &str = "BEGIN IMMEDIATE;
        ALTER TABLE episode_search_pending ADD COLUMN title_folded TEXT;
        DROP TRIGGER episode_search_insert;
        CREATE TRIGGER episode_search_insert AFTER INSERT ON episode BEGIN
            INSERT INTO episode_search_pending(episode_rowid,title_folded)
                SELECT new.rowid,new.title_folded
                WHERE EXISTS (SELECT 1 FROM sync_meta WHERE key='deferSearch');
            INSERT INTO episode_search(rowid,title_folded,description_folded)
                SELECT new.rowid,new.title_folded,new.description_folded
                WHERE NOT EXISTS (SELECT 1 FROM episode_search_pending WHERE episode_rowid=new.rowid);
        END;
        CREATE TRIGGER episode_pending_title AFTER UPDATE OF title_folded ON episode
        WHEN old.title_folded IS NOT new.title_folded BEGIN
            UPDATE episode_search_pending SET title_folded=new.title_folded WHERE episode_rowid=new.rowid;
        END;
        COMMIT;";

    /// One-word queries only, which is all the probes here use.
    pub fn narrow_ids(conn: &Connection, word: &str) -> Result<Vec<String>> {
        let mut found = conn.prepare(
            "SELECT id FROM episode WHERE rowid IN
                (SELECT episode_rowid FROM episode_search_pending WHERE title_folded LIKE ?1)
             ORDER BY published DESC, id LIMIT ?2",
        )?;
        let pattern = format!("%{}%", fold(word));
        found
            .query_map(rusqlite::params![pattern, PAGE_SIZE as i64], |r| r.get(0))?
            .collect()
    }

    /// What a populated Library would have to do to gain the prototype's index. The product
    /// never does this. Returns the milliseconds that each batch held the write lock.
    pub fn backfill(conn: &Connection) -> Result<Vec<f64>> {
        conn.execute_batch(
            "CREATE VIRTUAL TABLE episode_title_search USING fts5(
                title_folded, content='episode', content_rowid='rowid',
                tokenize='trigram', detail=none, columnsize=0)",
        )?;
        let last: i64 = conn.query_row("SELECT max(rowid) FROM episode", [], |r| r.get(0))?;
        let mut insert = conn.prepare(
            "INSERT INTO episode_title_search(rowid,title_folded)
             SELECT rowid,title_folded FROM episode WHERE rowid > ?1 AND rowid <= ?1 + 2000",
        )?;
        let mut held = Vec::new();
        for start in (0..last).step_by(2_000) {
            let clock = std::time::Instant::now();
            insert.execute([start])?;
            held.push(clock.elapsed().as_secs_f64() * 1e3);
        }
        Ok(held)
    }
}

#[cfg(feature = "sync")]
mod shapes {
    //! Libraries as older builds and the Kotlin client leave them, made from a finished one.
    use podlist_core::storage::schema::{PORTABLE_MIGRATIONS, SHARED_MIGRATIONS};
    use rusqlite::{Connection, Result};
    use serde_json::json;

    const WITHOUT_LATER_MIGRATIONS: &str = "
        DROP TRIGGER episode_total_insert; DROP TRIGGER episode_total_delete; DROP TRIGGER episode_total_move;
        DROP TABLE episode_totals;
        DROP TRIGGER episode_search_insert; DROP TRIGGER episode_search_delete; DROP TRIGGER episode_search_update;
        DROP TRIGGER episode_search_waiting_update; DROP TRIGGER episode_search_waiting_delete; DROP TABLE episode_search_build;
        DROP TABLE episode_search_pending;";

    /// As the Rust client left its Library before portable migration 5: positional search
    /// and six sort indexes, with nothing deferred.
    pub fn older_rust(conn: &Connection) -> Result<()> {
        conn.execute_batch(&format!(
            "BEGIN; {WITHOUT_LATER_MIGRATIONS} DROP TABLE episode_search;
             DELETE FROM _podlist_migrations WHERE scope='portable' AND id>=5;"
        ))?;
        let kept = ["subscription", "episode_starred", "entry_"];
        for sql in PORTABLE_MIGRATIONS[2].statements {
            let about_episodes = sql.contains("episode_subscription_published")
                || !kept.iter().any(|name| sql.contains(name))
                || sql.contains("ON episode (");
            if about_episodes {
                conn.execute_batch(sql)?;
            }
        }
        conn.execute_batch("COMMIT")
    }

    /// The tables, indexes, triggers and keys of `LocalDatabase.kt`, paired and fully indexed.
    pub fn android(conn: &Connection) -> Result<()> {
        conn.execute_batch(&format!(
            "BEGIN; {WITHOUT_LATER_MIGRATIONS}
             DROP TABLE _podlist_migrations; DROP TABLE feed_poll;
             DROP INDEX episode_published; DROP INDEX episode_subscription_published;
             DROP INDEX episode_starred; DROP INDEX entry_in_progress; DROP INDEX entry_playlist_ordinal;
             ALTER TABLE download_rule DROP COLUMN ordinal;
             CREATE INDEX episode_published ON episode (published DESC);
             CREATE INDEX episode_subscription_published ON episode (subscription_id, published DESC);
             CREATE INDEX episode_sub_pub_cov ON episode (subscription_id, published DESC, id, duration);
             CREATE INDEX episode_pub_cov ON episode (published DESC, id, subscription_id, duration);
             CREATE INDEX episode_duration_cov ON episode (duration, id);
             CREATE INDEX episode_state_cov ON episode_state (episode_id, played_at, starred);
             CREATE INDEX episode_state_starred ON episode_state (episode_id) WHERE starred = 1;
             CREATE INDEX episode_state_played ON episode_state (episode_id) WHERE played_at IS NOT NULL;
             CREATE INDEX entry_index_in_progress ON entry_index (episode_id) WHERE position > 0;
             CREATE TABLE feed_state (subscription_id TEXT PRIMARY KEY REFERENCES subscription(id), etag TEXT,
                last_modified TEXT, checked_at INTEGER, failures INTEGER NOT NULL DEFAULT 0, last_error TEXT);
             CREATE TABLE local_operation (seq INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT NOT NULL UNIQUE, operation TEXT NOT NULL);
             CREATE TABLE android_migration (scope TEXT NOT NULL, id INTEGER NOT NULL, name TEXT NOT NULL, PRIMARY KEY (scope, id));
             INSERT INTO sync_meta SELECT 'catalogueCursor', value FROM sync_meta WHERE key='libraryCursor';
             INSERT INTO sync_meta SELECT 'sequence', value FROM sync_meta WHERE key='nextSequence';
             INSERT INTO sync_meta VALUES ('catalogueReaderV6','true'), ('catalogueInitialSyncComplete','true');
             DELETE FROM sync_meta WHERE key IN ('libraryCursor','nextSequence','librarySyncCompleted');"
        ))?;
        for m in SHARED_MIGRATIONS {
            conn.execute(
                "INSERT INTO android_migration VALUES ('shared', ?, ?)",
                rusqlite::params![m.id, m.name],
            )?;
        }
        conn.execute_batch(&format!("{} COMMIT", search_triggers("ai", "ad", "au")))
    }

    fn search_triggers(insert: &str, delete: &str, update: &str) -> String {
        format!(
            "CREATE TRIGGER episode_search_{insert} AFTER INSERT ON episode BEGIN
                INSERT INTO episode_search(rowid,title_folded,description_folded)
                VALUES (new.rowid,new.title_folded,new.description_folded); END;
             CREATE TRIGGER episode_search_{delete} AFTER DELETE ON episode BEGIN
                INSERT INTO episode_search(episode_search,rowid,title_folded,description_folded)
                VALUES ('delete',old.rowid,old.title_folded,old.description_folded); END;
             CREATE TRIGGER episode_search_{update} AFTER UPDATE OF title_folded, description_folded ON episode
             WHEN old.title_folded IS NOT new.title_folded OR old.description_folded IS NOT new.description_folded BEGIN
                INSERT INTO episode_search(episode_search,rowid,title_folded,description_folded)
                VALUES ('delete',old.rowid,old.title_folded,old.description_folded);
                INSERT INTO episode_search(rowid,title_folded,description_folded)
                VALUES (new.rowid,new.title_folded,new.description_folded); END;"
        )
    }

    fn owner(name: &str, generation: i64) -> String {
        let record = json!({"owner": name, "generation": generation});
        format!("INSERT OR REPLACE INTO sync_meta VALUES ('portableHandoff', '{record}');")
    }

    /// What `prepareForPortableLibrary` writes. `PortableHandoffTest.kt` covers the Kotlin code
    /// itself, including everything it refuses.
    pub fn lend(conn: &Connection, generation: i64) -> Result<()> {
        let first = if generation == 1 {
            format!(
                "DROP TRIGGER episode_search_ai; DROP TRIGGER episode_search_ad; DROP TRIGGER episode_search_au; {}
                 CREATE TABLE _podlist_migrations (scope TEXT NOT NULL, id INTEGER NOT NULL, name TEXT NOT NULL, PRIMARY KEY (scope, id));
                 INSERT INTO _podlist_migrations SELECT scope, id, name FROM android_migration WHERE scope='shared';",
                search_triggers("insert", "delete", "update")
            )
        } else {
            String::new()
        };
        conn.execute_batch(&format!(
            "BEGIN IMMEDIATE; {first}
             INSERT OR REPLACE INTO sync_meta SELECT 'nextSequence', value FROM sync_meta WHERE key='sequence';
             INSERT OR REPLACE INTO sync_meta SELECT 'libraryCursor', value FROM sync_meta WHERE key='catalogueCursor';
             INSERT OR REPLACE INTO sync_meta VALUES ('librarySyncCompleted','true'), ('nativeProfile','paired');
             CREATE TABLE IF NOT EXISTS feed_poll (subscription_id TEXT PRIMARY KEY REFERENCES subscription (id) ON DELETE CASCADE,
                checked_at INTEGER, failures INTEGER NOT NULL DEFAULT 0, etag TEXT, last_modified TEXT);
             {} COMMIT;",
            owner("Rust", generation)
        ))
    }

    /// What `returnFromPortableLibrary` writes once its checks pass.
    pub fn take_back(conn: &Connection, generation: i64) -> Result<()> {
        conn.execute_batch(&format!(
            "BEGIN IMMEDIATE;
             INSERT OR REPLACE INTO sync_meta SELECT 'sequence', value FROM sync_meta WHERE key='nextSequence';
             INSERT OR REPLACE INTO sync_meta SELECT 'catalogueCursor', value FROM sync_meta WHERE key='libraryCursor';
             DELETE FROM sync_meta WHERE key='nativeProfile'; {} COMMIT;",
            owner("Kotlin", generation)
        ))
    }

    /// Only the records that say Swift converted this Library. The conversion of its rows is
    /// Swift's, and RustUpgradeTests.swift covers it.
    pub fn converted_apple(conn: &Connection) -> Result<()> {
        conn.execute_batch(
            "BEGIN;
             CREATE TABLE apple_migration (scope TEXT NOT NULL, id INTEGER NOT NULL, name TEXT NOT NULL, PRIMARY KEY (scope, id));
             INSERT INTO apple_migration VALUES ('shared', 1, 'library_and_state');
             INSERT INTO _podlist_migrations VALUES ('conversion', 1, 'apple_library');
             CREATE TABLE local_operation (seq INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT NOT NULL UNIQUE, operation TEXT NOT NULL);
             INSERT INTO sync_meta VALUES ('nativeProfile','paired');
             COMMIT",
        )
    }
}

#[cfg(feature = "sync")]
mod contents {
    //! Everything that a crash, an upgrade or a handover must keep, as comparable digests.
    use super::fixture;
    use podlist_core::domain::types::{EpisodeState, State};
    use podlist_core::storage::{EpisodeListQuery, LocalDatabase};
    use rusqlite::Connection;
    use serde_json::{Map, Value, json};
    use sha2::{Digest, Sha256};
    use std::path::Path;

    fn hex(hash: Sha256) -> String {
        hash.finalize()[..8]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    fn of(items: impl IntoIterator<Item = String>) -> Value {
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
        let rows = stmt.query_map([], |r| {
            Ok((0..columns)
                .map(|i| format!("{:?}|", r.get_ref(i).unwrap()))
                .collect::<String>())
        });
        of(rows.unwrap().map(Result::unwrap))
    }

    /// Storage keeps no row for an Episode without facts, and a server may.
    pub fn facts(state: &State) -> Value {
        let mut state = state.clone();
        let plain = |s: &EpisodeState| s.played.is_none() && !s.starred;
        state.episode_states.retain(|_, s| !plain(s));
        serde_json::to_value(state).unwrap()
    }

    /// `deep` also compares the search index with the text it covers, word by word.
    pub fn read(path: &Path, deep: bool) -> Map<String, Value> {
        let db = LocalDatabase::open_read_only(path).unwrap();
        let conn = db.connection();
        let mut all = Map::new();
        let mut put = |key: &str, value: Value| all.insert(key.into(), value);
        put(
            "catalogue",
            rows(
                conn,
                "SELECT id,subscription_id,guid,title,title_folded,description,description_folded,
                    published,duration,audio_url,chapters FROM episode ORDER BY rowid",
            ),
        );
        put(
            "podcasts",
            rows(
                conn,
                "SELECT id,feed_url,title,title_folded FROM subscription ORDER BY id",
            ),
        );
        let ids = |query| of(db.list_episode_ids(&query).unwrap());
        let search = |text: &str| EpisodeListQuery::Search { query: text.into() };
        put("newest", ids(search("")));
        for text in ["railways", fixture::NOTES_ONLY, "podcast 7", "nowherefound"] {
            put(&format!("search {text}"), ids(search(text)));
        }
        let state = db.load_state().unwrap();
        for view in &state.views {
            put(
                &format!("view {}", view.id),
                ids(EpisodeListQuery::View {
                    view: view.clone(),
                    now: 0,
                    search: None,
                }),
            );
        }
        put(
            "queue",
            ids(EpisodeListQuery::Playlist {
                playlist_id: "default".into(),
                search: None,
            }),
        );
        put(
            "podcast",
            ids(EpisodeListQuery::Podcast {
                subscription_id: fixture::podcast_id(3),
                search: String::new(),
            }),
        );
        let mut counts: Vec<_> = db.count_podcasts().unwrap().into_iter().collect();
        counts.sort_by(|a, b| a.0.cmp(&b.0));
        put(
            "podcast counts",
            of(counts.iter().map(|c| format!("{c:?}"))),
        );
        put("state", of([facts(&state).to_string()]));
        put("queue cursor", json!(state.playlists[0].cursor));
        put(
            "downloads",
            rows(conn, "SELECT * FROM download ORDER BY episode_id"),
        );
        for key in [
            "libraryCursor",
            "userCursor",
            "nextSequence",
            "librarySyncCompleted",
        ] {
            put(key, json!(db.get_meta(key).unwrap()));
        }
        put(
            "outbox",
            rows(conn, "SELECT id, operation FROM outbox ORDER BY seq"),
        );
        put(
            "waiting",
            json!(
                conn.query_row("SELECT count(*) FROM episode_search_pending", [], |r| r
                    .get::<_, i64>(0))
                    .unwrap()
            ),
        );
        if deep {
            let writer = Connection::open(path).unwrap();
            let sound: String = writer
                .query_row("PRAGMA integrity_check", [], |r| r.get(0))
                .unwrap();
            put("integrity", json!(sound));
            // Fails if the index lacks a word of any Episode, or has one too many. Waiting
            // Episodes aren't in it, so this needs a finished index.
            let indexed = writer.execute_batch(
                "INSERT INTO episode_search(episode_search,rank) VALUES ('integrity-check',1)",
            );
            put(
                "search index",
                json!(indexed.map_or_else(|e| e.to_string(), |()| "ok".into())),
            );
        }
        all
    }

    /// Fails with every difference outside `except`.
    pub fn same(
        what: &str,
        before: &Map<String, Value>,
        after: &Map<String, Value>,
        except: &[&str],
    ) {
        let differ: Vec<_> = before
            .iter()
            .filter(|(key, value)| {
                !except.contains(&key.as_str()) && after.get(*key) != Some(value)
            })
            .map(|(key, value)| format!("{key}: {value} became {:?}", after.get(key)))
            .collect();
        assert!(
            differ.is_empty(),
            "{what} changed the Library:\n{}",
            differ.join("\n")
        );
    }
}

#[cfg(feature = "sync")]
mod server {
    //! A protocol 12 server in this process, with a queue of requests that will go wrong.
    use super::fixture;
    use podlist_core::domain::reducer::apply_operations;
    use podlist_core::domain::types::{Operation, State};
    use podlist_core::sync::{SyncError, SyncTransport};
    use serde_json::{Value, json};
    use std::collections::{HashSet, VecDeque};
    use std::sync::{Arc, Mutex};

    pub struct Remote {
        pub state: State,
        pub operations: Vec<Operation>,
        pub seen: HashSet<String>,
        pub size: usize,
        /// Episodes that exist now. More than `size` once the server found new ones.
        pub episodes: usize,
        /// The next request to each route is handled if true, and its answer is lost either way.
        pub faults: VecDeque<(&'static str, bool)>,
        pub offline: bool,
    }

    #[derive(Clone)]
    pub struct Server(pub Arc<Mutex<Remote>>);

    impl SyncTransport for Server {
        fn request(&self, _: &str, path: &str, body: Option<&str>) -> Result<String, SyncError> {
            let mut remote = self.0.lock().unwrap();
            let lost = || SyncError::Network("lost".into());
            if remote.offline {
                return Err(lost());
            }
            let (route, query) = path.split_once('?').unwrap_or((path, ""));
            let fault = remote.faults.front().filter(|f| f.0 == route).copied();
            if fault.is_some() {
                remote.faults.pop_front();
            }
            if fault.is_some_and(|f| !f.1) {
                return Err(lost());
            }
            let since = || {
                query
                    .strip_prefix("since=")
                    .unwrap()
                    .parse::<usize>()
                    .unwrap()
            };
            let body: Value = body.map_or(Value::Null, |b| serde_json::from_str(b).unwrap());
            let answer = match route {
                "/api/health" => json!({ "status": "ok", "protocolVersion": 12 }),
                "/api/devices" => body,
                "/api/sync/push" => {
                    let mut sent: Vec<Operation> =
                        serde_json::from_value(body["operations"].clone()).unwrap();
                    sent.retain(|op| remote.seen.insert(op.id.clone()));
                    remote.state = apply_operations(&remote.state, &sent, None).state;
                    let accepted = sent.len();
                    remote.operations.extend(sent);
                    json!({ "cursor": remote.operations.len() + 1, "accepted": accepted })
                }
                "/api/sync/pull" => {
                    let cursor = remote.operations.len() + 1;
                    match since() {
                        0 => {
                            json!({ "cursor": cursor, "snapshot": remote.state, "operations": [] })
                        }
                        n => {
                            json!({ "cursor": cursor, "snapshot": null, "operations": remote.operations[n - 1..] })
                        }
                    }
                }
                "/api/library/changes" => {
                    let start = since().min(remote.episodes);
                    let end = remote.episodes.min(start + fixture::PAGE);
                    let podcasts = (start.div_ceil(fixture::PER_FEED)
                        ..end.div_ceil(fixture::PER_FEED))
                        .map(fixture::podcast);
                    json!({ "cursor": end, "more": end < remote.episodes, "subscriptions": podcasts.collect::<Vec<_>>(),
                        "episodes": (start..end).map(|n| fixture::episode(n, remote.size)).collect::<Vec<_>>() })
                }
                _ => return Err(SyncError::HttpStatus(404)),
            };
            match fault {
                Some(_) => Err(lost()),
                None => Ok(answer.to_string()),
            }
        }
    }
}

#[cfg(feature = "sync")]
mod phases {
    use super::server::{Remote, Server};
    use super::title_index::{self, Variant};
    use super::{contents, fixture, shapes};
    use podlist_core::domain::types::{Change, Episode, Operation};
    use podlist_core::domain::view_query::ViewQueryInput;
    use podlist_core::storage::{
        BLOCK_SIZE, EpisodeListQuery, EpisodeOrder, FirstPage, LocalDatabase,
    };
    use podlist_core::sync::{SyncClient, SyncError, SyncTransport};
    use rusqlite::Connection;
    use serde_json::{Value, json};
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};
    use std::{env, fs, thread};

    /// What the desktop session gives its import and index connections.
    const BACKGROUND: &str = "PRAGMA temp_store=MEMORY; PRAGMA cache_size=-49152;
        PRAGMA wal_autocheckpoint=16384; PRAGMA busy_timeout=5000;";
    /// As the desktop session indexes.
    const INDEX_BATCH: u32 = 256;
    const DEVICE: &str = "bench-device";

    pub fn run() {
        let args: Vec<String> = env::args().skip(1).collect();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let report = match args.as_slice() {
            ["import", db, size, variant] => import(Path::new(db), size.parse().unwrap(), variant),
            ["index", db] => index(Path::new(db), false, true),
            ["index", db, "alone"] => index(Path::new(db), false, false),
            // One Episode after another, as before pod-gwoe.1.
            ["index", db, "fts5"] => index(Path::new(db), true, true),
            ["index", db, "fts5", "alone"] => index(Path::new(db), true, false),
            ["search", db, text] => search(Path::new(db), text),
            ["scroll", db] => scroll(Path::new(db)),
            ["upkeep", db, size] => upkeep(Path::new(db), size.parse().unwrap()),
            ["backfill", db] => backfill(Path::new(db)),
            ["shape", db, "older-rust"] => shape(Path::new(db), shapes::older_rust),
            ["shape", db, "android"] => shape(Path::new(db), shapes::android),
            ["shape", db, "lent"] => shape(Path::new(db), |c| shapes::lend(c, 1)),
            ["open", db] => open(Path::new(db)),
            ["digest", db] => contents::read(Path::new(db), false).into(),
            ["digest", db, "deep"] => contents::read(Path::new(db), true).into(),
            ["edits", db, client] => edits_then_crash(Path::new(db), client.parse().unwrap()),
            ["check", dir, size] => check(Path::new(dir), size.parse().unwrap()),
            _ => panic!("see the match in phases::run for the arguments"),
        };
        println!("{report}");
    }

    fn ms(clock: Instant) -> f64 {
        (clock.elapsed().as_secs_f64() * 1e5).round() / 100.
    }

    fn spread(mut samples: Vec<f64>) -> Value {
        if samples.is_empty() {
            return Value::Null;
        }
        samples.sort_by(f64::total_cmp);
        let at = |q: f64| samples[((samples.len() - 1) as f64 * q).round() as usize];
        json!({ "n": samples.len(), "p50": at(0.5), "p95": at(0.95), "max": at(1.) })
    }

    /// This process, from the kernel. Linux only: elsewhere the fields are absent.
    fn cost() -> Value {
        let field = |path: &str, name: &str| {
            let text = fs::read_to_string(path).ok()?;
            let line = text.lines().find(|l| l.starts_with(name))?;
            line.split_whitespace().nth(1)?.parse::<u64>().ok()
        };
        let cpu = fs::read_to_string("/proc/self/stat").ok().and_then(|text| {
            let mut fields = text.rsplit_once(')')?.1.split_whitespace().skip(11);
            let user: u64 = fields.next()?.parse().ok()?;
            Some(user + fields.next()?.parse::<u64>().ok()?)
        });
        json!({
            "cpuSeconds": cpu.map(|ticks| ticks as f64 / 100.),
            "writtenMB": field("/proc/self/io", "wchar:").map(|b| b >> 20),
            "peakMB": field("/proc/self/status", "VmHWM:").map(|kb| kb >> 10),
        })
    }

    fn sizes(path: &Path) -> Value {
        let of = |suffix: &str| {
            fs::metadata(format!("{}{suffix}", path.display())).map_or(0, |m| m.len() >> 10)
        };
        json!({ "databaseKB": of(""), "logKB": of("-wal") })
    }

    fn everything() -> ViewQueryInput {
        EpisodeListQuery::Search {
            query: String::new(),
        }
        .view_input()
        .unwrap()
        .0
    }

    /// Ends early with the phase, so that this isn't what a kill interrupts.
    fn pause(stop: &AtomicBool, long: Duration) {
        let clock = Instant::now();
        while !stop.load(Ordering::Acquire) && clock.elapsed() < long {
            thread::sleep(Duration::from_millis(2));
        }
    }

    /// Reads a block near the top of the Library ten times a second, as someone browsing would.
    fn browse_until(path: &Path, stop: &AtomicBool) -> Vec<f64> {
        let mut db = LocalDatabase::open_read_only(path).unwrap();
        let mut waits = Vec::new();
        while !stop.load(Ordering::Acquire) {
            let clock = Instant::now();
            let offset = waits.len() % 30 * BLOCK_SIZE;
            FirstPage::read(&mut db, &everything(), 0, offset, false).unwrap();
            waits.push(ms(clock));
            pause(stop, Duration::from_millis(100));
        }
        waits
    }

    struct NoServer;
    impl SyncTransport for NoServer {
        fn request(&self, _: &str, _: &str, _: Option<&str>) -> Result<String, SyncError> {
            Err(SyncError::Network("offline".into()))
        }
    }

    fn edit(
        db: &mut LocalDatabase,
        device: &str,
        change: Value,
        at: i64,
    ) -> Result<Operation, SyncError> {
        let change: Change = serde_json::from_value(change).unwrap();
        SyncClient::<NoServer>::record_edit(db, device, change, at, false).map(Option::unwrap)
    }

    /// Stars an Episode that already has one, so the State stays comparable.
    fn edit_until(path: &Path, stop: &AtomicBool) -> Vec<f64> {
        let mut db = LocalDatabase::open(path).unwrap();
        db.connection()
            .execute_batch("PRAGMA wal_autocheckpoint=16384")
            .unwrap();
        let star = json!({"_tag": "SetStar", "episodeId": fixture::episode_id(2), "starred": true});
        let mut waits = Vec::new();
        while !stop.load(Ordering::Acquire) {
            let clock = Instant::now();
            edit(&mut db, DEVICE, star.clone(), 1).unwrap();
            waits.push(ms(clock));
            pause(stop, Duration::from_millis(250));
        }
        waits
    }

    /// The transaction of `commit_catalogue_page` with `defer`, which only the crate can call.
    fn commit_page(db: &mut LocalDatabase, start: usize, size: usize) -> f64 {
        let (podcasts, episodes) = fixture::page(start, size);
        let cursor = start + episodes.len();
        let clock = Instant::now();
        db.connection().execute_batch("BEGIN IMMEDIATE").unwrap();
        db.upsert_subscriptions(&podcasts).unwrap();
        db.set_meta("deferSearch", "1").unwrap();
        db.upsert_episodes(&episodes).unwrap();
        db.delete_meta("deferSearch").unwrap();
        db.set_meta("libraryCursor", &cursor.to_string()).unwrap();
        if cursor == size {
            db.set_meta("librarySyncCompleted", "true").unwrap();
        }
        db.connection().execute_batch("COMMIT").unwrap();
        ms(clock)
    }

    /// Resumes after whatever the last run committed.
    fn import(path: &Path, size: usize, variant: &str) -> Value {
        let launch = Instant::now();
        let mut db = LocalDatabase::open(path).unwrap();
        db.connection().execute_batch(BACKGROUND).unwrap();
        let start: usize = match db.get_meta("libraryCursor").unwrap() {
            Some(cursor) => cursor.parse().unwrap(),
            None => {
                Variant::parse(variant).install(db.connection()).unwrap();
                db.save_state(&fixture::state(size)).unwrap();
                for record in fixture::downloads() {
                    db.record_download(&record).unwrap();
                }
                db.set_meta("libraryCursor", "0").unwrap();
                0
            }
        };
        let opened = ms(launch);
        let stop = AtomicBool::new(false);
        let mut pages = Vec::new();
        let mut first_rows = None;
        let clock = Instant::now();
        let browse = thread::scope(|scope| {
            let browser = scope.spawn(|| browse_until(path, &stop));
            for start in (start..size).step_by(fixture::PAGE) {
                pages.push(commit_page(&mut db, start, size));
                if first_rows.is_none() {
                    let mut reader = LocalDatabase::open_read_only(path).unwrap();
                    FirstPage::read(&mut reader, &everything(), 0, 0, false).unwrap();
                    first_rows = Some(ms(launch));
                }
            }
            stop.store(true, Ordering::Release);
            browser.join().unwrap()
        });
        let wall = ms(clock);
        // Every page costs the same if the import doesn't slow down as the Library grows.
        let tenth = (pages.len() / 10).max(1);
        let mean = |part: &[f64]| part.iter().sum::<f64>() / part.len().max(1) as f64;
        json!({ "phase": "import", "variant": variant, "episodes": size, "from": start, "openMs": opened,
            "firstRowsMs": first_rows, "wallMs": wall, "commitMs": pages.iter().sum::<f64>().round(),
            "firstTenthMeanMs": mean(&pages[..tenth.min(pages.len())]), "lastTenthMeanMs": mean(&pages[pages.len().saturating_sub(tenth)..]),
            "page": spread(pages), "browse": spread(browse), "cost": cost(), "size": sizes(path) })
    }

    /// Someone else browses and edits meanwhile if `busy`.
    fn index(path: &Path, by_fts5: bool, busy: bool) -> Value {
        let mut db = LocalDatabase::open(path).unwrap();
        db.connection().execute_batch(BACKGROUND).unwrap();
        let stop = AtomicBool::new(!busy);
        let clock = Instant::now();
        let (rows, wall, browse, edits) = thread::scope(|scope| {
            let browser = scope.spawn(|| browse_until(path, &stop));
            let editor = scope.spawn(|| edit_until(path, &stop));
            let mut rows = 0;
            if by_fts5 {
                loop {
                    match db.index_pending_episodes(INDEX_BATCH).unwrap() {
                        0 => break,
                        n => rows += n,
                    }
                    thread::yield_now();
                }
            } else {
                db.index_search(&mut |n| {
                    rows += n;
                    true
                })
                .unwrap();
            }
            let wall = ms(clock);
            stop.store(true, Ordering::Release);
            (rows, wall, browser.join().unwrap(), editor.join().unwrap())
        });
        // The first read starts with an empty cache when the phase does, so it is also reported alone.
        json!({ "phase": "index", "rows": rows, "wallMs": wall, "firstBrowseMs": browse.first(), "laterBrowse": spread(browse.get(1..).unwrap_or_default().to_vec()),
            "browse": spread(browse), "edit": spread(edits), "cost": cost(), "size": sizes(path) })
    }

    /// The first result and the complete one, then both again from a warm cache.
    fn search(path: &Path, text: &str) -> Value {
        let clock = Instant::now();
        let mut db = LocalDatabase::open_read_only(path).unwrap();
        let opened = ms(clock);
        let query = EpisodeListQuery::Search { query: text.into() };
        let input = query.view_input().unwrap().0;
        let narrow = db
            .connection()
            .prepare("SELECT title_folded FROM episode_search_pending")
            .is_ok();
        let mut round = || {
            let clock = Instant::now();
            let first = FirstPage::read(&mut db, &input, 0, 0, true);
            let mut source = match &first {
                Some(page) if page.title_preview => "titles",
                Some(_) => "recent",
                None => "none",
            };
            let mut shown = first.map_or(0, |page| page.rows.len());
            if shown == 0 && narrow {
                shown = title_index::narrow_ids(db.connection(), text)
                    .unwrap()
                    .len();
                source = if shown > 0 { "titles" } else { "none" };
            }
            let first = ms(clock);
            let total = db.list_episode_ids(&query).unwrap().len();
            let complete = ms(clock);
            json!({ "firstMs": first, "source": source, "shown": shown, "completeMs": complete, "total": total })
        };
        let (cold, warm) = (round(), round());
        let waiting: i64 = db
            .connection()
            .query_row("SELECT count(*) FROM episode_search_pending", [], |r| {
                r.get(0)
            })
            .unwrap();
        json!({ "phase": "search", "text": text, "waiting": waiting, "openMs": opened, "cold": cold, "warm": warm })
    }

    fn scroll(path: &Path) -> Value {
        let clock = Instant::now();
        let mut db = LocalDatabase::open(path).unwrap();
        let opened = ms(clock);
        FirstPage::read(&mut db, &everything(), 0, 0, false).unwrap();
        let first = ms(clock);
        let clock = Instant::now();
        let order = EpisodeOrder::build(
            &db,
            EpisodeListQuery::Search {
                query: String::new(),
            },
            1,
        )
        .unwrap();
        let ordered = ms(clock);
        let block = |start: usize| {
            let clock = Instant::now();
            assert!(!order.rows(&db, start).unwrap().unwrap().is_empty());
            ms(clock)
        };
        let down = (0..200.min(order.count() / BLOCK_SIZE))
            .map(|i| block(i * BLOCK_SIZE))
            .collect();
        // Far apart, as dragging the scroll bar asks for them.
        let jumps = (0..100)
            .map(|i| block(i * 7_919 % 100 * (order.count() - BLOCK_SIZE) / 100))
            .collect();
        let clock = Instant::now();
        let podcasts = db.count_podcasts().unwrap().len();
        json!({ "phase": "scroll", "openMs": opened, "firstRowsMs": first, "orderMs": ordered, "rows": order.count(),
            "down": spread(down), "jump": spread(jumps), "podcasts": podcasts, "podcastCountsMs": ms(clock), "cost": cost() })
    }

    /// What a finished Library pays for an index it no longer needs: new, renamed and unchanged
    /// Episodes, then three seconds of an open, idle connection.
    fn upkeep(path: &Path, size: usize) -> Value {
        let mut db = LocalDatabase::open(path).unwrap();
        let mut timed = |change: &dyn Fn(usize) -> Vec<Episode>| {
            let clock = Instant::now();
            for feed in 0..100 {
                db.upsert_episodes(&change(feed * 7 % (size / fixture::PER_FEED)))
                    .unwrap();
            }
            ms(clock)
        };
        let existing = |feed: usize| {
            (0..10).map(move |i| fixture::episode(feed * fixture::PER_FEED + i, size))
        };
        let unchanged = timed(&|feed| existing(feed).collect());
        let renamed = timed(&|feed| {
            existing(feed)
                .map(|mut e| {
                    e.title.push_str(" (updated)");
                    e
                })
                .collect()
        });
        let added = timed(&|feed| {
            existing(feed)
                .map(|mut e| {
                    e.id = format!("new-{}", e.id);
                    e.guid = e.id.clone();
                    e
                })
                .collect()
        });
        let busy = cost();
        thread::sleep(Duration::from_secs(3));
        let idle = cost();
        let used = |key: &str| Some(idle[key].as_f64()? - busy[key].as_f64()?);
        let bytes = |table: &str| {
            let sql = format!("SELECT sum(length(block)) FROM {table}_data");
            db.connection()
                .query_row(&sql, [], |r| r.get::<_, i64>(0))
                .ok()
        };
        json!({ "phase": "upkeep", "unchangedMs": unchanged, "renamedMs": renamed, "addedMs": added, "cost": busy,
            "idleCpuSeconds": used("cpuSeconds"), "idleWrittenMB": used("writtenMB"),
            "searchBytes": bytes("episode_search"), "titleBytes": bytes("episode_title_search"), "size": sizes(path) })
    }

    fn backfill(path: &Path) -> Value {
        let db = LocalDatabase::open(path).unwrap();
        db.connection().execute_batch(BACKGROUND).unwrap();
        let clock = Instant::now();
        let held = title_index::backfill(db.connection()).unwrap();
        json!({ "phase": "backfill", "wallMs": ms(clock), "held": spread(held), "cost": cost(), "size": sizes(path) })
    }

    fn shape(path: &Path, change: impl FnOnce(&Connection) -> rusqlite::Result<()>) -> Value {
        let conn = Connection::open(path).unwrap();
        conn.execute_batch("PRAGMA synchronous=OFF; PRAGMA cache_size=-262144")
            .unwrap();
        let clock = Instant::now();
        change(&conn).unwrap();
        json!({ "phase": "shape", "wallMs": ms(clock), "size": sizes(path) })
    }

    /// Every migration that is due, then the first rows.
    fn open(path: &Path) -> Value {
        let clock = Instant::now();
        let mut db = LocalDatabase::open(path).unwrap();
        let opened = ms(clock);
        FirstPage::read(&mut db, &everything(), 0, 0, false).unwrap();
        json!({ "phase": "open", "openMs": opened, "firstRowsMs": ms(clock), "cost": cost(), "size": sizes(path) })
    }

    // ---------- Whether anything is lost ----------

    fn child(args: &[&str]) -> Command {
        let mut command = Command::new(env::current_exe().unwrap());
        command.args(args).stdout(Stdio::null());
        command
    }

    fn finish(args: &[&str]) -> Duration {
        let clock = Instant::now();
        assert!(child(args).status().unwrap().success(), "{args:?} failed");
        clock.elapsed()
    }

    /// SIGKILL after `wait`. True if the process was still running.
    fn kill_after(args: &[&str], wait: Duration) -> bool {
        let mut running = child(args).stderr(Stdio::null()).spawn().unwrap();
        thread::sleep(wait);
        let alive = running.try_wait().unwrap().is_none();
        let _ = running.kill();
        running.wait().unwrap();
        alive
    }

    fn copy(from: &Path, to: &Path) -> PathBuf {
        for suffix in ["-wal", "-shm"] {
            let _ = fs::remove_file(format!("{}{suffix}", to.display()));
        }
        // A reader that closes last leaves the log for someone who may write.
        let log = Connection::open(from).unwrap();
        log.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
            .unwrap();
        drop(log);
        fs::copy(from, to).unwrap();
        to.to_owned()
    }

    fn done(name: &str, clock: Instant, detail: Value) {
        println!(
            "{}",
            json!({ "check": name, "ok": true, "ms": ms(clock).round(), "detail": detail })
        );
    }

    fn check(dir: &Path, size: usize) -> Value {
        assert!(!dir.exists(), "choose a new directory");
        fs::create_dir_all(dir).unwrap();
        let text = |path: &Path| path.to_str().unwrap().to_owned();
        let n = size.to_string();

        // The reference: one import and one index run without interruption or edits.
        let base = dir.join("base.sqlite");
        let importing = finish(&["import", &text(&base), &n, "none"]);
        let clock = Instant::now();
        LocalDatabase::open(&base)
            .unwrap()
            .index_search(&mut |_| true)
            .unwrap();
        let indexing = clock.elapsed();
        let whole = contents::read(&base, true);
        assert_eq!(
            (&whole["integrity"], &whole["search index"]),
            (&json!("ok"), &json!("ok"))
        );

        let clock = Instant::now();
        let killed = dir.join("killed.sqlite");
        let mut kills = 0;
        while kill_after(
            &["import", &text(&killed), &n, "none"],
            importing.mul_f64(0.15 + 0.07 * (kills % 4) as f64),
        ) {
            kills += 1;
            assert!(kills < 200, "the import makes no progress");
        }
        // The last run may have been killed between its last commit and its exit.
        finish(&["import", &text(&killed), &n, "none"]);
        let imported = contents::read(&killed, false);
        contents::same(
            "Killing the import",
            &whole,
            &imported,
            &["waiting", "integrity", "search index"],
        );
        assert_eq!(imported["waiting"], json!(size));
        done(
            "import killed and resumed",
            clock,
            json!({ "kills": kills }),
        );

        let clock = Instant::now();
        let mut kills = 0;
        // This phase also edits, which the kill may leave in the outbox. Nothing else may change.
        while kill_after(
            &["index", &text(&killed)],
            (indexing / 4).max(Duration::from_millis(60)),
        ) {
            kills += 1;
            assert!(kills < 200, "indexing makes no progress");
        }
        finish(&["index", &text(&killed)]);
        contents::same(
            "Killing the indexer",
            &whole,
            &contents::read(&killed, true),
            &["outbox", "nextSequence"],
        );
        done(
            "indexing killed and resumed",
            clock,
            json!({ "kills": kills }),
        );

        for (name, from) in [("older Rust", "older-rust"), ("lent Android", "android")] {
            let clock = Instant::now();
            let old = copy(&base, &dir.join("old.sqlite"));
            finish(&["shape", &text(&old), from]);
            if from == "android" {
                finish(&["shape", &text(&old), "lent"]);
            }
            let work = dir.join("work.sqlite");
            let upgrading = finish(&["open", &text(&copy(&old, &work))]);
            let upgraded = contents::read(&work, true);
            contents::same("Upgrading", &whole, &upgraded, &[]);
            // Time it again on a warm copy, which is what the kills below will meet.
            let warm = finish(&["open", &text(&copy(&old, &work))]);
            let mut killed = 0;
            let mut recorded = Vec::new();
            for i in 1..=8 {
                copy(&old, &work);
                if kill_after(&["open", &text(&work)], warm.mul_f64(f64::from(i) / 9.)) {
                    killed += 1;
                    recorded.push(migrations(&work));
                }
                finish(&["open", &text(&work)]);
                contents::same(
                    "Killing the upgrade",
                    &upgraded,
                    &contents::read(&work, i == 8),
                    &["integrity", "search index"],
                );
            }
            assert!(killed > 0, "every upgrade finished before it was killed");
            done(
                &format!("{name} Library upgraded, killed and resumed"),
                clock,
                json!({ "kills": killed, "migrationsRecorded": recorded, "upgradeMs": upgrading.as_millis() as u64 }),
            );
        }

        let clock = Instant::now();
        full_disk(&base, dir, size);
        done("no space left", clock, Value::Null);
        let clock = Instant::now();
        handover(&base, dir, &whole);
        done("lent to Rust and taken back twice", clock, Value::Null);
        let clock = Instant::now();
        let detail = offline(&base, dir, size);
        done("three clients edit offline and reconnect", clock, detail);
        fs::remove_dir_all(dir).unwrap();
        json!({ "phase": "check", "episodes": size, "ok": true })
    }

    fn migrations(path: &Path) -> i64 {
        // Opening for writing recovers the log, as the next launch does.
        Connection::open(path)
            .and_then(|conn| {
                conn.query_row("SELECT count(*) FROM _podlist_migrations", [], |r| r.get(0))
            })
            .unwrap()
    }

    /// SQLite reports the same error when its page limit is reached as when the disk is full.
    fn full_disk(base: &Path, dir: &Path, size: usize) {
        let limit = |conn: &Connection, spare: i64| {
            let count = |pragma: &str| conn.query_row(pragma, [], |r| r.get::<_, i64>(0)).unwrap();
            // SQLite would use its own free pages first. Don't VACUUM them away: the search
            // index refers to rowids, which that may change.
            conn.execute_batch("CREATE TABLE ballast (x)").unwrap();
            while count("PRAGMA freelist_count") > 0 {
                conn.execute("INSERT INTO ballast VALUES (zeroblob(3900))", [])
                    .unwrap();
            }
            count(&format!(
                "PRAGMA max_page_count={}",
                count("PRAGMA page_count") + spare
            ));
        };
        // Part of a page of new Episodes, so the transaction fails after it has written some.
        let path = copy(base, &dir.join("full.sqlite"));
        let before = contents::read(&path, false);
        let mut db = LocalDatabase::open(&path).unwrap();
        let (_, mut episodes) = fixture::page(0, size);
        for e in &mut episodes {
            e.id = format!("new-{}", e.id);
            e.guid = e.id.clone();
        }
        limit(db.connection(), 40);
        let error = db.upsert_episodes(&episodes).unwrap_err().to_string();
        assert!(error.contains("full"), "{error}");
        drop(db);
        contents::same("A full disk", &before, &contents::read(&path, false), &[]);
        LocalDatabase::open(&path)
            .unwrap()
            .upsert_episodes(&episodes)
            .unwrap();

        // An upgrade that runs out of space, then has enough.
        let path = copy(base, &dir.join("full.sqlite"));
        finish(&["shape", path.to_str().unwrap(), "older-rust"]);
        let mut conn = Connection::open(&path).unwrap();
        // Room for the new tables, not for their contents or the last migration.
        limit(&conn, 1);
        let error = podlist_core::storage::schema::migrate_all(&mut conn)
            .unwrap_err()
            .to_string();
        assert!(error.contains("full"), "{error}");
        drop(conn);
        drop(LocalDatabase::open(&path).unwrap());
        contents::same(
            "An upgrade without space",
            &before,
            &contents::read(&path, true),
            &[],
        );
    }

    fn handover(base: &Path, dir: &Path, whole: &serde_json::Map<String, Value>) {
        let path = copy(base, &dir.join("lent.sqlite"));
        shape(&path, shapes::android);
        let refused = |path: &Path| {
            LocalDatabase::open(path)
                .err()
                .expect("Kotlin owns this Library")
                .to_string()
        };
        assert!(refused(&path).contains("Android"));
        let star = |i: usize| json!({"_tag": "SetStar", "episodeId": fixture::episode_id(i), "starred": true});
        let mut expected = 0;
        for generation in 1..=2 {
            shapes::lend(&Connection::open(&path).unwrap(), generation).unwrap();
            let mut rust = LocalDatabase::open(&path).unwrap();
            for i in 0..3 {
                let op = edit(
                    &mut rust,
                    DEVICE,
                    star(10_001 * generation as usize % 997 + i),
                    5,
                )
                .unwrap();
                assert_eq!(
                    op.sequence, expected,
                    "a sequence was skipped or used twice"
                );
                expected += 1;
            }
            // Kotlin takes it back while Rust still has it open.
            shapes::take_back(&Connection::open(&path).unwrap(), generation).unwrap();
            let late = edit(&mut rust, DEVICE, star(1), 6).unwrap_err().to_string();
            assert!(late.contains("changed hands"), "{late}");
            assert!(rust.index_pending_episodes(1).is_err());
            drop(rust);
            assert!(refused(&path).contains("taken it back"));
        }
        let after = contents::read(&path, true);
        let edited = ["state", "outbox", "nextSequence"];
        contents::same("Handover", whole, &after, &edited);
        assert_eq!(after["nextSequence"], json!(expected.to_string()));
        assert!(
            after["outbox"]
                .as_str()
                .unwrap()
                .starts_with(&format!("{expected}:"))
        );
    }

    fn device(client: usize) -> String {
        format!("device-{client}")
    }

    /// Different facts, the same Playlist, and one name that all three clients change.
    fn changes(client: usize) -> Vec<Value> {
        let id = |i: usize| fixture::episode_id(300 + client * 20 + i);
        let mut all = vec![
            json!({"_tag": "SetStar", "episodeId": id(0), "starred": true}),
            json!({"_tag": "MarkPlayed", "episodeId": id(1), "source": {"_tag": "User"}}),
            json!({"_tag": "MarkUnplayed", "episodeId": fixture::episode_id(client * 4)}),
            json!({"_tag": "SetStar", "episodeId": fixture::episode_id(client * 4 + 2), "starred": false}),
            json!({"_tag": "CreatePlaylist", "playlistId": format!("list-{client}"), "name": format!("List {client}"), "clearOnPlayed": false}),
            json!({"_tag": "AddEntry", "playlistId": format!("list-{client}"), "episodeId": id(2), "placement": "last"}),
            json!({"_tag": "RenamePlaylist", "playlistId": "default", "name": format!("Named by {client}")}),
            json!({"_tag": "RemoveEntry", "playlistId": "default", "episodeId": fixture::episode_id(11 + client * 2)}),
            json!({"_tag": "SetCursor", "playlistId": "default", "episodeId": fixture::episode_id(21 + client * 2)}),
            json!({"_tag": "ReportPosition", "playlistId": "default", "episodeId": fixture::episode_id(21 + client * 2),
                "position": 100.5 + client as f64, "listenedAt": 1_800_000_000_000_i64 + client as i64}),
        ];
        all.extend((3..12).map(|i| json!({"_tag": "AddEntry", "playlistId": "default", "episodeId": id(i), "placement": "last"})));
        all
    }

    /// Records each edit, then dies without closing the Library.
    fn edits_then_crash(path: &Path, client: usize) -> Value {
        let mut db = LocalDatabase::open(path).unwrap();
        for (i, change) in changes(client).into_iter().enumerate() {
            edit(
                &mut db,
                &device(client),
                change,
                1_800_000_000_000 + i as i64,
            )
            .unwrap();
        }
        std::process::abort()
    }

    /// A desktop, a lent Android and a converted Apple Library. Each edits offline and crashes,
    /// then loses four answers while it reconnects. The server gets new Episodes meanwhile.
    fn offline(base: &Path, dir: &Path, size: usize) -> Value {
        let added = 700;
        let server = Server(Arc::new(Mutex::new(Remote {
            state: fixture::state(size),
            operations: Vec::new(),
            seen: Default::default(),
            size,
            episodes: size,
            faults: Default::default(),
            offline: false,
        })));
        let paths: Vec<_> = (0..3)
            .map(|c| dir.join(format!("client-{c}.sqlite")))
            .collect();
        let connect = || SyncClient::new(server.clone());
        for (client, path) in paths.iter().enumerate() {
            copy(base, path);
            if client == 1 {
                shape(path, shapes::android);
                shape(path, |c| shapes::lend(c, 1));
            } else if client == 2 {
                shape(path, shapes::converted_apple);
            }
            let mut db = LocalDatabase::open(path).unwrap();
            db.set_meta("deviceId", &device(client)).unwrap();
            connect().sync(&mut db, "Bench").unwrap();
            db.set_meta("serverProtocolVersion", "12").unwrap();
        }
        let downloads = contents::read(&paths[0], false)["downloads"].clone();

        server.0.lock().unwrap().offline = true;
        server.0.lock().unwrap().episodes = size + added;
        for (client, path) in paths.iter().enumerate() {
            let status = child(&["edits", path.to_str().unwrap(), &client.to_string()])
                .stderr(Stdio::null())
                .status()
                .unwrap();
            assert!(!status.success());
            let mut db = LocalDatabase::open(path).unwrap();
            assert_eq!(
                db.load_outbox().unwrap().len(),
                changes(client).len(),
                "an edit was lost in the crash"
            );
            assert!(connect().sync(&mut db, "Bench").is_err());
            assert_eq!(
                db.load_outbox().unwrap().len(),
                changes(client).len(),
                "an edit was lost offline"
            );
        }

        server.0.lock().unwrap().offline = false;
        let mut lost = 0;
        for path in &paths {
            // Each stands for one attempt that fails. True: the server had acted on it.
            for fault in [
                ("/api/sync/push", false),
                ("/api/sync/push", true),
                ("/api/sync/pull", true),
                ("/api/library/changes", true),
            ] {
                server.0.lock().unwrap().faults.push_back(fault);
                let mut db = LocalDatabase::open(path).unwrap();
                assert!(
                    connect().sync(&mut db, "Bench").is_err(),
                    "{fault:?} went unnoticed"
                );
                assert!(server.0.lock().unwrap().faults.is_empty());
                lost += 1;
            }
            connect()
                .sync(&mut LocalDatabase::open(path).unwrap(), "Bench")
                .unwrap();
        }
        // The first two haven't seen what the later ones sent.
        for path in &paths {
            connect()
                .sync(&mut LocalDatabase::open(path).unwrap(), "Bench")
                .unwrap();
        }

        let sent: usize = (0..3).map(|c| changes(c).len()).sum();
        let remote = server.0.lock().unwrap();
        assert_eq!(
            remote.operations.len(),
            sent,
            "the server applied an edit twice, or missed one"
        );
        let all: Vec<_> = paths
            .iter()
            .map(|path| contents::read(path, true))
            .collect();
        for (client, path) in paths.iter().enumerate() {
            let db = LocalDatabase::open(path).unwrap();
            assert_eq!(
                contents::facts(&db.load_state().unwrap()),
                contents::facts(&remote.state),
                "client {client}"
            );
            assert!(db.load_outbox().unwrap().is_empty());
            assert_eq!(db.catalogue_size().unwrap(), size + added);
            assert_eq!(all[client]["downloads"], downloads);
            contents::same(&format!("Client {client}"), &all[0], &all[client], &[]);
        }
        json!({ "edits": sent, "lostAnswers": lost, "newEpisodes": added })
    }
}
