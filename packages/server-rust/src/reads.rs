use super::*;
use axum::extract::Path;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use hmac::{Hmac, Mac};
use podlist_core::domain::{
    types::{PublishedFilter, ViewFilter, ViewSort},
    view_query::{self, CompileOptions, SqlParam, ViewQueryInput},
};
use rusqlite::{OptionalExtension, params_from_iter, types::Value};
use serde::Deserialize;
use sha2::{Digest, Sha256};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Filter {
    filter: ViewFilter,
    sort: ViewSort,
    limit: Option<i64>,
    #[serde(flatten)]
    page: Page,
}
#[derive(Deserialize)]
pub(super) struct Search {
    q: String,
    #[serde(flatten)]
    page: Page,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    page_size: Option<i64>,
    continuation: Option<String>,
    /// Rust server extension: read any page of the current list directly. The
    /// response repeats the offset, so a client can tell when a server that
    /// predates it ignored the field. Clients compare `cursors` between pages.
    offset: Option<i64>,
}

#[derive(Deserialize, Serialize)]
struct Token {
    state: i64,
    library: i64,
    offset: i64,
    now: i64,
    key: String,
}

fn invalid_token() -> Fault {
    Fault(StatusCode::BAD_REQUEST, "InvalidContinuation")
}
fn invalid_query() -> Fault {
    Fault(StatusCode::BAD_REQUEST, "InvalidReadQuery")
}

impl Token {
    fn encode(&self, key: &[u8]) -> Result<String> {
        let body = B64.encode(serde_json::to_vec(self)?);
        let mut mac = Hmac::<Sha256>::new_from_slice(key).map_err(internal)?;
        mac.update(body.as_bytes());
        Ok(format!(
            "{body}.{}",
            B64.encode(mac.finalize().into_bytes())
        ))
    }
    fn decode(token: &str, key: &[u8]) -> Result<Self> {
        if token.len() > 2048 {
            return Err(invalid_token());
        }
        let (body, sig) = token.split_once('.').ok_or_else(invalid_token)?;
        let mut mac = Hmac::<Sha256>::new_from_slice(key).map_err(internal)?;
        mac.update(body.as_bytes());
        mac.verify_slice(&B64.decode(sig).map_err(|_| invalid_token())?)
            .map_err(|_| invalid_token())?;
        serde_json::from_slice(&B64.decode(body).map_err(|_| invalid_token())?)
            .map_err(|_| invalid_token())
    }
}

fn bind(params: Vec<SqlParam>) -> Vec<Value> {
    params
        .into_iter()
        .map(|p| match p {
            SqlParam::Text(s) => Value::Text(s),
            SqlParam::Int(i) => Value::Integer(i),
            SqlParam::Float(f) => Value::Real(f),
        })
        .collect()
}

use axum::extract::Query;
use podlist_core::domain::types::View;
use serde_json::Value as Data;

fn validate(input: &ViewQueryInput, size: i64) -> Result<()> {
    let filter = &input.filter;
    if !(1..=200).contains(&size)
        || input.limit.is_some_and(|n| n < 1)
        || filter.text.as_ref().is_some_and(|q| {
            q.is_empty() || q.encode_utf16().count() > 1024 || q.split_whitespace().count() > 32
        })
        || filter.podcasts.as_ref().is_some_and(|p| {
            !(1..=200).contains(&p.subscription_ids.len())
                || p.subscription_ids
                    .iter()
                    .any(|id| id.is_empty() || id.encode_utf16().count() > 256)
        })
        || filter.min_duration.is_some_and(|v| v < 0.)
        || filter.max_duration.is_some_and(|v| v < 0.)
        || matches!(filter.published,Some(PublishedFilter::LastDays{days}) if !(1..=100_000_000).contains(&days))
    {
        return Err(invalid_query());
    }
    Ok(())
}
fn input(v: &View) -> ViewQueryInput {
    ViewQueryInput {
        filter: v.filter.clone(),
        sort: v.sort,
        limit: v.limit,
    }
}
fn count(db: &Connection, v: &ViewQueryInput, now: i64, all_subscribed: bool) -> Result<i64> {
    validate(v, 100)?;
    let q = view_query::compile_count(
        v,
        now,
        &CompileOptions {
            use_fts5: true,
            all_subscribed,
        },
    );
    Ok(db
        .prepare_cached(&q.sql)?
        .query_row(params_from_iter(bind(q.params)), |r| r.get(0))?)
}
fn all(db: &Connection) -> Result<bool> {
    Ok(db.query_row(
        "SELECT NOT EXISTS(SELECT 1 FROM subscription WHERE unsubscribed_at IS NOT NULL)",
        [],
        |r| r.get(0),
    )?)
}
pub async fn counts(State(app): State<Shared>) -> Result<Response> {
    run(app, |s| {
        let tx = s.db.transaction()?;
        db::refresh(&tx, &mut s.state, &mut s.data_version)?;
        let now = now_ms();
        let shortcut = all(&tx)?;
        let mut counts = Vec::new();
        for v in &s.state.views {
            counts.push(json!({"id":v.id,"count":count(&tx,&input(v),now,shortcut)?}));
        }
        Ok(
            Json(json!({"counts":counts,"cursors":s.announcements.visible(cursors(&tx)?)}))
                .into_response(),
        )
    })
    .await
}
pub async fn filter(
    State(app): State<Shared>,
    headers: HeaderMap,
    Json(v): Json<Data>,
) -> Result<Response> {
    let f: Filter = decode("filter", v)?;
    page(
        app,
        "filter".into(),
        Some(ViewQueryInput {
            filter: f.filter,
            sort: f.sort,
            limit: f.limit,
        }),
        f.page,
        version(&headers),
    )
    .await
}
pub async fn search(
    State(app): State<Shared>,
    headers: HeaderMap,
    Json(v): Json<Data>,
) -> Result<Response> {
    let q: Search = decode("search", v)?;
    page(
        app,
        "search".into(),
        Some(ViewQueryInput {
            filter: ViewFilter {
                text: Some(q.q),
                ..Default::default()
            },
            sort: ViewSort::PublishedDesc,
            limit: None,
        }),
        q.page,
        version(&headers),
    )
    .await
}
pub async fn view(
    State(app): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(p): Query<Page>,
) -> Result<Response> {
    page(app, format!("view:{id}"), None, p, version(&headers)).await
}
pub async fn subscriptions(State(app): State<Shared>, Query(p): Query<Page>) -> Result<Response> {
    page(app, "subscriptions".into(), None, p, 0).await
}
pub async fn stats(
    State(app): State<Shared>,
    Path(kind): Path<String>,
    Query(p): Query<Page>,
) -> Result<Response> {
    if !matches!(kind.as_str(), "podcasts" | "episodes") {
        return Err(invalid_query());
    }
    page(app, kind, None, p, 0).await
}
fn missing() -> Fault {
    Fault(StatusCode::NOT_FOUND, "ReadNotFound")
}
async fn page(
    app: Shared,
    kind: String,
    mut selection: Option<ViewQueryInput>,
    page: Page,
    version: i64,
) -> Result<Response> {
    let size = page.page_size.unwrap_or(100);
    let random = page.offset;
    if !(1..=200).contains(&size)
        || random.is_some_and(|n| !(0..=1 << 40).contains(&n) || page.continuation.is_some())
    {
        return Err(invalid_query());
    }
    if let (Some(offset), Some(_)) = (random, &selection) {
        let input = selection.ok_or_else(invalid_query)?;
        return offset_page(app, input, size, offset).await;
    }
    run(app, move |s| {
        let tx = s.db.transaction()?;
        if let Some(id) = kind.strip_prefix("view:") {
            db::refresh(&tx, &mut s.state, &mut s.data_version)?;
            selection = Some(input(
                s.state
                    .views
                    .iter()
                    .find(|v| v.id == id)
                    .ok_or_else(missing)?,
            ));
        }
        let rev = cursors(&tx)?;
        let key = B64.encode(Sha256::digest(serde_json::to_vec(&(
            &kind,
            selection.as_ref().map(|v| (&v.filter, v.sort, v.limit)),
            size,
        ))?));
        let (offset, now) = if let Some(token) = page.continuation {
            let token = Token::decode(&token, &s.paging_key)?;
            if token.state != rev.state || token.library != rev.library {
                return Err(Fault(StatusCode::CONFLICT, "ReadChanged"));
            }
            if token.key != key {
                return Err(invalid_token());
            }
            (token.offset, token.now)
        } else {
            (
                0,
                if selection.as_ref().is_some_and(|v| {
                    matches!(v.filter.published, Some(PublishedFilter::LastDays { .. }))
                }) {
                    now_ms()
                } else {
                    0
                },
            )
        };

        let days = selection
            .as_ref()
            .and_then(|input| match input.filter.published {
                Some(PublishedFilter::LastDays { days }) => Some(days),
                _ => None,
            });
        let (total, items) = if let Some(input) = selection {
            let total = count(&tx, &input, now, all(&tx)?)?;
            let opts = CompileOptions {
                use_fts5: true,
                all_subscribed: false,
            };
            let query = view_query::compile(&input, now, &opts);
            let mut sql = query.sql;
            if input.limit.is_some() {
                sql = format!("SELECT * FROM ({sql})");
            }
            sql.push_str(" LIMIT ? OFFSET ?");
            let mut params = bind(query.params);
            params.extend([Value::Integer(size), Value::Integer(offset)]);
            let mut items = tx
                .prepare_cached(&sql)?
                .query_map(params_from_iter(params), summary)?
                .collect::<rusqlite::Result<Vec<_>>>()?;

            if version < 9 {
                for i in &mut items {
                    omit(i, "subscriptionId");
                }
            }
            (total, items)
        } else {
            type RowMapper = fn(&rusqlite::Row) -> rusqlite::Result<Data>;
            let (count, query, map): (&str, &str, RowMapper) = match kind.as_str() {
                "episodes" => (
                    "SELECT count(*) FROM episode",
                    "SELECT id,NULL FROM episode ORDER BY id LIMIT ? OFFSET ?",
                    stat,
                ),
                "podcasts" => (
                    "SELECT count(*) FROM subscription",
                    "SELECT id,title FROM subscription ORDER BY id LIMIT ? OFFSET ?",
                    stat,
                ),
                _ => (
                    "SELECT count(*) FROM subscription WHERE unsubscribed_at IS NULL",
                    LIST,
                    detail,
                ),
            };
            let n: i64 = tx.query_row(count, [], |r| r.get(0))?;
            let rows = tx
                .prepare_cached(query)?
                .query_map([size, offset], map)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            (n, rows)
        };
        // Pin relative windows to the last expired episode so an unchanged
        // result also retains its ETag between requests.
        let now = if offset == 0
            && let Some(days) = days
        {
            let window = days * 86_400_000;
            let expired: Option<i64> = tx.query_row(
                "SELECT max(published) FROM episode WHERE published<?",
                [now - window],
                |r| r.get(0),
            )?;
            expired.map_or(0, |p| (p + window + 1).max(0))
        } else {
            now
        };
        tx.commit()?;
        let offset = offset + items.len() as i64;
        let continuation = if offset < total {
            Some(
                Token {
                    key,
                    offset,
                    now,
                    state: rev.state,
                    library: rev.library,
                }
                .encode(&s.paging_key)?,
            )
        } else {
            None
        };
        Ok(Json(json!({
            "items": items,
            "total": total,
            "continuation": continuation,
            "cursors": s.announcements.visible(rev)
        }))
        .into_response())
    })
    .await
}

/// Longer than this and the client has shown something else.
const READ_LIMIT: Duration = Duration::from_secs(8);
static READS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(4);

/// Stops the query when the request ends early, by its limit or by the client.
struct Interrupt(rusqlite::InterruptHandle);
impl Drop for Interrupt {
    fn drop(&mut self) {
        self.0.interrupt();
    }
}

fn busy() -> Fault {
    Fault(StatusCode::SERVICE_UNAVAILABLE, "ReadTimedOut")
}

/// A page read by position. It has its own read-only connection: a search of a very
/// large Library can read the whole of it, and sync shouldn't wait for that.
async fn offset_page(
    app: Shared,
    input: ViewQueryInput,
    size: i64,
    offset: i64,
) -> Result<Response> {
    let read = async {
        let _permit = READS.acquire().await.map_err(internal)?;
        let shared = app.clone();
        let (db, announcements, cached) = query(app.clone(), |s| {
            let path = s.db.path().ok_or_else(|| internal("no database path"))?;
            Ok((
                db::open_read_only(path)?,
                s.announcements.clone(),
                s.page_total.clone(),
            ))
        })
        .await?;
        let _interrupt = Interrupt(db.get_interrupt_handle());
        tokio::task::spawn_blocking(move || {
            let mut db = db;
            let tx = db.transaction()?;
            let rev = cursors(&tx)?;
            let shortcut = all(&tx)?;
            let relative = matches!(
                input.filter.published,
                Some(PublishedFilter::LastDays { .. })
            );
            let now = if relative { now_ms() } else { 0 };
            let key = serde_json::to_string(&(&input.filter, input.sort, input.limit))?;
            // Scrolling reads many pages of one unchanged list. A relative
            // window moves with the clock, so it is always counted again.
            let cached = cached.filter(|(k, state, library, _)| {
                !relative && *k == key && *state == rev.state && *library == rev.library
            });
            let known = cached.as_ref().map(|(.., total)| *total);
            let (total, items) = rows_at(&tx, &input, now, shortcut, size, offset, known)?;
            tx.commit()?;
            if cached.is_none() {
                shared.lock().map_err(internal)?.page_total =
                    Some((key, rev.state, rev.library, total));
            }
            Ok(Json(json!({
                "items": items,
                "total": total,
                "continuation": null,
                "offset": offset,
                "cursors": announcements.visible(rev)
            }))
            .into_response())
        })
        .await
        .map_err(internal)?
    };
    tokio::time::timeout(READ_LIMIT, read)
        .await
        .map_err(|_| busy())?
}

/// One page at any offset, and the list's total unless it is already `known`. Walks
/// IDs, then loads summaries for that page only.
fn rows_at(
    db: &Connection,
    input: &ViewQueryInput,
    now: i64,
    all_subscribed: bool,
    size: i64,
    offset: i64,
    known: Option<i64>,
) -> Result<(i64, Vec<Data>)> {
    validate(input, size)?;
    let query = view_query::compile_page_ids(
        input,
        now,
        &CompileOptions {
            use_fts5: true,
            all_subscribed,
        },
    );
    let mut params = bind(query.params);
    let (total, ids) = if known.is_none() && input.filter.text.is_some() {
        // Matching the text is nearly all of the work, so do it once for both.
        let mut statement = db.prepare_cached(&query.sql)?;
        let mut rows = statement.query(params_from_iter(params))?;
        let (mut total, mut ids) = (0, Vec::new());
        while let Some(row) = rows.next()? {
            if (offset..offset + size).contains(&total) {
                ids.push(row.get::<_, String>(0)?);
            }
            total += 1;
        }
        (total, ids)
    } else {
        let total = match known {
            Some(total) => total,
            None => count(db, input, now, all_subscribed)?,
        };
        params.extend([Value::Integer(size), Value::Integer(offset)]);
        let ids = db
            .prepare_cached(&format!("SELECT * FROM ({}) LIMIT ? OFFSET ?", query.sql))?
            .query_map(params_from_iter(params), |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        (total, ids)
    };
    let mut load = db.prepare_cached(
        "SELECT e.id, e.subscription_id, e.title, e.published, e.duration, e.artwork_url,
            e.website_url, s.title AS podcast, s.artwork_url AS podcast_artwork_url,
            st.played_at, COALESCE(st.starred, 0) AS starred
         FROM episode e JOIN subscription s ON s.id = e.subscription_id
         LEFT JOIN episode_state st ON st.episode_id = e.id WHERE e.id = ?",
    )?;
    let items = ids
        .iter()
        .map(|id| {
            Ok(load.query_row([id], |r| {
                let mut item = summary(r)?;
                item["websiteUrl"] = r.get::<_, Option<String>>("website_url")?.into();
                Ok(item)
            })?)
        })
        .collect::<Result<_>>()?;
    Ok((total, items))
}

fn stat(r: &rusqlite::Row) -> rusqlite::Result<Data> {
    Ok(json!({"id":r.get::<_,String>(0)?,"title":r.get::<_,Option<String>>(1)?}))
}
fn detail(r: &rusqlite::Row) -> rusqlite::Result<Data> {
    let settings: Data =
        serde_json::from_str(&r.get::<_, String>(8)?).map_err(|_| rusqlite::Error::InvalidQuery)?;
    let threshold: Option<f64> = r.get(7)?;
    Ok(json!({
        "id": r.get::<_,String>(0)?,
        "feedUrl": r.get::<_,String>(1)?,
        "title": r.get::<_,String>(2)?,
        "author": r.get::<_,Option<String>>(3)?,
        "description": r.get::<_,Option<String>>(4)?,
        "artworkUrl": r.get::<_,Option<String>>(5)?,
        "subscribed": r.get::<_,bool>(6)?,
        "playedThreshold": threshold,
        "playbackSettings": settings,
        "episodes": r.get::<_,i64>(9)?,
        "unplayed": r.get::<_,i64>(10)?,
        "speed": settings["speed"],
        "customSettings": settings.as_object().map_or(0,|s|s.len())+usize::from(threshold.is_some())
    }))
}
pub async fn subscription(State(app): State<Shared>, Path(id): Path<String>) -> Result<Response> {
    run(app, move |s| {
        Ok(Json(
            s.db.query_row(SINGLE, [id], detail)
                .optional()?
                .ok_or_else(missing)?,
        )
        .into_response())
    })
    .await
}
pub async fn summaries(
    State(app): State<Shared>,
    h: HeaderMap,
    Json(v): Json<Data>,
) -> Result<Response> {
    let body: Data = decode("summaries", v)?;
    run(app, move |s| {
        let sql =
            "SELECT e.id, e.title, s.title, e.duration, e.artwork_url AS artwork_url, s.artwork_url
            AS podcast_artwork_url, e.subscription_id FROM episode e JOIN subscription s ON
            s.id=e.subscription_id WHERE e.id IN(SELECT value FROM json_each(?))";
        let mut items =
            s.db.prepare_cached(sql)?
                .query_map([body["ids"].to_string()], |r| {
                    Ok(json!({
                        "id": r.get::<_,String>(0)?,
                        "title": r.get::<_,String>(1)?,
                        "podcast": r.get::<_,String>(2)?,
                        "duration": r.get::<_,Option<f64>>(3)?,
                        "artworkUrl": artwork(r)?,
                        "subscriptionId": r.get::<_,String>(6)?
                    }))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
        if version(&h) < 11 {
            for i in &mut items {
                omit(i, "subscriptionId");
            }
        }
        Ok(Json(items).into_response())
    })
    .await
}
fn summary(r: &rusqlite::Row<'_>) -> rusqlite::Result<serde_json::Value> {
    Ok(json!({
        "id": r.get::<_, String>("id")?,
        "subscriptionId": r.get::<_, String>("subscription_id")?,
        "title": r.get::<_, String>("title")?,
        "podcast": r.get::<_, String>("podcast")?,
        "published": r.get::<_, i64>("published")?,
        "duration": r.get::<_, Option<f64>>("duration")?,
        "artworkUrl": artwork(r)?,
        "played": r.get::<_, Option<i64>>("played_at")?.is_some(),
        "starred": r.get::<_, bool>("starred")?
    }))
}

fn artwork(row: &rusqlite::Row<'_>) -> rusqlite::Result<Option<String>> {
    Ok(row
        .get::<_, Option<String>>("artwork_url")?
        .or(row.get("podcast_artwork_url")?))
}

pub(super) async fn episode(State(app): State<Shared>, Path(id): Path<String>) -> Result<Response> {
    run(app, move |s| load_episode(&s.db, id)).await
}

fn load_episode(db: &Connection, id: String) -> Result<Response> {
    let mut stmt = db.prepare_cached(
        "SELECT e.id, e.title, e.published, e.duration, e.artwork_url, e.description,
            e.chapters, s.title AS podcast, s.artwork_url AS podcast_artwork_url, e.audio_url,
            e.subscription_id, s.played_threshold, s.playback_settings FROM episode e JOIN
            subscription s ON s.id=e.subscription_id WHERE e.id=?",
    )?;
    let row = stmt
        .query_row([id], |r| {
            let item = json!({
                "id": r.get::<_, String>("id")?,
                "title": r.get::<_, String>("title")?,
                "published": r.get::<_, i64>("published")?,
                "duration": r.get::<_, Option<f64>>("duration")?,
                "artworkUrl": artwork(r)?,
                "description": r.get::<_, String>("description")?,
                "podcast": r.get::<_, String>("podcast")?,
                "audioUrl": r.get::<_, String>("audio_url")?,
                "subscriptionId": r.get::<_, String>("subscription_id")?,
                "threshold": r.get::<_, Option<f64>>("played_threshold")?
            });
            Ok((
                item,
                r.get::<_, String>("chapters")?,
                r.get::<_, String>("playback_settings")?,
            ))
        })
        .optional()?;
    let (mut item, chapters, settings) = row.ok_or(Fault(StatusCode::NOT_FOUND, "ReadNotFound"))?;
    item["chapters"] = serde_json::from_str(&chapters)?;
    item["override"] = serde_json::from_str(&settings)?;
    Ok(Json(item).into_response())
}

// Read both ends of the episode index with explicit limits. When all
// episodes belong to one show, SQLite can count the whole index and match plays
// by episode ID alone. The join still excludes state for missing episodes.
// If retained plays outnumber the page's episodes, probe by episode instead.
// With multiple shows, grouping plays costs an extra table lookup and sort,
// so switch to probes sooner (the measured crossover is about one third).
const LIST: &str = "WITH page AS (
  SELECT id FROM subscription WHERE unsubscribed_at IS NULL
  ORDER BY title COLLATE NOCASE, id LIMIT ? OFFSET ?
), only_show AS MATERIALIZED (
  SELECT id FROM (SELECT subscription_id AS id FROM episode ORDER BY subscription_id LIMIT 1)
  WHERE id = (SELECT subscription_id FROM episode ORDER BY subscription_id DESC LIMIT 1)
), counts AS MATERIALIZED (
  SELECT p.id, CASE WHEN p.id = (SELECT id FROM only_show)
    THEN (SELECT count(*) FROM episode)
    ELSE (SELECT count(*) FROM episode WHERE subscription_id = p.id)
  END AS episodes
  FROM page p
), sparse_played AS MATERIALIZED (
  SELECT e.subscription_id, count(*) AS played
  FROM episode_state st INDEXED BY episode_state_played
  CROSS JOIN episode e ON e.id = st.episode_id
  WHERE st.played_at IS NOT NULL
  GROUP BY e.subscription_id
)
SELECT s.id, s.feed_url AS feedUrl, s.title, s.author, s.description,
  s.artwork_url AS artworkUrl, s.unsubscribed_at IS NULL AS subscribed,
  s.played_threshold AS playedThreshold, s.playback_settings AS playbackSettings,
  c.episodes, c.episodes - CASE
    WHEN c.episodes = 0 THEN 0
    WHEN EXISTS (
      SELECT 1 FROM episode_state INDEXED BY episode_state_played
      WHERE played_at IS NOT NULL LIMIT 1 OFFSET (
        SELECT coalesce(sum(episodes), 0) /
          CASE WHEN EXISTS (SELECT 1 FROM only_show) THEN 1 ELSE 3 END
        FROM counts
      )
    ) THEN (
      SELECT count(*) FROM episode e
      CROSS JOIN episode_state st INDEXED BY episode_state_played ON st.episode_id = e.id
      WHERE e.subscription_id = s.id AND st.played_at IS NOT NULL
    )
    WHEN c.id = (SELECT id FROM only_show) THEN (
      SELECT count(*) FROM episode_state st INDEXED BY episode_state_played
      CROSS JOIN episode e ON e.id = st.episode_id
      WHERE st.played_at IS NOT NULL
    )
    ELSE coalesce((SELECT played FROM sparse_played WHERE subscription_id = s.id), 0)
  END AS unplayed
FROM counts c JOIN subscription s ON s.id = c.id
ORDER BY s.title COLLATE NOCASE, s.id";

const SINGLE: &str = "SELECT s.id, s.feed_url AS feedUrl, s.title, s.author, s.description,
  s.artwork_url AS artworkUrl, s.unsubscribed_at IS NULL AS subscribed,
  s.played_threshold AS playedThreshold, s.playback_settings AS playbackSettings,
  (SELECT count(*) FROM episode e WHERE e.subscription_id = s.id) AS episodes,
  (SELECT count(*) - count(st.played_at) FROM episode e
    LEFT JOIN episode_state st ON st.episode_id = e.id
    WHERE e.subscription_id = s.id) AS unplayed
FROM subscription s
WHERE s.id = ?";
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subscription_pages_match_details_without_counting_off_page_episodes() {
        let db = db::open(":memory:").unwrap();
        db.execute_batch(
            "INSERT INTO subscription (id, feed_url, title, subscribed_at, unsubscribed_at)
             VALUES ('gone', 'gone', 'A', 1, 2), ('b', 'b', 'SHOW', 1, NULL),
                    ('a', 'a', 'show', 1, NULL), ('empty', 'empty', 'Z', 1, NULL);
             WITH RECURSIVE n(i) AS (VALUES (1) UNION ALL SELECT i+1 FROM n WHERE i < 2000)
             INSERT INTO episode (id, subscription_id, guid, title, description, published, audio_url)
             SELECT 'e'||i, CASE WHEN i <= 3 THEN 'a' ELSE 'b' END, i, 'title', '', i, 'url' FROM n;
             INSERT INTO episode_state (episode_id, played_at, starred)
             VALUES ('e1', 0, 0), ('e2', NULL, 1), ('e4', 1, 0);",
        )
        .unwrap();
        let page = |offset| {
            let mut stmt = db.prepare(LIST).unwrap();
            let rows = stmt
                .query_map([1, offset], detail)
                .unwrap()
                .collect::<rusqlite::Result<Vec<_>>>()
                .unwrap();
            (rows, stmt.get_status(rusqlite::StatementStatus::VmStep))
        };
        // The large show has sparse history. Later it is fully played.
        for dense in [false, true] {
            if dense {
                db.execute_batch(
                    "INSERT OR IGNORE INTO episode_state (episode_id, played_at)
                     SELECT id, 1 FROM episode WHERE subscription_id = 'b';",
                )
                .unwrap();
            }
            for (offset, id) in ["a", "b", "empty"].into_iter().enumerate() {
                let (rows, steps) = page(offset as i64);
                assert_eq!(rows, [db.query_row(SINGLE, [id], detail).unwrap()]);
                if id == "a" {
                    // Fewer VM instructions than there are episodes in the library.
                    assert!(steps < 2000, "small page used {steps} SQLite steps");
                }
            }
            assert!(page(3).0.is_empty());
        }

        // With one show owning every episode, sparse plays and a late empty
        // page should both avoid walking the large show's episodes.
        db.execute_batch(
            "UPDATE episode SET subscription_id = 'b' WHERE subscription_id = 'a';
             DELETE FROM episode_state;
             INSERT INTO episode_state (episode_id, starred) SELECT id, 1 FROM episode;
             ANALYZE;",
        )
        .unwrap();
        for played in [0, 1, 666, 667, 2000] {
            db.execute(
                "UPDATE episode_state SET played_at = 0 WHERE rowid <= ?",
                [played],
            )
            .unwrap();
            let (rows, steps) = page(1);
            assert_eq!(rows[0]["episodes"], 2000);
            assert_eq!(rows[0]["unplayed"], 2000 - played);
            if played <= 1 {
                assert!(steps < 2000, "sparse history used {steps} SQLite steps");
            }
            let (empty, steps) = page(2);
            assert_eq!(empty[0]["unplayed"], 0);
            assert!(steps < 2000, "empty page used {steps} SQLite steps");
        }

        // Most state now belongs to episodes no longer in the catalogue.
        db.execute("DELETE FROM episode WHERE id NOT IN ('e1','e2','e3')", [])
            .unwrap();
        let (rows, steps) = page(1);
        assert_eq!(rows[0]["episodes"], 3);
        assert_eq!(rows[0]["unplayed"], 0);
        assert!(steps < 2000, "retained history used {steps} SQLite steps");
    }

    #[test]
    fn continuation_round_trips_and_expires_on_restart() {
        let original = Token {
            state: 9,
            library: 42,
            offset: 100,
            now: 1_790_000_000_000,
            key: "filter-identity".into(),
        };
        let encoded = original.encode(&[1; 32]).unwrap();
        let actual = Token::decode(&encoded, &[1; 32]).unwrap();
        assert_eq!(actual.key, original.key);
        assert_eq!(actual.offset, original.offset);
        assert_eq!(actual.now, original.now);
        assert_eq!(actual.library, original.library);
        assert_eq!(actual.state, original.state);
        assert!(Token::decode(&encoded, &[2; 32]).is_err());
        assert!(Token::decode("", &[1; 32]).is_err());
    }

    #[tokio::test]
    async fn offset_pages_match_the_continuation_walk() {
        let dir = tempfile::tempdir().unwrap();
        let db = db::open(dir.path().join("library.db").to_str().unwrap()).unwrap();
        db.execute_batch(
            "INSERT INTO subscription (id, feed_url, title, title_folded, subscribed_at, unsubscribed_at, playback_settings)
             VALUES ('a', 'https://feeds.invalid/a', 'Alpha', 'alpha', 1, NULL, '{}'),
                    ('b', 'https://feeds.invalid/b', 'Beta', 'beta', 1, NULL, '{}');",
        )
        .unwrap();
        for i in 0..450 {
            db.execute(
                "INSERT INTO episode (id, subscription_id, guid, title, title_folded, description,
                 description_folded, published, duration, audio_url, website_url)
                 VALUES (?1, ?2, ?1, ?3, ?3, 'notes', 'notes', ?4, ?5, 'https://audio.invalid/a',
                 'https://site.invalid/' || ?1)",
                rusqlite::params![
                    format!("ep-{i:03}"),
                    if i % 3 == 0 { "b" } else { "a" },
                    format!("episode {i} {}", if i % 2 == 0 { "even" } else { "odd" }),
                    // Shared dates exercise the ID tie-break across page edges.
                    i / 7,
                    (i % 11 != 0).then_some(i % 13),
                ],
            )
            .unwrap();
        }
        db.execute_batch(
            "INSERT INTO episode_state VALUES ('ep-004', 5, '{}', 1), ('ep-006', NULL, NULL, 1);",
        )
        .unwrap();
        let state = db::load(&db).unwrap();
        let app: Shared = std::sync::Arc::new(std::sync::Mutex::new(Server {
            db,
            state,
            data_version: 0,
            paging_key: [3; 32],
            announcements: Default::default(),
            page_total: None,
        }));
        let read = async |body: Data| -> std::result::Result<Data, StatusCode> {
            match filter(State(app.clone()), HeaderMap::new(), Json(body)).await {
                Ok(r) => Ok(serde_json::from_slice(
                    &axum::body::to_bytes(r.into_body(), usize::MAX)
                        .await
                        .unwrap(),
                )
                .unwrap()),
                Err(e) => Err(e.0),
            }
        };
        for unsubscribed in [false, true] {
            if unsubscribed {
                app.lock()
                    .unwrap()
                    .db
                    .execute("UPDATE subscription SET unsubscribed_at=2 WHERE id='b'", [])
                    .unwrap();
            }
            for (filter, sort, limit) in [
                (json!({}), "publishedDesc", None),
                (json!({}), "durationAsc", None),
                (json!({"text": "even"}), "publishedAsc", None),
                (
                    json!({"played": "unplayed", "text": "episode"}),
                    "durationDesc",
                    Some(190),
                ),
                (json!({"starred": true}), "publishedDesc", None),
            ] {
                let mut body =
                    json!({"filter": filter, "sort": sort, "limit": limit, "pageSize": 64});
                let mut walked = Vec::new();
                loop {
                    let page = read(body.clone()).await.unwrap();
                    assert!(page.get("offset").is_none());
                    walked.extend(page["items"].as_array().unwrap().clone());
                    if page["continuation"].is_null() {
                        assert_eq!(page["total"], walked.len());
                        break;
                    }
                    body["continuation"] = page["continuation"].clone();
                }
                body.as_object_mut().unwrap().remove("continuation");
                // Read backwards. No page depends on an earlier one.
                for start in (0..walked.len() + 1).step_by(64).rev() {
                    body["offset"] = start.into();
                    let page = read(body.clone()).await.unwrap();
                    assert_eq!(page["offset"], start);
                    assert_eq!(page["total"], walked.len());
                    assert!(page["continuation"].is_null());
                    let rows = page["items"].as_array().unwrap();
                    let end = walked.len().min(start + 64);
                    assert_eq!(rows.len(), end - start);
                    for (row, expected) in rows.iter().zip(&walked[start..end]) {
                        assert_eq!(
                            row["websiteUrl"],
                            format!("https://site.invalid/{}", row["id"].as_str().unwrap())
                        );
                        for (key, value) in expected.as_object().unwrap() {
                            assert_eq!(&row[key], value, "{key}");
                        }
                    }
                }
            }
        }
        for bad in [json!(-1), json!(1.5)] {
            let body = json!({"filter": {}, "sort": "publishedDesc", "limit": null, "offset": bad});
            assert_eq!(read(body).await.unwrap_err(), StatusCode::BAD_REQUEST);
        }
    }
}
