//! Bring Over: move this computer's Standalone Library into the connected
//! server's Library, as Electron and the Mac app do.
//!
//! `inspect` reads the retained Standalone Library and previews the counts.
//! `accept` saves the source snapshot and an empty checkpoint in the connected
//! Library, then the transfer runs on a worker thread and saves its checkpoint
//! after every step: catalogue imported per Podcast, Podcasts subscribed,
//! operations queued in the outbox with the checkpoint in one transaction, then
//! each download copied. Quitting, going offline or switching Libraries stops
//! it; the next launch or Retry resumes from the checkpoint with the same
//! operation ids, which the server deduplicates. The Standalone Library is only
//! ever read. The worker holds the session's sync slot so its own syncs never
//! overlap the actor's, and it uses the stored credential through
//! [`HttpTransport`] only.

use super::SessionActor;
use super::bring_over_plan::{
    self, Checkpoint, EpisodeRef, SOURCE_DEVICE_NAME, SourceDownload, SourceSnapshot, Target,
};
use crate::domain::reducer::apply_operations;
use crate::domain::types::{Device, DeviceKind, Operation, Subscription};
use crate::session::{BringOverSnapshot, Event};
use crate::storage::{DownloadFiles, DownloadRecord, LocalDatabase};
use crate::sync::{
    HttpTransport, ServerAccess, ServerAddress, SyncClient, SyncError, SyncTransport,
};
use rusqlite::OptionalExtension;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use uuid::Uuid;

/// Set in the connected Library when it was opened from the Standalone Library,
/// so the preview opens on its own once.
const OFFER_KEY: &str = "bringOverOffer";
const SOURCE_KEY: &str = "bringOverSource";
const JOB_KEY: &str = "bringOverJob";
/// Episodes per catalogue request, as the web client sends.
const CHUNK: usize = 100;

const DONE: &str = "Library brought over. The original Library is retained on this computer.";
const STOPPED: &str = "Bring Over stopped. Progress is saved.";

#[derive(Default)]
pub(super) struct BringOverView {
    snapshot: BringOverSnapshot,
    /// The snapshot the open preview describes, saved when accepted.
    offer: Option<SourceSnapshot>,
    running: bool,
    inspecting: bool,
    /// The worker holds the session's sync slot.
    holds_sync: bool,
    stop: Option<Arc<AtomicBool>>,
}

/// Everything the worker needs, without the actor.
struct Job {
    target_db: PathBuf,
    target_downloads: PathBuf,
    source_db: PathBuf,
    source_downloads: PathBuf,
    address: ServerAddress,
    access: ServerAccess,
    device_name: String,
    stop: Arc<AtomicBool>,
}

enum Step {
    /// Saved progress, and the target Episode of a download just copied.
    Progress(Checkpoint, Option<String>),
}

fn now_ms() -> i64 {
    super::now_millis()
}

fn fail(error: SyncError) -> String {
    match error {
        SyncError::Unauthorized => {
            "This computer is no longer paired with the server. Pair it again, then retry.".into()
        }
        SyncError::Network(_) | SyncError::HttpStatus(500..=599) => {
            "Cannot reach the server. Progress is saved; retry when it is back.".into()
        }
        SyncError::Compatibility(c) => c.message().into(),
        SyncError::HttpStatus(400) => {
            "The server could not read part of this Library. Retry after the Library syncs.".into()
        }
        _ => "Could not bring over the Library. Try again.".into(),
    }
}

fn storage(error: impl std::fmt::Display) -> String {
    format!("Could not read the Library on this computer: {error}")
}

/// The Standalone Library's identities and State, plus each Podcast's GUIDs for
/// the preview's matched counts.
struct Source {
    snapshot: SourceSnapshot,
    guids: HashMap<String, Vec<String>>,
}

fn read_source(dir: &Path, now: i64) -> Result<Option<Source>, String> {
    let path = dir.join("library.sqlite");
    if !path.is_file() {
        return Ok(None);
    }
    let db = LocalDatabase::open_read_only(&path).map_err(storage)?;
    let device_id = db
        .get_meta("deviceId")
        .map_err(storage)?
        .filter(|id| !id.is_empty())
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    let subscriptions = db.list_subscriptions(true).map_err(storage)?;
    let mut refs: HashMap<String, EpisodeRef> = HashMap::new();
    let mut guids: HashMap<String, Vec<String>> = HashMap::new();
    {
        let mut stmt = db
            .connection()
            .prepare("SELECT id, subscription_id, guid FROM episode")
            .map_err(storage)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(EpisodeRef {
                    id: r.get(0)?,
                    subscription_id: r.get(1)?,
                    guid: r.get(2)?,
                })
            })
            .map_err(storage)?;
        for row in rows {
            let row = row.map_err(storage)?;
            guids
                .entry(row.subscription_id.clone())
                .or_default()
                .push(row.guid.clone());
            refs.insert(row.id.clone(), row);
        }
    }
    let state = db.load_state().map_err(storage)?;
    let files = dir.join("downloads");
    let downloads: Vec<SourceDownload> = if files.is_dir() {
        let files = DownloadFiles::new(&files).map_err(storage)?;
        db.list_downloads()
            .map_err(storage)?
            .into_iter()
            .filter(|d| refs.contains_key(&d.episode_id) && files.exists(&d.episode_id))
            .map(|d| SourceDownload {
                episode_id: d.episode_id,
                bytes: d.bytes,
            })
            .collect()
    } else {
        Vec::new()
    };

    let known: HashSet<String> = refs.keys().cloned().collect();
    let synthesize = |state: &crate::domain::types::State| {
        bring_over_plan::synthesize(state, &known, &subscriptions, &device_id, now, || {
            Uuid::new_v4().to_string()
        })
    };
    let mut operations = synthesize(&state);
    if let Some(base) = db.get_meta("playlistLogBase").map_err(storage)?
        && db.get_meta("playlistLogNext").map_err(storage)?
            == db.get_meta("nextSequence").map_err(storage)?
    {
        // Use one source per change. Listening amounts already come from the daily
        // totals in the current snapshot, so only replay positions from the journal.
        operations.retain(|op| !op.change.affects_playlist_history());
        let before = serde_json::from_str(&base).map_err(storage)?;
        operations.extend(
            synthesize(&before)
                .into_iter()
                .filter(|op| op.change.affects_playlist_history()),
        );
        let mut stmt = db
            .connection()
            .prepare("SELECT operation FROM standalone_playlist_log ORDER BY seq")
            .map_err(storage)?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(storage)?;
        for row in rows {
            let mut op: Operation =
                serde_json::from_str(&row.map_err(storage)?).map_err(storage)?;
            if let crate::domain::types::Change::ReportPosition { listening, .. } = &mut op.change {
                *listening = None;
            }
            operations.push(op);
        }
        for (sequence, op) in operations.iter_mut().enumerate() {
            op.sequence = sequence as i64;
        }
    }
    let mut referenced: HashSet<&str> = downloads.iter().map(|d| d.episode_id.as_str()).collect();
    for op in &operations {
        referenced.extend(episode_ids(op));
    }
    let mut episodes: Vec<EpisodeRef> = referenced
        .into_iter()
        .filter_map(|id| refs.get(id).cloned())
        .collect();
    episodes.sort_by(|a, b| a.id.cmp(&b.id));
    let snapshot = SourceSnapshot {
        device_id,
        subscriptions,
        episodes,
        state,
        operations,
        downloads,
    };
    Ok((!snapshot.is_empty()).then_some(Source { snapshot, guids }))
}

/// Episode ids an operation refers to.
fn episode_ids(op: &Operation) -> Vec<&str> {
    use crate::domain::types::Change::*;
    match &op.change {
        AddEntry { episode_id, .. }
        | RemoveEntry { episode_id, .. }
        | ReportPosition { episode_id, .. }
        | MarkPlayed { episode_id, .. }
        | MarkUnplayed { episode_id }
        | SetStar { episode_id, .. } => vec![episode_id.as_str()],
        MoveEntry {
            episode_id, after, ..
        } => std::iter::once(episode_id.as_str())
            .chain(after.as_deref())
            .collect(),
        SetCursor { episode_id, .. } => episode_id.as_deref().into_iter().collect(),
        _ => Vec::new(),
    }
}

/// Preview counts, with the catalogue matched against the connected Library.
fn preview(
    source: &Source,
    target: &LocalDatabase,
    now: i64,
) -> Result<crate::session::BringOverPreview, String> {
    let snapshot = &source.snapshot;
    let mut counts = bring_over_plan::preview(&snapshot.state, snapshot.downloads.len(), now);
    let by_feed: HashMap<String, String> = target
        .list_subscriptions(true)
        .map_err(storage)?
        .into_iter()
        .map(|s| (s.feed_url, s.id))
        .collect();
    let mut stmt = target
        .connection()
        .prepare("SELECT guid FROM episode WHERE subscription_id = ?")
        .map_err(storage)?;
    for sub in &snapshot.subscriptions {
        let guids = source
            .guids
            .get(&sub.id)
            .map(Vec::as_slice)
            .unwrap_or_default();
        match by_feed.get(&sub.feed_url) {
            Some(target_id) => {
                counts.merged_subscriptions += 1;
                let have: HashSet<String> = stmt
                    .query_map([target_id], |r| r.get::<_, String>(0))
                    .map_err(storage)?
                    .filter_map(Result::ok)
                    .collect();
                let merged = guids.iter().filter(|g| have.contains(*g)).count();
                counts.merged_episodes += merged;
                counts.added_episodes += guids.len() - merged;
            }
            None => {
                counts.added_subscriptions += 1;
                counts.added_episodes += guids.len();
            }
        }
    }
    Ok(counts)
}

fn load_job(db: &LocalDatabase) -> Result<Option<Checkpoint>, String> {
    db.get_meta(JOB_KEY)
        .map_err(storage)?
        .map(|raw| serde_json::from_str(&raw).map_err(storage))
        .transpose()
}

fn save_job(db: &LocalDatabase, job: &Checkpoint) -> Result<(), String> {
    let raw = serde_json::to_string(job).map_err(storage)?;
    db.set_meta(JOB_KEY, &raw).map_err(storage)
}

fn subscription_body(s: &Subscription) -> Value {
    json!({
        "feedUrl": s.feed_url,
        "title": s.title,
        "author": s.author,
        "description": s.description,
        "artwork": s.artwork,
        "subscribedAt": s.subscribed_at,
        "unsubscribedAt": s.unsubscribed_at,
        "playedThreshold": s.played_threshold,
        "playbackSettings": s.playback_settings,
    })
}

/// One Podcast's Episodes in the server's Bring Over shape: identities are the
/// feed address and GUID, never this computer's ids.
fn episode_bodies(source: &LocalDatabase, sub: &Subscription) -> Result<Vec<Value>, String> {
    let mut stmt = source
        .connection()
        .prepare(
            "SELECT guid, title, description, published, duration, audio_url, artwork_url,
                    chapters, audio_updated_at
             FROM episode WHERE subscription_id = ? ORDER BY published, guid",
        )
        .map_err(storage)?;
    let rows = stmt
        .query_map([&sub.id], |r| {
            let artwork: Option<String> = r.get(6)?;
            let chapters: String = r.get(7)?;
            Ok(json!({
                "feedUrl": sub.feed_url,
                "guid": r.get::<_, String>(0)?,
                "title": r.get::<_, String>(1)?,
                "description": r.get::<_, String>(2)?,
                "published": r.get::<_, i64>(3)?,
                "duration": r.get::<_, Option<f64>>(4)?,
                "audioUrl": r.get::<_, String>(5)?,
                "artwork": artwork.map(|url| json!({ "url": url })),
                "chapters": serde_json::from_str::<Value>(&chapters).unwrap_or_else(|_| json!([])),
                "audioUpdatedAt": r.get::<_, Option<i64>>(8)?,
            }))
        })
        .map_err(storage)?;
    rows.collect::<Result<_, _>>().map_err(storage)
}

impl Job {
    fn stopped(&self) -> Result<(), String> {
        if self.stop.load(Ordering::SeqCst) {
            Err(STOPPED.into())
        } else {
            Ok(())
        }
    }

    fn sync(&self, db: &mut LocalDatabase, transport: &HttpTransport) -> Result<(), String> {
        self.stopped()?;
        SyncClient::new(transport.clone())
            .merging_first()
            .sync(db, &self.device_name)
            .map_err(fail)
    }

    fn run(&self, progress: &dyn Fn(Step)) -> Result<(), String> {
        let mut db = LocalDatabase::open(&self.target_db).map_err(storage)?;
        let Some(raw) = db.get_meta(SOURCE_KEY).map_err(storage)? else {
            return Ok(());
        };
        let snapshot: SourceSnapshot = serde_json::from_str(&raw).map_err(storage)?;
        let Some(mut job) = load_job(&db)? else {
            return Ok(());
        };
        if job.complete {
            return Ok(());
        }
        let transport = HttpTransport::new(self.address.clone(), self.access.clone());
        progress(Step::Progress(job.clone(), None));

        if !job.queued {
            let health = SyncClient::new(transport.clone())
                .health(&db)
                .map_err(fail)?;
            if snapshot.required_version() > health.protocol_version {
                return Err(bring_over_plan::UPDATE_SERVER.into());
            }

            let pending: Vec<&Subscription> = snapshot
                .subscriptions
                .iter()
                .filter(|s| !job.imported.contains(&s.id))
                .collect();
            if !pending.is_empty() {
                let source = LocalDatabase::open_read_only(&self.source_db).map_err(|_| {
                    "The original Library on this computer is missing, so Bring Over cannot continue."
                        .to_string()
                })?;
                for sub in pending {
                    self.stopped()?;
                    let episodes = episode_bodies(&source, sub)?;
                    let mut start = 0;
                    loop {
                        let end = (start + CHUNK).min(episodes.len());
                        let body = json!({
                            "subscriptions": (if start == 0 { vec![subscription_body(sub)] } else { Vec::new() }),
                            "episodes": &episodes[start..end],
                        });
                        transport
                            .request(
                                "POST",
                                "/api/subscriptions/bring-over",
                                Some(&body.to_string()),
                            )
                            .map_err(fail)?;
                        start = end;
                        if start >= episodes.len() {
                            break;
                        }
                    }
                    job.imported.push(sub.id.clone());
                    save_job(&db, &job)?;
                    progress(Step::Progress(job.clone(), None));
                }
            }
            self.sync(&mut db, &transport)?;

            let by_feed: HashMap<String, Subscription> = db
                .list_subscriptions(true)
                .map_err(storage)?
                .into_iter()
                .map(|s| (s.feed_url.clone(), s))
                .collect();
            for sub in &snapshot.subscriptions {
                if sub.unsubscribed_at.is_some() || job.subscribed.contains(&sub.id) {
                    continue;
                }
                self.stopped()?;
                if by_feed
                    .get(&sub.feed_url)
                    .is_none_or(|t| t.unsubscribed_at.is_some())
                {
                    let body = json!({ "feedUrl": sub.feed_url }).to_string();
                    transport
                        .request("POST", "/api/subscriptions", Some(&body))
                        .map_err(fail)?;
                }
                job.subscribed.push(sub.id.clone());
                save_job(&db, &job)?;
            }
            self.sync(&mut db, &transport)?;

            let target = self.target(&db, &snapshot, health.protocol_version)?;
            let (operations, downloads) = bring_over_plan::map_operations(&snapshot, &target)?;
            self.stopped()?;
            let device = Device {
                id: snapshot.device_id.clone(),
                name: SOURCE_DEVICE_NAME.into(),
                kind: DeviceKind::Desktop,
                registered_at: snapshot
                    .operations
                    .iter()
                    .map(|op| op.recorded_at)
                    .min()
                    .unwrap_or_else(now_ms),
            };
            let body = serde_json::to_string(&device).map_err(storage)?;
            transport
                .request("POST", "/api/devices", Some(&body))
                .map_err(fail)?;

            job.queued = true;
            job.downloads = downloads;
            let fresh = queue(&db, &operations, &job)?;
            let local = apply_operations(&db.load_state().map_err(storage)?, &fresh, None).state;
            db.save_state(&local).map_err(storage)?;
            progress(Step::Progress(job.clone(), None));
        }
        self.sync(&mut db, &transport)?;

        let pending: Vec<_> = job
            .downloads
            .iter()
            .filter(|d| !job.copied.contains(&d.source))
            .cloned()
            .collect();
        if !pending.is_empty() {
            let source = DownloadFiles::new(&self.source_downloads).map_err(storage)?;
            let target = DownloadFiles::new(&self.target_downloads).map_err(storage)?;
            for item in pending {
                self.stopped()?;
                let copied = copy_download(&source, &target, &item.source, &item.target)?;
                if let Some(bytes) = copied {
                    db.record_download(&DownloadRecord {
                        episode_id: item.target.clone(),
                        manual: true,
                        bytes,
                        saved_at: now_ms(),
                    })
                    .map_err(storage)?;
                }
                job.copied.push(item.source.clone());
                save_job(&db, &job)?;
                progress(Step::Progress(
                    job.clone(),
                    copied.map(|_| item.target.clone()),
                ));
            }
        }

        job.complete = true;
        save_job(&db, &job)?;
        db.delete_meta(SOURCE_KEY).map_err(storage)?;
        progress(Step::Progress(job, None));
        Ok(())
    }

    /// How the snapshot's ids land in the connected Library after its catalogue arrived.
    fn target(
        &self,
        db: &LocalDatabase,
        snapshot: &SourceSnapshot,
        version: i64,
    ) -> Result<Target, String> {
        let by_feed: HashMap<String, String> = db
            .list_subscriptions(true)
            .map_err(storage)?
            .into_iter()
            .map(|s| (s.feed_url, s.id))
            .collect();
        let subscriptions: HashMap<String, String> = snapshot
            .subscriptions
            .iter()
            .filter_map(|s| by_feed.get(&s.feed_url).map(|t| (s.id.clone(), t.clone())))
            .collect();
        let mut episodes = HashMap::new();
        let mut stmt = db
            .connection()
            .prepare("SELECT id FROM episode WHERE subscription_id = ? AND guid = ?")
            .map_err(storage)?;
        for e in &snapshot.episodes {
            let Some(sub) = subscriptions.get(&e.subscription_id) else {
                continue;
            };
            if let Some(id) = stmt
                .query_row([sub, &e.guid], |r| r.get::<_, String>(0))
                .optional()
                .map_err(storage)?
            {
                episodes.insert(e.id.clone(), id);
            }
        }
        let device_id = db
            .get_meta("deviceId")
            .map_err(storage)?
            .ok_or_else(|| "Sync the Library once, then retry.".to_string())?;
        Ok(Target {
            subscriptions,
            episodes,
            device_id,
            server_version: version,
            state: db.load_state().map_err(storage)?,
        })
    }
}

/// Add the operations to the outbox and save the checkpoint in one transaction.
/// Ids already there (from an interrupted attempt) are kept as they were.
fn queue(
    db: &LocalDatabase,
    operations: &[Operation],
    job: &Checkpoint,
) -> Result<Vec<Operation>, String> {
    let conn = db.connection();
    conn.execute_batch("BEGIN IMMEDIATE").map_err(storage)?;
    let result = (|| -> Result<Vec<Operation>, String> {
        let mut fresh = Vec::new();
        for op in operations {
            let raw = serde_json::to_string(op).map_err(storage)?;
            let added = conn
                .execute(
                    "INSERT OR IGNORE INTO outbox (id, operation) VALUES (?, ?)",
                    rusqlite::params![op.id, raw],
                )
                .map_err(storage)?;
            if added > 0 {
                fresh.push(op.clone());
            }
        }
        save_job(db, job)?;
        Ok(fresh)
    })();
    match result {
        Ok(fresh) => {
            conn.execute_batch("COMMIT").map_err(storage)?;
            Ok(fresh)
        }
        Err(error) => {
            let _ = conn.execute_batch("ROLLBACK");
            Err(error)
        }
    }
}

/// Copy one stored download into the connected Library, returning its size, or
/// `None` when the source file is gone. An existing target file is kept.
fn copy_download(
    source: &DownloadFiles,
    target: &DownloadFiles,
    from: &str,
    to: &str,
) -> Result<Option<i64>, String> {
    let dest = target.path_for(to);
    if dest.is_file() {
        return Ok(fs::metadata(&dest).ok().map(|m| m.len() as i64));
    }
    let src = source.path_for(from);
    if !src.is_file() {
        return Ok(None);
    }
    let part = dest.with_extension("part");
    let copy = || -> std::io::Result<i64> {
        let bytes = fs::copy(&src, &part)?;
        fs::rename(&part, &dest)?;
        Ok(bytes as i64)
    };
    match copy() {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) => {
            let _ = fs::remove_file(&part);
            Err(format!("Could not copy a download: {error}"))
        }
    }
}

impl SessionActor {
    pub(super) fn handle_bring_over(&mut self, sub: &str) {
        match sub {
            "inspect" => self.bring_over_inspect(false),
            "retry" => self.bring_over_inspect(true),
            "show" if self.bring_over.snapshot.status == "offer" => {
                self.bring_over.snapshot.open = true;
                self.emit_bring_over();
            }
            "decline" => {
                if let Some(db) = self.db.as_ref() {
                    let _ = db.delete_meta(OFFER_KEY);
                }
                self.bring_over.snapshot.open = false;
                self.emit_bring_over();
            }
            "accept" => self.bring_over_accept(),
            _ => {}
        }
    }

    /// After opening a connected Library: offer the preview on its own when the
    /// person came from the Standalone Library, and resume a saved transfer.
    pub(super) fn bring_over_opened(&mut self, from_standalone: bool) {
        if from_standalone
            && let Some(db) = self.db.as_ref()
            && db.get_meta(JOB_KEY).ok().flatten().is_none()
        {
            let _ = db.set_meta(OFFER_KEY, "automatic");
        }
        self.bring_over_inspect(false);
    }

    /// Stop a running transfer and forget the window, as the Library changes.
    pub(super) fn reset_bring_over(&mut self) {
        if let Some(stop) = self.bring_over.stop.take() {
            stop.store(true, Ordering::SeqCst);
        }
        let shown = !self.bring_over.snapshot.status.is_empty();
        self.bring_over = BringOverView::default();
        if shown {
            self.emit_bring_over();
        }
    }

    fn emit_bring_over(&self) {
        let _ = self
            .events
            .try_send(Event::BringOver(self.bring_over.snapshot.clone()));
    }

    fn bring_over_set(&mut self, status: &str, error: String) {
        let view = &mut self.bring_over.snapshot;
        view.status = status.into();
        view.error = error;
        view.busy = self.bring_over.running || self.bring_over.inspecting;
        if status != "offer" {
            view.open = false;
        }
        self.emit_bring_over();
    }

    fn bring_over_inspect(&mut self, force: bool) {
        let view = &self.bring_over;
        if view.running || view.inspecting {
            return;
        }
        if !force
            && matches!(
                view.snapshot.status.as_str(),
                "offer" | "complete" | "unavailable"
            )
        {
            self.emit_bring_over();
            return;
        }
        let (Some(address), Some(db_path), Some(db)) =
            (self.server.clone(), self.db_path.clone(), self.db.as_ref())
        else {
            self.bring_over_set("unavailable", String::new());
            return;
        };
        self.bring_over.snapshot.address = address.origin().to_owned();
        match load_job(db) {
            Ok(Some(job)) => {
                let total = db
                    .get_meta(SOURCE_KEY)
                    .ok()
                    .flatten()
                    .and_then(|raw| serde_json::from_str::<SourceSnapshot>(&raw).ok());
                if let Some(source) = total {
                    self.bring_over.snapshot.feed_total = source.subscriptions.len();
                    self.bring_over.snapshot.download_total = source.downloads.len();
                }
                self.bring_over_progress(&job, None);
                if job.complete {
                    self.bring_over_set("complete", String::new());
                } else {
                    self.bring_over_resume();
                }
                return;
            }
            Ok(None) => {}
            Err(error) => {
                self.bring_over_set("error", error);
                return;
            }
        }
        // Match against the catalogue once the sync that opened the Library is done.
        if self.sync_in_flight {
            self.spawn_task(
                "podlist-bring-over-wait",
                || std::thread::sleep(Duration::from_millis(250)),
                move |actor, ()| actor.bring_over_inspect(force),
            );
            return;
        }
        let automatic = db.get_meta(OFFER_KEY).ok().flatten().as_deref() == Some("automatic");
        self.bring_over.inspecting = true;
        self.bring_over.snapshot.busy = true;
        let source_dir = self.data_dir.join("standalone");
        self.spawn_task(
            "podlist-bring-over-inspect",
            move || -> Result<Option<(SourceSnapshot, crate::session::BringOverPreview)>, String> {
                let now = now_ms();
                let Some(source) = read_source(&source_dir, now)? else {
                    return Ok(None);
                };
                let target = LocalDatabase::open_read_only(&db_path).map_err(storage)?;
                let counts = preview(&source, &target, now)?;
                Ok(Some((source.snapshot, counts)))
            },
            move |actor, result| {
                actor.bring_over.inspecting = false;
                match result {
                    Ok(Some((snapshot, counts))) => {
                        let view = &mut actor.bring_over.snapshot;
                        view.preview = counts;
                        view.feed_total = snapshot.subscriptions.len();
                        view.download_total = snapshot.downloads.len();
                        view.feeds = 0;
                        view.downloads = 0;
                        view.open = automatic;
                        actor.bring_over.offer = Some(snapshot);
                        actor.bring_over_set("offer", String::new());
                    }
                    Ok(None) => actor.bring_over_set("unavailable", String::new()),
                    Err(error) => actor.bring_over_set("error", error),
                }
            },
        );
    }

    fn bring_over_accept(&mut self) {
        if self.bring_over.snapshot.status != "offer" || self.bring_over.running {
            return;
        }
        let Some(snapshot) = self.bring_over.offer.take() else {
            return;
        };
        let Some(db) = self.db.as_mut() else {
            return;
        };
        let saved = (|| -> Result<(), String> {
            if load_job(db)?.is_some() {
                return Ok(());
            }
            let source = serde_json::to_string(&snapshot).map_err(storage)?;
            let job = serde_json::to_string(&Checkpoint::default()).map_err(storage)?;
            db.set_meta_batch(&[(SOURCE_KEY.into(), source), (JOB_KEY.into(), job)])
                .map_err(storage)?;
            let _ = db.delete_meta(OFFER_KEY);
            Ok(())
        })();
        if let Err(error) = saved {
            self.bring_over.offer = Some(snapshot);
            self.bring_over_set("error", error);
            return;
        }
        let view = &mut self.bring_over.snapshot;
        view.feed_total = snapshot.subscriptions.len();
        view.download_total = snapshot.downloads.len();
        view.open = false;
        self.bring_over_resume();
    }

    fn bring_over_progress(&mut self, job: &Checkpoint, copied: Option<String>) {
        let view = &mut self.bring_over.snapshot;
        view.feeds = job.imported.len();
        view.downloads = job.copied.len();
        if !job.downloads.is_empty() {
            view.download_total = job.downloads.len();
        }
        if let Some(target) = copied {
            self.download_stored(target);
        }
    }

    fn bring_over_resume(&mut self) {
        if self.bring_over.running {
            return;
        }
        let (Some(address), Some(db_path)) = (self.server.clone(), self.db_path.clone()) else {
            return;
        };
        // Wait for a sync already running so the two never interleave.
        if self.sync_in_flight {
            self.bring_over_set("pending", String::new());
            self.spawn_task(
                "podlist-bring-over-wait",
                || std::thread::sleep(Duration::from_millis(250)),
                |actor, ()| actor.bring_over_resume(),
            );
            return;
        }
        self.sync_in_flight = true;
        self.bring_over.holds_sync = true;
        self.bring_over.running = true;
        let stop = Arc::new(AtomicBool::new(false));
        self.bring_over.stop = Some(stop.clone());
        self.bring_over_set("pending", String::new());

        let base = db_path.parent().map(Path::to_path_buf).unwrap_or_default();
        let source = self.data_dir.join("standalone");
        let job = Job {
            target_db: db_path,
            target_downloads: base.join("downloads"),
            source_db: source.join("library.sqlite"),
            source_downloads: source.join("downloads"),
            address,
            access: self.access.clone(),
            device_name: super::device_display_name(),
            stop,
        };
        let msg_tx = self.msg_tx.clone();
        let epoch = self.profile_epoch;
        self.spawn_task(
            "podlist-bring-over",
            move || {
                let progress = move |step: Step| {
                    let Step::Progress(job, copied) = step;
                    let _ = msg_tx.try_send(super::InternalMsg::Task {
                        profile_epoch: epoch,
                        run: Box::new(move |actor| {
                            actor.bring_over_progress(&job, copied);
                            actor.emit_bring_over();
                        }),
                    });
                };
                job.run(&progress)
            },
            |actor, result| actor.bring_over_finished(result),
        );
    }

    fn bring_over_finished(&mut self, result: Result<(), String>) {
        self.bring_over.running = false;
        self.bring_over.stop = None;
        if self.bring_over.holds_sync {
            self.bring_over.holds_sync = false;
            self.sync_in_flight = false;
        }
        self.reload_state_from_db();
        match result {
            Ok(()) => {
                self.bring_over_set("complete", String::new());
                self.emit_notice(DONE.into());
            }
            Err(error) => self.bring_over_set("error", error),
        }
        self.emit_library();
        if self.sync_pending {
            self.sync_pending = false;
            self.trigger_sync();
        }
    }
}
