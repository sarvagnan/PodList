//! Refresh Now and a Podcast's Refresh with progress and Cancel, OPML import reviewed
//! before it runs with a result per feed and Retry failed imports, Add Podcasts directory
//! search and Podcast previews read before subscribing.
//!
//! Network work runs on its own thread and reports through [`FeedMsg`]; each job carries
//! the profile epoch and a job number so a cancelled or replaced job only reloads the
//! Library, never overwrites the status a person sees.

use super::{InternalMsg, SessionActor, now_millis};
use crate::domain::feeds::parse_feed;
use crate::domain::opml::{SIZE_LIMIT, SIZE_MESSAGE};
use crate::domain::show_notes::plain_show_notes;
use crate::domain::types::Subscription;
use crate::session::feeds::{
    FeedCheck, FeedRefreshStatus, OpmlImportRow, OpmlImportStatus, PodcastPreview, PreviewEpisode,
    RefreshTally, SERVER_NEEDED, looks_like_feed, parse_directory_results, parse_refresh_result,
    parse_server_preview, podcast_refresh_message, preview_episodes, publisher_link,
};
use crate::session::{Command, DirectoryEntry, Event, PanelState};
use crate::storage::LocalDatabase;
use crate::sync::{
    FEEDS_AT_ONCE, FeedRefresh, HttpTransport, ServerAccess, ServerAddress, SyncError,
    SyncTransport, check_feeds, refresh_subscription_with_db_mutex, search_directory,
    subscribe_feed,
};
use serde_json::{Value, json};
use std::fs;
use std::ops::ControlFlow;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// Commands handled here.
pub(super) const ACTIONS: &[&str] = &[
    "refreshFeeds",
    "cancelFeedRefresh",
    "dismissFeedRefresh",
    "opmlImport",
    "previewPodcast",
];

const NOT_A_FEED: &str = "That address didn’t give a podcast feed.";
const FEED_UNREADABLE: &str = "Could not read the feed. Check the address and try again.";
const NOT_A_PODCAST: &str =
    "This address didn’t give a podcast feed. Check it, or find the podcast by name with Search.";
/// OPML rows are resent at most this often while an import runs.
const OPML_PROGRESS: Duration = Duration::from_millis(100);

pub(super) enum FeedMsg {
    RefreshProgress {
        epoch: u64,
        job: u64,
        checked: usize,
        total: usize,
    },
    RefreshDone {
        epoch: u64,
        job: u64,
        status: FeedRefreshStatus,
        connected: bool,
    },
    OpmlRow {
        epoch: u64,
        job: u64,
        index: usize,
        row: OpmlImportRow,
    },
    OpmlDone {
        epoch: u64,
        job: u64,
        added: bool,
    },
    Preview {
        epoch: u64,
        preview: PodcastPreview,
    },
}

#[derive(Debug, Default)]
pub(super) struct FeedJobs {
    refresh: FeedRefreshStatus,
    cancel: Option<Arc<AtomicBool>>,
    job: u64,
    opml: OpmlImportStatus,
    opml_job: u64,
    opml_sent: Option<Instant>,
}

enum CheckError {
    /// The Podcast is no longer subscribed.
    Gone,
    Failed(String),
}

impl SessionActor {
    pub(super) fn handle_feed_command(&mut self, cmd: &Command) {
        match cmd.action.as_str() {
            "refreshFeeds" => self.start_feed_refresh(&cmd.id),
            "cancelFeedRefresh" => self.cancel_feed_refresh(),
            "dismissFeedRefresh" if !self.feeds.refresh.running() => {
                self.feeds.refresh = FeedRefreshStatus::default();
                self.emit_feed_refresh();
            }
            "opmlImport" => match cmd.id.as_str() {
                "start" => self.run_opml_import(false),
                "retry" => self.run_opml_import(true),
                "cancel" if !self.feeds.opml.running() => {
                    self.feeds.opml_job += 1;
                    self.feeds.opml = OpmlImportStatus::default();
                    self.emit_opml();
                }
                _ => {}
            },
            "previewPodcast" => self.preview_podcast(&cmd.value),
            _ => {}
        }
    }

    pub(super) fn handle_feed_msg(&mut self, msg: FeedMsg) {
        match msg {
            FeedMsg::RefreshProgress {
                epoch,
                job,
                checked,
                total,
            } => {
                if epoch == self.profile_epoch
                    && job == self.feeds.job
                    && self.feeds.refresh.running()
                {
                    self.feeds.refresh.checked = checked;
                    self.feeds.refresh.total = total;
                    self.emit_feed_refresh();
                }
            }
            FeedMsg::RefreshDone {
                epoch,
                job,
                status,
                connected,
            } => {
                if epoch != self.profile_epoch {
                    return;
                }
                if job == self.feeds.job {
                    self.feeds.cancel = None;
                    self.feeds.refresh = status;
                    self.emit_feed_refresh();
                }
                if connected {
                    self.trigger_sync();
                } else {
                    self.reload_state_from_db();
                    self.emit_library();
                    self.refresh_active_panel();
                }
            }
            FeedMsg::OpmlRow {
                epoch,
                job,
                index,
                row,
            } => {
                if epoch != self.profile_epoch || job != self.feeds.opml_job {
                    return;
                }
                if let Some(slot) = self.feeds.opml.podcasts.get_mut(index) {
                    *slot = row;
                }
                if self
                    .feeds
                    .opml_sent
                    .is_none_or(|at| at.elapsed() >= OPML_PROGRESS)
                {
                    self.emit_opml();
                }
            }
            FeedMsg::OpmlDone { epoch, job, added } => {
                if epoch != self.profile_epoch || job != self.feeds.opml_job {
                    return;
                }
                self.feeds.opml.phase = "finished".into();
                self.emit_opml();
                if self.server.is_some() {
                    if added {
                        self.trigger_sync();
                    }
                } else {
                    self.reload_state_from_db();
                    self.emit_library();
                }
                self.refresh_active_panel();
            }
            FeedMsg::Preview { epoch, preview } => {
                if epoch != self.profile_epoch {
                    return;
                }
                let subscribed = self.subscribed_feed_urls();
                if let PanelState::Subscribe {
                    preview: Some(shown),
                    ..
                } = &mut self.active_panel
                    && shown.feed_url == preview.feed_url
                {
                    *shown = preview;
                    shown.subscribed = subscribed.contains(&shown.feed_url);
                    let _ = self
                        .events
                        .try_send(Event::Panel(self.active_panel.clone()));
                }
            }
        }
    }

    /// Drops the statuses of the previous Library and stops its refresh.
    pub(super) fn reset_feed_jobs(&mut self) {
        if let Some(cancel) = self.feeds.cancel.take() {
            cancel.store(true, Ordering::SeqCst);
        }
        self.feeds = FeedJobs {
            job: self.feeds.job + 1,
            opml_job: self.feeds.opml_job + 1,
            ..Default::default()
        };
        self.emit_feed_refresh();
        self.emit_opml();
    }

    fn emit_feed_refresh(&self) {
        let _ = self
            .events
            .try_send(Event::FeedRefresh(self.feeds.refresh.clone()));
    }

    fn emit_opml(&mut self) {
        self.feeds.opml_sent = Some(Instant::now());
        let _ = self
            .events
            .try_send(Event::OpmlImport(self.feeds.opml.clone()));
    }

    /// Refresh Now when `subscription_id` is empty, otherwise that Podcast's Refresh.
    fn start_feed_refresh(&mut self, subscription_id: &str) {
        if self.feeds.refresh.running() {
            return;
        }
        let (Some(db), Some(db_path)) = (self.db.as_ref(), self.db_path.clone()) else {
            return;
        };
        let active = db.list_subscriptions(false).unwrap_or_default();
        let one = (!subscription_id.is_empty()).then(|| {
            active
                .iter()
                .find(|s| s.id == subscription_id)
                .cloned()
                .ok_or_else(|| {
                    self.state_subscription_title(subscription_id)
                        .unwrap_or_else(|| "this podcast".into())
                })
        });
        if let Some(Err(title)) = &one {
            self.feeds.refresh = FeedRefreshStatus::finished(
                format!("You’re no longer subscribed to “{title}”."),
                false,
            );
            self.emit_feed_refresh();
            return;
        }
        let one = one.and_then(Result::ok);
        let interval = self.state.feed_refresh_minutes_or_default() * 60_000;
        let subs = match &one {
            Some(sub) => vec![sub.clone()],
            None => active,
        };
        self.feeds.job += 1;
        let cancel = Arc::new(AtomicBool::new(false));
        self.feeds.cancel = Some(cancel.clone());
        self.feeds.refresh = FeedRefreshStatus {
            kind: "running".into(),
            podcast_id: one.as_ref().map(|s| s.id.clone()).unwrap_or_default(),
            podcast_title: one.as_ref().map(|s| s.title.clone()).unwrap_or_default(),
            ..Default::default()
        };
        self.emit_feed_refresh();

        let epoch = self.profile_epoch;
        let job = self.feeds.job;
        let msg_tx = self.msg_tx.clone();
        let transport = self
            .server
            .clone()
            .map(|addr| HttpTransport::new(addr, self.access.clone()));
        let _ = thread::Builder::new()
            .name("podlist-feed-check".into())
            .spawn(move || {
                let connected = transport.is_some();
                let send = |msg: FeedMsg| {
                    let _ = msg_tx.try_send(InternalMsg::Feeds(msg));
                };
                let db = match transport {
                    Some(_) => None,
                    None => match LocalDatabase::open(&db_path) {
                        Ok(db) => Some(Mutex::new(db)),
                        Err(_) => {
                            send(FeedMsg::RefreshDone {
                                epoch,
                                job,
                                status: FeedRefreshStatus::finished(
                                    "Could not refresh the feeds. Try again.",
                                    true,
                                ),
                                connected,
                            });
                            return;
                        }
                    },
                };
                let force = one.is_some();
                let check = |sub: &Subscription| match (&transport, &db) {
                    (Some(t), _) => check_connected(t, &sub.id, force),
                    (None, Some(db)) => check_standalone(db, sub, force, interval),
                    (None, None) => Err(CheckError::Failed(String::new())),
                };
                let total = subs.len();
                let status = if let Some(sub) = &one {
                    match check(sub) {
                        Ok(result) => FeedRefreshStatus::finished(
                            podcast_refresh_message(&sub.title, result, now_millis()),
                            false,
                        ),
                        Err(CheckError::Gone) => FeedRefreshStatus::finished(
                            format!("You’re no longer subscribed to “{}”.", sub.title),
                            false,
                        ),
                        Err(CheckError::Failed(_)) => FeedRefreshStatus {
                            podcast_id: sub.id.clone(),
                            podcast_title: sub.title.clone(),
                            ..FeedRefreshStatus::finished(
                                "Could not refresh the feed. Try again.",
                                true,
                            )
                        },
                    }
                } else {
                    let progress = |checked| {
                        send(FeedMsg::RefreshProgress {
                            epoch,
                            job,
                            checked,
                            total,
                        });
                    };
                    progress(0);
                    // The server decides itself how many publishers it asks at once.
                    let at_once = if connected { 1 } else { FEEDS_AT_ONCE };
                    let done = Mutex::new((0, RefreshTally::default()));
                    check_feeds(&subs, at_once, |sub| {
                        if cancel.load(Ordering::SeqCst) {
                            return ControlFlow::Break(());
                        }
                        let result = check(sub);
                        // Held while reporting, so that the count never goes back.
                        let mut done = done.lock().unwrap_or_else(PoisonError::into_inner);
                        let (checked, tally) = &mut *done;
                        match result {
                            // A Podcast unsubscribed meanwhile isn't counted.
                            Err(CheckError::Gone) => {}
                            Err(CheckError::Failed(reason)) => tally.record(Err(reason)),
                            Ok(result) => tally.record(Ok(result)),
                        }
                        *checked += 1;
                        progress(*checked);
                        ControlFlow::Continue(())
                    });
                    let (_, tally) = done.into_inner().unwrap_or_else(PoisonError::into_inner);
                    tally.finish(now_millis())
                };
                send(FeedMsg::RefreshDone {
                    epoch,
                    job,
                    status,
                    connected,
                });
            });
    }

    fn state_subscription_title(&self, id: &str) -> Option<String> {
        self.db
            .as_ref()?
            .list_subscriptions(true)
            .ok()?
            .into_iter()
            .find(|s| s.id == id)
            .map(|s| s.title)
    }

    /// Starts no other feed. Those already being read finish and are kept.
    fn cancel_feed_refresh(&mut self) {
        if !self.feeds.refresh.running() {
            return;
        }
        if let Some(cancel) = self.feeds.cancel.take() {
            cancel.store(true, Ordering::SeqCst);
        }
        self.feeds.job += 1;
        let connected = self.server.is_some();
        self.feeds.refresh = FeedRefreshStatus::finished(
            if connected {
                "Feed refresh cancelled. The server may finish the current feed."
            } else {
                "Feed refresh cancelled."
            },
            false,
        );
        self.emit_feed_refresh();
        if connected {
            self.trigger_sync();
        }
    }

    /// Reads an OPML file for review before Import, showing it in Settings.
    pub(super) fn handle_import_opml(&mut self, path: &str) {
        if self.feeds.opml.running() {
            self.emit_error("Finish the current OPML import, then open the file again.".into());
            return;
        }
        if self.db.is_none() {
            return;
        }
        let name = Path::new(path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(path)
            .to_owned();
        self.feeds.opml_job += 1;
        self.feeds.opml = OpmlImportStatus {
            name: name.clone(),
            phase: "reading".into(),
            ..Default::default()
        };
        self.emit_opml();
        if !matches!(self.active_panel, PanelState::Settings(_)) {
            self.open_settings_panel();
        }
        self.feeds.opml = match read_opml(path) {
            Ok(podcasts) => OpmlImportStatus::review(&name, podcasts, &self.subscribed_feed_urls()),
            Err(err) => OpmlImportStatus::failed(&name, err),
        };
        self.emit_opml();
    }

    /// Import (or Retry failed imports): subscribes one feed at a time, skipping feeds
    /// already in the Library.
    fn run_opml_import(&mut self, retry: bool) {
        let Some(db_path) = self.db_path.clone() else {
            return;
        };
        let Some(targets) = self.feeds.opml.begin(retry) else {
            return;
        };
        self.feeds.opml_job += 1;
        self.emit_opml();
        let rows: Vec<(usize, OpmlImportRow)> = targets
            .into_iter()
            .filter_map(|i| self.feeds.opml.podcasts.get(i).cloned().map(|r| (i, r)))
            .collect();
        let mut known = self.subscribed_feed_urls();
        let epoch = self.profile_epoch;
        let job = self.feeds.opml_job;
        let msg_tx = self.msg_tx.clone();
        let transport = self
            .server
            .clone()
            .map(|addr| HttpTransport::new(addr, self.access.clone()));
        let _ = thread::Builder::new()
            .name("podlist-opml-import".into())
            .spawn(move || {
                let send = |msg: FeedMsg| {
                    let _ = msg_tx.try_send(InternalMsg::Feeds(msg));
                };
                let mut db = match &transport {
                    Some(_) => Ok(None),
                    None => LocalDatabase::open(&db_path)
                        .map(Some)
                        .map_err(|e| e.to_string()),
                };
                let mut added = false;
                for (index, mut row) in rows {
                    if known.contains(&row.feed_url) {
                        row.result = "already".into();
                    } else {
                        let result = match (&transport, &mut db) {
                            (Some(t), _) => subscribe_connected(t, &row.feed_url).map(|_| ()),
                            (None, Ok(Some(db))) => subscribe_feed(db, &row.feed_url)
                                .map(|_| ())
                                .map_err(|e| e.to_string()),
                            (None, Err(err)) => Err(err.clone()),
                            (None, Ok(None)) => Err(String::new()),
                        };
                        match result {
                            Ok(()) => {
                                known.insert(row.feed_url.clone());
                                row.result = "added".into();
                                added = true;
                            }
                            Err(reason) => {
                                row.result = "failed".into();
                                row.reason = if reason.is_empty() {
                                    "Could not import this podcast. Check your connection and retry."
                                        .into()
                                } else {
                                    reason
                                };
                            }
                        }
                    }
                    send(FeedMsg::OpmlRow {
                        epoch,
                        job,
                        index,
                        row,
                    });
                }
                send(FeedMsg::OpmlDone { epoch, job, added });
            });
    }

    /// Shows a Podcast read from its feed in Add Podcasts; an empty address goes back
    /// to the results.
    fn preview_podcast(&mut self, feed_url: &str) {
        let feed_url = feed_url.trim().to_owned();
        let preview = (!feed_url.is_empty()).then(|| PodcastPreview::loading(&feed_url));
        match &mut self.active_panel {
            PanelState::Subscribe { preview: shown, .. } => *shown = preview.clone(),
            _ => {
                self.active_panel = PanelState::Subscribe {
                    query: String::new(),
                    busy: false,
                    error: String::new(),
                    results: Vec::new(),
                    preview: preview.clone(),
                }
            }
        }
        let _ = self
            .events
            .try_send(Event::Panel(self.active_panel.clone()));
        if preview.is_none() {
            return;
        }
        let epoch = self.profile_epoch;
        let msg_tx = self.msg_tx.clone();
        let server = self.server.clone();
        let access = self.access.clone();
        let _ = thread::Builder::new()
            .name("podlist-podcast-read".into())
            .spawn(move || {
                let preview = read_preview(server, access, &feed_url);
                let _ = msg_tx.try_send(InternalMsg::Feeds(FeedMsg::Preview { epoch, preview }));
            });
    }
}

fn read_opml(path: &str) -> Result<Vec<crate::domain::opml::OpmlPodcast>, String> {
    let too_big = fs::metadata(path).is_ok_and(|m| m.len() > SIZE_LIMIT as u64);
    if too_big {
        return Err(SIZE_MESSAGE.into());
    }
    let bytes = fs::read(path).map_err(|_| "Could not read the file.".to_owned())?;
    crate::sync::import_opml_bytes(&bytes).map_err(|e| e.to_string())
}

fn check_standalone(
    db: &Mutex<LocalDatabase>,
    sub: &Subscription,
    force: bool,
    interval: i64,
) -> Result<FeedCheck, CheckError> {
    match refresh_subscription_with_db_mutex(db, sub, force, interval) {
        Ok(FeedRefresh::Updated { added }) => Ok(FeedCheck::Checked { added }),
        Ok(FeedRefresh::NotModified) => Ok(FeedCheck::Checked { added: 0 }),
        Ok(FeedRefresh::NotDue { checked_at }) => Ok(FeedCheck::NotDue { checked_at }),
        Ok(FeedRefresh::Gone) => Err(CheckError::Gone),
        Err(err) => Err(CheckError::Failed(err.to_string())),
    }
}

fn check_connected(
    transport: &HttpTransport,
    subscription_id: &str,
    force: bool,
) -> Result<FeedCheck, CheckError> {
    let mut path = format!("/api/subscriptions/{subscription_id}/refresh");
    if force {
        path.push_str("?force=true");
    }
    match transport.request("POST", &path, None) {
        Ok(body) => parse_refresh_result(&body)
            .ok_or_else(|| CheckError::Failed("Unexpected refresh answer".into())),
        Err(SyncError::HttpStatus(404)) => Err(CheckError::Gone),
        Err(err) => Err(CheckError::Failed(err.to_string())),
    }
}

/// What the server's error means to someone adding a podcast.
fn adding_message(err: &SyncError) -> String {
    match err {
        SyncError::HttpStatus(400 | 502) => NOT_A_FEED.into(),
        SyncError::Unauthorized | SyncError::Compatibility(_) => err.to_string(),
        _ => SERVER_NEEDED.into(),
    }
}

/// Subscribes on the server and returns the Podcast's title.
pub(super) fn subscribe_connected(
    transport: &HttpTransport,
    feed_url: &str,
) -> Result<String, String> {
    let body = json!({ "feedUrl": feed_url }).to_string();
    let answer = transport
        .request("POST", "/api/subscriptions", Some(&body))
        .map_err(|e| adding_message(&e))?;
    Ok(serde_json::from_str::<Value>(&answer)
        .ok()
        .and_then(|v| v.get("title")?.as_str().map(str::to_owned))
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| feed_url.to_owned()))
}

/// Add Podcasts search: the server's directory when connected; otherwise Apple's
/// directory for words, or the feed itself for a feed address.
pub(super) fn directory_results(
    server: Option<ServerAddress>,
    access: ServerAccess,
    query: &str,
) -> Result<Vec<DirectoryEntry>, String> {
    if let Some(addr) = server {
        let q: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
        let transport = HttpTransport::new(addr, access);
        let body = transport
            .request("GET", &format!("/api/directory/search?q={q}"), None)
            .map_err(|e| match e {
                SyncError::Unauthorized | SyncError::Compatibility(_) => e.to_string(),
                _ => SERVER_NEEDED.into(),
            })?;
        return parse_directory_results(&body).map_err(|_| SERVER_NEEDED.into());
    }
    if looks_like_feed(query) {
        let preview = read_preview(None, access, query);
        return if preview.phase == "loaded" {
            Ok(vec![preview.as_entry()])
        } else {
            Err(preview.message)
        };
    }
    search_directory(query)
        .map(|items| {
            items
                .into_iter()
                .map(|item| DirectoryEntry {
                    title: item.title,
                    author: item.author.unwrap_or_default(),
                    feed_url: item.feed_url,
                    artwork_url: item.artwork_url.unwrap_or_default(),
                    subscribed: false,
                })
                .collect()
        })
        .map_err(|_| {
            "Could not search the podcast directory. Check your connection and try again.".into()
        })
}

/// Reads a Podcast's feed without subscribing.
fn read_preview(
    server: Option<ServerAddress>,
    access: ServerAccess,
    feed_url: &str,
) -> PodcastPreview {
    if let Some(addr) = server {
        let transport = HttpTransport::new(addr, access);
        let body = json!({ "feedUrl": feed_url }).to_string();
        return match transport.request("POST", "/api/podcasts/read", Some(&body)) {
            Ok(answer) => parse_server_preview(feed_url, &answer, plain_show_notes)
                .unwrap_or_else(|_| PodcastPreview::failed(feed_url, NOT_A_FEED)),
            Err(err) => PodcastPreview::failed(feed_url, adding_message(&err)),
        };
    }
    match fetch_feed(feed_url) {
        Err(()) => PodcastPreview::failed(feed_url, FEED_UNREADABLE),
        Ok(xml) => match parse_feed(&xml) {
            Err(_) => PodcastPreview::failed(feed_url, NOT_A_PODCAST),
            Ok(feed) => PodcastPreview {
                feed_url: feed_url.into(),
                phase: "loaded".into(),
                message: String::new(),
                title: feed.title,
                author: feed.author.unwrap_or_default(),
                description: feed
                    .description
                    .as_deref()
                    .map(plain_show_notes)
                    .unwrap_or_default(),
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
            },
        },
    }
}

fn fetch_feed(feed_url: &str) -> Result<String, ()> {
    let url = url::Url::parse(feed_url.trim()).map_err(|_| ())?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.host_str().is_none()
    {
        return Err(());
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(crate::http::tls_config())
        .timeout_global(Some(Duration::from_secs(20)))
        .http_status_as_error(false)
        .build()
        .into();
    let response = agent
        .get(url.as_str())
        .header("User-Agent", "PodList Desktop")
        .call()
        .map_err(|_| ())?;
    if !(200..300).contains(&response.status().as_u16()) {
        return Err(());
    }
    response
        .into_body()
        .with_config()
        .limit(32 * 1024 * 1024)
        .read_to_string()
        .map_err(|_| ())
}
