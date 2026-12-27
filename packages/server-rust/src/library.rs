use super::*;
use axum::extract::{Path, Query};
use futures_util::{StreamExt, stream};
use podlist_core::domain::{
    episode_identity::{EpisodeCandidateIndex, EpisodeIdentity, match_episode},
    feeds::{self, FeedValidators, ParsedEpisode, ParsedFeed},
    id3_chapters::kept_artwork,
    opml,
};
use rusqlite::{OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::collections::{HashSet, VecDeque};
use std::time::Instant;
use uuid::Uuid;

pub static HTTP: LazyLock<reqwest::Client> = LazyLock::new(|| client(false));
static DIRECT: LazyLock<reqwest::Client> = LazyLock::new(|| client(true));
fn client(direct: bool) -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent("PodList/0.1 (self-hosted podcast client)")
        .redirect(if direct {
            reqwest::redirect::Policy::none()
        } else {
            reqwest::redirect::Policy::limited(5)
        })
        .timeout(Duration::from_secs(30))
        .build()
        .unwrap()
}
pub async fn bytes(mut r: reqwest::Response, limit: usize) -> Option<Vec<u8>> {
    if !r.status().is_success() || r.content_length().is_some_and(|n| n > limit as u64) {
        return None;
    }
    let mut b = Vec::new();
    while let Some(chunk) = r.chunk().await.ok()? {
        if chunk.len() > limit - b.len() {
            return None;
        }
        b.extend_from_slice(&chunk);
    }
    Some(b)
}
fn feed_error(message: &str) -> Response {
    (
        StatusCode::BAD_GATEWAY,
        Json(json!({"_tag":"FeedFailed","message":message})),
    )
        .into_response()
}
fn missing() -> Fault {
    Fault(StatusCode::NOT_FOUND, "SubscriptionNotFound")
}
fn uid(prefix: &str) -> String {
    format!("{prefix}_{}", Uuid::new_v4())
}
fn sub(r: &rusqlite::Row, v: i64) -> rusqlite::Result<Value> {
    let settings: Value = serde_json::from_str(&r.get::<_, String>("playback_settings")?)
        .map_err(|_| rusqlite::Error::InvalidQuery)?;
    let mut s = json!({"id": r.get::<_,String>("id")?,
        "title": r.get::<_,String>("title")?,
        "feedUrl": r.get::<_,String>("feed_url")?,
        "author": r.get::<_,Option<String>>("author")?,
        "description": r.get::<_,Option<String>>("description")?,
        "artwork": r.get::<_,Option<String>>("artwork_url")?.map(|url|json!({"url": url})),
        "subscribedAt": r.get::<_,i64>("subscribed_at")?,
        "unsubscribedAt": r.get::<_,Option<i64>>("unsubscribed_at")?,
        "playedThreshold": r.get::<_,Option<f64>>("played_threshold")?,
        "playbackSettings": settings});
    if v >= 6 {
        s["websiteUrl"] = json!(r.get::<_, Option<String>>("website_url")?);
    }
    Ok(s)
}
fn by_id(db: &Connection, id: &str, v: i64) -> Result<Value> {
    db.query_row("SELECT * FROM subscription WHERE id=?", [id], |r| sub(r, v))
        .optional()?
        .ok_or_else(missing)
}
pub async fn list(State(app): State<Shared>, h: HeaderMap) -> Result<Response> {
    run(app, move |s| {
        Ok(Json(
            s.db.prepare("SELECT * FROM subscription ORDER BY title")?
                .query_map([], |r| sub(r, version(&h)))?
                .collect::<rusqlite::Result<Vec<_>>>()?,
        )
        .into_response())
    })
    .await
}
pub async fn unsubscribe(
    State(app): State<Shared>,
    Path(id): Path<String>,
    h: HeaderMap,
) -> Result<Response> {
    run(app, move |s| {
        s.db.execute(
            "UPDATE subscription SET unsubscribed_at=coalesce(unsubscribed_at,?) WHERE id=?",
            params![now_ms(), id],
        )?;
        s.announcements.publish(&s.db)?;
        Ok(Json(by_id(&s.db, &id, version(&h))?).into_response())
    })
    .await
}
pub async fn export(State(app): State<Shared>) -> Result<Response> {
    run(app, |s| {
        let sql =
            "SELECT feed_url,title FROM subscription WHERE unsubscribed_at IS NULL ORDER BY title";
        let podcasts =
            s.db.prepare(sql)?
                .query_map([], |r| {
                    Ok(opml::OpmlPodcast {
                        feed_url: r.get(0)?,
                        title: r.get(1)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(([("content-type", "text/x-opml")], opml::write(&podcasts)).into_response())
    })
    .await
}
pub async fn bring(State(app): State<Shared>, Json(body): Json<Value>) -> Result<Response> {
    let body: Value = decode("bring", body)?;
    run(app, move |s| {
        let tx = s.db.transaction()?;
        for row in body["subscriptions"].as_array().ok_or(bad())? {
            tx.prepare_cached(
                "INSERT INTO subscription(id, feed_url, title, title_folded, author, description,
            artwork_url, subscribed_at, unsubscribed_at, played_threshold, playback_settings) VALUES
            (?1, ?2, ?3, fold(?3), ?4, ?5, ?6, ?7, ?8, ?9, ?10) ON CONFLICT(feed_url) DO NOTHING",
            )?
            .execute(params![
                uid("sub"),
                row["feedUrl"].as_str(),
                row["title"].as_str(),
                row["author"].as_str(),
                row["description"].as_str(),
                row["artwork"]["url"].as_str(),
                row["subscribedAt"].as_i64(),
                row["unsubscribedAt"].as_i64(),
                row["playedThreshold"].as_f64(),
                row["playbackSettings"].to_string()
            ])?;
        }
        for row in body["episodes"].as_array().ok_or(bad())? {
            let Some(id) = tx
                .prepare_cached("SELECT id FROM subscription WHERE feed_url=?")?
                .query_row([row["feedUrl"].as_str()], |r| r.get::<_, String>(0))
                .optional()?
            else {
                return Ok((
                    StatusCode::BAD_REQUEST,
                    Json(json!({"_tag":"MissingSubscription","feedUrl":row["feedUrl"]})),
                )
                    .into_response());
            };
            tx.prepare_cached(
                "INSERT INTO episode(id, subscription_id, guid, title, title_folded, description,
            description_folded, published, duration, audio_url, artwork_url, chapters,
            audio_updated_at) VALUES (?1, ?2, ?3, ?4, fold(?4), ?5, fold(?5), ?6, ?7, ?8, ?9, ?10,
            ?11) ON CONFLICT(subscription_id, guid) DO NOTHING",
            )?
            .execute(params![
                uid("ep"),
                id,
                row["guid"].as_str(),
                row["title"].as_str(),
                row["description"].as_str(),
                row["published"].as_i64(),
                row["duration"].as_f64(),
                row["audioUrl"].as_str(),
                row["artwork"]["url"].as_str(),
                row["chapters"].to_string(),
                row["audioUpdatedAt"].as_i64()
            ])?;
        }
        tx.commit()?;
        duration::WAKE.notify_one();
        s.announcements.publish(&s.db)?;
        Ok(StatusCode::NO_CONTENT.into_response())
    })
    .await
}

// Match the server's five-minute LRU windows. Only successful reads enter
// these small, process-local caches. Scheduled checks always revalidate.
struct Cache<T, const N: usize>(Mutex<VecDeque<(String, Instant, T)>>);
impl<T: Clone, const N: usize> Cache<T, N> {
    const fn new() -> Self {
        Self(Mutex::new(VecDeque::new()))
    }
    fn get(&self, key: &str) -> Option<T> {
        let mut entries = self.0.lock().ok()?;
        let i = entries.iter().position(|e| e.0 == key)?;
        let entry = entries.remove(i)?;
        if entry.1.elapsed() >= Duration::from_secs(300) {
            return None;
        }
        let hit = entry.2.clone();
        entries.push_back(entry);
        Some(hit)
    }
    fn put(&self, key: &str, data: T) {
        if let Ok(mut entries) = self.0.lock() {
            entries.retain(|entry| entry.0 != key);
            if entries.len() >= N {
                entries.pop_front();
            }
            entries.push_back((key.into(), Instant::now(), data));
        }
    }
}
static FEEDS: Cache<Fetch, 16> = Cache::new();
static DIRECTORY: Cache<Arc<Value>, 64> = Cache::new();
async fn preview(url: &str) -> std::result::Result<Fetch, String> {
    if let Some(hit) = FEEDS.get(url) {
        return Ok(hit);
    }
    let data = fetch(url, None).await?;
    FEEDS.put(url, data.clone());
    Ok(data)
}

#[derive(Clone)]
struct Fetch {
    feed: Option<Arc<ParsedFeed>>,
    etag: Option<String>,
    modified: Option<String>,
    resolved: Option<String>,
}
async fn fetch(
    url: &str,
    validators: Option<&FeedValidators>,
) -> std::result::Result<Fetch, String> {
    let mut target = reqwest::Url::parse(url).map_err(|_| "Invalid feed URL")?;
    let mut headers = feeds::conditional_feed_headers(validators);
    let mut resolved = None;
    let mut permanent = true;
    for _ in 0..=5 {
        if !matches!(target.scheme(), "http" | "https") {
            return Err("Invalid feed URL".into());
        }
        let mut req = DIRECT
            .get(target.clone())
            .header("accept", "application/rss+xml, application/xml, text/xml");
        for (k, v) in &headers {
            req = req.header(k, v);
        }
        let r = req.send().await.map_err(|_| "Fetch failed")?;
        let status = r.status().as_u16();
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            let location = header(r.headers(), "location");
            if location.is_empty() {
                return Err("Missing redirect location".into());
            }
            let next = target.join(location).map_err(|_| "Invalid feed redirect")?;
            if next.origin() != target.origin() {
                headers.clear();
            }
            permanent &= matches!(status, 301 | 308);
            if permanent {
                resolved = Some(next.to_string())
            }
            target = next;
            continue;
        }
        let field = |name: &str| {
            r.headers()
                .get(name)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned)
        };
        let mut result = Fetch {
            feed: None,
            etag: field("etag"),
            modified: field("last-modified"),
            resolved,
        };
        if status == 304
            && let Some(v) = validators
        {
            result.etag = result.etag.or(v.etag.clone());
            result.modified = result.modified.or(v.last_modified.clone());
            return Ok(result);
        }
        if !r.status().is_success() {
            return Err(format!("Feed answered HTTP {status}"));
        }
        let body = bytes(r, feeds::FEED_SIZE_LIMIT)
            .await
            .ok_or("Feed too large or incomplete")?;
        result.feed = Some(Arc::new(
            tokio::task::spawn_blocking(move || feeds::parse_feed(&String::from_utf8_lossy(&body)))
                .await
                .map_err(|_| "Feed parser failed")?
                .map_err(|e| e.to_string())?,
        ));
        return Ok(result);
    }
    Err("Too many redirects".into())
}
fn add_sub(db: &Connection, url: &str, f: &ParsedFeed, follow: bool) -> Result<String> {
    db.execute(
        "INSERT INTO subscription(id, feed_url, title, title_folded, author, description,
            artwork_url, website_url, subscribed_at, unsubscribed_at) VALUES (?1, ?2, ?3, fold(?3),
            ?4, ?5, ?6, ?7, ?8, ?9) ON CONFLICT(feed_url) DO NOTHING",
        params![
            uid("sub"),
            url,
            f.title,
            f.author,
            f.description,
            f.artwork_url,
            f.link,
            now_ms(),
            (!follow).then(now_ms)
        ],
    )?;
    Ok(
        db.query_row("SELECT id FROM subscription WHERE feed_url=?", [url], |r| {
            r.get(0)
        })?,
    )
}
fn insert(db: &Connection, id: &str, sid: &str, e: &ParsedEpisode) -> Result<()> {
    db.prepare_cached(
        "INSERT INTO episode(id, subscription_id, guid, title, title_folded, description,
            description_folded, published, duration, audio_url, artwork_url, website_url,
            chapters_url) VALUES (?1, ?2, ?3, ?4, fold(?4), ?5, fold(?5), ?6, ?7, ?8, ?9, ?10, ?11)
            ON CONFLICT(subscription_id, guid) DO NOTHING",
    )?
    .execute(params![
        id,
        sid,
        e.guid,
        e.title,
        e.description,
        e.published,
        e.duration.filter(|d| *d > 0.),
        e.audio_url,
        e.artwork_url,
        e.link,
        e.chapters_url
    ])?;
    Ok(())
}
fn store(db: &Connection, id: &str, result: Fetch) -> Result<Value> {
    db.execute(
        "INSERT OR REPLACE INTO feed_state(subscription_id, etag, last_modified, checked_at,
            resolved_url) VALUES (?, ?, ?, ?, ?)",
        params![id, result.etag, result.modified, now_ms(), result.resolved],
    )?;
    let Some(f) = result.feed else {
        return Ok(json!({"_tag":"NotModified"}));
    };
    db.execute(
        "UPDATE subscription SET title=?2, title_folded=fold(?2), author=?3, description=?4,
            artwork_url=?5, website_url=?6 WHERE id=?1 AND (title, author, description, artwork_url,
            website_url) IS NOT (?2, ?3, ?4, ?5, ?6)",
        params![id, f.title, f.author, f.description, f.artwork_url, f.link],
    )?;
    let (added, changed) = reconcile_episodes(db, id, &f.episodes)?;
    if added > 0 || changed > 0 {
        duration::WAKE.notify_one();
    }
    Ok(json!({"_tag":"Updated","added":added,"changed":changed}))
}

const MAX_GUID_PROBES: usize = 128;
const GUID_EXISTS: &str = "SELECT EXISTS(SELECT 1 FROM episode WHERE subscription_id=? AND guid=?)";

fn all_guids_known(db: &Connection, id: &str, episodes: &[ParsedEpisode]) -> Result<bool> {
    if episodes.len() > MAX_GUID_PROBES {
        return Ok(false);
    }
    let mut exists = db.prepare_cached(GUID_EXISTS)?;
    for e in episodes {
        if !exists.query_row([id, &e.guid], |r| r.get::<_, bool>(0))? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn reconcile_episodes(
    db: &Connection,
    id: &str,
    episodes: &[ParsedEpisode],
) -> Result<(usize, usize)> {
    // A cover found inside the audio lasts as long as the chapters found there.
    let artwork = kept_artwork("?9", "(abs(duration-?7)>30) IS NOT TRUE");
    let update = format!(
        "UPDATE episode SET guid=?3, title=?4, title_folded=fold(?4), description=?5,
            description_folded=fold(?5), published=?6,
            duration=coalesce(?7, CASE WHEN audio_url=?8 THEN duration END), audio_url=?8,
            artwork_url={artwork},
            website_url=?10, chapters_url=?11, audio_updated_at=CASE WHEN abs(duration-?7)>30 THEN
            ?12 ELSE audio_updated_at END, chapters_fetched_at=CASE WHEN abs(duration-?7)>30 OR
            chapters_url IS NOT ?11 THEN NULL ELSE chapters_fetched_at END WHERE subscription_id=?1
            AND guid=?2 AND (guid, title, description, published, duration, audio_url, artwork_url,
            website_url, chapters_url) IS NOT (?3, ?4, ?5, ?6,
            coalesce(?7, CASE WHEN audio_url=?8 THEN duration END), ?8, {artwork}, ?10, ?11)"
    );
    let mut update = db.prepare_cached(&update)?;
    let mut update_episode = |guid: &str, e: &ParsedEpisode| {
        update.execute(params![
            id,
            guid,
            e.guid,
            e.title,
            e.description,
            e.published,
            e.duration.filter(|d| *d > 0.),
            e.audio_url,
            e.artwork_url,
            e.link,
            e.chapters_url,
            now_ms()
        ])
    };

    // Exact GUIDs always win. Check the whole page before writing so a miss
    // still reconciles against the original archive, including ambiguous matches.
    let mut changed = 0;
    if all_guids_known(db, id, episodes)? {
        for e in episodes {
            changed += update_episode(&e.guid, e)?;
        }
        return Ok((0, changed));
    }

    let existing = db
        .prepare("SELECT guid,audio_url,title,published FROM episode WHERE subscription_id=?")?
        .query_map([id], |r| {
            Ok(EpisodeIdentity {
                guid: r.get(0)?,
                audio_url: r.get(1)?,
                title: r.get(2)?,
                published: r.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let index = EpisodeCandidateIndex::new(&existing);
    let mut guids: HashSet<String> = episodes.iter().map(|e| e.guid.clone()).collect();
    let mut added = 0;
    for e in episodes {
        let incoming = EpisodeIdentity {
            guid: e.guid.clone(),
            audio_url: e.audio_url.clone(),
            title: e.title.clone(),
            published: e.published,
        };
        let old = match_episode(&incoming, index.candidates(&incoming), Some(&guids));
        let guid = old.map_or(&e.guid, |o| &o.guid);
        if old.is_none()
            && !db
                .prepare_cached(GUID_EXISTS)?
                .query_row([id, guid], |r| r.get::<_, bool>(0))?
        {
            let mut key = format!(
                "ep_{:.24}",
                format!("{:x}", Sha256::digest(format!("{id}\n{guid}")))
            );
            if db
                .prepare_cached("SELECT EXISTS(SELECT 1 FROM episode WHERE id=?)")?
                .query_row([&key], |r| r.get::<_, bool>(0))?
            {
                key = uid("ep");
            }
            insert(db, &key, id, e)?;
            added += 1;
        } else {
            guids.insert(guid.clone());
            changed += update_episode(guid, e)?;
        }
    }
    Ok((added, changed))
}

pub async fn read(h: HeaderMap, Json(body): Json<Value>) -> Result<Response> {
    let b: Value = decode("podcast", body)?;
    match preview(b["feedUrl"].as_str().ok_or(bad())?).await {
        Err(e) => Ok(feed_error(&e)),
        Ok(result) => {
            let mut data = serde_json::to_value(result.feed.as_deref().ok_or(bad())?)?;
            if version(&h) < 6 {
                omit(&mut data, "link");
                for ep in data["episodes"].as_array_mut().ok_or(bad())? {
                    omit(ep, "link");
                }
            }
            Ok(Json(data).into_response())
        }
    }
}
pub async fn episode(State(app): State<Shared>, Json(body): Json<Value>) -> Result<Response> {
    let b: Value = decode("episode", body)?;
    let url = b["feedUrl"].as_str().ok_or(bad())?.to_owned();
    let guid = b["guid"].as_str().ok_or(bad())?.to_owned();
    let lookup = |db: &Connection, u: &str, g: &str| -> Result<Option<Value>> {
        let sql = "SELECT subscription_id, e.id FROM episode e JOIN subscription s ON
            s.id=e.subscription_id WHERE s.feed_url=? AND e.guid=?";
        Ok(db.query_row(sql, [u, g], |r| Ok(json!({"subscriptionId":r.get::<_,String>(0)?,"episodeId":r.get::<_,String>(1)?}))).optional()?)
    };
    let (u, g) = (url.clone(), guid.clone());
    if let Some(found) = query(app.clone(), move |s| lookup(&s.db, &u, &g)).await? {
        return Ok(Json(found).into_response());
    }
    let f = match preview(&url).await {
        Ok(r) => r.feed.ok_or(bad())?,
        Err(e) => return Ok(feed_error(&e)),
    };
    run(app, move |s| {
        let Some(e) = f.episodes.iter().find(|e| e.guid == guid) else {
            return Ok(feed_error("Episode is no longer in this feed"));
        };
        let tx = s.db.transaction()?;
        let id = add_sub(&tx, &url, &f, false)?;
        insert(&tx, &uid("ep"), &id, e)?;
        let found = lookup(&tx, &url, &guid)?.ok_or(bad())?;
        tx.commit()?;
        s.announcements.publish(&s.db)?;
        Ok(Json(found).into_response())
    })
    .await
}

// Striped locks bound memory even if a caller submits many distinct URLs.
static LOCKS: LazyLock<Vec<tokio::sync::Mutex<()>>> =
    LazyLock::new(|| (0..256).map(|_| tokio::sync::Mutex::new(())).collect());
pub async fn lock(key: &str) -> tokio::sync::MutexGuard<'static, ()> {
    LOCKS[Sha256::digest(key)[0] as usize].lock().await
}
async fn follow(app: Shared, url: String, v: i64) -> Result<std::result::Result<Value, String>> {
    let _lock = lock(&url).await;
    let u = url.clone();
    if let Some(row) = query(app.clone(), move |s| {
        let existing =
            s.db.query_row(
                "SELECT id FROM subscription WHERE feed_url=? AND (unsubscribed_at IS NULL OR
            EXISTS(SELECT 1 FROM feed_state WHERE subscription_id=subscription.id))",
                [u],
                |r| r.get::<_, String>(0),
            )
            .optional()?;
        if let Some(id) = existing {
            s.db.execute(
                "UPDATE subscription SET unsubscribed_at=NULL WHERE id=?",
                [&id],
            )?;
            s.announcements.publish(&s.db)?;
            return Ok(Some(by_id(&s.db, &id, v)?));
        }
        Ok(None)
    })
    .await?
    {
        return Ok(Ok(row));
    }
    let result = match preview(&url).await {
        Ok(r) => r,
        Err(e) => return Ok(Err(e)),
    };
    query(app, move |s| {
        let tx = s.db.transaction()?;
        let id = add_sub(&tx, &url, result.feed.as_ref().ok_or(bad())?, true)?;
        let sql = "UPDATE subscription SET unsubscribed_at=NULL WHERE id=? AND unsubscribed_at IS NOT NULL";
        tx.execute(sql, [&id])?;
        store(&tx, &id, result)?;
        let row = by_id(&tx, &id, v)?;
        tx.commit()?;
        s.announcements.publish(&s.db)?;
        Ok(Ok(row))
    })
    .await
}
pub async fn subscribe(
    State(app): State<Shared>,
    h: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Response> {
    let b: Value = decode("podcast", body)?;
    Ok(
        match follow(app, b["feedUrl"].as_str().ok_or(bad())?.into(), version(&h)).await? {
            Ok(r) => Json(r).into_response(),
            Err(e) => feed_error(&e),
        },
    )
}
pub async fn import(State(app): State<Shared>, Json(body): Json<Value>) -> Result<Response> {
    let b: Value = decode("import", body)?;
    let xml = b["opml"].as_str().ok_or(bad())?;
    let feeds = match opml::read(xml) {
        Ok(f) => f,
        Err(e) => {
            return Ok((
                StatusCode::BAD_REQUEST,
                Json(json!({"_tag":"InvalidOpml","message":e})),
            )
                .into_response());
        }
    };
    let known = query(app.clone(), |s| {
        Ok(s.db
            .prepare("SELECT feed_url FROM subscription WHERE unsubscribed_at IS NULL")?
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<HashSet<_>>>()?)
    })
    .await?;
    let total = feeds.len();
    let results = stream::iter(feeds.into_iter().filter(|f| !known.contains(&f.feed_url)))
        .map(|f| {
            let app = app.clone();
            async move {
                let r = follow(app, f.feed_url.clone(), 12).await;
                (f.feed_url, r)
            }
        })
        .buffered(5)
        .collect::<Vec<_>>()
        .await;
    let already = total - results.len();
    let mut failed = vec![];
    for (url, r) in results {
        if let Err(e) = r? {
            failed.push(json!({"feedUrl":url,"message":e}));
        }
    }
    Ok(Json(
        json!({"added":total-already-failed.len(),"alreadySubscribed":already,"failed":failed}),
    )
    .into_response())
}

async fn check(app: Shared, id: String, force: bool, manual: bool) -> Result<Value> {
    let _lock = lock(&id).await;
    let key = id.clone();
    let (url, active, checked, failures, validators, resolved, interval) = query(app.clone(), move |s| {
        db::refresh(&s.db, &mut s.state, &mut s.data_version)?;
        let sql = "SELECT s.feed_url, s.unsubscribed_at IS NULL, f.checked_at, coalesce(f.failures, 0),
            f.etag, f.last_modified, f.resolved_url FROM subscription s LEFT JOIN feed_state f ON
            s.id=f.subscription_id WHERE s.id=?";
        s.db.query_row(sql, [key], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?, r.get::<_, Option<i64>>(2)?, r.get::<_, i64>(3)?, FeedValidators { etag: r.get(4)?, last_modified: r.get(5)? }, r.get::<_, Option<String>>(6)?, s.state.feed_refresh_minutes_or_default() * 60000))
        })
        .optional()?
        .ok_or_else(missing)
    })
    .await?;
    if let Some(t) = checked
        && (!active
            || (!force && !feeds::feed_poll_decision(checked, failures, now_ms(), interval).due))
    {
        return Ok(json!({"_tag":"NotDue","checkedAt":t}));
    }
    if !active {
        return Err(missing());
    }
    let result = fetch(resolved.as_deref().unwrap_or(&url), Some(&validators)).await;
    query(app, move |s| match result {
        Ok(mut data) => {
            data.resolved = data.resolved.or(resolved).filter(|v| v != &url);
            if data.feed.is_some() {
                FEEDS.put(&url, data.clone());
            }
            let tx = s.db.transaction()?;
            let outcome = store(&tx, &id, data)?;
            tx.commit()?;
            if manual {
                s.announcements.publish(&s.db)?;
            }
            Ok(outcome)
        }
        Err(e) => {
            let forget = resolved.is_some() && matches!(e.as_str(), "Feed answered HTTP 404" | "Feed answered HTTP 410");
            let sql = "INSERT INTO feed_state(subscription_id, checked_at, failures, last_error) VALUES(?1,
            ?2, 1, ?3) ON CONFLICT(subscription_id) DO UPDATE SET checked_at=?2,
            failures=failures+1, last_error=?3, resolved_url=iif(?4, NULL, resolved_url),
            etag=iif(?4, NULL, etag), last_modified=iif(?4, NULL, last_modified)";
            s.db.execute(sql, params![id, now_ms(), e, forget])?;
            Ok(json!({"_tag":"FeedFailed","message":e}))
        }
    })
    .await
}
pub async fn refresh(
    State(app): State<Shared>,
    Path(id): Path<String>,
    h: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response> {
    if q.get("force").is_some_and(|x| x != "true") {
        return Err(bad());
    }
    let v = version(&h);
    let mut r = check(app, id, v >= 10 && q.contains_key("force"), true).await?;
    if r["_tag"] == "FeedFailed" {
        return Ok((StatusCode::BAD_GATEWAY, Json(r)).into_response());
    }
    if v < 8 && r["_tag"] == "NotDue" {
        r = json!({"_tag":"NotModified"})
    }
    Ok(Json(r).into_response())
}
async fn sweep(app: Shared, v: i64) -> Result<Value> {
    let _sweep = query(app.clone(), |s| s.announcements.begin(&s.db)).await?;
    let (ids, mut skipped) = query(app.clone(), |s| {
        let mut due = Vec::new();
        let mut skipped = Vec::new();
        let now = now_ms();
        db::refresh(&s.db, &mut s.state, &mut s.data_version)?;
        let interval = s.state.feed_refresh_minutes_or_default() * 60000;
        let sql = "SELECT s.id,f.checked_at,coalesce(f.failures,0) FROM subscription s
                 LEFT JOIN feed_state f ON s.id=f.subscription_id WHERE s.unsubscribed_at IS NULL";
        let mut stmt = s.db.prepare(sql)?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            let id: String = r.get(0)?;
            let checked: Option<i64> = r.get(1)?;
            if feeds::feed_poll_decision(checked, r.get(2)?, now, interval).due {
                due.push(id);
            } else {
                skipped.push(json!({"subscriptionId":id,"checkedAt":checked}));
            }
        }
        Ok((due, skipped))
    })
    .await?;
    let mut results = stream::iter(ids)
        .map(|id| {
            let app = app.clone();
            async move {
                let r = check(app, id.clone(), false, false).await;
                (id, r)
            }
        })
        .buffered(5);
    let (mut updated, mut not_modified, mut failed) = (0, 0, 0);
    while let Some((id, r)) = results.next().await {
        match r {
            Ok(r) if r["_tag"] == "NotDue" => {
                skipped.push(json!({"subscriptionId":id,"checkedAt":r["checkedAt"]}))
            }
            Ok(r) if r["_tag"] == "Updated" => updated += 1,
            Ok(r) if r["_tag"] == "NotModified" => not_modified += 1,
            Err(Fault(StatusCode::NOT_FOUND, _)) => {}
            _ => failed += 1,
        }
    }
    let mut out = json!({
        "checked": updated+not_modified+failed,
        "updated": updated,
        "notModified": not_modified,
        "failed": failed
    });
    if v >= 8 {
        out["skipped"] = Value::Array(skipped);
    }
    Ok(out)
}
pub async fn refresh_all(State(app): State<Shared>, h: HeaderMap) -> Result<Response> {
    Ok(Json(sweep(app, version(&h)).await?).into_response())
}
pub async fn background(app: Shared) {
    loop {
        match sweep(app.clone(), 4).await {
            Ok(summary) => eprintln!("Feed poll {summary}"),
            Err(e) => eprintln!("Feed poll failed {e}"),
        }
        tokio::time::sleep(Duration::from_millis(feeds::POLL_INTERVAL_MILLIS as u64)).await;
    }
}
async fn directory_json(req: reqwest::RequestBuilder) -> Option<Value> {
    let r = req.timeout(Duration::from_secs(10)).send().await.ok()?;
    serde_json::from_slice(&bytes(r, 2 * 1024 * 1024).await?).ok()
}
async fn search(q: &str) -> Option<Value> {
    let url = q.trim();
    if (url.starts_with("https://") || url.starts_with("http://"))
        && !url.contains(char::is_whitespace)
    {
        let f = tokio::time::timeout(Duration::from_secs(10), fetch(url, None))
            .await
            .ok()?
            .ok()?
            .feed?;
        return Some(
            json!([{"feedUrl":url,"title":f.title,"author":f.author,"artworkUrl":f.artwork_url,"source":"feed"}]),
        );
    }
    if let (Some(key), Some(secret)) = (env("PODCASTINDEX_KEY"), env("PODCASTINDEX_SECRET")) {
        let date = (now_ms() / 1000).to_string();
        let auth = format!("{:x}", sha1::Sha1::digest(format!("{key}{secret}{date}")));
        if let Some(data) = directory_json(
            DIRECT
                .get("https://api.podcastindex.org/api/1.0/search/byterm")
                .query(&[("q", q), ("max", "30")])
                .header("x-auth-key", key)
                .header("x-auth-date", date)
                .header("authorization", auth),
        )
        .await
            && let Some(feeds) = data["feeds"].as_array()
        {
            return Some(Value::Array(
                feeds
                    .iter()
                    .filter(|r| r["title"].is_string() && r["url"].is_string())
                    .map(|r| {
                        let field = |k: &str| r[k].as_str().filter(|s| !s.is_empty());
                        json!({
                            "source": "podcastindex",
                            "title": r["title"],
                            "author": field("author"),
                            "feedUrl": r["url"],
                            "artworkUrl": field("artwork").or_else(||field("image"))
                        })
                    })
                    .collect(),
            ));
        }
    }
    Some(json!(apple(q, "30").await?))
}
pub async fn apple(q: &str, limit: &str) -> Option<Vec<feeds::AppleDirectoryResult>> {
    let data = directory_json(
        HTTP.get(
            env("ITUNES_SEARCH_URL").unwrap_or_else(|| "https://itunes.apple.com/search".into()),
        )
        .query(&[
            ("media", "podcast"),
            ("entity", "podcast"),
            ("limit", limit),
            ("term", q),
        ]),
    )
    .await?;
    Some(feeds::normalize_apple_directory_results(
        data["results"].as_array()?,
        feeds::DirectoryPolicy::Server,
    ))
}
pub async fn directory(Query(q): Query<HashMap<String, String>>) -> Result<Response> {
    let q = q.get("q").filter(|s| !s.is_empty()).ok_or(bad())?;
    let trimmed = q.trim();
    let key = if (trimmed.starts_with("https://") || trimmed.starts_with("http://"))
        && !trimmed.contains(char::is_whitespace)
    {
        trimmed.to_owned()
    } else {
        trimmed.to_lowercase()
    };
    if let Some(hit) = DIRECTORY.get(&key) {
        return Ok(Json(hit.as_ref()).into_response());
    }
    let Some(data) = search(q).await else {
        return Ok(Json(json!([])).into_response());
    };
    let data = Arc::new(data);
    DIRECTORY.put(&key, data.clone());
    Ok(Json(data.as_ref()).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn archived_feed() -> (Connection, String, ParsedFeed) {
        let db = db::open(":memory:").unwrap();
        let feed = feeds::parse_feed(
            r#"<rss><channel><title>News</title>
            <item><guid>a</guid><title>Morning</title>
            <enclosure url="https://example.org/a.mp3" type="audio/mpeg" length="42"/></item>
            <item><guid>b</guid><title>Evening</title>
            <enclosure url="https://example.org/b.mp3" type="audio/mpeg" length="42"/></item>
            </channel></rss>"#,
        )
        .unwrap();
        let id = add_sub(&db, "https://example.org/feed", &feed, true).unwrap();
        assert_eq!(
            reconcile_episodes(&db, &id, &feed.episodes).unwrap(),
            (2, 0)
        );
        (db, id, feed)
    }

    #[test]
    fn known_guids_are_scoped_and_bounded_and_duplicates_apply_in_order() {
        let (db, id, feed) = archived_feed();
        let other = add_sub(&db, "https://example.org/other", &feed, true).unwrap();
        let mut page = vec![feed.episodes[0].clone(); MAX_GUID_PROBES + 1];
        assert!(!all_guids_known(&db, &id, &page).unwrap());
        page.pop();
        assert!(all_guids_known(&db, &id, &page).unwrap());
        assert!(!all_guids_known(&db, &other, &page).unwrap());

        page.truncate(2);
        page[0].title = "Temporary edit".into();
        let cursor = cursors(&db).unwrap().library;
        assert_eq!(reconcile_episodes(&db, &id, &page).unwrap(), (0, 2));
        // The second copy restored the title and the omitted episode survived.
        assert_eq!(
            reconcile_episodes(&db, &id, &feed.episodes).unwrap(),
            (0, 0)
        );
        assert_eq!(cursors(&db).unwrap().library, cursor + 2);
    }

    #[test]
    fn late_guid_miss_preserves_identity_and_ambiguous_matches_insert() {
        let (db, id, mut feed) = archived_feed();
        let episode_id = |guid: &str| {
            db.query_row("SELECT id FROM episode WHERE guid=?", [guid], |r| {
                r.get::<_, String>(0)
            })
            .unwrap()
        };
        let original = episode_id(&feed.episodes[1].guid);
        feed.episodes[0].description = "Edited".into();
        feed.episodes[1].guid = "renamed".into();
        assert_eq!(
            reconcile_episodes(&db, &id, &feed.episodes).unwrap(),
            (0, 2)
        );
        assert_eq!(episode_id("renamed"), original);

        // Audio points to one archived row, title and date to the other.
        let mut ambiguous = feed.episodes[0].clone();
        ambiguous.guid = "new".into();
        ambiguous.audio_url = feed.episodes[1].audio_url.clone();
        assert_eq!(reconcile_episodes(&db, &id, &[ambiguous]).unwrap(), (1, 0));
        assert_eq!(episode_id("renamed"), original);
    }

    #[test]
    fn failed_known_page_rolls_back_edits_and_feed_state_before_retry() {
        let (mut db, id, mut feed) = archived_feed();
        for e in &mut feed.episodes {
            e.description = "Edited".into();
        }
        let result = Fetch {
            feed: Some(Arc::new(feed)),
            etag: Some("updated".into()),
            modified: None,
            resolved: None,
        };
        let cursor = cursors(&db).unwrap().library;
        db.execute_batch(
            "CREATE TEMP TRIGGER fail_second BEFORE UPDATE ON episode
             WHEN (SELECT count(*) FROM episode WHERE description='Edited')=1
             BEGIN SELECT RAISE(ABORT, 'second edit'); END;",
        )
        .unwrap();
        let tx = db.transaction().unwrap();
        assert!(store(&tx, &id, result.clone()).is_err());
        tx.rollback().unwrap();
        assert_eq!(cursors(&db).unwrap().library, cursor);
        let states: i64 = db
            .query_row("SELECT count(*) FROM feed_state", [], |r| r.get(0))
            .unwrap();
        assert_eq!(states, 0);
        db.execute_batch("DROP TRIGGER fail_second").unwrap();
        let tx = db.transaction().unwrap();
        assert_eq!(store(&tx, &id, result).unwrap()["changed"], 2);
        tx.commit().unwrap();
    }

    #[test]
    fn refresh_preserves_duration_only_for_the_same_audio() {
        let db = db::open(":memory:").unwrap();
        let url = "https://example.org/podcast.xml";
        let mut feed = feeds::parse_feed(
            r#"<rss><channel><title>Night Service</title><item><guid>1</guid><title>Train</title>
            <enclosure url="https://example.org/train.mp3" type="audio/mpeg" length="30055985"/>
            </item></channel></rss>"#,
        )
        .unwrap();
        let id = add_sub(&db, url, &feed, true).unwrap();
        let refresh = |f: &ParsedFeed| {
            store(
                &db,
                &id,
                Fetch {
                    feed: Some(Arc::new(f.clone())),
                    etag: None,
                    modified: None,
                    resolved: None,
                },
            )
            .unwrap()
        };
        let length = || {
            db.query_row("SELECT duration FROM episode", [], |r| {
                r.get::<_, Option<f64>>(0)
            })
            .unwrap()
        };
        refresh(&feed);
        assert_eq!(length(), None);
        db.execute("UPDATE episode SET duration=3706.704", [])
            .unwrap();
        let cursor = cursors(&db).unwrap().library;
        assert_eq!(refresh(&feed)["changed"], 0);
        assert_eq!(length(), Some(3706.704));
        assert_eq!(cursors(&db).unwrap().library, cursor);
        feed.episodes[0].duration = Some(0.);
        feed.episodes[0].title = "Updated title".into();
        refresh(&feed);
        assert_eq!(length(), Some(3706.704));
        feed.episodes[0].duration = Some(3707.);
        refresh(&feed);
        assert_eq!(length(), Some(3707.));
        let cover = "https://example.org/train.mp3#podlist-picture=20-90";
        let artwork = || {
            db.query_row("SELECT artwork_url FROM episode", [], |r| {
                r.get::<_, Option<String>>(0)
            })
            .unwrap()
        };
        db.execute("UPDATE episode SET artwork_url=?", [cover])
            .unwrap();
        assert_eq!(refresh(&feed)["changed"], 0);
        assert_eq!(artwork().as_deref(), Some(cover), "found in the audio");
        feed.episodes[0].artwork_url = Some("https://example.org/own.jpg".into());
        refresh(&feed);
        assert_eq!(artwork(), feed.episodes[0].artwork_url);
        feed.episodes[0].artwork_url = None;
        refresh(&feed);
        assert_eq!(artwork(), None);
        db.execute("UPDATE episode SET artwork_url=?", [cover])
            .unwrap();
        feed.episodes[0].duration = Some(3000.);
        refresh(&feed);
        assert_eq!(artwork(), None, "another recording");
        feed.episodes[0].audio_url = "https://example.org/replacement.mp3".into();
        feed.episodes[0].duration = None;
        refresh(&feed);
        assert_eq!(length(), None);
    }
}
