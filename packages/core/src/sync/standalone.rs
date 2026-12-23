//! Standalone feed subscription, conditional polling, podcast directory search,
//! and OPML import/export.

use crate::domain::episode_identity::{
    EpisodeCandidateIndex, EpisodeIdentity, HasEpisodeIdentity, match_episode,
};
use crate::domain::feeds::{
    AppleDirectoryResult, DirectoryPolicy, FeedValidators, conditional_feed_headers,
    feed_poll_decision, normalize_apple_directory_results, parse_feed,
};
use crate::domain::opml::{self, OpmlPodcast};
use crate::domain::types::{Artwork, Episode, Subscription};
use crate::storage::{FeedPollRecord, LocalDatabase, StorageError};
use serde_json::Value;
use std::collections::HashSet;
use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use ureq::Agent;
use url::Url;
use uuid::Uuid;

#[derive(Debug)]
pub enum StandaloneError {
    InvalidUrl(String),
    Network(String),
    Parse(String),
    Storage(StorageError),
}

impl fmt::Display for StandaloneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUrl(m) => write!(f, "Invalid feed URL: {m}"),
            Self::Network(m) => write!(f, "Network error: {m}"),
            Self::Parse(m) => f.write_str(m),
            Self::Storage(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for StandaloneError {}

impl From<StorageError> for StandaloneError {
    fn from(e: StorageError) -> Self {
        Self::Storage(e)
    }
}

impl From<rusqlite::Error> for StandaloneError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Storage(StorageError::Sqlite(e))
    }
}

struct StoredEp {
    id: String,
    guid: String,
    audio_url: String,
    title: String,
    published: i64,
}

impl HasEpisodeIdentity for StoredEp {
    fn guid(&self) -> &str {
        &self.guid
    }
    fn audio_url(&self) -> &str {
        &self.audio_url
    }
    fn title(&self) -> &str {
        &self.title
    }
    fn published(&self) -> i64 {
        self.published
    }
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn feed_agent() -> Agent {
    Agent::config_builder()
        .tls_config(crate::http::tls_config())
        .timeout_global(Some(Duration::from_secs(20)))
        .http_status_as_error(false)
        .build()
        .into()
}

fn validate_feed_url(raw: &str) -> Result<Url, StandaloneError> {
    let parsed = Url::parse(raw.trim()).map_err(|e| StandaloneError::InvalidUrl(e.to_string()))?;
    if !matches!(parsed.scheme(), "http" | "https")
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.host_str().is_none()
    {
        return Err(StandaloneError::InvalidUrl(
            "Feed URL must be HTTP or HTTPS without embedded credentials.".into(),
        ));
    }
    Ok(parsed)
}

/// Subscribe to a podcast RSS feed directly in standalone mode (or re-subscribe).
pub fn subscribe_feed(
    db: &mut LocalDatabase,
    feed_url: &str,
) -> Result<Subscription, StandaloneError> {
    let url = validate_feed_url(feed_url)?;
    db.require_owner()?;
    let canonical = url.as_str().to_string();
    let now = now_millis();

    let existing = db
        .list_subscriptions(true)?
        .into_iter()
        .find(|s| s.feed_url == canonical);
    let sub_id = existing
        .as_ref()
        .map(|s| s.id.clone())
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    let response = feed_agent()
        .get(&canonical)
        .header("User-Agent", "PodList Desktop")
        .call()
        .map_err(|e| StandaloneError::Network(e.to_string()))?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(StandaloneError::Network(format!(
            "Feed returned HTTP {status}"
        )));
    }
    let etag = response
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let last_modified = response
        .headers()
        .get("last-modified")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let xml = response
        .into_body()
        .with_config()
        .limit(32 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| StandaloneError::Network(e.to_string()))?;

    let parsed = parse_feed(&xml).map_err(|e| StandaloneError::Parse(e.0))?;
    let sub = Subscription {
        id: sub_id.clone(),
        feed_url: canonical,
        website_url: Some(parsed.link),
        title: parsed.title,
        author: parsed.author,
        description: parsed.description,
        artwork: parsed.artwork_url.map(|u| Artwork { url: u }),
        subscribed_at: existing.as_ref().map(|s| s.subscribed_at).unwrap_or(now),
        unsubscribed_at: None,
        played_threshold: existing.as_ref().and_then(|s| s.played_threshold),
        playback_settings: existing.map(|s| s.playback_settings).unwrap_or_default(),
    };
    db.upsert_subscriptions(std::slice::from_ref(&sub))?;
    reconcile_feed_episodes(db, &sub_id, &parsed.episodes)?;
    db.save_feed_poll(&FeedPollRecord {
        subscription_id: sub_id,
        checked_at: Some(now),
        failures: 0,
        etag,
        last_modified,
    })?;
    Ok(sub)
}

fn reconcile_feed_episodes(
    db: &mut LocalDatabase,
    subscription_id: &str,
    parsed_episodes: &[crate::domain::feeds::ParsedEpisode],
) -> Result<(), StandaloneError> {
    let stored: Vec<StoredEp> = {
        let mut stmt = db.connection().prepare(
            "SELECT id, guid, audio_url, title, published FROM episode WHERE subscription_id = ?",
        )?;
        let rows = stmt.query_map([subscription_id], |r| {
            Ok(StoredEp {
                id: r.get(0)?,
                guid: r.get(1)?,
                audio_url: r.get(2)?,
                title: r.get(3)?,
                published: r.get(4)?,
            })
        })?;
        rows.collect::<rusqlite::Result<_>>()?
    };

    let incoming_guids: HashSet<String> = parsed_episodes.iter().map(|e| e.guid.clone()).collect();
    let index = EpisodeCandidateIndex::new(&stored);
    let mut claimed: HashSet<String> = HashSet::new();
    let mut to_upsert = Vec::with_capacity(parsed_episodes.len());

    for pe in parsed_episodes {
        let probe = EpisodeIdentity {
            guid: pe.guid.clone(),
            audio_url: pe.audio_url.clone(),
            title: pe.title.clone(),
            published: pe.published,
        };
        let candidates: Vec<&StoredEp> = index
            .candidates(&probe)
            .into_iter()
            .filter(|c| !claimed.contains(&c.id))
            .collect();
        let matched_id =
            match_episode(&probe, candidates, Some(&incoming_guids)).map(|m| m.id.clone());
        let id = match matched_id {
            Some(existing_id) => {
                claimed.insert(existing_id.clone());
                existing_id
            }
            None => Uuid::new_v4().to_string(),
        };
        to_upsert.push(Episode {
            id,
            subscription_id: subscription_id.to_string(),
            guid: pe.guid.clone(),
            title: pe.title.clone(),
            description: pe.description.clone(),
            published: pe.published,
            duration: pe.duration,
            audio_url: pe.audio_url.clone(),
            website_url: Some(pe.link.clone()),
            artwork: pe.artwork_url.clone().map(|u| Artwork { url: u }),
            chapters: Vec::new(),
            audio_updated_at: None,
        });
    }
    db.upsert_episodes(&to_upsert)?;
    Ok(())
}

/// Refresh a single standalone subscription, respecting conditional GET validators.
pub fn refresh_subscription(
    db: &mut LocalDatabase,
    subscription: &Subscription,
    force: bool,
    interval_millis: i64,
) -> Result<bool, StandaloneError> {
    db.require_owner()?;
    let now = now_millis();
    let poll = db
        .get_feed_poll(&subscription.id)?
        .unwrap_or(FeedPollRecord {
            subscription_id: subscription.id.clone(),
            ..Default::default()
        });
    let decision = feed_poll_decision(poll.checked_at, poll.failures, now, interval_millis);
    if !force && !decision.due {
        return Ok(false);
    }

    let validators = FeedValidators {
        etag: poll.etag.clone(),
        last_modified: poll.last_modified.clone(),
    };
    let mut req = feed_agent()
        .get(&subscription.feed_url)
        .header("User-Agent", "PodList Desktop");
    for (k, v) in conditional_feed_headers(Some(&validators)) {
        req = req.header(&k, &v);
    }

    let response = match req.call() {
        Ok(r) => r,
        Err(err) => {
            db.save_feed_poll(&FeedPollRecord {
                subscription_id: subscription.id.clone(),
                checked_at: Some(now),
                failures: poll.failures + 1,
                etag: poll.etag,
                last_modified: poll.last_modified,
            })?;
            return Err(StandaloneError::Network(err.to_string()));
        }
    };

    let status = response.status().as_u16();
    if status == 304 {
        db.save_feed_poll(&FeedPollRecord {
            subscription_id: subscription.id.clone(),
            checked_at: Some(now),
            failures: 0,
            etag: poll.etag,
            last_modified: poll.last_modified,
        })?;
        return Ok(true);
    }
    if !(200..300).contains(&status) {
        db.save_feed_poll(&FeedPollRecord {
            subscription_id: subscription.id.clone(),
            checked_at: Some(now),
            failures: poll.failures + 1,
            etag: poll.etag,
            last_modified: poll.last_modified,
        })?;
        return Err(StandaloneError::Network(format!(
            "Feed returned HTTP {status}"
        )));
    }

    let etag = response
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let last_modified = response
        .headers()
        .get("last-modified")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let xml = response
        .into_body()
        .with_config()
        .limit(32 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| StandaloneError::Network(e.to_string()))?;

    let parsed = parse_feed(&xml).map_err(|e| StandaloneError::Parse(e.0))?;
    let mut updated = subscription.clone();
    updated.title = parsed.title;
    updated.author = parsed.author;
    updated.description = parsed.description;
    updated.artwork = parsed.artwork_url.map(|u| Artwork { url: u });
    updated.website_url = Some(parsed.link);
    db.upsert_subscriptions(&[updated])?;
    reconcile_feed_episodes(db, &subscription.id, &parsed.episodes)?;
    db.save_feed_poll(&FeedPollRecord {
        subscription_id: subscription.id.clone(),
        checked_at: Some(now),
        failures: 0,
        etag,
        last_modified,
    })?;
    Ok(true)
}

/// Refresh every active standalone subscription that is due according to the synced interval.
pub fn refresh_due_feeds(db: &mut LocalDatabase) -> Result<usize, StandaloneError> {
    let state = db.load_state()?;
    let interval_ms = state.feed_refresh_minutes_or_default() * 60_000;
    let subs = db.list_subscriptions(false)?;
    let mut refreshed = 0usize;
    for sub in &subs {
        // One feed's failure doesn't stop the others, but losing the Library does.
        db.require_owner()?;
        if matches!(refresh_subscription(db, sub, false, interval_ms), Ok(true)) {
            refreshed += 1;
        }
    }
    db.require_owner()?;
    Ok(refreshed)
}

/// Search Apple's podcast directory in standalone mode.
pub fn search_directory(query: &str) -> Result<Vec<AppleDirectoryResult>, StandaloneError> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let mut url = Url::parse("https://itunes.apple.com/search")
        .map_err(|e| StandaloneError::InvalidUrl(e.to_string()))?;
    url.query_pairs_mut()
        .append_pair("media", "podcast")
        .append_pair("entity", "podcast")
        .append_pair("limit", "25")
        .append_pair("term", trimmed);
    let text = feed_agent()
        .get(url.as_str())
        .header("User-Agent", "PodList Desktop")
        .call()
        .map_err(|e| StandaloneError::Network(e.to_string()))?
        .into_body()
        .read_to_string()
        .map_err(|e| StandaloneError::Network(e.to_string()))?;
    let json: Value =
        serde_json::from_str(&text).map_err(|e| StandaloneError::Parse(e.to_string()))?;
    let rows = json
        .get("results")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    Ok(normalize_apple_directory_results(
        rows,
        DirectoryPolicy::Standalone,
    ))
}

/// Decode and validate raw OPML bytes into podcast feed candidates.
pub fn import_opml_bytes(bytes: &[u8]) -> Result<Vec<OpmlPodcast>, StandaloneError> {
    let text = opml::decode(bytes).map_err(StandaloneError::Parse)?;
    opml::read(&text).map_err(StandaloneError::Parse)
}

/// Export all active subscriptions in `db` to an OPML 2.0 XML document.
pub fn export_opml(db: &LocalDatabase) -> Result<String, StandaloneError> {
    let subs = db.list_subscriptions(false)?;
    let items: Vec<OpmlPodcast> = subs
        .into_iter()
        .map(|s| OpmlPodcast {
            feed_url: s.feed_url,
            title: s.title,
        })
        .collect();
    Ok(opml::write(&items))
}
