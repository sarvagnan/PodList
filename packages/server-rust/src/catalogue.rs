//! Pages of the catalogue's change log. A new Device reads all of it, page by page.
use super::*;
use axum::{extract::Query, http::Method};
use podlist_core::domain::types::{Artwork, Chapter, Subscription};
use rusqlite::{OptionalExtension, Row, params_from_iter};
use serde::Deserialize;
use std::{
    collections::{BTreeSet, HashMap},
    num::NonZero,
    ops::{Range, RangeInclusive},
    sync::OnceLock,
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

#[derive(Deserialize)]
pub(super) struct Changes {
    since: i64,
    limit: Option<i64>,
}

/// What comes before a page's Episodes.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Head {
    cursor: i64,
    more: bool,
    subscriptions: Vec<Subscription>,
    #[serde(skip_serializing_if = "Option::is_none")]
    referenced_subscriptions: Option<Vec<Subscription>>,
}

const EPISODE_COLUMNS: &str = "id, subscription_id, guid, title, description, published, duration,
    audio_url, artwork_url, website_url, chapters, audio_updated_at";
/// Fewer Episodes than this are looked up one by one.
const MANY: usize = 64;
/// Connections kept open between pages, each with a cache of up to 2 MB.
const IDLE: usize = 4;

/// Read-only connections for catalogue pages. A first sync reads the whole catalogue, several pages
/// at a time, and none of that should hold up the connection every other request shares. Full pages
/// take turns, which leave one processor to other requests where there is more than one.
pub(super) struct Pages {
    path: String,
    turns: Arc<Semaphore>,
    idle: Mutex<Vec<Reader>>,
    leaves: OnceLock<Option<leaves::Leaves>>,
}

struct Reader {
    db: Connection,
    /// Whether SQLite answers a lookup of this many ids in the order of the ids.
    ordered: HashMap<usize, bool>,
    rows: Vec<u8>,
    body: Vec<u8>,
    gzip: encode::Gzip,
}

impl Pages {
    pub(super) fn new(path: &str) -> Arc<Self> {
        let cores = std::thread::available_parallelism().map_or(1, NonZero::get);
        Arc::new(Self {
            path: path.into(),
            turns: Arc::new(Semaphore::new((cores - 1).clamp(1, 3))),
            idle: Mutex::default(),
            leaves: OnceLock::new(),
        })
    }

    fn reader(&self) -> Result<Reader> {
        if let Some(reader) = self.idle.lock().map_err(internal)?.pop() {
            return Ok(reader);
        }
        let db = db::open_read_only(&self.path)?;
        db.execute_batch("PRAGMA query_only=ON; PRAGMA cache_size=-2048; PRAGMA mmap_size=0;")?;
        Ok(Reader {
            db,
            ordered: HashMap::new(),
            rows: vec![],
            body: vec![],
            gzip: encode::Gzip::new(),
        })
    }

    fn put_back(&self, mut reader: Reader) -> Result<()> {
        encode::recycle(&mut reader.rows);
        encode::recycle(&mut reader.body);
        let mut idle = self.idle.lock().map_err(internal)?;
        if idle.len() < IDLE {
            idle.push(reader);
        }
        Ok(())
    }

    /// A small page needs no turn: a Device that is nearly up to date doesn't wait for one that is
    /// reading everything.
    async fn turn(self: &Arc<Self>, since: i64) -> Result<Option<OwnedSemaphorePermit>> {
        if let Ok(turn) = self.turns.clone().try_acquire_owned() {
            return Ok(Some(turn));
        }
        let pages = self.clone();
        let more = tokio::task::spawn_blocking(move || {
            let reader = pages.reader()?;
            let more = reader
                .db
                .prepare_cached("SELECT 1 FROM catalogue_change WHERE seq>? LIMIT 1 OFFSET ?")?
                .exists([since, MANY as i64])?;
            pages.put_back(reader)?;
            Ok::<_, Fault>(more)
        });
        if !more.await.map_err(internal)?? {
            return Ok(None);
        }
        let turn = self.turns.clone().acquire_owned().await;
        turn.map(Some).map_err(internal)
    }

    fn leaves(&self, db: &Connection) -> Option<&leaves::Leaves> {
        self.leaves
            .get_or_init(|| {
                let root = db.query_row(
                    "SELECT rootpage FROM sqlite_schema WHERE type='table' AND name='episode'",
                    [],
                    |r| r.get(0),
                );
                leaves::Leaves::open(&self.path, root.ok()?)
            })
            .as_ref()
    }
}

pub(super) async fn changes(
    State(pages): State<Arc<Pages>>,
    method: Method,
    headers: HeaderMap,
    Query(q): Query<Changes>,
) -> Result<Response> {
    let limit = q.limit.unwrap_or(500).min(2000);
    if limit <= 0 || q.since < 0 {
        return Err(Fault(StatusCode::BAD_REQUEST, "InvalidReadQuery"));
    }
    let turn = pages.turn(q.since).await?;
    tokio::task::spawn_blocking(move || {
        let _turn = turn;
        let mut reader = pages.reader()?;
        reader.load(&pages, q.since, limit, version(&headers))?;
        let answer = if method == Method::GET {
            encode::finish(&headers, &reader.body, &mut reader.gzip)?
        } else {
            ([("content-type", "application/json")], reader.body.clone()).into_response()
        };
        // One that failed is closed instead.
        pages.put_back(reader)?;
        Ok(answer)
    })
    .await
    .map_err(internal)?
}

fn placeholders(n: usize) -> String {
    std::iter::repeat_n("?", n).collect::<Vec<_>>().join(",")
}

/// Episodes of one page as JSON, in the order they were read.
struct Episodes<'a> {
    json: &'a mut Vec<u8>,
    version: i64,
    /// Where each wanted Episode is in `json`. Empty until it is found.
    places: Vec<Range<usize>>,
    podcasts: BTreeSet<String>,
}

impl Episodes<'_> {
    /// Append the Episode in `r`, the same bytes that serializing `Episode` gives.
    fn add(&mut self, r: &Row, place: usize) -> Result<()> {
        let start = self.json.len();
        let out = &mut *self.json;
        let name = |out: &mut Vec<u8>, name: &str| out.extend_from_slice(name.as_bytes());
        let string = |out: &mut Vec<u8>, i: usize| -> Result<()> {
            encode::text(out, text(r, i)?);
            Ok(())
        };
        let optional = |out: &mut Vec<u8>, i: usize| -> Result<()> {
            match r.get_ref(i)?.data_type() {
                rusqlite::types::Type::Null => out.extend_from_slice(b"null"),
                _ => encode::text(out, text(r, i)?),
            }
            Ok(())
        };
        name(out, "{\"id\":");
        string(out, 0)?;
        name(out, ",\"subscriptionId\":");
        string(out, 1)?;
        name(out, ",\"guid\":");
        string(out, 2)?;
        name(out, ",\"title\":");
        string(out, 3)?;
        name(out, ",\"description\":");
        string(out, 4)?;
        name(out, ",\"published\":");
        serde_json::to_writer(&mut *out, &r.get::<_, i64>(5)?)?;
        name(out, ",\"duration\":");
        serde_json::to_writer(&mut *out, &r.get::<_, Option<f64>>(6)?)?;
        name(out, ",\"audioUrl\":");
        string(out, 7)?;
        if self.version >= 6 {
            name(out, ",\"websiteUrl\":");
            optional(out, 9)?;
        }
        name(out, ",\"artwork\":");
        if r.get_ref(8)?.data_type() == rusqlite::types::Type::Null {
            name(out, "null");
        } else {
            name(out, "{\"url\":");
            string(out, 8)?;
            out.push(b'}');
        }
        name(out, ",\"chapters\":");
        match text(r, 10)? {
            "[]" => name(out, "[]"),
            chapters => {
                serde_json::to_writer(&mut *out, &serde_json::from_str::<Vec<Chapter>>(chapters)?)?
            }
        }
        name(out, ",\"audioUpdatedAt\":");
        serde_json::to_writer(&mut *out, &r.get::<_, Option<i64>>(11)?)?;
        out.push(b'}');
        self.places[place] = start..self.json.len();
        if self.version >= 7 {
            let podcast = text(r, 1)?;
            if !self.podcasts.contains(podcast) {
                self.podcasts.insert(podcast.into());
            }
        }
        Ok(())
    }
}

fn text<'a>(r: &'a Row, i: usize) -> Result<&'a str> {
    let value = r.get_ref(i)?;
    value
        .as_str()
        .map_err(|e| internal(format!("Episode column {i}: {e}")))
}

/// Where rows are stored: ranges of rowids that hold the Episodes in `ids` and few others.
///
/// Episodes are mostly stored in the order they entered the change log, so looking up the first and
/// the last of a stretch tells where all of it is. A stretch that is spread out is halved.
fn stretches(db: &Connection, ids: &[&str]) -> Result<Vec<RangeInclusive<i64>>> {
    let mut lookup = db.prepare_cached("SELECT rowid FROM episode WHERE id=?")?;
    let mut find = |i: usize| -> Result<Option<i64>> {
        Ok(lookup.query_row([ids[i]], |r| r.get(0)).optional()?)
    };
    let mut found = vec![];
    let mut todo = vec![(0..ids.len(), None, None)];
    while let Some((mut part, mut first, mut last)) = todo.pop() {
        // Deleted Episodes are in the log too.
        while first.is_none() && !part.is_empty() {
            first = find(part.start)?;
            part.start += usize::from(first.is_none());
        }
        if part.len() == 1 {
            last = first;
        }
        while last.is_none() && !part.is_empty() {
            last = find(part.end - 1)?;
            part.end -= usize::from(last.is_none());
        }
        let (Some(from), Some(to)) = (first, last) else {
            continue;
        };
        let count = part.len() as i64;
        if from <= to && to.saturating_sub(from) < count + count / 4 {
            found.push(from..=to);
        } else {
            let middle = part.start + part.len() / 2;
            todo.push((part.start..middle, first, None));
            todo.push((middle..part.end, None, last));
        }
    }
    found.sort_unstable_by_key(|rows| *rows.start());
    Ok(found)
}

impl Reader {
    /// Whether `sql`, a lookup of `ids`, gives them back sorted. It does unless the table is so small
    /// that SQLite reads all of it.
    fn sorts(&mut self, sql: &str, ids: &[&str]) -> Result<bool> {
        if let Some(known) = self.ordered.get(&ids.len()) {
            return Ok(*known);
        }
        let plan: String = self
            .db
            .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))?
            .query_row(params_from_iter(ids), |r| r.get(3))?;
        let sorts = plan.contains("sqlite_autoindex_episode_1 (id=?)");
        self.ordered.insert(ids.len(), sorts);
        Ok(sorts)
    }

    /// Put the page after `since` in `body`.
    fn load(&mut self, pages: &Pages, since: i64, limit: i64, version: i64) -> Result<()> {
        let mut entries = vec![];
        self.rows.clear();
        self.body.clear();
        // One snapshot for the whole page.
        self.db.execute_batch("BEGIN")?;
        {
            let mut log = self.db.prepare_cached(
                "SELECT seq,kind,row_id FROM catalogue_change WHERE seq>? ORDER BY seq LIMIT ?",
            )?;
            let mut rows = log.query([since, limit + 1])?;
            while let Some(r) = rows.next()? {
                let podcast = r.get_ref(1)?.as_str().map_err(internal)? == "subscription";
                entries.push((r.get::<_, i64>(0)?, podcast, r.get::<_, String>(2)?));
            }
        }
        let more = entries.len() > limit as usize;
        entries.truncate(limit as usize);
        let cursor = entries.last().map_or(since, |e| e.0);
        let changed: BTreeSet<&str> = entries.iter().filter(|e| e.1).map(|e| &*e.2).collect();
        let ids: Vec<&str> = entries.iter().filter(|e| !e.1).map(|e| &*e.2).collect();

        let mut json = std::mem::take(&mut self.rows);
        let mut episodes = Episodes {
            json: &mut json,
            version,
            places: vec![0..0; ids.len()],
            podcasts: changed.iter().map(|id| (*id).to_owned()).collect(),
        };
        if !ids.is_empty() {
            let sql = format!(
                "SELECT {EPISODE_COLUMNS} FROM episode WHERE id IN ({})",
                placeholders(ids.len())
            );
            if ids.len() >= MANY && self.sorts(&sql, &ids)? {
                self.stored_order(pages, &ids, &mut episodes)?;
            } else {
                let mut query = self.db.prepare_cached(&sql)?;
                let mut rows = query.query(params_from_iter(&ids))?;
                let mut n = 0;
                while let Some(r) = rows.next()? {
                    episodes.add(r, n)?;
                    n += 1;
                }
            }
        }
        let Episodes {
            places, podcasts, ..
        } = episodes;

        let mut head = Head {
            cursor,
            more,
            subscriptions: vec![],
            referenced_subscriptions: (version >= 7).then(Vec::new),
        };
        if !podcasts.is_empty() {
            let mut query = self.db.prepare_cached(&format!(
                "SELECT id, feed_url, title, author, description, artwork_url, website_url,
                subscribed_at, unsubscribed_at, played_threshold, playback_settings FROM subscription
                WHERE id IN ({})",
                placeholders(podcasts.len())
            ))?;
            let mut rows = query.query(params_from_iter(podcasts))?;
            while let Some(r) = rows.next()? {
                let sub = Subscription {
                    id: r.get(0)?,
                    feed_url: r.get(1)?,
                    title: r.get(2)?,
                    author: r.get(3)?,
                    description: r.get(4)?,
                    artwork: r.get::<_, Option<String>>(5)?.map(|url| Artwork { url }),
                    website_url: (version >= 6).then_some(r.get(6)?),
                    subscribed_at: r.get(7)?,
                    unsubscribed_at: r.get(8)?,
                    played_threshold: r.get(9)?,
                    playback_settings: serde_json::from_str(&r.get::<_, String>(10)?)?,
                };
                if changed.contains(&*sub.id) {
                    head.subscriptions.push(sub);
                } else if let Some(others) = &mut head.referenced_subscriptions {
                    others.push(sub);
                }
            }
        }
        self.db.execute_batch("COMMIT")?;

        serde_json::to_writer(&mut self.body, &head)?;
        self.body.pop();
        self.body.extend_from_slice(b",\"episodes\":[");
        let mut separate = false;
        for place in places.into_iter().filter(|place| !place.is_empty()) {
            if std::mem::replace(&mut separate, true) {
                self.body.push(b',');
            }
            self.body.extend_from_slice(&json[place]);
        }
        self.body.extend_from_slice(b"]}");
        self.rows = json;
        Ok(())
    }

    /// Read the Episodes in `ids` in the order they are stored in, and place them in that of the ids.
    fn stored_order(&self, pages: &Pages, ids: &[&str], episodes: &mut Episodes) -> Result<()> {
        let mut sorted: Vec<usize> = (0..ids.len()).collect();
        sorted.sort_unstable_by_key(|i| ids[*i]);
        let mut place = vec![0; ids.len()];
        for (rank, i) in sorted.into_iter().enumerate() {
            place[i] = rank;
        }
        let by_id: HashMap<&str, usize> = ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();

        let mut query = self.db.prepare_cached(&format!(
            "SELECT {EPISODE_COLUMNS} FROM episode WHERE rowid BETWEEN ? AND ?"
        ))?;
        let mut next = 0;
        let mut read = |parts: &[RangeInclusive<i64>], episodes: &mut Episodes| -> Result<()> {
            if let Some(leaves) = pages.leaves(&self.db) {
                leaves.fetch(parts);
            }
            for part in parts {
                let mut rows = query.query([part.start(), part.end()])?;
                while let Some(r) = rows.next()? {
                    let id = text(r, 0)?;
                    // Usually the one after the last.
                    let found = if ids.get(next).is_some_and(|next| *next == id) {
                        Some(next)
                    } else {
                        by_id.get(id).copied()
                    };
                    if let Some(i) = found {
                        next = i + 1;
                        // Stretches can overlap.
                        if episodes.places[place[i]].is_empty() {
                            episodes.add(r, place[i])?;
                        }
                    }
                }
            }
            Ok(())
        };
        read(&stretches(&self.db, ids)?, episodes)?;
        // Episodes stored away from their neighbours in the log. Those that are gone stay missing.
        let away: Vec<&str> = (0..ids.len())
            .filter(|i| episodes.places[place[*i]].is_empty())
            .map(|i| ids[i])
            .collect();
        let mut lookup = self
            .db
            .prepare_cached("SELECT rowid FROM episode WHERE id=?")?;
        let mut parts = vec![];
        for id in away {
            if let Some(row) = lookup.query_row([id], |r| r.get::<_, i64>(0)).optional()? {
                parts.push(row..=row);
            }
        }
        parts.sort_unstable_by_key(|rows| *rows.start());
        read(&parts, episodes)
    }
}

#[cfg(test)]
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use super::*;
    use podlist_core::domain::types::Episode;

    /// The same page from one plain query, serialized by serde.
    fn plain(db: &Connection, since: i64, limit: i64, v: i64) -> Value {
        let list = |sql: &str, ids: &[String]| -> Vec<Value> {
            let sql = sql.replace("?", &placeholders(ids.len()));
            let mut query = db.prepare(&sql).unwrap();
            let names: Vec<String> = query.column_names().map(Into::into).collect();
            let row = |r: &Row| {
                let cells = names.iter().enumerate().map(|(i, name)| {
                    let value = match r.get_ref(i).unwrap() {
                        rusqlite::types::ValueRef::Null => Value::Null,
                        rusqlite::types::ValueRef::Integer(n) => n.into(),
                        rusqlite::types::ValueRef::Real(n) => n.into(),
                        cell => cell.as_str().unwrap().into(),
                    };
                    (name.clone(), value)
                });
                Ok(Value::Object(cells.collect()))
            };
            query
                .query_map(params_from_iter(ids), row)
                .unwrap()
                .map(rusqlite::Result::unwrap)
                .collect()
        };
        let mut log = db
            .prepare(
                "SELECT seq,kind,row_id FROM catalogue_change WHERE seq>? ORDER BY seq LIMIT ?",
            )
            .unwrap()
            .query_map([since, limit + 1], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .unwrap()
            .collect::<rusqlite::Result<Vec<(i64, String, String)>>>()
            .unwrap();
        let more = log.len() > limit as usize;
        log.truncate(limit as usize);
        let of = |kind: &str| -> Vec<String> {
            let rows = log.iter().filter(|e| e.1 == kind);
            rows.map(|e| e.2.clone()).collect()
        };
        let nested = |row: &mut Value, from: &str, to: &str| {
            row[to] = serde_json::from_str(row[from].as_str().unwrap()).unwrap();
        };
        let artwork = |row: &mut Value| {
            let url = row["artworkUrl"].take();
            omit(row, "artworkUrl");
            row["artwork"] = if url.is_null() {
                url
            } else {
                json!({"url":url})
            };
            if v < 6 {
                omit(row, "websiteUrl");
            }
        };
        let mut episodes = list(
            "SELECT id, subscription_id AS subscriptionId, guid, title, description, published, duration,
             audio_url AS audioUrl, artwork_url AS artworkUrl, website_url AS websiteUrl, chapters,
             audio_updated_at AS audioUpdatedAt FROM episode WHERE id IN (?)",
            &of("episode"),
        );
        let mut wanted: BTreeSet<String> = of("subscription").into_iter().collect();
        for row in &mut episodes {
            artwork(row);
            nested(row, "chapters", "chapters");
            // The columns are what the shared type says.
            serde_json::from_value::<Episode>(row.clone()).unwrap();
            if v >= 7 {
                wanted.insert(row["subscriptionId"].as_str().unwrap().into());
            }
        }
        let mut podcasts = list(
            "SELECT id, feed_url AS feedUrl, title, author, description, artwork_url AS artworkUrl,
             website_url AS websiteUrl, subscribed_at AS subscribedAt, unsubscribed_at AS unsubscribedAt,
             played_threshold AS playedThreshold, playback_settings AS playbackSettings
             FROM subscription WHERE id IN (?)",
            &wanted.into_iter().collect::<Vec<_>>(),
        );
        for row in &mut podcasts {
            artwork(row);
            nested(row, "playbackSettings", "playbackSettings");
        }
        let changed = of("subscription");
        let (own, others): (Vec<_>, Vec<_>) = podcasts
            .into_iter()
            .partition(|p| changed.iter().any(|id| p["id"] == **id));
        let mut page = json!({"cursor":log.last().map_or(since,|e|e.0),"more":more,"subscriptions":own,"episodes":episodes});
        if v >= 7 {
            page["referencedSubscriptions"] = others.into();
        }
        // Reading a number back can change its last digit, so do that to both.
        serde_json::from_str(&page.to_string()).unwrap()
    }

    fn library(path: &str, episodes: i64) -> Connection {
        let db = db::open(path).unwrap();
        db.execute_batch("BEGIN").unwrap();
        for s in 0..=episodes / 90 {
            db.execute(
                "INSERT INTO subscription (id, feed_url, title, subscribed_at, website_url, artwork_url)
                 VALUES (?1, ?1, 'S', 1, 'https://s', iif(?2, 'https://i', NULL))",
                rusqlite::params![format!("s{s}"), s % 2],
            )
            .unwrap();
        }
        for i in 0..episodes {
            db.execute(
                "INSERT INTO episode (id, subscription_id, guid, title, description, published, duration, audio_url)
                 VALUES (?1, ?2, ?1, ?3, ?4, ?5, ?6, 'https://audio.invalid/a')",
                rusqlite::params![
                    format!("{:05}", i * 7919 % 99_991),
                    format!("s{}", i / 90),
                    format!("E \"{i}\"\n"),
                    "Notes \\ “é” ".repeat((i % 50) as usize * if i % 77 == 0 { 40 } else { 1 }),
                    i,
                    (i % 7 != 0).then_some(i as f64 / 3.)
                ],
            )
            .unwrap();
        }
        db.execute_batch("COMMIT").unwrap();
        db
    }

    fn compare(path: &str, db: &Connection) -> usize {
        let pages = Pages::new(path);
        let mut count = 0;
        for v in [0, 5, 6, 7, 12] {
            for limit in [1, 63, 64, 500, 2000] {
                let mut since = 0;
                if limit == 1 {
                    since = cursors(db).unwrap().library - 40;
                }
                loop {
                    let mut reader = pages.reader().unwrap();
                    reader.load(&pages, since.max(0), limit, v).unwrap();
                    let page: Value = serde_json::from_slice(&reader.body).unwrap();
                    assert_eq!(page, plain(db, since.max(0), limit, v));
                    since = page["cursor"].as_i64().unwrap();
                    pages.put_back(reader).unwrap();
                    count += 1;
                    if page["more"] != true {
                        break;
                    }
                }
            }
        }
        assert_eq!(pages.idle.lock().unwrap().len(), 1);
        count
    }

    #[test]
    fn pages_match_a_plain_query() {
        let dir = tempfile::tempdir().unwrap();
        for episodes in [0, 1, 70, 700, 3000] {
            let path = dir.path().join(format!("{episodes}.db"));
            let path = path.to_str().unwrap();
            let db = library(path, episodes);
            assert!(compare(path, &db) >= 25);
            // Rows that moved in the log, are gone, came late, or have something in every column.
            db.execute_batch(
                "UPDATE episode SET title='moved' WHERE rowid%5=0;
                 UPDATE episode SET description='again' WHERE rowid%11 IN (3,4,5) AND rowid%2;
                 DELETE FROM episode WHERE rowid%13=0 OR rowid BETWEEN 200 AND 290;
                 UPDATE episode SET artwork_url='https://i/\"', website_url='https://w', audio_updated_at=9,
                   chapters='[{\"title\":\"c\",\"start\":1.5,\"artwork\":{\"url\":\"u\"},\"url\":null}]' WHERE rowid%17=0;
                 INSERT INTO episode(id,subscription_id,guid,title,description,published,audio_url)
                   SELECT 'late-'||id,subscription_id,'late-'||id,'','',5,'a' FROM episode WHERE rowid%19=0;
                 UPDATE subscription SET unsubscribed_at=5, played_threshold=0.5, playback_settings='{\"speed\":2.5}'
                   WHERE rowid%3=0;",
            )
            .unwrap();
            compare(path, &db);
            // With statistics, SQLite may choose to read a small table whole.
            db.execute_batch("ANALYZE").unwrap();
            compare(path, &db);
        }
    }

    #[tokio::test]
    async fn small_pages_need_no_turn() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.db");
        let path = path.to_str().unwrap();
        let high = cursors(&library(path, 300)).unwrap().library;
        let pages = Pages::new(path);
        let page = async |since: i64| {
            let q = Changes { since, limit: None };
            let get = changes(
                State(pages.clone()),
                Method::GET,
                HeaderMap::new(),
                Query(q),
            );
            tokio::time::timeout(Duration::from_millis(200), get).await
        };
        assert!(page(0).await.unwrap().is_ok());
        let count = pages.turns.available_permits() as u32;
        let all = pages.turns.clone().acquire_many_owned(count).await.unwrap();
        assert!(page(high - MANY as i64).await.unwrap().is_ok());
        assert!(page(high).await.unwrap().is_ok());
        assert!(page(high - MANY as i64 - 1).await.is_err());
        drop(all);
        assert!(page(0).await.unwrap().is_ok());
        assert_eq!(pages.turns.available_permits() as u32, count);
    }

    #[test]
    fn stretches_follow_the_log() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.db");
        let db = library(path.to_str().unwrap(), 400);
        let ids: Vec<String> = (0..400)
            .map(|i| format!("{:05}", i * 7919 % 99_991))
            .collect();
        let pick = |rows: &mut dyn Iterator<Item = usize>| {
            let ids: Vec<&str> = rows
                .map(|i| ids.get(i).map_or("gone", |id| &**id))
                .collect();
            stretches(&db, &ids).unwrap()
        };
        assert_eq!(pick(&mut (0..400)), [1..=400]);
        // A few that moved away don't matter, nor do ones that are gone.
        assert_eq!(pick(&mut (0..400).filter(|i| i % 9 != 4)), [1..=400]);
        assert_eq!(pick(&mut [900, 901, 7, 8, 9, 902].into_iter()), [8..=10]);
        assert_eq!(pick(&mut (200..300).chain(0..100)), [1..=100, 201..=300]);
        assert_eq!(
            pick(&mut [5, 300, 100].into_iter()),
            [6..=6, 101..=101, 301..=301]
        );
        assert!(pick(&mut [900].into_iter()).is_empty());
        assert!(pick(&mut std::iter::empty()).is_empty());
    }

    #[test]
    fn a_page_is_one_snapshot_beside_a_writer() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.db");
        let path = path.to_str().unwrap();
        let db = library(path, 900);
        let pages = Pages::new(path);
        let done = std::sync::atomic::AtomicBool::new(false);
        let done = &done;
        std::thread::scope(|scope| {
            scope.spawn(move || {
                // Every Episode and Podcast has the same round in each commit.
                for round in 0..60 {
                    let sql = format!(
                        "BEGIN; UPDATE episode SET guid='{round}-'||id, title='{round}';
                         UPDATE subscription SET title='{round}'; COMMIT;"
                    );
                    db.execute_batch(&sql).unwrap();
                }
                done.store(true, std::sync::atomic::Ordering::Release);
            });
            let mut reader = pages.reader().unwrap();
            while !done.load(std::sync::atomic::Ordering::Acquire) {
                reader.load(&pages, 0, 500, 12).unwrap();
                let page: Value = serde_json::from_slice(&reader.body).unwrap();
                let mut titles = BTreeSet::new();
                for list in ["subscriptions", "referencedSubscriptions", "episodes"] {
                    for row in page[list].as_array().unwrap() {
                        titles.insert(row["title"].as_str().unwrap().to_owned());
                    }
                }
                let first = page["episodes"][0]["title"].as_str().unwrap();
                assert!(titles.len() == 1 || first.starts_with('E'), "{titles:?}");
            }
        });
    }
}
