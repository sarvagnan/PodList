//! A first import that reads ahead ends with what the server has, whatever its change log looks
//! like and whatever happens meanwhile.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use podlist_core::storage::LocalDatabase;
use podlist_core::sync::{ImportStep, SyncClient, SyncError, SyncTransport};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;

const PAGE: usize = 500;

#[derive(Default)]
struct Catalogue {
    /// Podcasts and Episodes by sequence. A change moves its row to the end.
    log: BTreeMap<i64, String>,
    titles: BTreeMap<String, String>,
    asked: Vec<i64>,
    /// Requests until one fails, and what happens to the catalogue at each.
    fails_at: Option<usize>,
    edits_at: BTreeMap<usize, Vec<usize>>,
}

struct Server(Mutex<Catalogue>);

impl Catalogue {
    fn put(&mut self, id: String, title: String) {
        let next = self.log.last_key_value().map_or(1, |(seq, _)| seq + 1);
        self.log.retain(|_, other| *other != id);
        self.log.insert(next, id.clone());
        self.titles.insert(id, title);
    }

    fn page(&mut self, since: i64) -> Result<Value, SyncError> {
        let request = self.asked.len();
        self.asked.push(since);
        if self.fails_at == Some(request) {
            return Err(SyncError::HttpStatus(503));
        }
        for n in self.edits_at.remove(&request).unwrap_or_default() {
            self.put(format!("ep-{n}"), format!("Changed at {request}"));
        }
        let mut rows = self.log.range(since + 1..).take(PAGE + 1);
        let page: Vec<_> = rows.by_ref().take(PAGE).collect();
        let cursor = page.last().map_or(since, |(seq, _)| **seq);
        let more = self.log.range(cursor + 1..).next().is_some();
        let (podcasts, episodes): (Vec<_>, Vec<_>) =
            page.iter().partition(|(_, id)| id.starts_with("pod"));
        let podcast = |id: &str| {
            json!({ "id": id, "feedUrl": format!("https://example.test/{id}"), "title": id,
                "subscribedAt": 1 })
        };
        let episodes = episodes.iter().map(|(_, id)| {
            json!({ "id": id, "subscriptionId": "pod", "guid": id, "title": self.titles[*id],
                "description": "Notes", "published": 1, "audioUrl": "https://example.test/a.mp3",
                "chapters": [] })
        });
        Ok(json!({ "cursor": cursor, "more": more,
            "subscriptions": podcasts.iter().map(|(_, id)| podcast(id)).collect::<Vec<_>>(),
            "referencedSubscriptions": if podcasts.is_empty() { vec![podcast("pod")] } else { vec![] },
            "episodes": episodes.collect::<Vec<_>>() }))
    }
}

impl Server {
    fn new(episodes: usize) -> Self {
        let mut catalogue = Catalogue::default();
        catalogue.log.insert(1, "pod".into());
        for n in 0..episodes {
            catalogue.log.insert(n as i64 + 2, format!("ep-{n}"));
            catalogue
                .titles
                .insert(format!("ep-{n}"), format!("Episode {n}"));
        }
        Self(Mutex::new(catalogue))
    }
}

impl SyncTransport for &Server {
    fn request(&self, _: &str, path: &str, body: Option<&str>) -> Result<String, SyncError> {
        if let Some(since) = path.strip_prefix("/api/library/changes?since=") {
            let since: i64 = since.parse().unwrap();
            // Let later requests overtake this one now and then.
            std::thread::sleep(Duration::from_micros((since as u64 * 7919) % 3_000));
            return Ok(self.0.lock().unwrap().page(since)?.to_string());
        }
        Ok(match path {
            "/api/devices" => body.unwrap().to_owned(),
            _ => json!({ "cursor": 1, "snapshot": null, "operations": [] }).to_string(),
        })
    }
}

/// Through a connection that also browses and edits, or one of its own, which reads further ahead.
#[derive(Clone, Copy, PartialEq)]
enum Through {
    Shared,
    Own,
}

const BOTH: [Through; 2] = [Through::Shared, Through::Own];

fn import(
    db: &Mutex<LocalDatabase>,
    server: impl SyncTransport,
    through: Through,
) -> Result<usize, SyncError> {
    if through == Through::Own {
        let mut db = db.lock().unwrap();
        SyncClient::new(server).import(&mut db, "Mac", &mut |_| {})?;
        return Ok(db
            .connection()
            .query_row("SELECT count(*) FROM episode", [], |r| r.get::<_, i64>(0))
            .unwrap() as usize);
    }
    let mut last = 0;
    SyncClient::new(server).import_with_db_mutex(db, "Phone", &mut |step, received| {
        assert!(received >= last);
        if step == ImportStep::Catalogue {
            last = received;
        }
    })?;
    Ok(last)
}

fn check(db: &Mutex<LocalDatabase>, server: &Server) {
    let db = db.lock().unwrap();
    let conn = db.connection();
    let saved: BTreeMap<String, String> = conn
        .prepare("SELECT id, title FROM episode")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    let server = server.0.lock().unwrap();
    assert!(saved == server.titles);
    let (total, waiting, cursor): (i64, i64, String) = conn
        .query_row(
            "SELECT (SELECT sum(episodes) FROM episode_totals),
                (SELECT count(*) FROM episode_search_pending),
                (SELECT value FROM sync_meta WHERE key = 'libraryCursor')",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    let every = saved.len() as i64;
    assert_eq!((total, waiting), (every, every));
    assert_eq!(
        cursor.parse::<i64>().unwrap(),
        *server.log.last_key_value().unwrap().0
    );
    assert!(db.catalogue_complete().unwrap());
    // It has every index again, and nothing that stood in for them.
    let indexes: Vec<String> = conn
        .prepare(
            "SELECT name FROM sqlite_schema
             WHERE name GLOB 'importing_*'
                OR (type = 'index' AND tbl_name = 'episode' AND sql IS NOT NULL)
             ORDER BY 1",
        )
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    // A Library that had one page has its keys in the table.
    let keys: &[&str] = match every {
        0..=500 => &[],
        _ => &["episode_guid", "episode_id"],
    };
    let dates = ["episode_published", "episode_subscription_published"];
    assert_eq!(indexes, [keys, &dates].concat());
}

fn library() -> Mutex<LocalDatabase> {
    Mutex::new(LocalDatabase::open_in_memory().unwrap())
}

#[test]
fn pages_are_read_ahead_and_saved_in_order() {
    for through in BOTH {
        let (db, server) = (library(), Server::new(20_000));
        assert_eq!(import(&db, &server, through).unwrap(), 20_000);
        check(&db, &server);
        // Only the last guesses, past the end, were for nothing.
        let asked = server.0.lock().unwrap().asked.len();
        assert!((41..=47).contains(&asked), "{asked}");
    }
}

#[test]
fn a_log_with_gaps_gives_the_same_library() {
    for through in BOTH {
        // Every third entry is gone, as are longer runs, and some rows have moved to the end.
        let (db, server) = (library(), Server::new(15_000));
        {
            let mut catalogue = server.0.lock().unwrap();
            let gone: Vec<String> = (4_000..12_000)
                .filter(|n| n % 3 == 0 || (7_000..9_000).contains(n))
                .map(|n| format!("ep-{n}"))
                .collect();
            catalogue.log.retain(|_, id| !gone.contains(id));
            for id in &gone[..500] {
                let title = format!("Again {id}");
                catalogue.put(id.clone(), title);
            }
            for id in &gone[500..] {
                catalogue.titles.remove(id);
            }
        }
        import(&db, &server, through).unwrap();
        check(&db, &server);
    }
}

#[test]
fn episodes_that_change_during_the_import_end_up_changed() {
    for through in BOTH {
        let (db, server) = (library(), Server::new(12_000));
        server.0.lock().unwrap().edits_at = [
            (0, vec![1, 11_000]),
            (4, vec![0, 2_100, 2_600, 3_100, 3_600, 8_000]),
            (9, (4_000..4_700).collect()),
            (24, vec![5, 11_999]),
        ]
        .into();
        import(&db, &server, through).unwrap();
        assert!(server.0.lock().unwrap().edits_at.is_empty());
        check(&db, &server);
    }
}

#[test]
fn a_failure_keeps_the_pages_before_it_and_the_next_sync_goes_on_from_there() {
    for through in BOTH {
        let (db, server) = (library(), Server::new(20_000));
        let mut most = 0;
        for fails_at in [0, 1, 3, 4, 6, 9, 2] {
            {
                let mut catalogue = server.0.lock().unwrap();
                catalogue.asked.clear();
                catalogue.fails_at = Some(fails_at);
            }
            assert!(matches!(
                import(&db, &server, through),
                Err(SyncError::HttpStatus(503))
            ));
            let db = db.lock().unwrap();
            let count = |sql| {
                db.connection()
                    .query_row(sql, [], |r| r.get::<_, i64>(0))
                    .unwrap()
            };
            let cursor = count(
                "SELECT coalesce((SELECT CAST(value AS INTEGER) FROM sync_meta WHERE key = 'libraryCursor'), 0)",
            );
            // The Podcast is the first entry, and nothing is saved past the resume point.
            assert_eq!(count("SELECT count(*) FROM episode"), (cursor - 1).max(0));
            assert!(cursor >= most && !db.catalogue_complete().unwrap());
            most = cursor;
        }
        assert!(most >= 2_000, "{most}");
        server.0.lock().unwrap().fails_at = None;
        import(&db, &server, through).unwrap();
        check(&db, &server);
    }
}

#[test]
fn a_small_sync_asks_only_for_the_pages_there_are() {
    for through in BOTH {
        for episodes in [3, 499, 700] {
            let (db, server) = (library(), Server::new(episodes));
            import(&db, &server, through).unwrap();
            check(&db, &server);
            assert_eq!(
                server.0.lock().unwrap().asked,
                if episodes > PAGE - 1 {
                    vec![0, 500]
                } else {
                    vec![0]
                }
            );
            // And later, for one new Episode.
            let next = {
                let mut catalogue = server.0.lock().unwrap();
                catalogue.asked.clear();
                catalogue.put("ep-new".into(), "New".into());
                episodes as i64 + 1
            };
            import(&db, &server, through).unwrap();
            check(&db, &server);
            assert_eq!(server.0.lock().unwrap().asked, [next]);
        }
    }
}

/// Answers the last pages only once some Episodes of earlier ones are in the search index.
struct Patient<'a> {
    server: &'a Server,
    library: std::path::PathBuf,
}

impl SyncTransport for &Patient<'_> {
    fn request(&self, method: &str, path: &str, body: Option<&str>) -> Result<String, SyncError> {
        if path == "/api/library/changes?since=6000" {
            let db = LocalDatabase::open_read_only(&self.library).unwrap();
            let started = std::time::Instant::now();
            while let (waiting, all) = waiting(&db)
                && waiting == all
            {
                let waited = started.elapsed();
                assert!(waited < Duration::from_secs(30), "none of {all} indexed");
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        (&self.server).request(method, path, body)
    }
}

/// Episodes that wait for the search index, and all.
fn waiting(db: &LocalDatabase) -> (i64, i64) {
    let both =
        "SELECT (SELECT count(*) FROM episode_search_pending), (SELECT count(*) FROM episode)";
    let both = db
        .connection()
        .query_row(both, [], |r| Ok((r.get(0)?, r.get(1)?)));
    both.unwrap()
}

#[test]
fn episodes_are_indexed_while_others_arrive() {
    for through in BOTH {
        let dir = std::env::temp_dir().join(format!(
            "podlist-import-index-{}-{}",
            std::process::id(),
            through == Through::Own
        ));
        let library = dir.join("library.sqlite");
        let db = Mutex::new(LocalDatabase::open(&library).unwrap());
        let server = Server::new(6_300);
        let patient = Patient {
            server: &server,
            library,
        };
        import(&db, &patient, through).unwrap();
        {
            let db = db.lock().unwrap();
            let titles = "SELECT count(*) FROM episode WHERE title = 'Episode ' || substr(id, 4)";
            let titles: i64 = db.connection().query_row(titles, [], |r| r.get(0)).unwrap();
            assert_eq!(titles, 6_300);
        }
        let mut db = db.into_inner().unwrap();
        // Native clients take a Library back once nothing waits, so that is left to the end.
        assert!((1..6_300).contains(&waiting(&db).0));
        db.index_search(&mut |_| true).unwrap();
        assert_eq!(waiting(&db), (0, 6_300));
        db.connection()
            .execute_batch(
                "INSERT INTO episode_search(episode_search,rank) VALUES ('integrity-check',1)",
            )
            .unwrap();
        drop(db);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
