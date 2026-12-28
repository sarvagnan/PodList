//! Standalone feed subscription, conditional polling, podcast directory search,
//! and OPML import/export.
//!
//! A publisher can take 20 seconds to answer, and the Library can change meanwhile. A feed job
//! notes what it starts from, asks the publisher without holding the Library, then checks again
//! in the transaction that saves the answer. So a late answer keeps newer edits, never brings
//! back a Podcast removed since, and changes nothing once the Library has another owner.

use crate::domain::episode_identity::{
    EpisodeCandidateIndex, EpisodeIdentity, HasEpisodeIdentity, match_episode,
};
use crate::domain::feeds::{
    AppleDirectoryResult, DirectoryPolicy, FeedValidators, ParsedEpisode, ParsedFeed,
    conditional_feed_headers, feed_poll_decision, normalize_apple_directory_results, parse_feed,
};
use crate::domain::opml::{self, OpmlPodcast};
use crate::domain::types::{Artwork, Chapter, Episode, Subscription};
use crate::storage::{FeedPollRecord, LocalDatabase, StorageError};
use rusqlite::{OptionalExtension, Row};
use serde_json::Value;
use std::borrow::BorrowMut;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use ureq::Agent;
use url::Url;
use uuid::Uuid;

#[derive(Debug)]
pub enum StandaloneError {
    InvalidUrl(String),
    Network(String),
    Parse(String),
    /// Unsubscribed while its feed was being read.
    Removed,
    NotFound,
    /// The feed was read, and has no Episode with the GUID asked for.
    NotInFeed,
    Storage(StorageError),
}

impl fmt::Display for StandaloneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUrl(m) => write!(f, "Invalid feed URL: {m}"),
            Self::Network(m) => write!(f, "Network error: {m}"),
            Self::Parse(m) => f.write_str(m),
            Self::Removed => f.write_str("You unsubscribed while this podcast was being added."),
            Self::NotFound => f.write_str("This podcast isn’t in the Library."),
            Self::NotInFeed => f.write_str("This episode is no longer in the feed."),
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

/// What came of asking for one feed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedRefresh {
    /// The publisher sent the feed, with `added` Episodes that are new here.
    Updated { added: usize },
    /// The publisher says nothing changed.
    NotModified,
    /// It isn't due, or another job read it meanwhile.
    NotDue { checked_at: i64 },
    /// Not subscribed, perhaps only since the publisher was asked. Nothing was saved.
    Gone,
}

/// An Episode as a feed job finds it.
struct StoredEp {
    id: String,
    guid: String,
    audio_url: String,
    title: String,
    published: i64,
    duration: Option<f64>,
    audio_updated_at: Option<i64>,
    chapters: String,
    chapters_url: Option<String>,
}

impl StoredEp {
    const SELECT: &str = "SELECT id, guid, audio_url, title, published, duration,
        audio_updated_at, chapters, chapters_url FROM episode WHERE subscription_id = ?";

    fn read(r: &Row) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            guid: r.get(1)?,
            audio_url: r.get(2)?,
            title: r.get(3)?,
            published: r.get(4)?,
            duration: r.get(5)?,
            audio_updated_at: r.get(6)?,
            chapters: r.get(7)?,
            chapters_url: r.get(8)?,
        })
    }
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

pub(super) fn now_millis() -> i64 {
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

/// The Library as a feed job reaches it: for one short step at a time.
trait Library {
    fn step<T>(
        &mut self,
        work: impl FnOnce(&mut LocalDatabase) -> Result<T, StandaloneError>,
    ) -> Result<T, StandaloneError>;
}

/// A connection of the job's own.
impl Library for &mut LocalDatabase {
    fn step<T>(
        &mut self,
        work: impl FnOnce(&mut LocalDatabase) -> Result<T, StandaloneError>,
    ) -> Result<T, StandaloneError> {
        work(self)
    }
}

/// The connection that edits use too.
impl<D: BorrowMut<LocalDatabase>> Library for &Mutex<D> {
    fn step<T>(
        &mut self,
        work: impl FnOnce(&mut LocalDatabase) -> Result<T, StandaloneError>,
    ) -> Result<T, StandaloneError> {
        let mut db = self
            .lock()
            .map_err(|e| StorageError::Io(std::io::Error::other(e.to_string())))?;
        work((*db).borrow_mut())
    }
}

struct Answer {
    /// `None` if the publisher says nothing changed.
    feed: Option<ParsedFeed>,
    validators: FeedValidators,
}

/// Without `known`, the publisher has to send the whole feed.
fn read_feed(url: &str, known: Option<FeedValidators>) -> Result<Answer, StandaloneError> {
    let network = |e: ureq::Error| StandaloneError::Network(e.to_string());
    let mut request = feed_agent()
        .get(url)
        .header("User-Agent", "PodList Desktop");
    for (name, value) in conditional_feed_headers(known.as_ref()) {
        request = request.header(&name, &value);
    }
    let response = request.call().map_err(network)?;
    let status = response.status().as_u16();
    if let Some(validators) = known.filter(|_| status == 304) {
        return Ok(Answer {
            feed: None,
            validators,
        });
    }
    if !(200..300).contains(&status) {
        return Err(StandaloneError::Network(format!(
            "Feed returned HTTP {status}"
        )));
    }
    let header = |name: &str| {
        let value = response.headers().get(name)?.to_str().ok()?;
        Some(value.to_string())
    };
    let validators = FeedValidators {
        etag: header("etag"),
        last_modified: header("last-modified"),
    };
    let xml = response
        .into_body()
        .with_config()
        .limit(32 * 1024 * 1024)
        .read_to_string()
        .map_err(network)?;
    let feed = parse_feed(&xml).map_err(|e| StandaloneError::Parse(e.0))?;
    Ok(Answer {
        feed: Some(feed),
        validators,
    })
}

/// Read a feed for Add Podcasts without subscribing or saving validators.
#[cfg(feature = "desktop")]
pub(crate) fn preview_feed(raw: &str) -> Result<ParsedFeed, StandaloneError> {
    let url = validate_feed_url(raw)?;
    read_feed(url.as_str(), None)?
        .feed
        .ok_or_else(|| StandaloneError::Network("Missing feed".into()))
}

fn last_check(db: &LocalDatabase, id: &str) -> Result<FeedPollRecord, StorageError> {
    Ok(db.get_feed_poll(id)?.unwrap_or(FeedPollRecord {
        subscription_id: id.to_string(),
        ..Default::default()
    }))
}

/// Another job read this feed since `before`, so an answer asked for earlier may be older.
fn read_since(before: Option<&FeedPollRecord>, now: &FeedPollRecord) -> bool {
    now.checked_at.is_some() && now.failures == 0 && before != Some(now)
}

/// `sub` as its feed describes it now. Its settings stay, and whether it is subscribed.
fn described(sub: Subscription, feed: &ParsedFeed) -> Subscription {
    Subscription {
        website_url: Some(feed.link.clone()),
        title: feed.title.clone(),
        author: feed.author.clone(),
        description: feed.description.clone(),
        artwork: feed.artwork_url.clone().map(|url| Artwork { url }),
        ..sub
    }
}

fn new_podcast(feed_url: String, now: i64) -> Subscription {
    Subscription {
        id: Uuid::new_v4().to_string(),
        feed_url,
        website_url: None,
        title: String::new(),
        author: None,
        description: None,
        artwork: None,
        subscribed_at: now,
        unsubscribed_at: None,
        played_threshold: None,
        playback_settings: Default::default(),
    }
}

/// Call this in the transaction that checked `current`. Its settings stay.
fn save_answer(
    db: &LocalDatabase,
    current: Subscription,
    answer: Answer,
    checked_at: i64,
) -> Result<Subscription, StandaloneError> {
    let sub = match answer.feed {
        None => current,
        Some(feed) => {
            let sub = described(current, &feed);
            let stored = stored_episodes(db, &sub.id)?;
            let items = reconcile_feed_episodes(&stored, &feed.episodes);
            save_items(db, &sub, &items, checked_at)?;
            sub
        }
    };
    db.save_feed_poll(&FeedPollRecord {
        subscription_id: sub.id.clone(),
        checked_at: Some(checked_at),
        failures: 0,
        etag: answer.validators.etag,
        last_modified: answer.validators.last_modified,
    })?;
    Ok(sub)
}

/// Subscribe to a podcast RSS feed directly in standalone mode (or re-subscribe).
pub fn subscribe_feed(
    db: &mut LocalDatabase,
    feed_url: &str,
) -> Result<Subscription, StandaloneError> {
    subscribe(db, feed_url)
}

/// [`subscribe_feed`] without holding `db` while the publisher answers.
pub fn subscribe_feed_with_db_mutex(
    db: &Mutex<LocalDatabase>,
    feed_url: &str,
) -> Result<Subscription, StandaloneError> {
    subscribe(db, feed_url)
}

fn subscribe(mut library: impl Library, feed_url: &str) -> Result<Subscription, StandaloneError> {
    let feed_url = validate_feed_url(feed_url)?.to_string();
    let now = now_millis();
    let (before, checked) = library.step(|db| {
        db.require_owner()?;
        let before = db.subscription_to(&feed_url)?;
        let checked = match &before {
            Some(sub) => Some(last_check(db, &sub.id)?),
            None => None,
        };
        Ok((before, checked))
    })?;
    let answer = read_feed(&feed_url, None)?;
    library.step(|db| {
        db.atomically(|db| {
            let current = db.subscription_to(&feed_url)?;
            let left = |sub: &Option<Subscription>| sub.as_ref().and_then(|s| s.unsubscribed_at);
            if (before.is_some() && current.is_none())
                || (left(&current).is_some() && left(&current) != left(&before))
            {
                return Err(StandaloneError::Removed);
            }
            let sub = Subscription {
                unsubscribed_at: None,
                ..current.unwrap_or_else(|| new_podcast(feed_url, now))
            };
            if read_since(checked.as_ref(), &last_check(db, &sub.id)?) {
                db.write_feed(&sub, &[])?;
                return Ok(sub);
            }
            save_answer(db, sub, answer, now)
        })
    })
}

/// Store the one Episode of a feed that has this GUID, without subscribing, and return its id.
/// `db` isn't held while the publisher answers.
///
/// A Podcast that is new here is stored as unsubscribed. A known one stays subscribed or not, as
/// it is when the feed arrives, and keeps its settings. Its other Episodes and the record of when
/// its feed was checked stay as they are, so the next check still finds what else is new.
pub fn bring_episode_with_db_mutex(
    db: &Mutex<LocalDatabase>,
    feed_url: &str,
    guid: &str,
) -> Result<String, StandaloneError> {
    let mut library = db;
    let address = validate_feed_url(feed_url)?.to_string();
    // A native client may have stored the address as it was typed.
    let podcast = |db: &LocalDatabase| -> Result<Option<Subscription>, StorageError> {
        match db.subscription_to(feed_url)? {
            None => db.subscription_to(&address),
            known => Ok(known),
        }
    };
    let now = now_millis();
    let checked = library.step(|db| {
        db.require_owner()?;
        Ok(match podcast(db)? {
            Some(sub) => Some(last_check(db, &sub.id)?),
            None => None,
        })
    })?;
    let feed = read_feed(&address, None)?.feed;
    // The last one wins where a feed repeats a GUID, as in Swift.
    let (feed, episode) = feed
        .as_ref()
        .and_then(|feed| Some((feed, feed.episodes.iter().rfind(|e| e.guid == guid)?)))
        .ok_or(StandaloneError::NotInFeed)?;
    library.step(|db| {
        db.atomically(|db| {
            let current = podcast(db)?;
            let newer = match &current {
                Some(sub) => read_since(checked.as_ref(), &last_check(db, &sub.id)?),
                None => false,
            };
            let sub = current.unwrap_or_else(|| Subscription {
                unsubscribed_at: Some(now),
                ..new_podcast(address.clone(), now)
            });
            let stored = stored_episode(db, &sub.id, guid)?;
            if newer && let Some(stored) = stored {
                return Ok(stored.id);
            }
            let sub = if newer { sub } else { described(sub, feed) };
            let item = FeedItem::new(episode, stored.as_ref());
            save_items(db, &sub, std::slice::from_ref(&item), now)?;
            Ok(item.id)
        })
    })
}

/// Only the GUID counts. The whole feed would be needed to recognise an Episode whose GUID changed.
fn stored_episode(
    db: &LocalDatabase,
    subscription_id: &str,
    guid: &str,
) -> Result<Option<StoredEp>, StandaloneError> {
    Ok(db
        .connection()
        .query_row(
            &format!("{} AND guid = ?", StoredEp::SELECT),
            [subscription_id, guid],
            StoredEp::read,
        )
        .optional()?)
}

fn stored_episodes(
    db: &LocalDatabase,
    subscription_id: &str,
) -> Result<Vec<StoredEp>, StandaloneError> {
    let mut stmt = db.connection().prepare(StoredEp::SELECT)?;
    let rows = stmt.query_map([subscription_id], StoredEp::read)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// What a feed says of one Episode, and what is stored of it.
struct FeedItem<'a> {
    id: String,
    parsed: &'a ParsedEpisode,
    stored: Option<&'a StoredEp>,
}

impl<'a> FeedItem<'a> {
    /// Under the id it is stored with, or a new one.
    fn new(parsed: &'a ParsedEpisode, stored: Option<&'a StoredEp>) -> Self {
        let id = stored.map_or_else(|| Uuid::new_v4().to_string(), |e| e.id.clone());
        Self { id, parsed, stored }
    }

    /// Whether the audio is another recording, which only its length tells.
    fn replaced(&self) -> bool {
        self.stored
            .and_then(|e| e.duration)
            .zip(self.parsed.duration)
            .is_some_and(|(was, is)| (was - is).abs() > 30.0)
    }

    /// Whether the chapters that were fetched no longer count.
    fn drops_chapters(&self) -> bool {
        let was = self.stored.and_then(|e| e.chapters_url.as_ref());
        self.replaced() || was != self.parsed.chapters_url.as_ref()
    }

    fn episode(&self, subscription_id: &str, now: i64) -> Episode {
        let parsed = self.parsed;
        let chapters: Vec<Chapter> = match self.stored {
            Some(e) if !self.drops_chapters() => {
                serde_json::from_str(&e.chapters).unwrap_or_default()
            }
            _ => Vec::new(),
        };
        let audio_updated_at = match self.replaced() {
            true => Some(now),
            false => self.stored.and_then(|e| e.audio_updated_at),
        };
        Episode {
            id: self.id.clone(),
            subscription_id: subscription_id.to_string(),
            guid: parsed.guid.clone(),
            title: parsed.title.clone(),
            description: parsed.description.clone(),
            published: parsed.published,
            duration: parsed.duration,
            audio_url: parsed.audio_url.clone(),
            website_url: Some(parsed.link.clone()),
            artwork: parsed.artwork_url.clone().map(|url| Artwork { url }),
            chapters,
            audio_updated_at,
        }
    }
}

/// Call this in the transaction that read what is stored.
fn save_items(
    db: &LocalDatabase,
    sub: &Subscription,
    items: &[FeedItem],
    now: i64,
) -> Result<(), StandaloneError> {
    let episodes: Vec<Episode> = items.iter().map(|i| i.episode(&sub.id, now)).collect();
    db.write_feed(sub, &episodes)?;
    // An Episode has no field for the address of its chapters.
    let mut stmt = db.connection().prepare(
        "UPDATE episode SET chapters = '[]', chapters_url = ?, chapters_fetched_at = NULL
         WHERE id = ?",
    )?;
    for item in items.iter().filter(|i| i.drops_chapters()) {
        stmt.execute(rusqlite::params![item.parsed.chapters_url, item.id])?;
    }
    Ok(())
}

/// Unsubscribe in standalone mode. The Podcast's settings, states and Entries stay.
///
/// Unsubscribing again moves the time, which is how [`subscribe_feed`] sees that this decision
/// is later than its own.
pub fn unsubscribe_feed(db: &mut LocalDatabase, id: &str) -> Result<(), StandaloneError> {
    db.atomically(|db| {
        let sub = db.subscription(id)?.ok_or(StandaloneError::NotFound)?;
        let now = now_millis();
        let at = sub.unsubscribed_at.map_or(now, |last| now.max(last + 1));
        db.connection().execute(
            "UPDATE subscription SET unsubscribed_at = ? WHERE id = ?",
            rusqlite::params![at, id],
        )?;
        Ok(())
    })
}

fn episode_count(db: &LocalDatabase, subscription_id: &str) -> Result<usize, StandaloneError> {
    let count: i64 = db.connection().query_row(
        "SELECT COUNT(*) FROM episode WHERE subscription_id = ?",
        [subscription_id],
        |r| r.get(0),
    )?;
    Ok(count as usize)
}

/// The feed's Episodes, each with the stored one it is. The last item wins where a feed repeats
/// a GUID.
fn reconcile_feed_episodes<'a>(
    stored: &'a [StoredEp],
    parsed_episodes: &'a [ParsedEpisode],
) -> Vec<FeedItem<'a>> {
    let incoming_guids: HashSet<String> = parsed_episodes.iter().map(|e| e.guid.clone()).collect();
    let mut last: HashMap<&str, &ParsedEpisode> = parsed_episodes
        .iter()
        .map(|e| (e.guid.as_str(), e))
        .collect();
    let index = EpisodeCandidateIndex::new(stored);
    let mut claimed: HashSet<&str> = HashSet::new();
    let mut items = Vec::with_capacity(last.len());

    for guid in parsed_episodes.iter().map(|e| e.guid.as_str()) {
        let Some(parsed) = last.remove(guid) else {
            continue;
        };
        let probe = EpisodeIdentity {
            guid: parsed.guid.clone(),
            audio_url: parsed.audio_url.clone(),
            title: parsed.title.clone(),
            published: parsed.published,
        };
        let candidates = index
            .candidates(&probe)
            .into_iter()
            .filter(|c| !claimed.contains(c.id.as_str()));
        let matched = match_episode(&probe, candidates, Some(&incoming_guids));
        claimed.extend(matched.map(|e| e.id.as_str()));
        items.push(FeedItem::new(parsed, matched));
    }
    items
}

/// Refresh a single standalone subscription, respecting conditional GET validators. `force`
/// asks even if it isn't due.
pub fn refresh_subscription(
    db: &mut LocalDatabase,
    subscription: &Subscription,
    force: bool,
    interval_millis: i64,
) -> Result<FeedRefresh, StandaloneError> {
    refresh(&mut { db }, &subscription.id, force, interval_millis)
}

/// [`refresh_subscription`] without holding `db` while the publisher answers.
#[cfg(feature = "desktop")]
pub(crate) fn refresh_subscription_with_db_mutex(
    mut db: &Mutex<LocalDatabase>,
    subscription: &Subscription,
    force: bool,
    interval_millis: i64,
) -> Result<FeedRefresh, StandaloneError> {
    refresh(&mut db, &subscription.id, force, interval_millis)
}

/// [`refresh_subscription`] at the Library's own interval, without holding `db` while the
/// publisher answers.
pub fn refresh_feed_with_db_mutex(
    db: &Mutex<LocalDatabase>,
    id: &str,
    force: bool,
) -> Result<FeedRefresh, StandaloneError> {
    let mut library = db;
    let interval = library.step(|db| feed_interval(db))?;
    refresh(&mut library, id, force, interval)
}

fn feed_interval(db: &LocalDatabase) -> Result<i64, StandaloneError> {
    Ok(db.load_state()?.feed_refresh_minutes_or_default() * 60_000)
}

fn refresh(
    library: &mut impl Library,
    id: &str,
    force: bool,
    interval_millis: i64,
) -> Result<FeedRefresh, StandaloneError> {
    let now = now_millis();
    let not_due = |last: &FeedPollRecord| FeedRefresh::NotDue {
        checked_at: last.checked_at.unwrap_or(now),
    };
    let subscribed = |db: &LocalDatabase| -> Result<Option<Subscription>, StorageError> {
        Ok(db.subscription(id)?.filter(|s| s.unsubscribed_at.is_none()))
    };
    let start = library.step(|db| {
        db.require_owner()?;
        Ok((subscribed(db)?, last_check(db, id)?))
    })?;
    let (Some(before), checked) = start else {
        return Ok(FeedRefresh::Gone);
    };
    let decision = feed_poll_decision(checked.checked_at, checked.failures, now, interval_millis);
    if !force && !decision.due {
        return Ok(not_due(&checked));
    }
    let known = FeedValidators {
        etag: checked.etag.clone(),
        last_modified: checked.last_modified.clone(),
    };
    let answer = read_feed(&before.feed_url, Some(known));
    library.step(|db| {
        db.atomically(|db| {
            let Some(current) = subscribed(db)? else {
                return Ok(Ok(FeedRefresh::Gone));
            };
            let last = last_check(db, id)?;
            // An answer from an address the feed has left says nothing about it.
            if current.feed_url != before.feed_url || read_since(Some(&checked), &last) {
                return Ok(Ok(not_due(&last)));
            }
            Ok(match answer {
                Ok(answer) => {
                    let sent = answer.feed.is_some();
                    let had = episode_count(db, id)?;
                    save_answer(db, current, answer, now)?;
                    Ok(if sent {
                        FeedRefresh::Updated {
                            added: episode_count(db, id)?.saturating_sub(had),
                        }
                    } else {
                        FeedRefresh::NotModified
                    })
                }
                Err(error) => {
                    db.save_feed_poll(&FeedPollRecord {
                        checked_at: Some(now),
                        failures: last.failures + 1,
                        ..last
                    })?;
                    // Returned after the commit, which has to keep the failure.
                    Err(error)
                }
            })
        })
    })?
}

/// How many publishers are asked at once, as on the server.
pub(crate) const FEEDS_AT_ONCE: usize = 5;

/// Checks every feed in order, `at_once` of them at a time. After a break no other one starts, but
/// those that have started finish.
pub(crate) fn check_feeds<T: Sync>(
    feeds: &[T],
    at_once: usize,
    check: impl Fn(&T) -> ControlFlow<()> + Sync,
) {
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..at_once.min(feeds.len()) {
            scope.spawn(|| {
                while let Some(feed) = feeds.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if check(feed).is_break() {
                        next.store(feeds.len(), Ordering::Relaxed);
                    }
                }
            });
        }
    });
}

/// Refresh every active standalone subscription that is due according to the synced interval.
pub fn refresh_due_feeds(db: &mut LocalDatabase) -> Result<usize, StandaloneError> {
    refresh_due(&Mutex::new(db))
}

/// [`refresh_due_feeds`] without holding `db` while publishers answer.
pub fn refresh_due_feeds_with_db_mutex(
    db: &Mutex<LocalDatabase>,
) -> Result<usize, StandaloneError> {
    refresh_due(db)
}

/// Only the waiting for publishers overlaps. The Library still takes one step at a time.
fn refresh_due<D: BorrowMut<LocalDatabase> + Send>(
    db: &Mutex<D>,
) -> Result<usize, StandaloneError> {
    let mut library = db;
    let (interval_ms, subs) = library.step(|db| {
        db.require_owner()?;
        Ok((feed_interval(db)?, db.list_subscriptions(false)?))
    })?;
    let refreshed = AtomicUsize::new(0);
    let lost = OnceLock::new();
    check_feeds(&subs, FEEDS_AT_ONCE, |sub| {
        let mut library = db;
        if let Ok(FeedRefresh::Updated { .. } | FeedRefresh::NotModified) =
            refresh(&mut library, &sub.id, false, interval_ms)
        {
            refreshed.fetch_add(1, Ordering::Relaxed);
        }
        // One feed's failure doesn't stop the others, but losing the Library does.
        match library.step(|db| Ok(db.require_owner()?)) {
            Ok(()) => ControlFlow::Continue(()),
            Err(error) => {
                let _ = lost.set(error);
                ControlFlow::Break(())
            }
        }
    });
    match lost.into_inner() {
        Some(error) => Err(error),
        None => Ok(refreshed.into_inner()),
    }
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
