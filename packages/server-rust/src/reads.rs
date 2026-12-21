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
    if !(1..=200).contains(&size) {
        return Err(invalid_query());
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
                    "SELECT id,NULL FROM episode ORDER BY id",
                    stat,
                ),
                "podcasts" => (
                    "SELECT count(*) FROM subscription",
                    "SELECT id,title FROM subscription ORDER BY id",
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
                .prepare_cached(&format!("{query} LIMIT ? OFFSET ?"))?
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

const LIST: &str = "SELECT s.id, s.feed_url AS feedUrl, s.title, s.author, s.description,
  s.artwork_url AS artworkUrl, s.unsubscribed_at IS NULL AS subscribed,
  s.played_threshold AS playedThreshold, s.playback_settings AS playbackSettings,
  COALESCE(ec.episodes, 0) AS episodes,
  COALESCE(ec.episodes, 0) - COALESCE(pc.played, 0) AS unplayed
FROM subscription s
LEFT JOIN (
  SELECT subscription_id, count(*) AS episodes
  FROM episode
  GROUP BY subscription_id
) ec ON ec.subscription_id = s.id
LEFT JOIN (
  SELECT e.subscription_id, count(*) AS played
  FROM episode_state st
  JOIN episode e ON e.id = st.episode_id
  WHERE st.played_at IS NOT NULL
  GROUP BY e.subscription_id
) pc ON pc.subscription_id = s.id
WHERE s.unsubscribed_at IS NULL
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
}
