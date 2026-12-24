//! Times a first catalogue import against a real server on this machine, without a window.
//!
//!   catalogue_import import <database> <pairing-link> [browse] [native] [edits]
//!   catalogue_import client <database> <episodes> [native] [mixed] [browse] [edits]
//!   catalogue_import again <database> <pairing-link>
//!   catalogue_import digest <database>
//!
//! `apps/gpui/bench/headless-import.mjs` makes the server and the link. It
//! imports as the desktop session does, through a connection of its own, or as `native` clients do,
//! through one that is also browsed with.
//! `browse` reads blocks from another connection meanwhile, and `edits` stars Episodes, through the
//! import's connection if it is `native` and another one otherwise, and prints each one it saved.
//! `client` leaves the server out: pages like the fixture's come from memory. `mixed` gives them
//! dates and lengths in no order, as Podcasts have when they were added one after another.
//! `again` takes away the last 20 Episodes and syncs them, 50 times over.
//! An import that was killed goes on when it is started again. Never point this at a real profile.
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
            "PRAGMA temp_store=MEMORY; PRAGMA cache_size=-32768; PRAGMA busy_timeout=5000;
             PRAGMA wal_autocheckpoint={}",
            (64 << 20) / page
        ))
        .unwrap();
    }

    pub fn run() {
        let args: Vec<String> = env::args().skip(1).collect();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let report = match args.as_slice() {
            ["import", db, link, how @ ..] => import(
                Path::new(db),
                pair(link),
                &["browse", "native", "edits"].map(|name| how.contains(&name)),
            ),
            ["client", db, count, how @ ..] => {
                let pages = Pages {
                    episodes: count.parse().unwrap(),
                    mixed: how.contains(&"mixed"),
                };
                let how = ["browse", "native", "edits"].map(|name| how.contains(&name));
                import(Path::new(db), pages, &how)
            }
            ["again", db, link] => again(Path::new(db), link),
            ["digest", db] => digest(Path::new(db)),
            _ => panic!("see the top of this file for the arguments"),
        };
        println!("{report}");
    }

    /// Adds up the time spent waiting for catalogue pages, which includes unpacking them.
    struct Timed<T> {
        inner: T,
        pages: Arc<[AtomicU64; 3]>,
    }

    impl<T: SyncTransport> SyncTransport for Timed<T> {
        fn request(
            &self,
            method: &str,
            path: &str,
            body: Option<&str>,
        ) -> Result<String, SyncError> {
            let clock = Instant::now();
            let answer = self.inner.request(method, path, body)?;
            if path.starts_with("/api/library/changes") {
                let spent = clock.elapsed().as_micros() as u64;
                for (total, more) in self.pages.iter().zip([1, spent, answer.len() as u64]) {
                    total.fetch_add(more, Ordering::Relaxed);
                }
            }
            Ok(answer)
        }
    }

    fn pair(link: &str) -> HttpTransport {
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
        http
    }

    fn again(path: &Path, link: &str) -> Value {
        let mut client = SyncClient::new(pair(link));
        let mut db = LocalDatabase::open(path).unwrap();
        configure(db.connection());
        let cursor: i64 = db
            .get_meta("libraryCursor")
            .unwrap()
            .unwrap()
            .parse()
            .unwrap();
        let mut waits = Vec::new();
        for _ in 0..50 {
            {
                db.connection()
                    .execute_batch(
                        "DELETE FROM episode WHERE rowid > (SELECT max(rowid) - 20 FROM episode)",
                    )
                    .unwrap();
                let earlier = (cursor - 20).to_string();
                db.set_meta("libraryCursor", &earlier).unwrap();
            }
            let clock = Instant::now();
            client.import(&mut db, "Bench", &mut |_| {}).unwrap();
            waits.push(clock.elapsed().as_secs_f64() * 1e3);
        }
        spread(waits)
    }

    /// The answers of a server with a Library like `bench/server-fixture.mjs` makes.
    struct Pages {
        episodes: i64,
        mixed: bool,
    }

    impl Pages {
        const EACH: i64 = 350;

        fn id(n: i64, kind: u8) -> String {
            let hash = (n + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15_u64 as i64) as u64;
            let (a, b) = (hash >> 32, (hash >> 16) & 0xffff);
            format!("{a:08x}-{b:04x}-4c1{kind}-8000-{n:012x}")
        }

        fn podcast(n: i64) -> Value {
            json!({ "id": Self::id(n, 4), "feedUrl": format!("http://127.0.0.1:9/feed/{n}.xml"),
                "title": format!("Synthetic Podcast {}", n + 1), "subscribedAt": 1 })
        }

        fn page(&self, since: i64) -> String {
            use std::fmt::Write;
            const BODY: &str = "This episode starts in the field and follows the question back to \
                the people who work on it. The host asks how the methods changed over time. ";
            let podcasts = (self.episodes + Self::EACH - 1) / Self::EACH;
            let last = podcasts + self.episodes;
            let to = (since + 500).min(last);
            let subscriptions: Vec<Value> = (since..to.min(podcasts)).map(Self::podcast).collect();
            let episodes = since.max(podcasts) - podcasts..to - podcasts;
            let needed: Vec<Value> = match episodes.is_empty() {
                true => Vec::new(),
                false => (episodes.start / Self::EACH..=(episodes.end - 1) / Self::EACH)
                    .map(Self::podcast)
                    .collect(),
            };
            let mut out = format!(
                "{{\"cursor\":{to},\"more\":{},\"subscriptions\":{},\"referencedSubscriptions\":{},\"episodes\":[",
                to < last,
                json!(subscriptions),
                json!(needed)
            );
            for n in episodes.clone() {
                let order = match self.mixed {
                    true => n.wrapping_mul(7_368_787) % self.episodes,
                    false => n,
                };
                write!(
                    out,
                    "{}{{\"id\":\"{}\",\"subscriptionId\":\"{}\",\"guid\":\"bench-{n}\",\
                     \"title\":\"The night sky — Episode {}\",\"description\":\"Field notes on the \
                     night sky, episode {}. {}\",\"published\":{},\"duration\":{}.0,\
                     \"audioUrl\":\"http://127.0.0.1:18999/{n}.mp3\",\"websiteUrl\":null,\
                     \"artwork\":null,\"chapters\":[],\"audioUpdatedAt\":null}}",
                    if n == episodes.start { "" } else { "," },
                    Self::id(n, 7),
                    Self::id(n / Self::EACH, 4),
                    n + 1,
                    n + 1,
                    BODY.repeat(11),
                    1_790_000_000_000 - order * 31_536_000,
                    180 + order * 193 % 7_200,
                )
                .unwrap();
            }
            out + "]}"
        }
    }

    impl SyncTransport for Pages {
        fn request(&self, _: &str, path: &str, body: Option<&str>) -> Result<String, SyncError> {
            if let Some(since) = path.strip_prefix("/api/library/changes?since=") {
                return Ok(self.page(since.parse().unwrap()));
            }
            Ok(match path {
                "/api/devices" => body.unwrap().to_owned(),
                "/api/health" => json!({ "status": "ok", "protocolVersion": 12 }).to_string(),
                _ => json!({ "cursor": 1, "snapshot": null, "operations": [], "accepted": 0 })
                    .to_string(),
            })
        }
    }

    fn import<T: SyncTransport>(
        path: &Path,
        inner: T,
        &[browse, native, edits]: &[bool; 3],
    ) -> Value {
        let pages = Arc::new([const { AtomicU64::new(0) }; 3]);
        let transport = Timed {
            inner,
            pages: Arc::clone(&pages),
        };
        let clock = Instant::now();
        let db = LocalDatabase::open(path).unwrap();
        if !native {
            configure(db.connection());
        }
        let db = Mutex::new(db);
        let stop = AtomicBool::new(false);
        let mut quarters = Vec::new();
        let (seconds, reads, edits) = thread::scope(|scope| {
            let reader = browse.then(|| scope.spawn(|| browse_until(path, &stop)));
            let editor = edits.then(|| {
                scope.spawn(|| {
                    if native {
                        return edit_until(&db, &stop);
                    }
                    edit_until(&Mutex::new(LocalDatabase::open(path).unwrap()), &stop)
                })
            });
            let mut client = SyncClient::new(transport);
            let done = if native {
                client.import_with_db_mutex(&db, "Bench", &mut |_, received| {
                    quarters.push((received, clock.elapsed().as_secs_f64()));
                })
            } else {
                client.import(&mut db.lock().unwrap(), "Bench", &mut |_| {})
            };
            let seconds = clock.elapsed().as_secs_f64();
            stop.store(true, Ordering::Release);
            done.unwrap();
            (
                seconds,
                reader.map(|r| r.join().unwrap()),
                editor.map(|e| e.join().unwrap()),
            )
        });
        let received: usize = db
            .lock()
            .unwrap()
            .connection()
            .query_row("SELECT count(*) FROM episode", [], |r| r.get::<_, i64>(0))
            .unwrap() as usize;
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
            "quarters": steps, "reads": reads, "edits": edits,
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
        spread(waits)
    }

    /// Stars an Episode ten times a second. The wait includes the one for the connection.
    fn edit_until(db: &Mutex<LocalDatabase>, stop: &AtomicBool) -> Value {
        let mut waits = Vec::new();
        while !stop.load(Ordering::Acquire) {
            let id = format!("bench-{}-{}", std::process::id(), waits.len());
            let change = json!({ "_tag": "SetStar", "episodeId": id, "starred": true });
            let change = serde_json::from_value(change).unwrap();
            let clock = Instant::now();
            let mut db = db.lock().unwrap();
            SyncClient::<HttpTransport>::record_edit(&mut db, "Bench", change, 1, false).unwrap();
            drop(db);
            waits.push(clock.elapsed().as_secs_f64() * 1e3);
            println!("starred {id}");
            thread::sleep(Duration::from_millis(100));
        }
        spread(waits)
    }

    fn spread(mut waits: Vec<f64>) -> Value {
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
        let mut digest = json!({
            "episodes": rows("SELECT id, subscription_id, guid, title, title_folded, description,
                description_folded, published, duration, audio_url, website_url, artwork_url,
                chapters, audio_updated_at FROM episode ORDER BY id"),
            "podcasts": rows("SELECT * FROM subscription ORDER BY id"),
            "order": rows("SELECT id FROM episode ORDER BY published DESC, id"),
            "byPodcast": rows("SELECT id FROM episode ORDER BY subscription_id, published DESC, id"),
            "totals": rows("SELECT * FROM episode_totals ORDER BY subscription_id"),
            "recount": rows("SELECT subscription_id, count(*) FROM episode GROUP BY 1 ORDER BY 1"),
            "meta": rows("SELECT key, value FROM sync_meta
                WHERE key IN ('libraryCursor', 'librarySyncCompleted', 'deferSearch') ORDER BY key"),
            "schema": rows("SELECT type, name, sql FROM sqlite_schema
                WHERE name NOT LIKE 'sqlite_%' ORDER BY name"),
            "stars": rows("SELECT episode_id FROM episode_state WHERE starred ORDER BY 1"),
            "outbox": rows("SELECT id FROM outbox"),
            "check": check,
        });
        for (name, answer) in answers(path) {
            digest[name] = answer;
        }
        digest
    }

    /// What someone finds once the search index is built, and their State. Leaves the index there.
    fn answers(path: &Path) -> Vec<(String, Value)> {
        let hash = |what: String, n: usize| {
            let hash = Sha256::digest(what);
            let hex: String = hash[..8].iter().map(|b| format!("{b:02x}")).collect();
            json!(format!("{n}:{hex}"))
        };
        let mut db = LocalDatabase::open(path).unwrap();
        db.index_search(&mut |_| true).unwrap();
        let state = db.load_state().unwrap();
        let text = serde_json::to_string(&state).unwrap();
        // How much was indexed during the import depends on the time it had. In the end nothing
        // waits, and FTS5 finds the text of every Episode in its index.
        db.connection()
            .query_row("SELECT count(*) FROM episode_search_pending", [], |r| {
                r.get(0)
            })
            .map(|waiting: i64| assert_eq!(waiting, 0))
            .unwrap();
        let check =
            "INSERT INTO episode_search(episode_search, rank) VALUES ('integrity-check', 1)";
        db.connection().execute(check, []).unwrap();
        let mut all = vec![("state".into(), hash(text, state.episode_states.len()))];
        let mut lists = vec![EpisodeListQuery::Playlist {
            playlist_id: "default".into(),
            search: None,
        }];
        for query in [
            "",
            "weather",
            "tramlines",
            "größe",
            "night sky episode 77",
            "podcast 1",
        ] {
            lists.push(EpisodeListQuery::Search {
                query: query.into(),
            });
        }
        for list in lists {
            let ids = db.list_episode_ids(&list).unwrap();
            all.push((format!("{list:?}"), hash(ids.join(","), ids.len())));
        }
        let mut counts: Vec<_> = db.count_podcasts().unwrap().into_iter().collect();
        counts.sort_by(|a, b| a.0.cmp(&b.0));
        all.push(("counts".into(), hash(format!("{counts:?}"), counts.len())));
        all
    }
}
