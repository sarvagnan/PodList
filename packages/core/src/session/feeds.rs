//! Feed refresh progress, OPML import review and progress, directory results and
//! Podcast previews for the session protocol, saying what the web client says
//! (`packages/web/src/app/runFeedRefresh.ts`, `lib/feedRefreshMessage.ts`,
//! `library/OpmlImport.ts`, `components/library/AddPodcastSheet.tsx`).

use super::DirectoryEntry;
use crate::domain::opml::OpmlPodcast;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// What Search and adding podcasts say when the server can't be reached.
pub const SERVER_NEEDED: &str = "Can’t reach your PodList server. Searching and adding podcasts need the server. Try again when it’s reachable.";

/// Refresh Now, or one Podcast's Refresh: `idle`, `running` or `finished`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FeedRefreshStatus {
    pub kind: String,
    /// Feeds asked about so far, and in all, during Refresh Now.
    pub checked: usize,
    pub total: usize,
    /// Set for one Podcast's Refresh, and kept on a failure so Retry repeats it.
    pub podcast_id: String,
    pub podcast_title: String,
    pub message: String,
    pub error: bool,
}

impl FeedRefreshStatus {
    pub fn running(&self) -> bool {
        self.kind == "running"
    }

    pub fn finished(message: impl Into<String>, error: bool) -> Self {
        Self {
            kind: "finished".into(),
            message: message.into(),
            error,
            ..Default::default()
        }
    }

    /// The status line, as the web's `FeedRefreshStatus` words it. Empty when idle.
    pub fn line(&self) -> String {
        match self.kind.as_str() {
            "finished" => self.message.clone(),
            "running" if !self.podcast_id.is_empty() => {
                format!("Refreshing {}…", self.podcast_title)
            }
            "running" if self.checked >= self.total => "Refreshing feeds…".into(),
            "running" => format!("Checking feed {} of {}…", self.checked + 1, self.total),
            _ => String::new(),
        }
    }
}

fn span(millis: i64, round: fn(f64) -> f64) -> String {
    let minutes = round(millis.max(0) as f64 / 60_000.0);
    let (count, unit) = if minutes < 60.0 {
        (minutes, "minute")
    } else if minutes < 24.0 * 60.0 {
        (round(minutes / 60.0), "hour")
    } else {
        (round(minutes / (24.0 * 60.0)), "day")
    };
    let count = count as i64;
    format!("{count} {unit}{}", if count == 1 { "" } else { "s" })
}

/// "Checked 12 minutes ago": when a feed that wasn't due was last checked.
pub fn checked_ago(checked_at: i64, now: i64) -> String {
    if now - checked_at < 60_000 {
        "Checked just now".into()
    } else {
        format!("Checked {} ago", span(now - checked_at, f64::floor))
    }
}

fn feeds(n: usize) -> &'static str {
    if n == 1 { "feed" } else { "feeds" }
}

/// What a finished Refresh Now says. `not_due` holds when each skipped feed was last
/// checked; `checked` includes the failed feeds.
pub fn feed_refresh_message(checked: usize, failed: usize, not_due: &[i64], now: i64) -> String {
    if failed > 0 {
        return format!(
            "Could not refresh {failed} of {checked} {}. Try again.",
            feeds(checked)
        );
    }
    let Some(oldest_at) = not_due.iter().copied().min() else {
        return "Feeds refreshed.".into();
    };
    if checked == 0 && not_due.len() == 1 {
        return format!("{}.", checked_ago(oldest_at, now));
    }
    let oldest = now - oldest_at;
    let within = if oldest < 60_000 {
        "within the last minute".to_owned()
    } else {
        format!("within the last {}", span(oldest, f64::ceil))
    };
    if checked == 0 {
        return format!("All feeds were checked {within}.");
    }
    format!(
        "Refreshed {checked} {}. The other {} {} checked {within}.",
        feeds(checked),
        not_due.len(),
        if not_due.len() == 1 { "was" } else { "were" }
    )
}

/// One feed's answer to a refresh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedCheck {
    /// Checked; `added` new Episodes.
    Checked { added: usize },
    /// Left alone because the Library's interval or backoff hasn't passed.
    NotDue { checked_at: i64 },
}

/// The server's `RefreshResult` (`Updated`, `NotModified` or `NotDue`).
pub fn parse_refresh_result(json: &str) -> Option<FeedCheck> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    match value.get("_tag")?.as_str()? {
        "NotDue" => Some(FeedCheck::NotDue {
            checked_at: value.get("checkedAt")?.as_i64()?,
        }),
        "Updated" => Some(FeedCheck::Checked {
            added: value.get("added").and_then(|a| a.as_u64()).unwrap_or(0) as usize,
        }),
        "NotModified" => Some(FeedCheck::Checked { added: 0 }),
        _ => None,
    }
}

/// What one Podcast's Refresh says when it worked.
pub fn podcast_refresh_message(title: &str, check: FeedCheck, now: i64) -> String {
    match check {
        FeedCheck::NotDue { checked_at } => {
            format!(
                "{title} was {}.",
                checked_ago(checked_at, now).to_lowercase()
            )
        }
        FeedCheck::Checked { added: 0 } => format!("{title} is up to date."),
        FeedCheck::Checked { added } => format!(
            "{added} new {} in {title}.",
            if added == 1 { "Episode" } else { "Episodes" }
        ),
    }
}

/// Counts for a finished Refresh Now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RefreshTally {
    pub checked: usize,
    pub failed: usize,
    pub not_due: Vec<i64>,
}

impl RefreshTally {
    pub fn record(&mut self, result: Result<FeedCheck, String>) {
        match result {
            Ok(FeedCheck::Checked { .. }) => self.checked += 1,
            Ok(FeedCheck::NotDue { checked_at }) => self.not_due.push(checked_at),
            Err(_) => self.failed += 1,
        }
    }

    /// The finished status, counting failed feeds among the checked ones like the web.
    pub fn finish(&self, now: i64) -> FeedRefreshStatus {
        let checked = self.checked + self.failed;
        if checked == 0 && self.not_due.is_empty() {
            return FeedRefreshStatus::finished("No subscribed podcasts to refresh.", false);
        }
        FeedRefreshStatus::finished(
            feed_refresh_message(checked, self.failed, &self.not_due, now),
            self.failed > 0,
        )
    }
}

/// One podcast of an OPML import: `pending`, `added`, `already` (in the Library) or `failed`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OpmlImportRow {
    pub feed_url: String,
    pub title: String,
    pub result: String,
    pub reason: String,
}

impl OpmlImportRow {
    /// The row's state as the web lists it.
    pub fn label(&self) -> String {
        match self.result.as_str() {
            "pending" => "Waiting".into(),
            "failed" => format!("Failed: {}", self.reason),
            "added" => "Added".into(),
            _ => "Already in the Library".into(),
        }
    }
}

/// An OPML import, reviewed before it runs: `empty`, `reading`, `ready`, `running`,
/// `finished` or `error`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OpmlImportStatus {
    pub name: String,
    pub phase: String,
    pub error: String,
    pub podcasts: Vec<OpmlImportRow>,
}

impl OpmlImportStatus {
    /// The podcasts of one file, first copy of each feed kept, marking those already
    /// in the Library.
    pub fn review(name: &str, podcasts: Vec<OpmlPodcast>, known: &HashSet<String>) -> Self {
        let mut seen = HashSet::new();
        let podcasts = podcasts
            .into_iter()
            .filter(|p| seen.insert(p.feed_url.clone()))
            .map(|p| OpmlImportRow {
                result: if known.contains(&p.feed_url) {
                    "already"
                } else {
                    "pending"
                }
                .into(),
                feed_url: p.feed_url,
                title: p.title,
                reason: String::new(),
            })
            .collect();
        Self {
            name: name.into(),
            phase: "ready".into(),
            error: String::new(),
            podcasts,
        }
    }

    pub fn failed(name: &str, error: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            phase: "error".into(),
            error: error.into(),
            podcasts: Vec::new(),
        }
    }

    pub fn running(&self) -> bool {
        self.phase == "running"
    }

    pub fn already(&self) -> usize {
        self.podcasts
            .iter()
            .filter(|p| p.result == "already")
            .count()
    }

    pub fn completed(&self) -> usize {
        self.podcasts
            .iter()
            .filter(|p| p.result != "pending")
            .count()
    }

    pub fn any_failed(&self) -> bool {
        self.podcasts.iter().any(|p| p.result == "failed")
    }

    /// Starts Import (from `ready`) or Retry failed imports (from `finished`), setting
    /// the rows it will try back to pending. Returns their indices, or `None` when the
    /// import isn't in a phase that allows it.
    pub fn begin(&mut self, retry: bool) -> Option<Vec<usize>> {
        let allowed = if retry {
            self.phase == "finished"
        } else {
            self.phase == "ready"
        };
        if !allowed {
            return None;
        }
        let targets: Vec<usize> = self
            .podcasts
            .iter()
            .enumerate()
            .filter(|(_, p)| !retry || p.result == "failed")
            .map(|(i, _)| i)
            .collect();
        for &i in &targets {
            if let Some(row) = self.podcasts.get_mut(i) {
                row.result = "pending".into();
                row.reason.clear();
            }
        }
        self.phase = "running".into();
        self.error.clear();
        Some(targets)
    }

    /// "Importing 3 of 10 · podcasts.opml".
    pub fn summary(&self) -> String {
        format!(
            "{} {} of {} · {}",
            if self.running() {
                "Importing"
            } else {
                "Imported"
            },
            self.completed(),
            self.podcasts.len(),
            self.name
        )
    }
}

/// An Episode listed on a Podcast preview.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PreviewEpisode {
    pub guid: String,
    pub title: String,
    pub published: i64,
    /// Local date of `published` ("Dec 2, 2025").
    pub date: String,
    pub duration: f64,
}

/// A Podcast read from its feed before subscribing: `loading`, `loaded` or `failed`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PodcastPreview {
    pub feed_url: String,
    pub phase: String,
    pub message: String,
    pub title: String,
    pub author: String,
    pub description: String,
    pub artwork_url: String,
    pub website: String,
    pub subscribed: bool,
    pub episodes: Vec<PreviewEpisode>,
}

impl PodcastPreview {
    pub fn loading(feed_url: &str) -> Self {
        Self {
            feed_url: feed_url.into(),
            phase: "loading".into(),
            ..Default::default()
        }
    }

    pub fn failed(feed_url: &str, message: impl Into<String>) -> Self {
        Self {
            feed_url: feed_url.into(),
            phase: "failed".into(),
            message: message.into(),
            ..Default::default()
        }
    }

    /// A directory row for a feed address typed into Search.
    pub fn as_entry(&self) -> DirectoryEntry {
        DirectoryEntry {
            title: self.title.clone(),
            author: if self.author.is_empty() {
                "Feed address".into()
            } else {
                self.author.clone()
            },
            feed_url: self.feed_url.clone(),
            artwork_url: self.artwork_url.clone(),
            subscribed: self.subscribed,
        }
    }
}

/// Only a plain http(s) link to the publisher's site is offered.
pub fn publisher_link(value: Option<&str>) -> String {
    value
        .and_then(|v| url::Url::parse(v.trim()).ok())
        .filter(|u| {
            matches!(u.scheme(), "http" | "https")
                && u.username().is_empty()
                && u.password().is_none()
        })
        .map(|u| u.to_string())
        .unwrap_or_default()
}

/// Newest first, one Episode per guid, with dates for the list.
pub fn preview_episodes(mut episodes: Vec<PreviewEpisode>) -> Vec<PreviewEpisode> {
    let mut seen = HashSet::new();
    episodes.retain(|e| seen.insert(e.guid.clone()));
    episodes.sort_by_key(|a| std::cmp::Reverse(a.published));
    for e in &mut episodes {
        e.date = published_label(e.published);
    }
    episodes
}

fn published_label(ms: i64) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    if ms <= 0 {
        return String::new();
    }
    let Ok(ts) = jiff::Timestamp::from_millisecond(ms) else {
        return String::new();
    };
    let day = ts.to_zoned(jiff::tz::TimeZone::system());
    let month = MONTHS
        .get((day.month() as usize).saturating_sub(1))
        .copied()
        .unwrap_or("");
    format!("{month} {}, {}", day.day(), day.year())
}

/// Text typed into Add Podcasts that is a feed address rather than a name.
pub fn looks_like_feed(text: &str) -> bool {
    let text = text.trim();
    let rest = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"));
    rest.is_some_and(|rest| {
        let host = rest.split(char::is_whitespace).next().unwrap_or("");
        !host.is_empty() && host.len() == rest.len() && host.contains('.') && !host.ends_with('.')
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServerDirectoryResult {
    title: String,
    #[serde(default)]
    author: Option<String>,
    feed_url: String,
    #[serde(default)]
    artwork_url: Option<String>,
}

/// The server's `/api/directory/search` answer.
pub fn parse_directory_results(json: &str) -> Result<Vec<DirectoryEntry>, String> {
    let rows: Vec<ServerDirectoryResult> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    Ok(rows
        .into_iter()
        .map(|r| DirectoryEntry {
            title: r.title,
            author: r.author.unwrap_or_default(),
            feed_url: r.feed_url,
            artwork_url: r.artwork_url.unwrap_or_default(),
            subscribed: false,
        })
        .collect())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServerFeedEpisode {
    guid: String,
    title: String,
    #[serde(default)]
    published: i64,
    #[serde(default)]
    duration: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServerPodcastFeed {
    title: String,
    #[serde(default)]
    author: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    artwork_url: Option<String>,
    #[serde(default)]
    link: Option<String>,
    #[serde(default)]
    episodes: Vec<ServerFeedEpisode>,
}

/// The server's `/api/podcasts/read` answer as a loaded preview. `notes` turns show
/// notes into plain text.
pub fn parse_server_preview(
    feed_url: &str,
    json: &str,
    notes: impl Fn(&str) -> String,
) -> Result<PodcastPreview, String> {
    let feed: ServerPodcastFeed = serde_json::from_str(json).map_err(|e| e.to_string())?;
    Ok(PodcastPreview {
        feed_url: feed_url.into(),
        phase: "loaded".into(),
        message: String::new(),
        title: feed.title,
        author: feed.author.unwrap_or_default(),
        description: feed.description.as_deref().map(&notes).unwrap_or_default(),
        artwork_url: feed.artwork_url.unwrap_or_default(),
        website: publisher_link(feed.link.as_deref()),
        subscribed: false,
        episodes: preview_episodes(
            feed.episodes
                .into_iter()
                .map(|e| PreviewEpisode {
                    guid: e.guid,
                    title: e.title,
                    published: e.published,
                    date: String::new(),
                    duration: e.duration.unwrap_or(0.0),
                })
                .collect(),
        ),
    })
}
