//! SyncClient and WebSocket live-update listener (`SyncClient.swift`).

use super::address::{ServerAccess, ServerAddress};
use super::first_merge::{self, Recorded};
use super::read_ahead::{Page, ReadAhead, Ready};
use super::standalone::now_millis;
use super::transport::SyncTransport;
use crate::domain::protocol::{
    LEGACY_VERSION, PROTOCOL_VERSION, Replica, ReplicaEvent, minimum_version, required_version,
    unknown_operations,
};
use crate::domain::types::{Change, Device, DeviceKind, Episode, Operation, State, Subscription};
use crate::storage::import::{CatalogueBatch, CatalogueRow, Imported, More};
use crate::storage::importing::{Aside, Seen};
use crate::storage::log_keeper::LogKeeper;
use crate::storage::{EditState, Importing, LocalDatabase, StorageError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Health {
    pub status: String,
    pub protocol_version: i64,
    #[serde(default)]
    pub release: Option<String>,
}

impl Health {
    fn save_version(&self, db: &LocalDatabase) -> Result<(), SyncError> {
        Ok(db.set_meta("serverProtocolVersion", &self.protocol_version.to_string())?)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PullPage {
    pub cursor: i64,
    pub snapshot: Option<State>,
    pub operations: Vec<Operation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryPage {
    pub cursor: i64,
    pub subscriptions: Vec<Subscription>,
    pub episodes: Vec<Episode>,
    pub more: bool,
    #[serde(default)]
    pub referenced_subscriptions: Option<Vec<Subscription>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncCompatibilityFailure {
    #[serde(rename = "_tag")]
    pub tag: String,
    #[serde(default)]
    pub minimum_protocol_version: Option<i64>,
    #[serde(default)]
    pub server_protocol_version: Option<i64>,
}

impl SyncCompatibilityFailure {
    pub fn is_compatibility_error(&self) -> bool {
        matches!(self.tag.as_str(), "UpdateRequired" | "UnsupportedOperation")
    }

    /// Which side has to be updated: the server, or this app.
    pub fn server_too_old(&self) -> bool {
        self.tag != "UpdateRequired"
    }

    pub fn message(&self) -> &'static str {
        if self.server_too_old() {
            "Update the PodList server to keep syncing"
        } else {
            "Update PodList to keep syncing"
        }
    }
}

#[derive(Debug)]
pub enum SyncError {
    Unauthorized,
    HttpStatus(u16),
    Network(String),
    InvalidResponse(String),
    Compatibility(SyncCompatibilityFailure),
    Storage(StorageError),
    Json(serde_json::Error),
}

impl fmt::Display for SyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unauthorized => {
                f.write_str("Device pairing required. Pair this device in Settings → Server.")
            }
            Self::HttpStatus(code) => write!(f, "Server returned HTTP {code}"),
            Self::Network(msg) => write!(f, "Network error: {msg}"),
            Self::InvalidResponse(msg) => write!(f, "Invalid PodList response: {msg}"),
            Self::Compatibility(c) => f.write_str(c.message()),
            Self::Storage(e) => write!(f, "{e}"),
            Self::Json(e) => write!(f, "JSON error: {e}"),
        }
    }
}

impl std::error::Error for SyncError {}

impl From<StorageError> for SyncError {
    fn from(e: StorageError) -> Self {
        Self::Storage(e)
    }
}

impl From<serde_json::Error> for SyncError {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}

fn with_ids(changes: Vec<(Change, i64)>) -> Vec<(String, Change, i64)> {
    let named = |(change, at)| (Uuid::new_v4().to_string(), change, at);
    changes.into_iter().map(named).collect()
}

/// The most one push carries, unless a single edit is larger. The server refuses a body over
/// 16 MB, which about 69,000 stars make.
const MOST_PUSHED: usize = 4 * 1024 * 1024;

#[derive(Deserialize)]
struct PushResult {
    #[allow(dead_code)]
    cursor: i64,
    #[allow(dead_code)]
    accepted: i64,
}

/// How the desktop session follows and steers a sync running on another thread.
pub(crate) struct ImportHooks<'a> {
    /// Leave search indexing for later (see `commit_catalogue_page`).
    pub defer: bool,
    /// Set when the server announced a change, to pull State before the import ends.
    pub state_due: &'a AtomicBool,
    pub progress: &'a mut dyn FnMut(ImportStep),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportStep {
    /// Playlists, Views and Episode states were merged.
    State,
    /// More of the catalogue is saved.
    Catalogue,
}

/// What each step saved, and the Episodes received so far. Called with no lock held.
type Progress<'a> = &'a mut dyn FnMut(ImportStep, usize);

fn lock(db: &Mutex<LocalDatabase>) -> Result<MutexGuard<'_, LocalDatabase>, SyncError> {
    db.lock()
        .map_err(|_| SyncError::InvalidResponse("Database mutex poisoned".into()))
}

// Compatibility failures pause syncing, even when the other request also failed.
fn sync_result(
    state: Result<(), SyncError>,
    library: Result<(), SyncError>,
) -> Result<(), SyncError> {
    match (state, library) {
        (Err(e @ SyncError::Compatibility(_)), _) | (_, Err(e @ SyncError::Compatibility(_))) => {
            Err(e)
        }
        (state, library) => state.and(library),
    }
}

fn require_version(minimum: i64, server: i64) -> Result<(), SyncError> {
    if server < minimum {
        return Err(SyncError::Compatibility(SyncCompatibilityFailure {
            tag: "UnsupportedOperation".into(),
            minimum_protocol_version: Some(minimum),
            server_protocol_version: Some(server),
        }));
    }
    Ok(())
}

/// Sync engine operating over [`LocalDatabase`] and [`SyncTransport`].
pub struct SyncClient<T: SyncTransport> {
    transport: T,
    device_kind: DeviceKind,
    blocked: Option<SyncCompatibilityFailure>,
    merges_first: bool,
}

impl<T: SyncTransport> SyncClient<T> {
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            device_kind: DeviceKind::Desktop,
            blocked: None,
            merges_first: false,
        }
    }

    /// Send no edit before the server's State has been merged once, so that what the edits
    /// replace is known and they can be undone exactly. They wait in the outbox until then.
    pub fn merging_first(mut self) -> Self {
        self.merges_first = true;
        self
    }

    pub fn with_device_kind(mut self, device_kind: DeviceKind) -> Self {
        self.device_kind = device_kind;
        self
    }

    pub fn transport(&self) -> &T {
        &self.transport
    }

    pub fn retry(&mut self) {
        self.blocked = None;
    }

    pub fn health(&self, db: &LocalDatabase) -> Result<Health, SyncError> {
        let health = self.fetch_health()?;
        health.save_version(db)?;
        Ok(health)
    }

    fn fetch_health(&self) -> Result<Health, SyncError> {
        // What the Library knows stays until the answer: edits made meanwhile go by it.
        let text = self.transport.request("GET", "/api/health", None)?;
        let health: Health = serde_json::from_str(&text)?;
        if health.status != "ok" {
            return Err(SyncError::InvalidResponse("Unhealthy server status".into()));
        }
        Ok(health)
    }

    fn register(&self, device: &Device) -> Result<(), SyncError> {
        let body = serde_json::to_string(device)?;
        let text = self
            .transport
            .request("POST", "/api/devices", Some(&body))?;
        let registered: Device = serde_json::from_str(&text)?;
        if registered.id != device.id {
            return Err(SyncError::InvalidResponse(
                "Registration returned a different Device".into(),
            ));
        }
        Ok(())
    }

    pub fn ensure_device(
        &self,
        db: &LocalDatabase,
        device_name: &str,
    ) -> Result<Device, SyncError> {
        let id = match db.get_meta("deviceId")? {
            Some(existing) if !existing.is_empty() => existing,
            _ => {
                let generated = Uuid::new_v4().to_string();
                db.set_meta("deviceId", &generated)?;
                generated
            }
        };
        let registered_at = db
            .get_meta("deviceRegisteredAt")?
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or_else(|| {
                let ts = now_millis();
                let _ = db.set_meta("deviceRegisteredAt", &ts.to_string());
                ts
            });
        Ok(Device {
            id,
            name: device_name.to_string(),
            kind: self.device_kind,
            registered_at,
        })
    }

    pub fn server_protocol_version(db: &LocalDatabase) -> Result<i64, SyncError> {
        Ok(db
            .get_meta("serverProtocolVersion")?
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(LEGACY_VERSION))
    }

    pub fn load_replica(db: &LocalDatabase) -> Result<Replica, SyncError> {
        let local = db.load_state()?;
        let confirmed: State = match db.get_meta("confirmedState")? {
            Some(raw) => serde_json::from_str(&raw)?,
            None => local.clone(),
        };
        let outbox = db.load_outbox()?;
        let user = db
            .get_meta("userCursor")?
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0);
        let library = db
            .get_meta("libraryCursor")?
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0);
        Ok(Replica {
            confirmed,
            local,
            outbox,
            user,
            library,
        })
    }

    /// Record a local edit into `outbox` and optimistically apply it to local SQLite state.
    pub fn record_edit(
        db: &mut LocalDatabase,
        device_id: &str,
        change: Change,
        at: i64,
        standalone: bool,
    ) -> Result<Option<Operation>, SyncError> {
        Self::record_edits(db, device_id, vec![change], at, standalone).map(|mut edits| edits.pop())
    }

    /// Replay in order and save once, even for a many-thousand-Episode edit.
    pub(crate) fn record_edits(
        db: &mut LocalDatabase,
        device_id: &str,
        changes: Vec<Change>,
        at: i64,
        standalone: bool,
    ) -> Result<Vec<Operation>, SyncError> {
        let changes: Vec<_> = changes.into_iter().map(|change| (change, at)).collect();
        if changes.is_empty() {
            return Ok(Vec::new());
        }
        Self::check_supported(db, changes.iter().map(|(change, _)| change), standalone)?;
        db.atomically(|db| {
            Ok(Self::record_in(db, device_id, with_ids(changes), standalone, None)?.0)
        })
    }

    /// As [`Self::record_edits`], each at its own time. `unmerged` is whether the caller
    /// last saw this Library without the server's State. The answer says how it was when the
    /// edits were recorded.
    ///
    /// The reducer leaves Podcasts alone, so their settings are saved here, and nothing else
    /// about them: a feed job or a sync may have newer details than the caller has seen.
    ///
    /// Also returns the State after the edits, as far as they needed it.
    #[cfg_attr(not(feature = "desktop"), allow(dead_code))]
    pub(crate) fn record_dated(
        db: &mut LocalDatabase,
        device_id: &str,
        changes: Vec<(Change, i64)>,
        standalone: bool,
        unmerged: bool,
    ) -> Result<(Recorded, EditState), SyncError> {
        Self::check_supported(db, changes.iter().map(|(change, _)| change), standalone)?;
        db.atomically(|db| {
            let before = match unmerged && first_merge::merged(db)? {
                true => Some(db.load_state()?),
                false => None,
            };
            let (ops, after) = Self::record_in(db, device_id, with_ids(changes), standalone, None)?;
            for op in &ops {
                if let Change::SetSubscriptionOverrides {
                    subscription_id,
                    playback_settings,
                    played_threshold,
                } = &op.change
                {
                    let settings = serde_json::to_string(playback_settings)?;
                    db.connection()
                        .execute(
                            "UPDATE subscription SET playback_settings = ?, played_threshold = ?
                             WHERE id = ?",
                            rusqlite::params![settings, played_threshold, subscription_id],
                        )
                        .map_err(StorageError::from)?;
                }
            }
            let ids = || ops.iter().map(|op| op.id.clone()).collect::<Vec<_>>();
            let recorded = match before {
                Some(before) => {
                    let each = first_merge::undo_each(&before, &ops);
                    Recorded::Merged(first_merge::undo_all(&ids(), &each))
                }
                None if unmerged => Recorded::Waiting(ids()),
                None => Recorded::Known,
            };
            Ok((recorded, after))
        })
    }

    pub(super) fn check_supported<'a>(
        db: &LocalDatabase,
        changes: impl Iterator<Item = &'a Change>,
        standalone: bool,
    ) -> Result<(), SyncError> {
        let server_version = if standalone {
            PROTOCOL_VERSION
        } else {
            Self::server_protocol_version(db)?
        };
        let req = required_version(&changes.map(Change::tag).collect::<Vec<_>>());
        require_version(req, server_version)
    }

    /// Call this in the transaction that records the edits. Each has the id of its Operation.
    /// `before` is what [`LocalDatabase::state_for`] read for them in this transaction, if the
    /// caller did. Returns the State after them, as far as they needed it.
    pub(super) fn record_in(
        db: &LocalDatabase,
        device_id: &str,
        changes: Vec<(String, Change, i64)>,
        standalone: bool,
        before: Option<EditState>,
    ) -> Result<(Vec<Operation>, EditState), SyncError> {
        let earliest = changes.iter().map(|(_, _, at)| *at).min().unwrap_or(0);
        let native = db.next_native_sequence(device_id, earliest, standalone)?;
        let seq = match native {
            Some(next) => next,
            None => db
                .get_meta("nextSequence")?
                .and_then(|s| s.parse::<i64>().ok())
                .unwrap_or(0),
        };
        let ops: Vec<_> = changes
            .into_iter()
            .enumerate()
            .map(|(index, (id, change, at))| Operation {
                id,
                device_id: device_id.to_string(),
                sequence: seq + index as i64,
                recorded_at: at,
                change,
            })
            .collect();
        let before = match before {
            Some(before) => before,
            None => db.state_for(ops.iter().map(|op| &op.change))?,
        };
        let history = match native {
            Some(_) if standalone => Some(db.native_history(&before.state, &ops)?),
            _ => None,
        };
        let log = history.as_ref().unwrap_or(&ops);
        let after = crate::domain::reducer::apply_operations(&before.state, log, None).state;
        db.log_edits(log, standalone)?;
        db.write_changes(&before, &after)?;
        Ok((ops, before.with(after)))
    }

    /// Merge a pull with whatever the outbox holds now. Edits recorded while the
    /// request was in flight are replayed on top, in the same transaction. `first` is for
    /// the first merge of a client that sent none of them. Return a new base cursor if
    /// another sync committed during the request and we need to pull again.
    fn commit_pull(
        db: &mut LocalDatabase,
        since: i64,
        page: &PullPage,
        sent: &[Operation],
        first: bool,
    ) -> Result<Option<i64>, SyncError> {
        db.atomically(|db| {
            // Even a cursor of zero means the first merge already saved its Undo.
            if first && first_merge::merged(db)? {
                return Ok(None);
            }
            let replica = Self::load_replica(db)?;
            if replica.user != since {
                // An overlapping delta could repeat Listening events. Keep the outbox
                // intact until a pull based on the current confirmed State succeeds.
                return Ok(Some(replica.user));
            }
            let next = replica.commit(ReplicaEvent::Pull {
                cursor: page.cursor,
                snapshot: page.snapshot.as_ref(),
                operations: &page.operations,
                sent,
            });
            db.forget_sent(sent.iter().map(|op| op.id.as_str()))?;
            db.set_meta("confirmedState", &serde_json::to_string(&next.confirmed)?)?;
            db.set_meta("userCursor", &next.user.to_string())?;
            db.replace_state(&next.local)?;
            if first {
                first_merge::keep_undo(db, &next.confirmed, &next.outbox)?;
                db.drop_provisional()?;
            }
            Ok(None)
        })
    }

    /// Full sync pass: device registration → state push/pull → paginated catalogue changes.
    pub fn sync(&mut self, db: &mut LocalDatabase, device_name: &str) -> Result<(), SyncError> {
        self.sync_inner(db, device_name, None)
    }

    /// [`Self::import_with_db_mutex`] through a connection that does nothing else, as the desktop
    /// session's import does. It uses more memory and takes longer turns.
    #[doc(hidden)]
    pub fn import(
        &mut self,
        db: &mut LocalDatabase,
        device_name: &str,
        progress: &mut dyn FnMut(ImportStep),
    ) -> Result<(), SyncError> {
        let hooks = ImportHooks {
            defer: true,
            state_due: &AtomicBool::new(false),
            progress,
        };
        self.sync_inner(db, device_name, Some(hooks))
    }

    pub(crate) fn sync_inner(
        &mut self,
        db: &mut LocalDatabase,
        device_name: &str,
        mut hooks: Option<ImportHooks<'_>>,
    ) -> Result<(), SyncError> {
        if let Some(compat) = &self.blocked {
            return Err(SyncError::Compatibility(compat.clone()));
        }
        db.refuse_native_standalone_sync()?;

        if db.get_meta("registered")?.as_deref() != Some("true") {
            let device = self.ensure_device(db, device_name)?;
            self.register(&device)?;
            db.set_meta("registered", "true")?;
        }

        let state_res = match self.merge_once(db) {
            Ok(true) => {
                // Shown before the edits made here go out, which can take as long again.
                if let Some(hooks) = hooks.as_mut() {
                    (hooks.progress)(ImportStep::State);
                }
                match db.has_outbox()? {
                    true => self.sync_state(db),
                    false => Ok(()),
                }
            }
            Ok(false) => self.sync_state(db),
            Err(error) => Err(error),
        };
        if let Err(SyncError::Compatibility(ref c)) = state_res {
            self.blocked = Some(c.clone());
        }
        if let Some(hooks) = hooks.as_mut()
            && state_res.is_ok()
        {
            (hooks.progress)(ImportStep::State);
        }
        let lib_res = self.import_pages(db, hooks);

        sync_result(state_res, lib_res)
    }

    pub fn sync_state(&self, db: &mut LocalDatabase) -> Result<(), SyncError> {
        // Its outbox isn't ours to send once the client has taken the Library back.
        db.require_owner()?;
        if self.merge_once(db)? && !db.has_outbox()? {
            return Ok(());
        }
        let sent = db.load_outbox()?;
        self.push(&sent, |health| health.save_version(db))?;
        self.pull_state(db, &sent, false)
    }

    /// Sends edits in order, in as many requests as they need. The server knows an Operation by its
    /// id, so if a request fails, those before it can be sent again.
    fn push(
        &self,
        operations: &[Operation],
        save_version: impl FnOnce(&Health) -> Result<(), SyncError>,
    ) -> Result<(), SyncError> {
        let minimum = operations
            .iter()
            .filter_map(|op| minimum_version(op.change.tag()))
            .max()
            .unwrap_or(LEGACY_VERSION);
        if minimum > LEGACY_VERSION {
            let health = self.fetch_health()?;
            save_version(&health)?;
            require_version(minimum, health.protocol_version)?;
        }

        const OPEN: &str = r#"{"operations":["#;
        let send = |body: &mut String| -> Result<(), SyncError> {
            body.push_str("]}");
            let text = self
                .transport
                .request("POST", "/api/sync/push", Some(body.as_str()))?;
            let _: PushResult = serde_json::from_str(&text)?;
            body.truncate(OPEN.len());
            Ok(())
        };
        let mut body = OPEN.to_owned();
        for operation in operations {
            let next = serde_json::to_string(operation)?;
            if body.len() > OPEN.len() {
                if body.len() + next.len() > MOST_PUSHED {
                    send(&mut body)?;
                } else {
                    body.push(',');
                }
            }
            body.push_str(&next);
        }
        if body.len() > OPEN.len() {
            send(&mut body)?;
        }
        Ok(())
    }

    /// Merge the server's State for the first time, if this client does that before it
    /// sends anything. True if it did now.
    fn merge_once(&self, db: &mut LocalDatabase) -> Result<bool, SyncError> {
        if !self.merges_first || first_merge::merged(db)? {
            return Ok(false);
        }
        self.pull_state(db, &[], true)?;
        Ok(true)
    }

    fn pull_state(
        &self,
        db: &mut LocalDatabase,
        sent: &[Operation],
        first: bool,
    ) -> Result<(), SyncError> {
        let mut since = db
            .get_meta("userCursor")?
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0);
        loop {
            let page = self.fetch_pull(since)?;
            match Self::commit_pull(db, since, &page, sent, first)? {
                Some(cursor) => since = cursor,
                None => return Ok(()),
            }
        }
    }

    fn fetch_pull(&self, since: i64) -> Result<PullPage, SyncError> {
        let text = self
            .transport
            .request("GET", &format!("/api/sync/pull?since={since}"), None)?;
        let page: PullPage = match serde_json::from_str(&text) {
            Ok(p) => p,
            Err(err) => {
                if let Ok(raw) = serde_json::from_str::<Value>(&text)
                    && let Some(ops) = raw.get("operations").and_then(Value::as_array)
                    && !unknown_operations(ops).is_empty()
                {
                    return Err(SyncError::Compatibility(SyncCompatibilityFailure {
                        tag: "UpdateRequired".into(),
                        minimum_protocol_version: Some(PROTOCOL_VERSION + 1),
                        server_protocol_version: None,
                    }));
                }
                return Err(SyncError::Json(err));
            }
        };
        if page.cursor < since {
            return Err(SyncError::InvalidResponse(
                "State cursor moved backwards".into(),
            ));
        }

        Ok(page)
    }

    pub fn sync_library(&self, db: &mut LocalDatabase) -> Result<(), SyncError> {
        self.import_pages(db, None)
    }

    fn import_pages(
        &self,
        db: &mut LocalDatabase,
        mut hooks: Option<ImportHooks<'_>>,
    ) -> Result<(), SyncError> {
        db.require_owner()?;
        let mut catalogue = Catalogue::new(db)?;
        let mut received = 0usize;
        let mut next_preview = 1usize;
        let defer = hooks.as_ref().is_some_and(|h| h.defer);
        let mut push = self.blocked.is_none();
        let mut first = true;

        thread::scope(|scope| {
            let index = (defer && catalogue.first_import)
                .then(|| Indexing::start(scope, db, false, &self.transport))
                .transpose()?;
            thread::scope(|scope| {
                let mut pages = ReadAhead::new(scope, &self.transport, catalogue.saved, OWN_AHEAD);
                let mut log = match defer && catalogue.first_import {
                    true => LogKeeper::start(scope, db)?,
                    false => None,
                };
                let mut import = || loop {
                    // A first import can take many minutes. Send edits and listening
                    // between pages rather than holding them until it ends. A failure
                    // here leaves the outbox alone for the next sync.
                    if let Some(hooks) = hooks.as_mut()
                        && !std::mem::take(&mut first)
                        && push
                        && (hooks.state_due.swap(false, Ordering::AcqRel) || db.has_outbox()?)
                    {
                        push = self.sync_state(db).is_ok();
                        if push {
                            (hooks.progress)(ImportStep::State);
                        }
                    }
                    let page = pages.next()?;
                    let Some(rows) = catalogue.save(db, page, &mut pages, defer.then_some(TURN))?
                    else {
                        continue;
                    };
                    if let Some(log) = log.as_mut() {
                        log.committed()?;
                    }
                    received += rows;
                    if let Some(hooks) = hooks.as_mut()
                        && catalogue.more
                        && received >= next_preview
                    {
                        (hooks.progress)(ImportStep::Catalogue);
                        // Bound the cumulative cost of rebuilding the visible order.
                        next_preview = received.saturating_mul(4);
                    }
                    if !catalogue.more {
                        return Ok::<_, SyncError>(());
                    }
                    while defer && catalogue.set_aside(db)? {}
                };
                let done = import();
                let stopped = log.map_or(Ok(()), |log| log.stop(db));
                done.and(stopped.map_err(Into::into))
            })?;
            catalogue.complete()?;
            db.release_memory()?;
            let alone = index.as_ref().map(Indexing::alone);
            built(match db.reopen()? {
                Some(own) => own.build_apart(&mut || !self.transport.stopped())?,
                None => db.build_indexes(&Arc::default())?,
            })?;
            drop(alone);
            if let Some(index) = index {
                index.end();
            }
            Ok(db.set_meta("librarySyncCompleted", "true")?)
        })
    }

    /// Non-blocking sync variant that locks `db` only for short SQLite reads/writes,
    /// never holding the database mutex across HTTP requests.
    pub fn sync_with_db_mutex(
        &mut self,
        db: &Mutex<LocalDatabase>,
        device_name: &str,
    ) -> Result<(), SyncError> {
        self.sync_shared(db, device_name, None)
    }

    /// [`Self::sync_with_db_mutex`] for an import that may take minutes. It leaves search
    /// indexing to [`LocalDatabase::index_pending_episodes`], sends edits and gets those of other
    /// Devices between pages, and reports every page it saved.
    ///
    /// Each page is saved together with the place to go on from. To stop, let the transport
    /// fail and say that it has [`stopped`](SyncTransport::stopped): nothing more is asked for or
    /// saved, and the next sync continues after the last page saved.
    pub fn import_with_db_mutex(
        &mut self,
        db: &Mutex<LocalDatabase>,
        device_name: &str,
        progress: Progress<'_>,
    ) -> Result<(), SyncError> {
        self.sync_shared(db, device_name, Some(progress))
    }

    fn sync_shared(
        &mut self,
        db: &Mutex<LocalDatabase>,
        device_name: &str,
        mut progress: Option<Progress<'_>>,
    ) -> Result<(), SyncError> {
        if let Some(compat) = &self.blocked {
            return Err(SyncError::Compatibility(compat.clone()));
        }

        let needs_reg = {
            let guard = lock(db)?;
            guard.refuse_native_standalone_sync()?;
            guard.get_meta("registered")?.as_deref() != Some("true")
        };
        if needs_reg {
            let device = {
                let guard = lock(db)?;
                self.ensure_device(&guard, device_name)?
            };
            self.register(&device)?;
            let guard = lock(db)?;
            guard.set_meta("registered", "true")?;
        }

        let state_res = self.sync_state_with_db_mutex(db);
        if let Err(SyncError::Compatibility(ref c)) = state_res {
            self.blocked = Some(c.clone());
        }
        if state_res.is_ok()
            && let Some(progress) = progress.as_mut()
        {
            progress(ImportStep::State, 0);
        }
        let lib_res = self.import_pages_shared(db, progress);

        sync_result(state_res, lib_res)
    }

    pub fn sync_state_with_db_mutex(&self, db: &Mutex<LocalDatabase>) -> Result<(), SyncError> {
        self.exchange_state(db).map(|_| ())
    }

    /// Sends the edits made here and gets those made elsewhere. False if there were none.
    fn exchange_state(&self, db: &Mutex<LocalDatabase>) -> Result<bool, SyncError> {
        let (sent, mut since) = {
            let guard = lock(db)?;
            guard.require_owner()?;
            let sent = guard.load_outbox()?;
            let since = guard
                .get_meta("userCursor")?
                .and_then(|s| s.parse::<i64>().ok())
                .unwrap_or(0);
            (sent, since)
        };

        self.push(&sent, |health| health.save_version(&*lock(db)?))?;

        loop {
            let page = self.fetch_pull(since)?;
            // Saving writes the whole State again. The first answer is always saved, as lists rely on it.
            let nothing = sent.is_empty() && page.operations.is_empty() && page.snapshot.is_none();
            if nothing && page.cursor == since && since > 0 {
                return Ok(false);
            }
            let mut guard = lock(db)?;
            match Self::commit_pull(&mut guard, since, &page, &sent, false)? {
                Some(cursor) => since = cursor,
                None => return Ok(true),
            }
        }
    }

    pub fn sync_library_with_db_mutex(&self, db: &Mutex<LocalDatabase>) -> Result<(), SyncError> {
        self.import_pages_shared(db, None)
    }

    fn import_pages_shared(
        &self,
        db: &Mutex<LocalDatabase>,
        mut progress: Option<Progress<'_>>,
    ) -> Result<(), SyncError> {
        let mut catalogue = {
            let guard = lock(db)?;
            guard.require_owner()?;
            Catalogue::new(&guard)?
        };
        // Reading all that an earlier import saved could hold up an edit.
        let reader = lock(db)?.reopen()?;
        if let Some(reader) = reader {
            catalogue
                .seen
                .catch_up(reader.connection())
                .map_err(StorageError::from)?;
        }
        let mut received = 0usize;
        let mut push = self.blocked.is_none();
        let mut pulled = Instant::now();

        thread::scope(|scope| {
            let index = (progress.is_some() && catalogue.first_import)
                .then(|| Indexing::start(scope, &*lock(db)?, true, &self.transport))
                .transpose()?;
            thread::scope(|scope| {
                let mut pages =
                    ReadAhead::new(scope, &self.transport, catalogue.saved, SHARED_AHEAD);
                let mut import = || loop {
                    let page = pages.next()?;
                    let turn = progress.is_some().then_some(SHARED_TURN);
                    let saved = catalogue.save(&mut *lock(db)?, page, &mut pages, turn)?;
                    let Some(rows) = saved else {
                        continue;
                    };
                    received += rows;
                    if let Some(progress) = progress.as_mut() {
                        progress(ImportStep::Catalogue, received);
                    }
                    if !catalogue.more {
                        return Ok::<_, SyncError>(());
                    }
                    thread::sleep(SHARED_GAP);
                    while turn.is_some() && catalogue.set_aside(&*lock(db)?)? {
                        thread::sleep(SHARED_GAP);
                    }
                    // As in `import_pages`: a failure leaves the outbox to the next sync. Nobody
                    // tells this one when something changes elsewhere, so it asks.
                    if let Some(progress) = progress.as_mut()
                        && push
                        && (pulled.elapsed() >= SHARED_PULL || lock(db)?.has_outbox()?)
                    {
                        let exchanged = self.exchange_state(db);
                        push = exchanged.is_ok();
                        if exchanged.is_ok_and(|new| new) {
                            progress(ImportStep::State, received);
                        }
                        pulled = Instant::now();
                    }
                };
                import()
            })?;
            catalogue.complete()?;
            // An edit waits for that lock where a build can't see it.
            let own = {
                let db = lock(db)?;
                db.release_memory()?;
                db.reopen()?
            };
            let alone = index.as_ref().map(Indexing::alone);
            built(match own {
                Some(own) => own.build_apart(&mut || !self.transport.stopped())?,
                None => lock(db)?.build_indexes(&Arc::default())?,
            })?;
            drop(alone);
            if let Some(index) = index {
                index.end();
            }
            Ok(lock(db)?.set_meta("librarySyncCompleted", "true")?)
        })
    }
}

/// Indexes what a first import saves, beside it. If it can't, all of that is left for later.
struct Indexing<'scope> {
    import: Arc<Importing>,
    thread: Option<thread::ScopedJoinHandle<'scope, ()>>,
}

impl<'scope> Indexing<'scope> {
    fn start<'env, T: SyncTransport>(
        scope: &'scope thread::Scope<'scope, 'env>,
        db: &LocalDatabase,
        shared: bool,
        transport: &'env T,
    ) -> Result<Self, SyncError> {
        let import = Arc::<Importing>::default();
        let follows = Arc::clone(&import);
        let thread = db.reopen()?.map(|mut own| {
            scope.spawn(move || {
                let mut go_on = |_| !transport.stopped();
                if let Err(e) = own.index_import(&follows, shared, &mut go_on) {
                    eprintln!("Search indexing paused: {e}");
                }
            })
        });
        Ok(Self { import, thread })
    }

    /// Until this is dropped it only collects, so that the import can make its own indexes.
    fn alone(&self) -> MutexGuard<'_, ()> {
        self.import.alone()
    }

    /// Wait until what it has begun is in the index. That takes a few seconds at most, or a moment
    /// if the import was told to stop.
    fn end(mut self) {
        self.import.done();
        if let Some(Err(panic)) = self.thread.take().map(|thread| thread.join()) {
            std::panic::resume_unwind(panic);
        }
    }
}

/// The scope waits for the thread even if the import fails or panics.
impl Drop for Indexing<'_> {
    fn drop(&mut self) {
        self.import.done();
    }
}

/// Fails unless every index is there.
fn built(done: bool) -> Result<(), SyncError> {
    done.then_some(())
        .ok_or_else(|| SyncError::InvalidResponse("Stopped".into()))
}

/// How long a transaction of a first import goes on taking pages that were read ahead. Other
/// writers are let in after the page being saved.
const TURN: Duration = Duration::from_millis(500);
/// Pages to read ahead through a connection of its own. The server answers one request at a time,
/// so more would only hold up someone browsing.
const OWN_AHEAD: usize = 4;
/// Through the connection of a phone or a Mac that also edits with it. Each page read ahead takes
/// two megabytes.
const SHARED_AHEAD: usize = 2;
/// An edit waits for that connection's lock, where an import can't see it. So a turn saves one page,
/// and the next leaves an edit time to wake up and take the lock.
const SHARED_TURN: Duration = Duration::ZERO;
const SHARED_GAP: Duration = Duration::from_millis(1);
/// How long edits from other Devices wait for each other during such an import.
const SHARED_PULL: Duration = Duration::from_secs(3);

/// How far a sync of the catalogue has got.
struct Catalogue {
    /// The saved resume point. Behind the last page while Episodes wait for their Subscription.
    saved: i64,
    known_subs: HashSet<String>,
    waiting: Vec<CatalogueRow>,
    more: bool,
    /// The whole catalogue has never been here.
    first_import: bool,
    /// Its indexes will be built at the end.
    aside: bool,
    seen: Seen,
}

impl Catalogue {
    fn new(db: &LocalDatabase) -> Result<Self, SyncError> {
        Ok(Self {
            saved: db.library_cursor()?,
            known_subs: db.subscription_ids()?,
            waiting: Vec::new(),
            more: true,
            first_import: !db.catalogue_complete()?,
            aside: false,
            seen: Seen::default(),
        })
    }

    /// The part of a page that can be saved now, with what waited for it.
    fn batch(&mut self, page: Page) -> CatalogueBatch {
        self.more = page.more;
        let known = page.subscriptions.iter().map(|s| s.id.clone());
        self.known_subs.extend(known);
        let mut rows = std::mem::take(&mut self.waiting);
        rows.extend(page.rows);
        let ready = |row: &CatalogueRow| self.known_subs.contains(&row.episode.subscription_id);
        if !rows.iter().all(ready) {
            (rows, self.waiting) = rows.into_iter().partition(ready);
        }
        CatalogueBatch {
            subscriptions: page.subscriptions,
            rows,
            cursor: self.waiting.is_empty().then_some(page.cursor),
            more: self.more,
        }
    }

    /// Saves a page, and on a first import those that arrive within `turn`. How many Episodes that
    /// were, or `None` if another sync saved something newer and this one goes on from there.
    fn save<T: SyncTransport>(
        &mut self,
        db: &mut LocalDatabase,
        page: Page,
        pages: &mut ReadAhead<'_, '_, T>,
        turn: Option<Duration>,
    ) -> Result<Option<usize>, SyncError> {
        let since = self.saved;
        let batch = self.batch(page);
        let done = if let Some(turn) = turn.filter(|_| self.first_import) {
            let mut seen = std::mem::take(&mut self.seen);
            let mut more = |wait| match pages.ready(wait) {
                Ready::Page(page) => More::Batch(self.batch(page)),
                Ready::NotYet => More::NotYet,
                Ready::Nothing => More::Nothing,
            };
            let done = db.import_catalogue(since, batch, turn, &mut more, &mut seen)?;
            self.seen = seen;
            done
        } else {
            let done = Imported {
                cursor: batch.cursor.unwrap_or(since),
                rows: batch.rows.len(),
            };
            db.commit_catalogue_page(&batch, since, turn.is_some())?
                .then_some(done)
        };
        match done {
            Some(done) => self.saved = done.cursor,
            None => {
                (self.saved, self.known_subs) = (db.library_cursor()?, db.subscription_ids()?);
                self.waiting.clear();
                pages.restart(self.saved);
            }
        }
        Ok(done.map(|done| done.rows))
    }

    /// Between pages of a first import, go on without some indexes. True if that takes more calls.
    fn set_aside(&mut self, db: &LocalDatabase) -> Result<bool, SyncError> {
        if !self.first_import || self.aside {
            return Ok(false);
        }
        let now = db.set_indexes_aside()?;
        self.aside = now == Aside::Done;
        Ok(now == Aside::Partly)
    }

    fn complete(self) -> Result<(), SyncError> {
        if !self.waiting.is_empty() {
            return Err(SyncError::InvalidResponse(
                "Episodes still waiting for their Subscription".into(),
            ));
        }
        Ok(())
    }
}

#[derive(serde::Deserialize)]
struct Notice {
    state: i64,
    library: i64,
    reset: bool,
}

fn live_changed(previous: &mut Option<(i64, i64)>, text: &str) -> bool {
    let Ok(n) = serde_json::from_str::<Notice>(text) else {
        return true;
    };
    let next = (n.state, n.library);
    previous.replace(next) != Some(next) || n.reset
}

/// Spawn a background WebSocket listener for `/api/live` that calls `on_change`
/// whenever the server announces new state/catalogue cursors.
pub fn spawn_live_updates(
    address: ServerAddress,
    access: ServerAccess,
    stop: Arc<AtomicBool>,
    on_change: impl Fn() + Send + 'static,
) -> Option<thread::JoinHandle<()>> {
    spawn_live_updates_with_retry(
        address,
        access,
        stop,
        Arc::new(AtomicBool::new(false)),
        on_change,
    )
}

pub(crate) fn spawn_live_updates_with_retry(
    address: ServerAddress,
    access: ServerAccess,
    stop: Arc<AtomicBool>,
    retry: Arc<AtomicBool>,
    on_change: impl Fn() + Send + 'static,
) -> Option<thread::JoinHandle<()>> {
    thread::Builder::new()
        .name("podlist-live-ws".into())
        .spawn(move || {
            let mut backoff_secs = 1u64;
            while !stop.load(Ordering::Acquire) {
                match super::socket::connect(&address, &access, "/api/live", |_| {}) {
                    Ok(mut socket) => {
                        backoff_secs = 1;
                        let mut previous = None;
                        while !stop.load(Ordering::Acquire) {
                            match socket.read() {
                                Ok(tungstenite::Message::Text(text)) => {
                                    let changed = live_changed(&mut previous, &text);
                                    if retry.swap(false, Ordering::AcqRel) || changed {
                                        on_change();
                                    }
                                }
                                Ok(tungstenite::Message::Ping(payload)) => {
                                    let _ = socket.send(tungstenite::Message::Pong(payload));
                                }
                                Ok(tungstenite::Message::Close(_)) => break,
                                Ok(_) => {}
                                Err(_) => break,
                            }
                        }
                    }
                    Err(_) => {
                        for _ in 0..(backoff_secs * 10) {
                            if stop.load(Ordering::Acquire) {
                                return;
                            }
                            thread::sleep(Duration::from_millis(100));
                        }
                        backoff_secs = (backoff_secs * 2).min(30);
                    }
                }
            }
        })
        .ok()
}

#[cfg(test)]
mod live_tests {
    use super::live_changed;

    #[test]
    fn wake_on_connect_changes_and_resets_but_not_heartbeats() {
        let mut last = None;
        let initial = r#"{"library":3,"state":2,"reset":false}"#;
        assert!(live_changed(&mut last, initial));
        assert!(!live_changed(
            &mut last,
            r#"{"state":2,"library":3,"reset":false}"#
        ));
        assert!(live_changed(
            &mut last,
            r#"{"library":3,"state":4,"reset":false}"#
        ));
        assert!(live_changed(
            &mut last,
            r#"{"library":5,"state":4,"reset":false}"#
        ));
        assert!(live_changed(
            &mut last,
            r#"{"library":5,"state":4,"reset":true}"#
        ));
        assert!(live_changed(&mut last, "unknown"));
        assert!(live_changed(&mut None, initial));
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod push_tests {
    use super::*;
    use serde_json::json;

    /// Refuses what the real server does, and each push whose turn is in `fails`.
    #[derive(Default)]
    struct Server {
        pushes: Mutex<Vec<Vec<Operation>>>,
        fails: Vec<usize>,
        version: Option<i64>,
    }

    impl SyncTransport for Server {
        fn request(&self, _: &str, path: &str, body: Option<&str>) -> Result<String, SyncError> {
            if path == "/api/health" {
                let version = self
                    .version
                    .ok_or_else(|| SyncError::Network("offline".into()))?;
                return Ok(json!({"status": "ok", "protocolVersion": version}).to_string());
            }
            if path == "/api/sync/pull?since=1" {
                let operations = self.pushes.lock().unwrap().concat();
                return Ok(
                    json!({"cursor": 2, "snapshot": null, "operations": operations}).to_string(),
                );
            }
            if path != "/api/sync/push" {
                let snapshot = State::default();
                let page = json!({ "cursor": 1, "snapshot": snapshot, "operations": [] });
                return Ok(page.to_string());
            }
            let body = body.unwrap();
            assert!(body.len() <= 16 << 20, "413");
            let mut sent: Value = serde_json::from_str(body).unwrap();
            let sent = serde_json::from_value(sent["operations"].take()).unwrap();
            let mut pushes = self.pushes.lock().unwrap();
            pushes.push(sent);
            if self.fails.contains(&pushes.len()) {
                return Err(SyncError::HttpStatus(503));
            }
            Ok(json!({ "cursor": 1, "accepted": 1 }).to_string())
        }
    }

    #[test]
    fn a_server_rollback_keeps_the_whole_finish_batch_for_retry_after_upgrade() {
        let mut db = LocalDatabase::open_in_memory().unwrap();
        let mut client = SyncClient::new(Server {
            version: Some(13),
            ..Server::default()
        });
        client.sync_state(&mut db).unwrap();
        let record = |db: &mut LocalDatabase| {
            let changes = vec![
                Change::SetStar {
                    episode_id: "a".into(),
                    starred: true,
                },
                Change::FinishEntry {
                    episode_id: "b".into(),
                    playlist_id: "default".into(),
                },
            ];
            SyncClient::<Server>::record_edits(db, "phone", changes, 100, false)
        };
        client.health(&db).unwrap();
        assert!(matches!(record(&mut db), Err(SyncError::Compatibility(_))));
        assert!(!db.has_outbox().unwrap());
        assert!(db.load_state().unwrap().episode_states.is_empty());

        client.transport.version = Some(14);
        client.health(&db).unwrap();
        client.transport.version = None;
        assert!(matches!(client.health(&db), Err(SyncError::Network(_))));
        let recorded = record(&mut db).unwrap();
        let local = db.load_state().unwrap();
        client.transport.version = Some(13);
        assert!(matches!(
            client.sync_state(&mut db),
            Err(SyncError::Compatibility(_))
        ));
        assert!(client.transport.pushes.lock().unwrap().is_empty());
        assert!(matches!(record(&mut db), Err(SyncError::Compatibility(_))));
        assert_eq!(db.load_outbox().unwrap(), recorded);
        assert_eq!(db.get_meta("userCursor").unwrap().as_deref(), Some("1"));
        assert_eq!(db.load_state().unwrap(), local);

        client.transport.version = Some(14);
        client.sync_state(&mut db).unwrap();
        assert_eq!(*client.transport.pushes.lock().unwrap(), [recorded]);
        assert!(!db.has_outbox().unwrap());
        assert_eq!(db.get_meta("userCursor").unwrap().as_deref(), Some("2"));
        assert_eq!(db.load_state().unwrap(), local);
    }

    fn library(ids: impl Iterator<Item = String>) -> LocalDatabase {
        let mut db = LocalDatabase::open_in_memory().unwrap();
        let star = |episode_id| Change::SetStar {
            episode_id,
            starred: true,
        };
        SyncClient::<Server>::record_edits(&mut db, "phone", ids.map(star).collect(), 1, false)
            .unwrap();
        db
    }

    #[test]
    fn late_snapshot_retries_from_the_concurrent_commit_without_sending_new_edits() {
        struct Late(Mutex<LocalDatabase>);

        impl SyncTransport for Late {
            fn request(&self, _: &str, path: &str, _: Option<&str>) -> Result<String, SyncError> {
                match path {
                    "/api/sync/pull?since=0" => {
                        let mut other = lock(&self.0)?;
                        assert!(!first_merge::merged(&other)?);
                        SyncClient::new(Server::default()).sync_state(&mut other)?;
                        let star = Change::SetStar {
                            episode_id: "pending".into(),
                            starred: true,
                        };
                        SyncClient::<Server>::record_edit(&mut other, "phone", star, 1, false)?;
                        let mut stale = State::default();
                        stale.playback_settings.speed = 1.5;
                        Ok(json!({"cursor": 0, "snapshot": stale, "operations": []}).to_string())
                    }
                    "/api/sync/pull?since=1" => {
                        let ops = library(["remote".into()].into_iter()).load_outbox()?;
                        Ok(json!({"cursor": 2, "snapshot": null, "operations": ops}).to_string())
                    }
                    _ => panic!("unexpected request {path}"),
                }
            }
        }

        for shared in [false, true] {
            let dir = std::env::temp_dir().join(format!("podlist-late-{}", Uuid::new_v4()));
            let db = LocalDatabase::open(dir.join("library.db")).unwrap();
            let client = SyncClient::new(Late(Mutex::new(db.reopen().unwrap().unwrap())));
            let db = Mutex::new(db);
            match shared {
                true => client.sync_state_with_db_mutex(&db),
                false => client.sync_state(&mut db.lock().unwrap()),
            }
            .unwrap();
            let replica = SyncClient::<Server>::load_replica(&db.lock().unwrap()).unwrap();
            assert_eq!(replica.user, 2);
            assert_eq!(replica.confirmed.playback_settings.speed, 1.0);
            assert!(replica.confirmed.episode_states["remote"].starred);
            assert!(!replica.confirmed.episode_states.contains_key("pending"));
            assert!(replica.local.episode_states["pending"].starred);
            assert_eq!(replica.outbox.len(), 1);
            drop(client);
            drop(db);
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn late_first_merge_does_not_recreate_undo_at_cursor_zero() {
        let mut db = library(["waiting".into()].into_iter());
        let page = PullPage {
            cursor: 0,
            snapshot: Some(State::default()),
            operations: Vec::new(),
        };
        let merge = |db: &mut LocalDatabase| {
            SyncClient::<Server>::commit_pull(db, 0, &page, &[], true).unwrap()
        };
        assert_eq!(merge(&mut db), None);
        assert_eq!(first_merge::take_undo(&db).len(), 1);
        assert_eq!(merge(&mut db), None);
        assert!(first_merge::take_undo(&db).is_empty());
    }

    #[test]
    fn many_edits_go_in_parts_and_a_failed_part_is_sent_again() {
        for shared in [false, true] {
            let db = library((0..100_000).map(|n| format!("episode-{n}")));
            let outbox = db.load_outbox().unwrap();
            let db = Mutex::new(db);
            let sync = |fails: Vec<usize>| {
                let client = SyncClient::new(Server {
                    fails,
                    ..Server::default()
                });
                let end = match shared {
                    true => client.sync_state_with_db_mutex(&db),
                    false => client.sync_state(&mut db.lock().unwrap()),
                };
                (end, client.transport.pushes.into_inner().unwrap())
            };

            let (end, pushes) = sync(vec![3]);
            assert!(matches!(end, Err(SyncError::HttpStatus(503))), "{end:?}");
            assert_eq!(pushes.len(), 3, "nothing after the failure");
            assert_eq!(db.lock().unwrap().load_outbox().unwrap(), outbox);

            let (end, pushes) = sync(vec![]);
            end.unwrap();
            assert!((4..=8).contains(&pushes.len()), "{}", pushes.len());
            assert_eq!(pushes.concat(), outbox, "each once, in order");
            assert!(!db.lock().unwrap().has_outbox().unwrap());

            let (end, pushes) = sync(vec![]);
            end.unwrap();
            assert!(pushes.is_empty());
        }
    }

    #[test]
    fn an_edit_larger_than_a_part_goes_alone() {
        let large = "e".repeat(MOST_PUSHED + 1);
        let mut db = library(["a".into(), "b".into(), large, "c".into()].into_iter());
        let client = SyncClient::new(Server::default());
        client.sync_state(&mut db).unwrap();
        let pushes = client.transport.pushes.into_inner().unwrap();
        assert_eq!(pushes.iter().map(Vec::len).collect::<Vec<_>>(), [2, 1, 1]);
    }
}
