//! Apply this Device's Download Rules off the session thread. Manual and automatic
//! requests share two transfer slots. Only the actor commits a finished transfer.
use super::{PlaybackDetail, SessionActor, now_millis};
use crate::domain::downloads::{
    DownloadPlan, EpisodeFacts, RuleFacts, StoredFacts, plan_downloads,
};
use crate::domain::types::{Change, DownloadMode, DownloadRule};
use crate::storage::{DownloadFiles, DownloadRecord, LocalDatabase, StorageError};
use crate::sync::{
    HttpTransport, ServerAccess, ServerAddress, SyncTransport, look_up_chapters,
    transport::episode_audio_reader,
};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct Jobs {
    due: Option<Instant>,
    planning: bool,
    manual: VecDeque<(String, String)>,
    automatic: VecDeque<String>,
    running: HashMap<String, Transfer>,
    // Explicit removal wins until the rule stops asking for this Episode.
    removed: HashSet<String>,
}

struct Transfer {
    manual: bool,
    cancelled: Arc<AtomicBool>,
}

// Removing the transfer releases its slot immediately. Ignore late answers, even
// when a retry for the very same Episode has already started.
impl Drop for Transfer {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

pub(super) fn affects_plan(change: &Change) -> bool {
    matches!(
        change,
        Change::AddEntry { .. }
            | Change::RemoveEntry { .. }
            | Change::MarkPlayed { .. }
            | Change::FinishEntry { .. }
            | Change::MarkUnplayed { .. }
            | Change::MarkSubscriptionPlayed { .. }
            | Change::SetStar { .. }
            | Change::DeletePlaylist { .. }
            | Change::RestorePlaylist { .. }
            | Change::Rewind { .. }
            | Change::SetDownloadRule { .. }
    )
}

fn plan(
    path: &Path,
    files: &DownloadFiles,
    mine: Vec<DownloadRule>,
) -> Result<DownloadPlan, StorageError> {
    let db = LocalDatabase::open(path)?;
    let mut legacy: HashMap<_, _> = db.list_meta_by_prefix("ruleSince:")?.into_iter().collect();
    let now = now_millis();
    let mut rules = Vec::new();
    let mut fresh = HashMap::new();
    for rule in mine {
        let mut since = rule.since.unwrap_or(0);
        if rule.mode == DownloadMode::AllNew {
            if rule.since.is_none() {
                let key = format!("ruleSince:{}", rule.subscription_id);
                since = match legacy.remove(&key).and_then(|s| s.parse().ok()) {
                    Some(date) => date,
                    None => {
                        db.set_meta(&key, &now.to_string())?;
                        now
                    }
                };
            }
            fresh.insert(rule.subscription_id.clone(), since);
        }
        rules.push(RuleFacts {
            subscription_id: rule.subscription_id,
            mode: rule.mode,
            keep_at_most: rule.keep_at_most,
            since,
        });
    }
    for key in legacy.keys() {
        db.delete_meta(key)?;
    }

    // Use the Entry and Published indexes. No full catalogue scan, even for a
    // large Library. Unsubscribed or not-yet-synced Episodes keep their files.
    let mut stmt = db.connection().prepare(
        "WITH candidates(id) AS (
            SELECT episode_id FROM entry_index
            UNION SELECT episode_id FROM download
            UNION SELECT e.id FROM json_each(?) r JOIN episode e
                ON e.subscription_id = r.key AND e.published >= r.value
         )
         SELECT e.id, e.subscription_id, e.published, s.played_at IS NOT NULL,
                coalesce(s.starred, 0), EXISTS (SELECT 1 FROM entry_index x WHERE x.episode_id = e.id),
                d.manual
         FROM candidates c JOIN episode e ON e.id = c.id
         JOIN subscription p ON p.id = e.subscription_id
         LEFT JOIN episode_state s ON s.episode_id = e.id
         LEFT JOIN download d ON d.episode_id = e.id
         WHERE p.unsubscribed_at IS NULL")?;
    let mut rows = stmt.query([serde_json::to_string(&fresh)?])?;
    let mut episodes = Vec::new();
    let mut stored = Vec::new();
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        if let Some(manual) = row.get(6)?
            && files.exists(&id)
        {
            stored.push(StoredFacts {
                episode_id: id.clone(),
                manual,
            });
        }
        episodes.push(EpisodeFacts {
            id,
            subscription_id: row.get(1)?,
            published: row.get(2)?,
            played: row.get(3)?,
            starred: row.get(4)?,
            entry: row.get(5)?,
        });
    }
    Ok(plan_downloads(&rules, &episodes, &stored))
}

// A cancelled transfer or a result for an old profile leaves no playable file.
struct Part(PathBuf, i64);
impl Drop for Part {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn fetch(
    path: &Path,
    url: &str,
    server: Option<(&ServerAddress, &ServerAccess)>,
    cancelled: &AtomicBool,
) -> Result<i64, String> {
    if cancelled.load(Ordering::Acquire) {
        return Err("Cancelled".into());
    }
    let mut body = episode_audio_reader(url, server).map_err(|e| e.to_string())?;
    let mut file = fs::File::create(path).map_err(|e| e.to_string())?;
    let mut buf = [0; 32 * 1024];
    let mut bytes = 0;
    while !cancelled.load(Ordering::Acquire) {
        let n = body.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(bytes);
        }
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        bytes += n as i64;
    }
    Err("Cancelled".into())
}

// A failed SQL commit has already rolled back the record. Roll the rename
// back as well, whether this was a new download or a removal.
fn commit_move(
    db: &mut LocalDatabase,
    from: &Path,
    to: &Path,
    edit: impl FnOnce(&LocalDatabase) -> Result<bool, StorageError>,
) -> Result<bool, StorageError> {
    let mut moved = false;
    let mut backup = None;
    let result = db.atomically(|db| {
        if !edit(db)? {
            return Ok(false);
        }
        if to.is_file() {
            let old = to.with_extension(format!("{}.previous", uuid::Uuid::new_v4()));
            fs::rename(to, &old)?;
            backup = Some(old);
        }
        fs::rename(from, to)?;
        moved = true;
        Ok(true)
    });
    if let Some(old) = backup {
        if result.is_err() {
            fs::rename(old, to)?;
        } else if let Err(error) = fs::remove_file(old) {
            eprintln!("Could not remove previous download: {error}");
        }
    } else if moved && result.is_err() {
        fs::rename(to, from)?;
    }
    result
}

fn discard(
    db: &mut LocalDatabase,
    path: &Path,
    id: &str,
    explicit: bool,
) -> Result<bool, StorageError> {
    if !path.try_exists()? {
        db.delete_download(id)?;
        return Ok(true);
    }
    let staged = path.with_extension(format!("{}.remove", uuid::Uuid::new_v4()));
    let mut previous = None;
    let moved = commit_move(db, path, &staged, |db| {
        // A manual request or a remote Star can arrive while planning.
        if !explicit {
            let allowed: bool = db.connection().query_row(
                "SELECT EXISTS(SELECT 1 FROM download d JOIN episode e ON e.id = d.episode_id
                 JOIN subscription p ON p.id = e.subscription_id
                 LEFT JOIN episode_state s ON s.episode_id = d.episode_id
                 WHERE d.episode_id = ? AND d.manual = 0 AND coalesce(s.starred, 0) = 0
                 AND p.unsubscribed_at IS NULL)",
                [id],
                |r| r.get(0),
            )?;
            if !allowed {
                return Ok(false);
            }
        }
        previous = db.get_download(id)?;
        db.delete_download(id)?;
        Ok(true)
    })?;
    if moved && let Err(error) = fs::remove_file(&staged) {
        fs::rename(staged, path)?;
        if let Some(record) = previous {
            db.record_download(&record)?;
        }
        return Err(error.into());
    }
    Ok(moved)
}

impl SessionActor {
    pub(super) fn schedule_downloads(&mut self) {
        if self.unmerged()
            || (self.state.download_rules.is_empty() && self.download_status.is_empty())
        {
            return;
        }
        let jobs = &mut self.download_jobs;
        let already_waiting = jobs
            .due
            .replace(Instant::now() + Duration::from_secs(1))
            .is_some();
        if !already_waiting && !jobs.planning {
            self.plan_when_ready();
        }
    }

    fn plan_when_ready(&mut self) {
        let (Some(due), Some(path), Some(files)) = (
            self.download_jobs.due,
            self.db_path.clone(),
            self.downloads.clone(),
        ) else {
            return;
        };
        if let Some(delay) = due.checked_duration_since(Instant::now()) {
            self.after(delay, Self::plan_when_ready);
            return;
        }
        self.download_jobs.due = None;
        self.download_jobs.planning = true;
        let device = self.ensure_device_id();
        let mine = self
            .state
            .download_rules
            .iter()
            .filter(|r| r.device_id == device)
            .cloned()
            .collect();
        self.spawn_task(
            "podlist-download-plan",
            move || plan(&path, &files, mine),
            |actor, result| {
                actor.download_jobs.planning = false;
                if actor.download_jobs.due.is_some() {
                    actor.plan_when_ready();
                    return;
                }
                match result {
                    Ok(plan) => actor.apply_download_plan(plan),
                    Err(error) => actor.emit_error(format!("Could not plan downloads: {error}")),
                }
            },
        );
    }

    fn apply_download_plan(&mut self, plan: DownloadPlan) {
        let mut changed = false;
        for id in plan.discard {
            if !self.replacing_download(&id) {
                changed |= self.remove_download(&id, false);
            }
        }
        let jobs = &mut self.download_jobs;
        let wanted: HashSet<_> = plan.fetch.iter().collect();
        jobs.removed.retain(|id| wanted.contains(id));
        jobs.running.retain(|id, transfer| {
            let keep = transfer.manual || wanted.contains(id);
            if !keep {
                changed |= self.download_status.remove(id).is_some();
            }
            keep
        });
        for id in jobs.automatic.drain(..) {
            self.download_status.remove(&id);
            changed = true;
        }
        for id in plan.fetch {
            if self.download_status.get(&id).is_some_and(|s| s == "stored")
                && self.downloads.as_ref().is_some_and(|f| !f.exists(&id))
            {
                self.download_status.remove(&id);
            }
            if !self.download_status.contains_key(&id) && !jobs.removed.contains(&id) {
                self.download_status.insert(id.clone(), "queued".into());
                jobs.automatic.push_back(id);
                changed = true;
            }
        }
        self.run_downloads();
        if changed {
            self.emit_library();
        }
    }

    pub(super) fn handle_download(&mut self, id: &str) {
        if id.is_empty() {
            return;
        }
        if let Some(detail) = self.playback_detail(id) {
            self.start_download(id, detail);
        } else {
            self.remember(id);
            self.download_pending(id.to_owned());
        }
    }

    pub(super) fn start_download(&mut self, id: &str, detail: PlaybackDetail) {
        let jobs = &mut self.download_jobs;
        jobs.removed.remove(id);
        if let Some(transfer) = jobs.running.get_mut(id) {
            transfer.manual = true;
            self.download_status
                .insert(id.to_owned(), "transferring".into());
        } else if !jobs.manual.iter().any(|(queued, _)| queued == id) {
            jobs.automatic.retain(|queued| queued != id);
            jobs.manual.push_back((id.to_owned(), detail.audio_url));
            self.download_status.insert(id.to_owned(), "queued".into());
            self.run_downloads();
        }
        self.emit_library();
    }

    fn run_downloads(&mut self) {
        while self.download_jobs.running.len() < 2 {
            let (id, url, manual) = if let Some((id, url)) = self.download_jobs.manual.pop_front() {
                (id, url, true)
            } else {
                if self.download_jobs.due.is_some() || self.download_jobs.planning {
                    break;
                }
                let Some(id) = self.download_jobs.automatic.pop_front() else {
                    break;
                };
                let Some(detail) = self.playback_detail(&id) else {
                    self.download_status.remove(&id);
                    continue;
                };
                (id, detail.audio_url, false)
            };
            let (Some(db_path), Some(files)) = (self.db_path.clone(), self.downloads.clone())
            else {
                return;
            };
            let cancelled = Arc::new(AtomicBool::new(false));
            self.download_jobs.running.insert(
                id.clone(),
                Transfer {
                    manual,
                    cancelled: cancelled.clone(),
                },
            );
            let stop = cancelled.clone();
            self.download_status
                .insert(id.clone(), "transferring".into());
            let server = self.server.clone();
            let access = self.access.clone();
            let ep = id.clone();
            self.spawn_task(
                "podlist-download",
                move || -> Result<Part, String> {
                    let srv = server.as_ref().map(|a| (a, &access));
                    let mut file = Part(
                        files
                            .path_for(&ep)
                            .with_extension(format!("{}.part", uuid::Uuid::new_v4())),
                        0,
                    );
                    file.1 = fetch(&file.0, &url, srv, &stop).or_else(|error| {
                        let Some(address) = &server else {
                            return Err(error);
                        };
                        let encoded: String =
                            url::form_urlencoded::byte_serialize(ep.as_bytes()).collect();
                        let proxy = format!("{}/api/episodes/{encoded}/audio", address.origin());
                        if proxy == url {
                            return Err(error);
                        }
                        fetch(&file.0, &proxy, srv, &stop)
                    })?;
                    if stop.load(Ordering::Acquire) {
                        return Err("Cancelled".into());
                    }
                    let mut db = LocalDatabase::open(&db_path).map_err(|e| e.to_string())?;
                    let transport = server.map(|a| HttpTransport::new(a, access));
                    let ask = transport.as_ref().map(|t| t as &dyn SyncTransport);
                    let _ = look_up_chapters(&mut db, &ep, ask, Some(&file.0));
                    Ok(file)
                },
                move |actor, result| {
                    if !cancelled.load(Ordering::Acquire) {
                        actor.download_finished(id, result);
                    }
                },
            );
        }
    }

    fn download_finished(&mut self, id: String, result: Result<Part, String>) {
        let Some(transfer) = self.download_jobs.running.remove(&id) else {
            return;
        };
        let (Some(db), Some(files)) = (&mut self.db, &self.downloads) else {
            return;
        };
        let path = files.path_for(&id);
        let saved = result.and_then(|part| {
            commit_move(db, &part.0, &path, |db| {
                // Only an explicit request replaces existing audio. A Bring Over
                // may have landed while an automatic download was on its way.
                if !transfer.manual && path.is_file() {
                    return Ok(false);
                }
                let manual = transfer.manual || db.get_download(&id)?.is_some_and(|r| r.manual);
                db.record_download(&DownloadRecord {
                    episode_id: id.clone(),
                    manual,
                    bytes: part.1,
                    saved_at: now_millis(),
                })?;
                Ok(true)
            })
            .map_err(|e| e.to_string())
        });
        match saved {
            Ok(_) => {
                self.download_stored(id.clone());
                self.play_download(&id);
            }
            Err(error) => {
                let status = if path.is_file() { "stored" } else { "failed" };
                self.download_status.insert(id.clone(), status.into());
                self.emit_error(format!("Download failed: {error}"));
            }
        }
        self.show_chapters(&id);
        // A plan read before this transfer landed can have missed a discard.
        if !transfer.manual && self.download_jobs.planning {
            self.schedule_downloads();
        }
        self.run_downloads();
        self.emit_library();
    }

    fn replacing_download(&self, id: &str) -> bool {
        matches!(
            self.download_status.get(id).map(String::as_str),
            Some("queued" | "transferring")
        ) && self
            .downloads
            .as_ref()
            .is_some_and(|files| files.exists(id))
    }

    pub(super) fn handle_remove_download(&mut self, id: &str) {
        if id.is_empty() {
            return;
        }
        if self.replacing_download(id) {
            // Cancel the replacement, leaving the previous file and its map intact.
            self.download_status.insert(id.to_owned(), "stored".into());
        } else if !self.remove_download(id, true) {
            return;
        }
        self.download_jobs.running.remove(id);
        self.download_jobs.removed.insert(id.to_owned());
        self.download_jobs.manual.retain(|(queued, _)| queued != id);
        self.download_jobs.automatic.retain(|queued| queued != id);
        self.run_downloads();
        self.schedule_downloads();
        self.emit_library();
    }

    fn remove_download(&mut self, id: &str, explicit: bool) -> bool {
        let (Some(db), Some(files)) = (&mut self.db, &self.downloads) else {
            return false;
        };
        match discard(db, &files.path_for(id), id, explicit) {
            Ok(true) => {
                self.download_status.remove(id);
                if let Some(gains) = self.gains.as_ref() {
                    gains.removed(&files.path_for(id));
                }
                true
            }
            Ok(false) => false,
            Err(error) => {
                self.emit_error(format!("Could not remove download: {error}"));
                false
            }
        }
    }
}
