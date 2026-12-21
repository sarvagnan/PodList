use super::*;
use axum::extract::Query;
use podlist_core::domain::types::{Artwork, Episode, Subscription};
use rusqlite::params_from_iter;
use serde::Deserialize;
use std::{
    collections::BTreeSet,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};

#[derive(Deserialize)]
pub(super) struct Changes {
    since: i64,
    limit: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    cursor: i64,
    more: bool,
    subscriptions: Vec<Subscription>,
    #[serde(skip_serializing_if = "Option::is_none")]
    referenced_subscriptions: Option<Vec<Subscription>>,
    episodes: Vec<Episode>,
}

const EPISODE_COLUMNS: &str = "id, subscription_id, guid, title, description, published, duration,
    audio_url, artwork_url, website_url, chapters, audio_updated_at";
const READERS: usize = 8;
const PREFETCH_MIN: usize = 64;
const HEDGE: Duration = Duration::from_millis(2);

/// A cold catalogue walk is bound by one-at-a-time random page reads, since the
/// episode rows sit between FTS and index pages. When a large page is still being
/// read after a short hedge, side readers touch its rows concurrently so the
/// device serves them in parallel, then stop when the request's query finishes.
/// They only warm the OS page cache: the response still comes from the request's
/// own read transaction, so contents, order and snapshot are unchanged. Warm
/// pages finish before the hedge and cost one idle thread. Best effort, small
/// caches, read-only connections opened on the first large page.
pub(super) struct Prefetch {
    path: String,
    readers: Vec<Connection>,
    hedge: Duration,
}

impl Prefetch {
    pub(super) fn new(path: &str) -> Self {
        Self {
            path: path.into(),
            readers: Vec::new(),
            hedge: HEDGE,
        }
    }
    fn reader(path: &str) -> rusqlite::Result<Connection> {
        use rusqlite::OpenFlags;
        let db = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        db.execute_batch(
            "PRAGMA query_only=ON; PRAGMA busy_timeout=5000; PRAGMA cache_size=-2048; PRAGMA mmap_size=0;",
        )?;
        Ok(db)
    }
    /// Run `main`, which reads the rows for `ids`, with hedged prefetch.
    fn during<T>(&mut self, ids: &[String], main: impl FnOnce() -> T) -> T {
        if ids.len() < PREFETCH_MIN {
            return main();
        }
        if self.readers.is_empty() {
            match (0..READERS)
                .map(|_| Self::reader(&self.path))
                .collect::<rusqlite::Result<Vec<_>>>()
            {
                Ok(readers) => self.readers = readers,
                Err(_) => return main(),
            }
        }
        // The IN list is probed in BINARY order, so readers walk ahead in that order.
        let mut sorted: Vec<&String> = ids.iter().collect();
        sorted.sort_unstable();
        let done = AtomicBool::new(false);
        let (finished, wait) = mpsc::channel::<()>();
        let (readers, hedge, done) = (&mut self.readers, self.hedge, &done);
        std::thread::scope(|scope| {
            scope.spawn(move || {
                if wait.recv_timeout(hedge) != Err(mpsc::RecvTimeoutError::Timeout) {
                    return;
                }
                let n = readers.len();
                std::thread::scope(|inner| {
                    for (i, db) in readers.iter_mut().enumerate() {
                        let chunk: Vec<&String> =
                            sorted.iter().skip(i).step_by(n).copied().collect();
                        inner.spawn(move || {
                            let _ = read_rows(db, &chunk, done);
                        });
                    }
                });
            });
            let out = main();
            done.store(true, Ordering::Relaxed);
            let _ = finished.send(());
            out
        })
    }
}

fn read_rows(db: &Connection, ids: &[&String], done: &AtomicBool) -> rusqlite::Result<()> {
    let mut query = db.prepare_cached(&format!(
        "SELECT {EPISODE_COLUMNS} FROM episode WHERE id IN ({})",
        placeholders(ids.len())
    ))?;
    let mut rows = query.query(params_from_iter(ids))?;
    while !done.load(Ordering::Relaxed)
        && let Some(r) = rows.next()?
    {
        for i in 0..12 {
            r.get_ref(i)?;
        }
    }
    Ok(())
}

fn placeholders(n: usize) -> String {
    std::iter::repeat_n("?", n).collect::<Vec<_>>().join(",")
}

pub(super) async fn changes(
    State(app): State<Shared>,
    headers: HeaderMap,
    Query(q): Query<Changes>,
) -> Result<Response> {
    let limit = q.limit.unwrap_or(500).min(2000);
    if limit <= 0 || q.since < 0 {
        return Err(Fault(StatusCode::BAD_REQUEST, "InvalidReadQuery"));
    }
    run(app, move |s| {
        load_page(
            &mut s.db,
            &mut s.prefetch,
            q.since,
            limit,
            version(&headers),
        )
    })
    .await
}

fn load_page(
    db: &mut Connection,
    prefetch: &mut Prefetch,
    since: i64,
    limit: i64,
    v: i64,
) -> Result<Response> {
    let tx = db.transaction()?;
    let mut entries = tx
        .prepare_cached(
            "SELECT seq,kind,row_id FROM catalogue_change WHERE seq>? ORDER BY seq LIMIT ?",
        )?
        .query_map([since, limit + 1], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let more = entries.len() > limit as usize;
    if more {
        entries.pop();
    }
    let cursor = entries.last().map_or(since, |e| e.0);
    let mut changed = BTreeSet::new();
    let mut ids = Vec::new();
    for (_, kind, id) in entries {
        if kind == "subscription" {
            changed.insert(id);
        } else {
            ids.push(id);
        }
    }
    let mut page = Page {
        cursor,
        more,
        subscriptions: vec![],
        referenced_subscriptions: (v >= 7).then(Vec::new),
        episodes: vec![],
    };
    let mut subs = changed.clone();
    if !ids.is_empty() {
        prefetch.during(&ids, || -> Result<()> {
            let mut query = tx.prepare_cached(&format!(
                "SELECT {EPISODE_COLUMNS} FROM episode WHERE id IN ({})",
                placeholders(ids.len())
            ))?;
            let mut rows = query.query(params_from_iter(&ids))?;
            while let Some(r) = rows.next()? {
                let subscription_id: String = r.get(1)?;
                if v >= 7 {
                    subs.insert(subscription_id.clone());
                }
                page.episodes.push(Episode {
                    id: r.get(0)?,
                    subscription_id,
                    guid: r.get(2)?,
                    title: r.get(3)?,
                    description: r.get(4)?,
                    published: r.get(5)?,
                    duration: r.get(6)?,
                    audio_url: r.get(7)?,
                    artwork: r.get::<_, Option<String>>(8)?.map(|url| Artwork { url }),
                    website_url: (v >= 6).then_some(r.get(9)?),
                    chapters: serde_json::from_str(&r.get::<_, String>(10)?)?,
                    audio_updated_at: r.get(11)?,
                });
            }
            Ok(())
        })?;
    }
    if !subs.is_empty() {
        let mut query = tx.prepare_cached(&format!(
            "SELECT id, feed_url, title, author, description, artwork_url, website_url,
            subscribed_at, unsubscribed_at, played_threshold, playback_settings FROM subscription
            WHERE id IN ({})",
            placeholders(subs.len())
        ))?;
        let mut rows = query.query(params_from_iter(subs))?;
        while let Some(r) = rows.next()? {
            let sub = Subscription {
                id: r.get(0)?,
                feed_url: r.get(1)?,
                title: r.get(2)?,
                author: r.get(3)?,
                description: r.get(4)?,
                artwork: r.get::<_, Option<String>>(5)?.map(|url| Artwork { url }),
                website_url: (v >= 6).then_some(r.get(6)?),
                subscribed_at: r.get(7)?,
                unsubscribed_at: r.get(8)?,
                played_threshold: r.get(9)?,
                playback_settings: serde_json::from_str(&r.get::<_, String>(10)?)?,
            };
            if changed.contains(&sub.id) {
                page.subscriptions.push(sub);
            } else {
                if let Some(refs) = &mut page.referenced_subscriptions {
                    refs.push(sub);
                }
            }
        }
    }
    tx.commit()?;
    Ok(Json(page).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn prefetched_pages_match_unprefetched_pages() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.db");
        let path = path.to_str().unwrap();
        let mut db = db::open(path).unwrap();
        db.execute_batch(
            "INSERT INTO subscription (id, feed_url, title, title_folded, subscribed_at, playback_settings)
             VALUES ('s', 'https://feeds.invalid/s', 'S', 's', 1, '{}');",
        )
        .unwrap();
        for i in 0..300 {
            db.execute(
                "INSERT INTO episode (id, subscription_id, guid, title, title_folded, description,
                 description_folded, published, duration, audio_url)
                 VALUES (?, 's', ?, ?, ?, 'Notes', 'notes', ?, 60, 'https://audio.invalid/a')",
                rusqlite::params![
                    format!("ep-{i}"),
                    format!("g{i}"),
                    format!("E{i}"),
                    format!("e{i}"),
                    i
                ],
            )
            .unwrap();
        }
        let mut warm = Prefetch::new(path);
        warm.hedge = Duration::ZERO;
        let mut none = Prefetch::new(&dir.path().join("missing/library.db").to_string_lossy());
        let mut since = 0;
        let mut pages = 0;
        loop {
            let mut bodies = Vec::new();
            for prefetch in [&mut warm, &mut none] {
                let r = load_page(&mut db, prefetch, since, 128, 12).unwrap();
                bodies.push(
                    axum::body::to_bytes(r.into_body(), usize::MAX)
                        .await
                        .unwrap(),
                );
            }
            assert_eq!(bodies[0], bodies[1]);
            let page: Value = serde_json::from_slice(&bodies[0]).unwrap();
            since = page["cursor"].as_i64().unwrap();
            pages += 1;
            if page["more"] != true {
                break;
            }
        }
        assert_eq!(pages, 3);
        assert_eq!(warm.readers.len(), READERS);
        assert!(none.readers.is_empty());
    }
}
