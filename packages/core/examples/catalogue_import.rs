//! Times a first catalogue import against a real server on this machine, without a window.
//!
//!   catalogue_import import <new-database> <pairing-link>     the whole import
//!   catalogue_import import <new-database> <pairing-link> 7   the same, reading blocks meanwhile
//!   catalogue_import digest <database>                        what it holds, in the server's order
//!
//! `apps/gpui/bench/headless-import.mjs` makes the server and the link. The database takes the
//! path of `import_with_db_mutex`, as the native clients do, with the settings that the desktop
//! session gives its own connection. Never point this at a real profile.
#![forbid(unsafe_code)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[cfg(not(feature = "sync"))]
fn main() {
    eprintln!("build with --features storage,sync");
    std::process::exit(2);
}

#[cfg(feature = "sync")]
fn main() {
    headless::run();
}

#[cfg(feature = "sync")]
mod headless {
    use podlist_core::platform::MemorySecretsStore;
    use podlist_core::storage::{EpisodeListQuery, FirstPage, LocalDatabase};
    use podlist_core::sync::{
        HttpTransport, PairingLink, ServerAccess, ServerAddress, SyncClient, SyncError,
        SyncTransport,
    };
    use rusqlite::Connection;
    use serde_json::{Value, json};
    use sha2::{Digest, Sha256};
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};
    use std::{env, fs, thread};

    /// What the desktop session gives its import connection.
    fn configure(conn: &Connection) {
        let page: i64 = conn
            .pragma_query_value(None, "page_size", |r| r.get(0))
            .unwrap();
        conn.execute_batch(&format!(
            "PRAGMA temp_store=MEMORY; PRAGMA cache_size=-49152; PRAGMA busy_timeout=5000;
             PRAGMA wal_autocheckpoint={}",
            (64 << 20) / page
        ))
        .unwrap();
    }

    pub fn run() {
        let args: Vec<String> = env::args().skip(1).collect();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let report = match args.as_slice() {
            ["import", db, link] => import(Path::new(db), link, false),
            ["import", db, link, _] => import(Path::new(db), link, true),
            ["digest", db] => digest(Path::new(db)),
            _ => panic!("see the top of this file for the arguments"),
        };
        println!("{report}");
    }

    /// Adds up the time spent waiting for catalogue pages, which includes unpacking them.
    struct Timed {
        http: HttpTransport,
        pages: Arc<[AtomicU64; 3]>,
    }

    impl SyncTransport for Timed {
        fn request(
            &self,
            method: &str,
            path: &str,
            body: Option<&str>,
        ) -> Result<String, SyncError> {
            let clock = Instant::now();
            let answer = self.http.request(method, path, body)?;
            if path.starts_with("/api/library/changes") {
                let spent = clock.elapsed().as_micros() as u64;
                for (total, more) in self.pages.iter().zip([1, spent, answer.len() as u64]) {
                    total.fetch_add(more, Ordering::Relaxed);
                }
            }
            Ok(answer)
        }
    }

    fn import(path: &Path, link: &str, browse: bool) -> Value {
        let link = PairingLink::parse(link).unwrap();
        let address = ServerAddress::parse(&link.origin, true).unwrap();
        let access = ServerAccess::new(Arc::<MemorySecretsStore>::default());
        let http = HttpTransport::new(address.clone(), access.clone());
        access
            .pair_with_transport(&address, &link.code, "Bench", |body| {
                http.request("POST", "/api/access", Some(body))
                    .map_err(|e| e.to_string())
            })
            .unwrap();

        let pages = Arc::new([const { AtomicU64::new(0) }; 3]);
        let transport = Timed {
            http,
            pages: Arc::clone(&pages),
        };
        let clock = Instant::now();
        let db = LocalDatabase::open(path).unwrap();
        configure(db.connection());
        let db = Mutex::new(db);
        let stop = AtomicBool::new(false);
        let mut quarters = Vec::new();
        let (seconds, reads) = thread::scope(|scope| {
            let reader = browse.then(|| scope.spawn(|| browse_until(path, &stop)));
            SyncClient::new(transport)
                .import_with_db_mutex(&db, "Bench", &mut |_, received| {
                    quarters.push((received, clock.elapsed().as_secs_f64()));
                })
                .unwrap();
            let seconds = clock.elapsed().as_secs_f64();
            stop.store(true, Ordering::Release);
            (seconds, reader.map(|r| r.join().unwrap()))
        });
        let received = quarters.last().unwrap().0;
        let steps: Vec<Value> = (1..=4)
            .filter_map(|q| quarters.iter().find(|(n, _)| *n >= received * q / 4))
            .map(|(n, at)| json!([n, at]))
            .collect();
        let log = fs::metadata(path.with_extension("sqlite-wal"))
            .unwrap()
            .len()
            >> 20;
        drop(db);
        let closed = clock.elapsed().as_secs_f64();
        let [requests, waited, bytes] = [0, 1, 2].map(|i| pages[i].load(Ordering::Relaxed));
        json!({ "received": received, "seconds": seconds, "withClose": closed,
            "requests": requests, "requestSeconds": waited as f64 / 1e6, "jsonMB": bytes >> 20,
            "quarters": steps, "reads": reads,
            "logMB": log,
            "databaseMB": fs::metadata(path).unwrap().len() >> 20 })
    }

    /// Reads a block near the top of the Library ten times a second, as someone browsing would.
    fn browse_until(path: &Path, stop: &AtomicBool) -> Value {
        let input = EpisodeListQuery::Search {
            query: String::new(),
        }
        .view_input()
        .unwrap()
        .0;
        let mut db = LocalDatabase::open_read_only(path).unwrap();
        let mut waits = Vec::new();
        while !stop.load(Ordering::Acquire) {
            let clock = Instant::now();
            FirstPage::read(&mut db, &input, 0, 0, false);
            waits.push(clock.elapsed().as_secs_f64() * 1e3);
            thread::sleep(Duration::from_millis(100));
        }
        waits.sort_by(f64::total_cmp);
        let at = |q: f64| waits[((waits.len() - 1) as f64 * q).round() as usize];
        json!({ "n": waits.len(), "p50ms": at(0.5), "p95ms": at(0.95), "maxms": at(1.) })
    }

    fn digest(path: &Path) -> Value {
        let conn = Connection::open(path).unwrap();
        let rows = |sql: &str| {
            let mut stmt = conn.prepare(sql).unwrap();
            let columns = stmt.column_count();
            let mut rows = stmt.query([]).unwrap();
            let mut hash = Sha256::new();
            let mut n = 0u64;
            while let Some(row) = rows.next().unwrap() {
                for i in 0..columns {
                    hash.update(format!("{:?}|", row.get_ref(i).unwrap()));
                }
                n += 1;
            }
            let hash = hash.finalize();
            let hex: String = hash[..8].iter().map(|b| format!("{b:02x}")).collect();
            json!(format!("{n}:{hex}"))
        };
        let check: String = conn
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .unwrap();
        json!({
            "episodes": rows("SELECT id, subscription_id, guid, title, title_folded, description,
                description_folded, published, duration, audio_url, website_url, artwork_url,
                chapters, audio_updated_at FROM episode ORDER BY id"),
            "podcasts": rows("SELECT * FROM subscription ORDER BY id"),
            "order": rows("SELECT id FROM episode ORDER BY published DESC, id"),
            "byPodcast": rows("SELECT id FROM episode ORDER BY subscription_id, published DESC, id"),
            "totals": rows("SELECT * FROM episode_totals ORDER BY subscription_id"),
            "recount": rows("SELECT subscription_id, count(*) FROM episode GROUP BY 1 ORDER BY 1"),
            "pending": rows("SELECT e.id FROM episode_search_pending p
                JOIN episode e ON e.rowid = p.episode_rowid ORDER BY e.id"),
            "meta": rows("SELECT key, value FROM sync_meta
                WHERE key IN ('libraryCursor', 'librarySyncCompleted', 'deferSearch') ORDER BY key"),
            "schema": rows("SELECT type, name, sql FROM sqlite_schema
                WHERE name NOT LIKE 'sqlite_%' ORDER BY name"),
            "check": check,
        })
    }
}
