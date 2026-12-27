//! Local SQLite database implementation using the shared PodList schema.

use super::edit_state;
#[cfg(feature = "sync")]
use super::import::{CatalogueBatch, CatalogueRow};
use super::importing::{self, ById, current};
use super::notes::{Derived, NotesColumn};
use super::order::EpisodeListQuery;
use super::provisional::with_facts;
use super::schema;
use crate::domain::id3_chapters::{is_picture, kept_artwork};
use crate::domain::mentions;
use crate::domain::play_choices::PlayChoices;
use crate::domain::types::{
    Artwork, AudioSettings, Chapter, DownloadMode, DownloadRule, Episode, EpisodeState,
    ListeningLog, Operation, PlaybackSettings, PlaybackSettingsOverride, Played, PlayedSource,
    Playlist, PodcastFilterMode, State, Subscription, TrashedPlaylist, View,
};
use crate::domain::view_query::{self, CompileOptions, SqlParam, ViewQueryInput};
use rusqlite::functions::FunctionFlags;
use rusqlite::types::Value as SqlValue;
use rusqlite::{Connection, InterruptHandle, OpenFlags, OptionalExtension, params_from_iter};
use std::borrow::Borrow;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

pub(super) mod native;
mod search_index;
use native::{Claim, NativeProfile};
#[cfg(feature = "sync")]
pub(crate) use search_index::Importing;

#[derive(Debug)]
pub enum StorageError {
    Sqlite(rusqlite::Error),
    Json(serde_json::Error),
    Io(std::io::Error),
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sqlite(e) => write!(f, "SQLite error: {e}"),
            Self::Json(e) => write!(f, "JSON error: {e}"),
            Self::Io(e) => write!(f, "IO error: {e}"),
        }
    }
}

impl std::error::Error for StorageError {}

impl From<rusqlite::Error> for StorageError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Sqlite(e)
    }
}

impl From<serde_json::Error> for StorageError {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}

impl From<std::io::Error> for StorageError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EpisodeSummary {
    pub id: String,
    pub subscription_id: String,
    pub title: String,
    pub podcast: String,
    pub published: i64,
    pub duration: Option<f64>,
    pub entry_position: Option<f64>,
    pub played: bool,
    pub starred: bool,
    pub is_cursor: bool,
    pub artwork_url: Option<String>,
    pub website_url: Option<String>,
    pub audio_url: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EpisodeDetail {
    pub episode: Episode,
    pub podcast_title: String,
    pub podcast_artwork: Option<String>,
    pub played_threshold: Option<f64>,
    pub playback_settings: PlaybackSettingsOverride,
}

/// An Episode as a chapter lookup finds it.
#[derive(Debug, Clone, PartialEq)]
pub struct ChapterLookup {
    pub audio_url: String,
    pub chapters_url: Option<String>,
    pub chapters: Vec<Chapter>,
    pub fetched_at: Option<i64>,
    /// The feed gives it a picture. One from inside the audio doesn't count.
    pub has_artwork: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadRecord {
    pub episode_id: String,
    pub manual: bool,
    pub bytes: i64,
    pub saved_at: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FeedPollRecord {
    pub subscription_id: String,
    pub checked_at: Option<i64>,
    pub failures: i64,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
}

/// Episodes and unplayed Episodes of one Podcast.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PodcastCount {
    pub episodes: usize,
    pub unplayed: usize,
}

/// SQLite's busy wait isn't fair: an import or index that commits and starts again
/// can hold off an edit for as long as it runs. A connection that finds the database
/// locked says so here, and background writers pause until it has had its turn.
pub(super) mod turns {
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
    use std::thread::sleep;
    use std::time::{Duration, Instant};

    /// Milliseconds since `clock` started at which someone last found a lock.
    static WAITING: AtomicU64 = AtomicU64::new(0);

    fn clock() -> u64 {
        static START: OnceLock<Instant> = OnceLock::new();
        // From 1, so that 0 means never.
        START.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
    }

    /// The busy handler of interactive connections: try again for about five seconds, or until an
    /// index is built.
    pub fn wait(attempt: i32) -> bool {
        let building = waiting();
        sleep(Duration::from_millis(1));
        attempt < 4_000 || building
    }

    /// Say that someone wants to write and found the lock taken, so background work lets them. True
    /// while an index is built, which may take longer than anyone should wait for another lock.
    pub fn waiting() -> bool {
        let now = clock();
        WAITING.store(now, Ordering::Release);
        // One who found the lock taken just before the end may only ask now, and has to try again.
        let built = BUILT.load(Ordering::Acquire);
        BUILDING.load(Ordering::Acquire) > 0 || built != 0 && now.saturating_sub(built) <= 1_000
    }

    /// Imports that are building an index. An edit may have to wait longer for one than for
    /// anything else, but not for ever.
    static BUILDING: AtomicUsize = AtomicUsize::new(0);
    /// When the last of them ended.
    static BUILT: AtomicU64 = AtomicU64::new(0);

    pub struct Building;

    #[cfg(feature = "sync")]
    pub fn building() -> Building {
        BUILDING.fetch_add(1, Ordering::AcqRel);
        Building
    }

    impl Drop for Building {
        fn drop(&mut self) {
            BUILT.store(clock(), Ordering::Release);
            BUILDING.fetch_sub(1, Ordering::AcqRel);
        }
    }

    /// Whether another connection is waiting to write.
    pub fn asked() -> bool {
        let last = WAITING.load(Ordering::Acquire);
        last != 0 && clock().saturating_sub(last) <= 8
    }

    /// Before a background write. Bounded, so steady edits only slow it down.
    pub fn give_way() {
        for _ in 0..50 {
            if !asked() {
                return;
            }
            sleep(Duration::from_millis(2));
        }
    }
}

/// What [`LocalDatabase::version`] saw. Comparable for one connection only.
#[cfg(feature = "desktop")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LibraryVersion {
    own: i64,
    others: i64,
}

#[cfg(feature = "desktop")]
impl LibraryVersion {
    /// As it is if the only change since is one through the same connection.
    pub fn after_one_change(self) -> Self {
        Self {
            own: self.own + 1,
            ..self
        }
    }
}

/// Whether a row can't be saved because another has its key.
fn is_taken(error: &rusqlite::Error) -> bool {
    let code = error.sqlite_error().map(|e| e.extended_code);
    code == Some(rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE)
}

pub struct LocalDatabase {
    conn: Connection,
    revision: AtomicI64,
    claim: Claim,
}

impl LocalDatabase {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        if let Some(parent) = path.as_ref().parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut conn = Connection::open(path)?;
        let claim = configure_connection(&mut conn)?;
        schema::migrate_claimed(&mut conn, &claim)?;
        Ok(Self {
            conn,
            revision: AtomicI64::new(1),
            claim,
        })
    }

    pub fn open_in_memory() -> Result<Self, StorageError> {
        let mut conn = Connection::open_in_memory()?;
        let claim = configure_connection(&mut conn)?;
        schema::migrate_claimed(&mut conn, &claim)?;
        Ok(Self {
            conn,
            revision: AtomicI64::new(1),
            claim,
        })
    }

    /// Another connection to the same file, on the terms this one opened it with. `None` in memory.
    pub fn reopen(&self) -> Result<Option<Self>, StorageError> {
        let Some(path) = self.conn.path().filter(|path| !path.is_empty()) else {
            return Ok(None);
        };
        let mut conn = Connection::open(path)?;
        configure_connection(&mut conn)?;
        Ok(Some(Self {
            conn,
            revision: AtomicI64::new(1),
            claim: self.claim.clone(),
        }))
    }

    /// Construct from a pre-migrated connection (for schema upgrade tests).
    pub fn from_connection(mut conn: Connection) -> Result<Self, StorageError> {
        let claim = configure_connection(&mut conn)?;
        schema::migrate_claimed(&mut conn, &claim)?;
        Ok(Self {
            conn,
            revision: AtomicI64::new(1),
            claim,
        })
    }

    /// Open a read-only WAL connection for concurrent queries without blocking writers.
    pub fn open_read_only(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        conn.execute_batch(
            "PRAGMA busy_timeout = 5000;
             PRAGMA cache_size = -16384;
             PRAGMA query_only = ON;",
        )?;
        register_podlist_functions(&conn)?;
        Ok(Self {
            conn,
            revision: AtomicI64::new(1),
            claim: Claim::default(),
        })
    }

    /// Return a thread-safe SQLite interrupt handle (`sqlite3_interrupt`) for cancelling reads.
    pub fn interrupt_handle(&self) -> InterruptHandle {
        self.conn.get_interrupt_handle()
    }

    /// Reads fail soon after `stopped` is set, until this is called again. An interrupt is lost if no
    /// statement runs yet.
    pub fn stop_when(&mut self, stopped: Option<Arc<AtomicBool>>) -> Result<(), StorageError> {
        let look = stopped.map(|stopped| move || stopped.load(Ordering::Acquire));
        Ok(self.conn.progress_handler(1_000, look)?)
    }

    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    #[cfg(feature = "sync")]
    pub(super) fn connection_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    /// Every change to the Library goes through here or [`Self::atomically`]: a connection must
    /// not write once the client that lent the Library has taken it back. Joins a transaction
    /// that is already open, which then decides whether the change is kept.
    pub(super) fn write<T>(
        &self,
        work: impl FnOnce(&Connection) -> Result<T, StorageError>,
    ) -> Result<T, StorageError> {
        if self.conn.is_autocommit() {
            return self.in_transaction(|db| work(&db.conn));
        }
        self.require_owner()?;
        work(&self.conn)
    }

    /// Take the write lock before asking who owns the Library, so the answer holds until commit.
    fn in_transaction<T, E: From<StorageError>>(
        &self,
        work: impl FnOnce(&Self) -> Result<T, E>,
    ) -> Result<T, E> {
        let tx = rusqlite::Transaction::new_unchecked(
            &self.conn,
            rusqlite::TransactionBehavior::Immediate,
        )
        .map_err(StorageError::from)?;
        self.require_owner()?;
        let out = work(self)?;
        tx.commit().map_err(StorageError::from)?;
        Ok(out)
    }

    pub fn revision(&self) -> i64 {
        self.revision.load(Ordering::Acquire)
    }

    /// Equal if nothing has changed this Library in between, through `self` or otherwise.
    #[cfg(feature = "desktop")]
    pub(crate) fn version(&self) -> Result<LibraryVersion, StorageError> {
        let others = self
            .conn
            .query_row("PRAGMA data_version", [], |r| r.get(0))?;
        Ok(LibraryVersion {
            own: self.revision(),
            others,
        })
    }

    pub(super) fn bump_revision(&self) {
        self.revision.fetch_add(1, Ordering::AcqRel);
    }

    // ---------- Sync metadata & Outbox ----------

    pub fn get_meta(&self, key: &str) -> Result<Option<String>, StorageError> {
        Ok(self
            .conn
            .query_row("SELECT value FROM sync_meta WHERE key = ?", [key], |r| {
                r.get(0)
            })
            .optional()?)
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<(), StorageError> {
        self.write(|conn| {
            conn.execute(
                "INSERT INTO sync_meta (key, value) VALUES (?, ?)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                rusqlite::params![key, value],
            )?;
            Ok(())
        })
    }

    /// The first import finished, so an order read here covers the whole catalogue.
    pub fn catalogue_complete(&self) -> Result<bool, StorageError> {
        // An older build doesn't know that indexes are missing.
        Ok(
            self.get_meta("librarySyncCompleted")?.as_deref() == Some("true")
                && !importing::unfinished(&self.conn)?,
        )
    }

    pub fn delete_meta(&self, key: &str) -> Result<(), StorageError> {
        self.write(|conn| {
            conn.execute("DELETE FROM sync_meta WHERE key = ?", [key])?;
            Ok(())
        })
    }

    pub fn list_meta_by_prefix(&self, prefix: &str) -> Result<Vec<(String, String)>, StorageError> {
        let escaped = prefix
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        let pattern = format!("{escaped}%");
        let mut stmt = self.conn.prepare(
            "SELECT key, value FROM sync_meta WHERE key LIKE ? ESCAPE '\\' ORDER BY key",
        )?;
        let rows = stmt.query_map([pattern], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn set_meta_batch(&mut self, entries: &[(String, String)]) -> Result<(), StorageError> {
        if entries.is_empty() {
            return Ok(());
        }
        self.write(|conn| {
            let mut stmt = conn.prepare(
                "INSERT INTO sync_meta (key, value) VALUES (?, ?)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            )?;
            for (key, value) in entries {
                stmt.execute(rusqlite::params![key, value])?;
            }
            Ok(())
        })
    }

    pub fn delete_meta_keys(&mut self, keys: &[String]) -> Result<(), StorageError> {
        if keys.is_empty() {
            return Ok(());
        }
        self.write(|conn| {
            let mut stmt = conn.prepare("DELETE FROM sync_meta WHERE key = ?")?;
            for key in keys {
                stmt.execute([key])?;
            }
            Ok(())
        })
    }

    pub fn load_outbox(&self) -> Result<Vec<Operation>, StorageError> {
        let mut stmt = self
            .conn
            .prepare("SELECT operation FROM outbox ORDER BY seq ASC")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        let mut ops = Vec::new();
        for raw in rows {
            ops.push(serde_json::from_str(&raw?)?);
        }
        Ok(ops)
    }

    pub fn append_outbox(&self, op: &Operation) -> Result<(), StorageError> {
        let json = serde_json::to_string(op)?;
        self.write(|conn| {
            conn.execute(
                "INSERT OR IGNORE INTO outbox (id, operation) VALUES (?, ?)",
                rusqlite::params![op.id, json],
            )?;
            Ok(())
        })
    }

    #[cfg(feature = "sync")]
    pub(crate) fn has_outbox(&self) -> Result<bool, StorageError> {
        Ok(self
            .conn
            .query_row("SELECT EXISTS(SELECT 1 FROM outbox)", [], |r| r.get(0))?)
    }

    /// Read and replace the State in one write transaction. The session records edits
    /// while the sync thread merges a pull on its own connection, so neither may write
    /// back a State it read before the other committed.
    pub(crate) fn atomically<T, E: From<StorageError>>(
        &mut self,
        work: impl FnOnce(&Self) -> Result<T, E>,
    ) -> Result<T, E> {
        let out = self.in_transaction(work)?;
        self.bump_revision();
        Ok(out)
    }

    #[cfg(feature = "sync")]
    pub(crate) fn forget_sent<'a>(
        &self,
        ids: impl Iterator<Item = &'a str>,
    ) -> Result<(), StorageError> {
        let mut stmt = self.conn.prepare("DELETE FROM outbox WHERE id = ?")?;
        for id in ids {
            stmt.execute([id])?;
        }
        Ok(())
    }

    pub fn remove_outbox_ids(&mut self, ids: &[String]) -> Result<(), StorageError> {
        if ids.is_empty() {
            return Ok(());
        }
        self.write(|conn| {
            let mut stmt = conn.prepare("DELETE FROM outbox WHERE id = ?")?;
            for id in ids {
                stmt.execute([id])?;
            }
            Ok(())
        })
    }

    // ---------- State persistence ----------

    pub fn load_state(&self) -> Result<State, StorageError> {
        let _snapshot = self.snapshot()?;
        let mut state = self.load_state_except_episodes()?;
        // Without a Playlist nothing has been saved yet.
        if self
            .conn
            .query_row("SELECT EXISTS(SELECT 1 FROM playlist)", [], |r| r.get(0))?
        {
            let mut stmt = self.conn.prepare(
                "SELECT episode_id, played_at, played_source, starred FROM episode_state",
            )?;
            let mut rows = stmt.query([])?;
            while let Some(row) = rows.next()? {
                if let Some(known) = Self::episode_state(row)? {
                    state.episode_states.insert(known.episode_id.clone(), known);
                }
            }
        }
        Ok(state)
    }

    /// `None` for a row that says nothing.
    pub(super) fn episode_state(
        row: &rusqlite::Row<'_>,
    ) -> Result<Option<EpisodeState>, StorageError> {
        let played_at: Option<i64> = row.get(1)?;
        let played_source: Option<String> = row.get(2)?;
        let starred = row.get::<_, i64>(3)? != 0;
        let played = match (played_at, played_source) {
            (Some(at), Some(src)) => {
                if let Ok(full) = serde_json::from_str::<Played>(&src) {
                    Some(full)
                } else {
                    let source: PlayedSource = serde_json::from_str(&src)?;
                    Some(Played { at, source })
                }
            }
            _ => None,
        };
        let known = played.is_some() || starred;
        Ok(if known {
            Some(EpisodeState {
                episode_id: row.get(0)?,
                played,
                starred,
            })
        } else {
            None
        })
    }

    /// Everything but Played and Starred, which grow with the Library.
    pub fn load_state_except_episodes(&self) -> Result<State, StorageError> {
        let playlists: Vec<Playlist> = {
            let mut stmt = self
                .conn
                .prepare("SELECT doc FROM playlist ORDER BY ordinal ASC, rowid ASC")?;
            let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
            let mut out = Vec::new();
            for doc in rows {
                out.push(serde_json::from_str(&doc?)?);
            }
            out
        };

        if playlists.is_empty() {
            return Ok(State::initial(PlaybackSettings::default()));
        }

        let views: Vec<View> = {
            let mut stmt = self
                .conn
                .prepare("SELECT doc FROM view ORDER BY ordinal ASC, rowid ASC")?;
            let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
            let mut out = Vec::new();
            for doc in rows {
                out.push(serde_json::from_str(&doc?)?);
            }
            out
        };

        let mut download_rules = Vec::new();
        {
            let mut stmt = self.conn.prepare(
                "SELECT subscription_id, device_id, mode, keep_at_most, since
                 FROM download_rule ORDER BY ordinal ASC, rowid ASC",
            )?;
            let mut rows = stmt.query([])?;
            while let Some(row) = rows.next()? {
                let mode_str: String = row.get(2)?;
                let mode = match mode_str.as_str() {
                    "onEntry" => DownloadMode::OnEntry,
                    "allNew" => DownloadMode::AllNew,
                    _ => DownloadMode::Never,
                };
                download_rules.push(DownloadRule {
                    subscription_id: row.get(0)?,
                    device_id: row.get(1)?,
                    mode,
                    keep_at_most: row.get(3)?,
                    since: row.get(4)?,
                });
            }
        }

        let mut settings: HashMap<String, String> = HashMap::new();
        {
            let mut stmt = self.conn.prepare("SELECT key, value FROM setting")?;
            let mut rows = stmt.query([])?;
            while let Some(row) = rows.next()? {
                settings.insert(row.get(0)?, row.get(1)?);
            }
        }

        let active_playlist_id = settings
            .get("activePlaylistId")
            .and_then(|v| serde_json::from_str::<String>(v).ok())
            .unwrap_or_else(|| "default".into());
        let playback_settings: PlaybackSettings = settings
            .get("playbackSettings")
            .and_then(|v| serde_json::from_str(v).ok())
            .unwrap_or_default();
        let audio_settings: Option<AudioSettings> = settings
            .get("audioSettings")
            .and_then(|v| serde_json::from_str(v).ok());
        let play_choices: Option<PlayChoices> = settings
            .get("playChoices")
            .and_then(|v| serde_json::from_str(v).ok());
        let trash: Option<Vec<TrashedPlaylist>> = settings
            .get("trash")
            .and_then(|v| serde_json::from_str(v).ok());
        let trash_days: Option<i64> = settings
            .get("trashDays")
            .and_then(|v| serde_json::from_str(v).ok());
        let listening_log: Option<ListeningLog> = settings
            .get("listeningLog")
            .and_then(|v| serde_json::from_str(v).ok());
        let feed_refresh_minutes: Option<i64> = settings
            .get("feedRefreshMinutes")
            .and_then(|v| serde_json::from_str(v).ok());

        Ok(State {
            playlists,
            active_playlist_id,
            episode_states: BTreeMap::new(),
            views,
            download_rules,
            playback_settings,
            audio_settings,
            play_choices,
            trash,
            trash_days,
            listening_log,
            feed_refresh_minutes,
        })
    }

    pub fn save_state(&mut self, state: &State) -> Result<(), StorageError> {
        self.atomically(|db| {
            db.settle_confirmed()?;
            db.replace_state(state)
        })
    }

    /// Add edits to the queue or the history, with the sequence that follows them. Call this in
    /// the transaction that saves what they change, and before it does.
    pub(crate) fn log_edits(
        &self,
        edits: &[Operation],
        standalone: bool,
    ) -> Result<(), StorageError> {
        let tx = &self.conn;
        let native = self.native_profile()?;
        let Some(last) = edits.last() else {
            return Ok(());
        };
        let mut meta = tx.prepare_cached("INSERT INTO sync_meta(key,value) VALUES (?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value")?;
        meta.execute(["nextSequence", &(last.sequence + 1).to_string()])?;
        if native == Some(NativeProfile::Standalone) {
            self.append_native_history(edits)?;
        } else if standalone {
            // This table is local to the standalone profile. Preserve the order of
            // Playlist edits without ever adding them to the sync outbox. Keep a
            // starting point for Libraries created before recording was available.
            if !schema::table_exists(tx, "standalone_playlist_log")? {
                tx.execute_batch(
                    "CREATE TABLE standalone_playlist_log (
                    seq INTEGER PRIMARY KEY, operation TEXT NOT NULL)",
                )?;
            }
            let seq = edits[0].sequence.to_string();
            if self.get_meta("playlistLogNext")?.as_ref() != Some(&seq) {
                // An intervening older build may have changed the Library.
                tx.execute("DELETE FROM standalone_playlist_log", [])?;
                let before = self.load_state()?;
                meta.execute(["playlistLogBase", &serde_json::to_string(&before)?])?;
            }
            let mut log = tx.prepare_cached(
                "INSERT INTO standalone_playlist_log(seq,operation) VALUES (?,?)",
            )?;
            for edit in edits
                .iter()
                .filter(|op| op.change.affects_playlist_history())
            {
                log.execute(rusqlite::params![
                    edit.sequence,
                    serde_json::to_string(edit)?
                ])?;
            }
            meta.execute(["playlistLogNext", &(last.sequence + 1).to_string()])?;
            self.confirm_every_edit()?;
        } else {
            self.settle_confirmed()?;
            let mut enqueue = tx.prepare_cached("INSERT INTO outbox(id,operation) VALUES (?,?)")?;
            for op in edits {
                enqueue.execute([&op.id, &serde_json::to_string(op)?])?;
            }
        }
        Ok(())
    }

    /// Save a whole State in place of the one that is there. Call this inside
    /// [`Self::atomically`], so that a failed write leaves the old one. An edit saves only what
    /// it changed instead, with [`Self::write_changes`].
    pub(crate) fn replace_state(&self, state: &State) -> Result<(), StorageError> {
        self.require_owner()?;
        let tx = &self.conn;
        tx.execute("DELETE FROM playlist", [])?;
        tx.execute("DELETE FROM entry_index", [])?;
        tx.execute("DELETE FROM episode_state", [])?;
        tx.execute("DELETE FROM setting", [])?;

        {
            let mut ins_pl =
                tx.prepare("INSERT INTO playlist (id, doc, ordinal) VALUES (?, ?, ?)")?;
            let mut ins_entry = tx.prepare(
                "INSERT INTO entry_index (playlist_id, episode_id, ordinal, position)
                 VALUES (?, ?, ?, ?)",
            )?;
            for (ordinal, p) in state.playlists.iter().enumerate() {
                ins_pl.execute(rusqlite::params![
                    p.id,
                    serde_json::to_string(p)?,
                    ordinal as i64
                ])?;
                for (e_ord, entry) in p.entries.iter().enumerate() {
                    ins_entry.execute(rusqlite::params![
                        p.id,
                        entry.episode_id,
                        e_ord as i64,
                        entry.position
                    ])?;
                }
            }
        }

        Self::replace_views(tx, state)?;

        {
            let mut ins_st = tx.prepare(
                "INSERT INTO episode_state (episode_id, played_at, played_source, starred)
                 VALUES (?, ?, ?, ?)",
            )?;
            for st in state.episode_states.values() {
                Self::put_episode_state(&mut ins_st, st)?;
            }
        }

        Self::replace_download_rules(tx, state)?;

        let mut ins_set = tx.prepare("INSERT INTO setting (key, value) VALUES (?, ?)")?;
        for (key, value) in edit_state::settings(state)? {
            if let Some(value) = value {
                ins_set.execute([key, &value])?;
            }
        }
        Ok(())
    }

    pub(super) fn put_episode_state(
        stmt: &mut rusqlite::Statement<'_>,
        state: &EpisodeState,
    ) -> Result<(), StorageError> {
        // Store full Played JSON matching Sql.ts, Apple LocalDatabase.swift, and Android LocalDatabase.kt.
        let played_source = match &state.played {
            Some(p) => Some(serde_json::to_string(p)?),
            None => None,
        };
        stmt.execute(rusqlite::params![
            state.episode_id,
            state.played.as_ref().map(|p| p.at),
            played_source,
            i64::from(state.starred)
        ])?;
        Ok(())
    }

    pub(super) fn replace_views(tx: &Connection, state: &State) -> Result<(), StorageError> {
        tx.execute("DELETE FROM view", [])?;
        let mut stmt = tx.prepare_cached("INSERT INTO view (id, doc, ordinal) VALUES (?, ?, ?)")?;
        for (ordinal, v) in state.views.iter().enumerate() {
            stmt.execute(rusqlite::params![
                v.id,
                serde_json::to_string(v)?,
                ordinal as i64
            ])?;
        }
        Ok(())
    }

    pub(super) fn replace_download_rules(
        tx: &Connection,
        state: &State,
    ) -> Result<(), StorageError> {
        tx.execute("DELETE FROM download_rule", [])?;
        let mut stmt = tx.prepare_cached(
            "INSERT INTO download_rule (subscription_id, device_id, mode, keep_at_most, since, ordinal)
             VALUES (?, ?, ?, ?, ?, ?)",
        )?;
        for (ordinal, r) in state.download_rules.iter().enumerate() {
            stmt.execute(rusqlite::params![
                r.subscription_id,
                r.device_id,
                edit_state::mode_name(r.mode),
                r.keep_at_most,
                r.since,
                ordinal as i64
            ])?;
        }
        Ok(())
    }

    // ---------- Catalogue (Subscriptions & Episodes) ----------

    pub fn upsert_subscriptions(&mut self, subs: &[Subscription]) -> Result<(), StorageError> {
        if subs.is_empty() {
            return Ok(());
        }
        self.write(|conn| Self::write_subscriptions(conn, subs))?;
        self.bump_revision();
        Ok(())
    }

    pub(super) fn write_subscriptions(
        tx: &Connection,
        subs: &[Subscription],
    ) -> Result<(), StorageError> {
        {
            let mut stmt_with_url = tx.prepare(
                "INSERT INTO subscription (
                    id, feed_url, website_url, title, title_folded, author, description,
                    artwork_url, subscribed_at, unsubscribed_at, played_threshold, playback_settings
                 ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                 ON CONFLICT(id) DO UPDATE SET
                    feed_url = excluded.feed_url,
                    website_url = excluded.website_url,
                    title = excluded.title,
                    title_folded = excluded.title_folded,
                    author = excluded.author,
                    description = excluded.description,
                    artwork_url = excluded.artwork_url,
                    subscribed_at = excluded.subscribed_at,
                    unsubscribed_at = excluded.unsubscribed_at,
                    played_threshold = excluded.played_threshold,
                    playback_settings = excluded.playback_settings",
            )?;
            let mut stmt_preserve_url = tx.prepare(
                "INSERT INTO subscription (
                    id, feed_url, website_url, title, title_folded, author, description,
                    artwork_url, subscribed_at, unsubscribed_at, played_threshold, playback_settings
                 ) VALUES (?, ?, NULL, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                 ON CONFLICT(id) DO UPDATE SET
                    feed_url = excluded.feed_url,
                    title = excluded.title,
                    title_folded = excluded.title_folded,
                    author = excluded.author,
                    description = excluded.description,
                    artwork_url = excluded.artwork_url,
                    subscribed_at = excluded.subscribed_at,
                    unsubscribed_at = excluded.unsubscribed_at,
                    played_threshold = excluded.played_threshold,
                    playback_settings = excluded.playback_settings",
            )?;
            for s in subs {
                let folded = mentions::fold(&s.title);
                let pb = serde_json::to_string(&s.playback_settings)?;
                let art = s.artwork.as_ref().map(|a| a.url.as_str());
                match &s.website_url {
                    Some(website_url) => {
                        stmt_with_url.execute(rusqlite::params![
                            s.id,
                            s.feed_url,
                            website_url.as_deref(),
                            s.title,
                            folded,
                            s.author,
                            s.description,
                            art,
                            s.subscribed_at,
                            s.unsubscribed_at,
                            s.played_threshold,
                            pb,
                        ])?;
                    }
                    None => {
                        stmt_preserve_url.execute(rusqlite::params![
                            s.id,
                            s.feed_url,
                            s.title,
                            folded,
                            s.author,
                            s.description,
                            art,
                            s.subscribed_at,
                            s.unsubscribed_at,
                            s.played_threshold,
                            pb,
                        ])?;
                    }
                }
            }
        }
        Ok(())
    }

    pub fn upsert_episodes(&mut self, episodes: &[Episode]) -> Result<(), StorageError> {
        if episodes.is_empty() {
            return Ok(());
        }
        self.write(|conn| Self::write_episodes(conn, episodes))?;
        self.bump_revision();
        Ok(())
    }

    fn write_episodes(tx: &Connection, episodes: &[Episode]) -> Result<(), StorageError> {
        Self::write_derived(tx, episodes.iter().map(|e| Ok((e, Derived::of(e)?))))
    }

    #[cfg(feature = "sync")]
    pub(super) fn write_rows(tx: &Connection, rows: &[CatalogueRow]) -> Result<(), StorageError> {
        Self::write_derived(tx, rows.iter().map(|r| Ok((&r.episode, &r.derived))))
    }

    fn write_derived<'a, D: Borrow<Derived>>(
        tx: &Connection,
        rows: impl Iterator<Item = Result<(&'a Episode, D), StorageError>>,
    ) -> Result<(), StorageError> {
        let column = NotesColumn::of(tx)?;
        let notes = column.name();
        // The server never learns of a cover that this Device found in a download.
        let artwork = kept_artwork(
            "excluded.artwork_url",
            "episode.audio_url = excluded.audio_url
             AND episode.audio_updated_at IS excluded.audio_updated_at",
        );
        // An import may have no key for the id. The rowid that has it does as well then.
        let row = ById::now(tx)?.row("?1");
        let (key, rowid, row) = match &row {
            Some(row) => ("rowid", "rowid, ", format!("{row}, ")),
            None => ("id", "", String::new()),
        };
        {
            // A row that would stay the same isn't written again.
            let unchanged = |website: &str| {
                format!(
                    "(episode.subscription_id, episode.guid, episode.title, episode.title_folded,
                      episode.description, episode.{notes}, episode.published, episode.duration,
                      episode.audio_url, {website}, episode.artwork_url,
                      episode.audio_updated_at)
                     IS (excluded.subscription_id, excluded.guid, excluded.title,
                      excluded.title_folded, excluded.description, excluded.{notes},
                      excluded.published, excluded.duration, excluded.audio_url,
                      excluded.website_url, {artwork}, excluded.audio_updated_at)
                     AND (excluded.chapters = '[]' OR episode.chapters IS excluded.chapters)"
                )
            };
            let same_with_url = unchanged("episode.website_url");
            let same = unchanged("excluded.website_url");
            let mut stmt_with_url = tx.prepare(&format!(
                "INSERT INTO episode (
                    {rowid}id, subscription_id, guid, title, title_folded, description, {notes},
                    published, duration, audio_url, website_url, artwork_url, chapters, audio_updated_at
                 ) VALUES ({row}?1, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                 ON CONFLICT({key}) DO UPDATE SET
                    subscription_id = excluded.subscription_id,
                    guid = excluded.guid,
                    title = excluded.title,
                    title_folded = excluded.title_folded,
                    description = excluded.description,
                    {notes} = excluded.{notes},
                    published = excluded.published,
                    duration = excluded.duration,
                    audio_url = excluded.audio_url,
                    website_url = excluded.website_url,
                    artwork_url = {artwork},
                    chapters = CASE
                        WHEN excluded.chapters = '[]'
                             AND episode.audio_url = excluded.audio_url
                             AND episode.audio_updated_at IS excluded.audio_updated_at
                        THEN episode.chapters
                        ELSE excluded.chapters
                    END,
                    chapters_fetched_at = CASE
                        WHEN episode.audio_url != excluded.audio_url
                             OR episode.audio_updated_at IS NOT excluded.audio_updated_at
                        THEN NULL
                        ELSE episode.chapters_fetched_at
                    END,
                    audio_updated_at = excluded.audio_updated_at
                 WHERE NOT ({same_with_url})"
            ))?;
            let mut stmt_preserve_url = tx.prepare(&format!(
                "INSERT INTO episode (
                    {rowid}id, subscription_id, guid, title, title_folded, description, {notes},
                    published, duration, audio_url, website_url, artwork_url, chapters, audio_updated_at
                 ) VALUES ({row}?1, ?, ?, ?, ?, ?, ?, ?, ?, ?, NULL, ?, ?, ?)
                 ON CONFLICT({key}) DO UPDATE SET
                    subscription_id = excluded.subscription_id,
                    guid = excluded.guid,
                    title = excluded.title,
                    title_folded = excluded.title_folded,
                    description = excluded.description,
                    {notes} = excluded.{notes},
                    published = excluded.published,
                    duration = excluded.duration,
                    audio_url = excluded.audio_url,
                    artwork_url = {artwork},
                    chapters = CASE
                        WHEN excluded.chapters = '[]'
                             AND episode.audio_url = excluded.audio_url
                             AND episode.audio_updated_at IS excluded.audio_updated_at
                        THEN episode.chapters
                        ELSE excluded.chapters
                    END,
                    chapters_fetched_at = CASE
                        WHEN episode.audio_url != excluded.audio_url
                             OR episode.audio_updated_at IS NOT excluded.audio_updated_at
                        THEN NULL
                        ELSE episode.chapters_fetched_at
                    END,
                    audio_updated_at = excluded.audio_updated_at
                 WHERE NOT ({same})"
            ))?;
            for row in rows {
                let (e, derived) = row?;
                let Derived {
                    title_folded,
                    notes,
                    chapters,
                } = derived.borrow();
                let desc_folded = column.value(e, notes);
                let art = e.artwork.as_ref().map(|a| a.url.as_str());
                let mut save = || match &e.website_url {
                    Some(website_url) => stmt_with_url.execute(rusqlite::params![
                        e.id,
                        e.subscription_id,
                        e.guid,
                        e.title,
                        title_folded,
                        e.description,
                        desc_folded,
                        e.published,
                        e.duration,
                        e.audio_url,
                        website_url.as_deref(),
                        art,
                        chapters,
                        e.audio_updated_at,
                    ]),
                    None => stmt_preserve_url.execute(rusqlite::params![
                        e.id,
                        e.subscription_id,
                        e.guid,
                        e.title,
                        title_folded,
                        e.description,
                        desc_folded,
                        e.published,
                        e.duration,
                        e.audio_url,
                        art,
                        chapters,
                        e.audio_updated_at,
                    ]),
                };
                match save() {
                    Err(error) if is_taken(&error) && Self::free_guid(tx, e)? => _ = save()?,
                    saved => _ = saved?,
                }
            }
        }
        Ok(())
    }

    /// Takes the GUID of this Episode from another one of its Podcast. True if one had it.
    ///
    /// Publishers change GUIDs, and then another Episode can get one that was given up. In the
    /// server's log the new owner may come first, as every change moves an Episode to the end. The
    /// other one follows with the GUID it has now.
    fn free_guid(tx: &Connection, e: &Episode) -> rusqlite::Result<bool> {
        let freed = tx.execute(
            "UPDATE episode SET guid = 'given up by ' || id
             WHERE subscription_id = ? AND guid = ? AND id <> ?",
            [&e.subscription_id, &e.guid, &e.id],
        )?;
        Ok(freed > 0)
    }

    /// An interactive write shouldn't be the one that copies a large import's log back
    /// into the database. The writer that filled it does that, or closing does.
    #[cfg(feature = "desktop")]
    pub(crate) fn configure_interactive(&self) -> Result<(), StorageError> {
        Ok(checkpoint_every(&self.conn, LARGE_LOG)?)
    }

    /// Dedicated desktop writer only. Keep the per-statement rollback journal
    /// in memory and avoid spilling a 500-episode page through SQLite's default
    /// 2 MiB cache. WAL durability settings are unchanged.
    #[cfg(feature = "desktop")]
    pub(crate) fn configure_import(&self) -> Result<(), StorageError> {
        #[cfg(feature = "title-preview")]
        self.write(|conn| Ok(schema::create_title_preview(conn)?))?;
        self.conn.execute_batch(
            "PRAGMA temp_store=MEMORY;
             PRAGMA cache_size=-49152;
             PRAGMA busy_timeout=5000;",
        )?;
        Ok(checkpoint_every(&self.conn, LARGE_LOG)?)
    }

    /// [`Self::configure_import`] with room left for the pages that a catalogue import reads ahead.
    #[cfg(feature = "desktop")]
    pub(crate) fn configure_catalogue(&self) -> Result<(), StorageError> {
        self.configure_import()?;
        Ok(self.conn.pragma_update(None, "cache_size", -32_768)?)
    }

    #[cfg(feature = "sync")]
    pub(crate) fn subscription_ids(
        &self,
    ) -> Result<std::collections::HashSet<String>, StorageError> {
        let mut stmt = self.conn.prepare("SELECT id FROM subscription")?;
        Ok(stmt
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// Where the next catalogue page starts.
    #[cfg(feature = "sync")]
    pub(crate) fn library_cursor(&self) -> Result<i64, StorageError> {
        let saved = self.get_meta("libraryCursor")?;
        Ok(saved.and_then(|s| s.parse().ok()).unwrap_or(0))
    }

    #[cfg(feature = "sync")]
    pub(super) fn save_library_cursor(conn: &Connection, cursor: i64) -> rusqlite::Result<()> {
        conn.execute(
            "INSERT INTO sync_meta(key,value) VALUES ('libraryCursor',?1)
            ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [cursor.to_string()],
        )?;
        Ok(())
    }

    /// Episodes inserted by `work` wait for the search index.
    #[cfg(feature = "sync")]
    pub(super) fn deferring_search(
        conn: &Connection,
        work: impl FnOnce(&Connection) -> Result<(), StorageError>,
    ) -> Result<(), StorageError> {
        conn.execute(
            "INSERT INTO sync_meta(key,value) VALUES ('deferSearch','1')",
            [],
        )?;
        work(conn)?;
        conn.execute("DELETE FROM sync_meta WHERE key='deferSearch'", [])?;
        Ok(())
    }

    /// Publish a whole page and its resume point together. The deferral marker
    /// is transaction-local, including on crash or rollback.
    ///
    /// False, with nothing saved, when the resume point is no longer `since`: another sync
    /// has saved a page meanwhile, and this one may be older.
    #[cfg(feature = "sync")]
    pub(crate) fn commit_catalogue_page(
        &mut self,
        page: &CatalogueBatch,
        since: i64,
        defer: bool,
    ) -> Result<bool, StorageError> {
        turns::give_way();
        let saved = self.write(|conn| {
            if self.library_cursor()? != since {
                return Ok(false);
            }
            if !page.subscriptions.is_empty() {
                Self::write_subscriptions(conn, &page.subscriptions)?;
            }
            if !page.rows.is_empty() {
                if defer {
                    Self::deferring_search(conn, |conn| Self::write_rows(conn, &page.rows))?;
                } else {
                    Self::write_rows(conn, &page.rows)?;
                }
            }
            importing::merge_runs(conn)?;
            if let Some(cursor) = page.cursor {
                Self::save_library_cursor(conn, cursor)?;
            }
            Ok(true)
        })?;
        if saved {
            self.bump_revision();
        }
        Ok(saved)
    }

    /// Call this in the transaction that checked what the feed's answer may still change.
    #[cfg(feature = "sync")]
    pub(crate) fn write_feed(
        &self,
        sub: &Subscription,
        episodes: &[Episode],
    ) -> Result<(), StorageError> {
        self.write(|conn| {
            Self::write_subscriptions(conn, std::slice::from_ref(sub))?;
            Self::write_episodes(conn, episodes)
        })
    }

    /// Index a few with FTS5. [`Self::index_search`] does all, and uses this for small numbers.
    /// Resolve text at drain time, so updates made while waiting are included.
    pub fn index_pending_episodes(&mut self, limit: u32) -> Result<usize, StorageError> {
        turns::give_way();
        self.write(|conn| {
            let n = conn.execute(
                "INSERT INTO episode_search(rowid,title_folded,description_folded)
                 SELECT e.rowid,e.title_folded,e.description_folded
                 FROM (SELECT episode_rowid FROM episode_search_pending
                       ORDER BY episode_rowid LIMIT ?1) p
                 JOIN episode e ON e.rowid=p.episode_rowid",
                [limit],
            )?;
            conn.execute(
                "DELETE FROM episode_search_pending WHERE episode_rowid IN
                 (SELECT episode_rowid FROM episode_search_pending ORDER BY episode_rowid LIMIT ?1)",
                [limit],
            )?;
            Ok(n)
        })
    }

    /// Episodes and unplayed Episodes per Podcast, counted as the web Library counts them.
    pub fn count_podcasts(&self) -> Result<HashMap<String, PodcastCount>, rusqlite::Error> {
        // Start the played count with the sparse state table. Otherwise SQLite can
        // walk every Episode a second time just to probe for a played timestamp.
        let _snapshot = self.snapshot()?;
        let same = ById::now(&self.conn)?.is("e", "st.episode_id");
        let sql = format!(
            "SELECT ec.subscription_id, ec.episodes, COALESCE(pc.played, 0)
         FROM episode_totals ec
         LEFT JOIN (
            SELECT e.subscription_id, count(*) AS played
            FROM episode_state st CROSS JOIN episode e ON {same}
            WHERE st.played_at IS NOT NULL
            GROUP BY e.subscription_id
         ) pc ON pc.subscription_id = ec.subscription_id",
        );
        let sql = with_facts(&self.conn, &sql)?;
        let mut stmt = self.conn.prepare_cached(&sql)?;
        let rows = stmt.query_map([], |row| {
            let episodes: i64 = row.get(1)?;
            let played: i64 = row.get(2)?;
            Ok((
                row.get::<_, String>(0)?,
                PodcastCount {
                    episodes: episodes.max(0) as usize,
                    unplayed: (episodes - played).max(0) as usize,
                },
            ))
        })?;
        rows.collect()
    }

    pub fn list_subscriptions(
        &self,
        include_unsubscribed: bool,
    ) -> Result<Vec<Subscription>, StorageError> {
        let which = if include_unsubscribed {
            ""
        } else {
            "WHERE unsubscribed_at IS NULL"
        };
        self.read_subscriptions(&format!("{which} ORDER BY lower(title) ASC, id ASC"), [])
    }

    #[cfg(feature = "sync")]
    pub(crate) fn subscription(&self, id: &str) -> Result<Option<Subscription>, StorageError> {
        Ok(self.read_subscriptions("WHERE id = ?", [id])?.pop())
    }

    #[cfg(feature = "sync")]
    pub(crate) fn subscription_to(
        &self,
        feed_url: &str,
    ) -> Result<Option<Subscription>, StorageError> {
        Ok(self
            .read_subscriptions("WHERE feed_url = ?", [feed_url])?
            .pop())
    }

    fn read_subscriptions(
        &self,
        which: &str,
        params: impl rusqlite::Params,
    ) -> Result<Vec<Subscription>, StorageError> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT id, feed_url, website_url, title, author, description, artwork_url,
                    subscribed_at, unsubscribed_at, played_threshold, playback_settings
             FROM subscription {which}"
        ))?;
        let mut rows = stmt.query(params)?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            let art: Option<String> = row.get(6)?;
            let pb: String = row.get(10)?;
            out.push(Subscription {
                id: row.get(0)?,
                feed_url: row.get(1)?,
                website_url: Some(row.get::<_, Option<String>>(2)?),
                title: row.get(3)?,
                author: row.get(4)?,
                description: row.get(5)?,
                artwork: art.map(|url| Artwork { url }),
                subscribed_at: row.get(7)?,
                unsubscribed_at: row.get(8)?,
                played_threshold: row.get(9)?,
                playback_settings: serde_json::from_str(&pb).unwrap_or_default(),
            });
        }
        Ok(out)
    }

    pub fn episode_detail(&self, id: &str) -> Result<Option<EpisodeDetail>, StorageError> {
        let _snapshot = self.snapshot()?;
        let same = ById::now(&self.conn)?.is("e", "?");
        let row = self
            .conn
            .query_row(
                &format!("SELECT e.id, e.subscription_id, e.guid, e.title, e.description, e.published,
                        e.duration, e.audio_url, e.website_url, e.artwork_url, e.chapters,
                        e.audio_updated_at, s.title, s.artwork_url, s.played_threshold, s.playback_settings
                 FROM episode e
                 JOIN subscription s ON s.id = e.subscription_id
                 WHERE {same}"),
                [id],
                |r| {
                    let art: Option<String> = r.get(9)?;
                    let chapters_raw: String = r.get(10)?;
                    let pb_raw: String = r.get(15)?;
                    Ok((
                        Episode {
                            id: r.get(0)?,
                            subscription_id: r.get(1)?,
                            guid: r.get(2)?,
                            title: r.get(3)?,
                            description: r.get(4)?,
                            published: r.get(5)?,
                            duration: r.get(6)?,
                            audio_url: r.get(7)?,
                            website_url: Some(r.get::<_, Option<String>>(8)?),
                            artwork: art.map(|url| Artwork { url }),
                            chapters: serde_json::from_str::<Vec<Chapter>>(&chapters_raw)
                                .unwrap_or_default(),
                            audio_updated_at: r.get(11)?,
                        },
                        r.get::<_, String>(12)?,
                        r.get::<_, Option<String>>(13)?,
                        r.get::<_, Option<f64>>(14)?,
                        serde_json::from_str::<PlaybackSettingsOverride>(&pb_raw)
                            .unwrap_or_default(),
                    ))
                },
            )
            .optional()?;

        Ok(row.map(
            |(episode, podcast_title, podcast_artwork, played_threshold, playback_settings)| {
                EpisodeDetail {
                    episode,
                    podcast_title,
                    podcast_artwork,
                    played_threshold,
                    playback_settings,
                }
            },
        ))
    }

    pub fn contains_episode(&self, id: &str) -> Result<bool, StorageError> {
        let _snapshot = self.snapshot()?;
        let same = ById::now(&self.conn)?.is("e", "?");
        let found: Option<i64> = self
            .conn
            .query_row(
                &format!(
                    "SELECT 1 FROM episode e
                 JOIN subscription s ON s.id = e.subscription_id
                 LEFT JOIN episode_state st ON st.episode_id = e.id
                 WHERE {same}
                   AND (s.unsubscribed_at IS NULL OR st.starred = 1
                        OR EXISTS (SELECT 1 FROM entry_index x WHERE x.episode_id = e.id))"
                ),
                [id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(found.is_some())
    }

    /// What a chapter lookup starts from.
    pub fn chapter_lookup(&self, episode_id: &str) -> Result<Option<ChapterLookup>, StorageError> {
        let _snapshot = self.snapshot()?;
        let same = ById::now(&self.conn)?.is("episode", "?");
        let cover = is_picture("artwork_url");
        let found = self
            .conn
            .query_row(
                &format!(
                    "SELECT audio_url, chapters_url, chapters, chapters_fetched_at,
                        artwork_url IS NOT NULL AND NOT {cover} FROM episode WHERE {same}"
                ),
                [episode_id],
                |r| {
                    Ok(ChapterLookup {
                        audio_url: r.get(0)?,
                        chapters_url: r.get(1)?,
                        chapters: serde_json::from_str(&r.get::<_, String>(2)?).unwrap_or_default(),
                        fetched_at: r.get(3)?,
                        has_artwork: r.get(4)?,
                    })
                },
            )
            .optional()?;
        Ok(found)
    }

    /// The downloaded Episode that has this audio.
    pub fn download_of(&self, audio_url: &str) -> Result<Option<String>, StorageError> {
        let sql = "SELECT d.episode_id FROM download d JOIN episode e ON e.id = d.episode_id
            WHERE e.audio_url = ? LIMIT 1";
        Ok(self
            .conn
            .query_row(sql, [audio_url], |r| r.get(0))
            .optional()?)
    }

    /// Save chapters looked up at these addresses. False, and nothing changed, if the Episode is
    /// gone or either address is another one by now. Without `fetched_at` they are saved, and
    /// the next lookup still asks again. `artwork` is a cover from inside the audio: it replaces
    /// an earlier one from there, never the feed's.
    pub fn save_fetched_chapters(
        &mut self,
        episode_id: &str,
        chapters: &[Chapter],
        artwork: Option<&Artwork>,
        fetched_at: Option<i64>,
        if_chapters_url: Option<&str>,
        if_audio_url: &str,
    ) -> Result<bool, StorageError> {
        let chapters = serde_json::to_string(chapters)?;
        let saved = self.write(|conn| {
            let same = ById::now(conn)?.is("episode", "?3");
            let cover = is_picture("artwork_url");
            Ok(conn.execute(
                &format!(
                    "UPDATE episode SET chapters = ?1, chapters_fetched_at = ?2,
                    artwork_url = CASE WHEN ?6 IS NOT NULL AND (artwork_url IS NULL OR {cover})
                        THEN ?6 ELSE artwork_url END
                 WHERE {same} AND chapters_url IS ?4 AND audio_url = ?5"
                ),
                rusqlite::params![
                    chapters,
                    fetched_at,
                    episode_id,
                    if_chapters_url,
                    if_audio_url,
                    artwork.map(|a| &a.url)
                ],
            )?)
        })? > 0;
        if saved {
            self.bump_revision();
        }
        Ok(saved)
    }

    // ---------- View / Search / Playlist queries ----------

    pub fn all_subscribed(&self) -> Result<bool, StorageError> {
        Ok(self.all_subscribed_now()?)
    }

    pub(super) fn all_subscribed_now(&self) -> rusqlite::Result<bool> {
        let count: i64 = self.conn.query_row(
            "SELECT count(*) FROM subscription WHERE unsubscribed_at IS NOT NULL",
            [],
            |r| r.get(0),
        )?;
        Ok(count == 0)
    }

    /// Execute a compiled `ViewQuery` directly against SQLite and return matching episode IDs.
    pub fn query_view_ids(
        &self,
        input: &ViewQueryInput,
        now: i64,
        use_fts5: bool,
    ) -> Result<Vec<String>, StorageError> {
        if let Some(ids) = self.view_ids_together(input, now)? {
            return Ok(ids);
        }
        let compiled = view_query::compile_ids(
            input,
            now,
            &CompileOptions {
                use_fts5,
                all_subscribed: self.all_subscribed()?,
            },
        );
        self.read_view_ids(compiled)
    }

    /// A bounded prefix for a first screen, never a claim that the search is complete.
    pub fn recent_search_ids(
        &self,
        input: &ViewQueryInput,
        now: i64,
        limit: usize,
    ) -> Result<Vec<String>, StorageError> {
        let mut prefix = input.clone();
        prefix.limit = Some(prefix.limit.unwrap_or(i64::MAX).min(limit as i64));
        // Keep a single snapshot so inserts cannot move a boundary between windows.
        let _snapshot = self.snapshot()?;
        let subscribed = self.all_subscribed()?;
        // A finished index is fast for sparse hits. While it is catching up, look
        // a little further before falling back to the full sequential scan. Do
        // not walk the entire publication index on a miss (random notes reads).
        for window in 0..4 {
            let offset = window * view_query::SEARCH_WINDOW;
            let Some(compiled) =
                view_query::compile_recent_search(&prefix, now, subscribed, offset)
            else {
                break;
            };
            let ids = self.read_view_ids(compiled)?;
            if !ids.is_empty() || (window == 0 && !self.search_pending()?) {
                return Ok(ids);
            }
        }
        Ok(Vec::new())
    }

    /// Hits in Episode and Podcast names can be shown while notes catch up.
    /// A later notes match can sort ahead of any of these.
    pub fn title_search_ids(
        &mut self,
        text: &str,
        limit: usize,
    ) -> Result<Vec<String>, StorageError> {
        if !self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='episode_title_search')",
            [],
            |r| r.get::<_, bool>(0),
        )? {
            return Ok(Vec::new());
        }
        let words: Vec<_> = text.split_whitespace().map(mentions::fold).collect();
        let keys: Vec<_> = words
            .iter()
            .filter(|w| !w.contains('\0') && w.chars().count() >= 3)
            .take(8)
            .collect();
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        // A common candidate word in a multi-word query can cover the
        // whole Library. Bound the extra work on this job's private reader
        // and always remove the hook before the authoritative query.
        let start = std::time::Instant::now();
        self.conn.progress_handler(
            10_000,
            Some(move || start.elapsed() > std::time::Duration::from_millis(100)),
        )?;
        let result = (|| {
            let mut best = keys[0];
            if keys.len() > 1 {
                let probe = format!(
                    "SELECT COUNT(*) FROM ({} LIMIT 2048)",
                    view_query::TITLE_CANDIDATES
                );
                let mut probe = self.conn.prepare(&current(&self.conn, &probe)?)?;
                let mut least = i64::MAX;
                for key in keys {
                    let count: i64 = probe.query_row(
                        [
                            view_query::episode_candidates(key),
                            view_query::quote_fts5_phrase(key),
                        ],
                        |r| r.get(0),
                    )?;
                    if count == 0 {
                        return Ok(Vec::new());
                    }
                    if count < least {
                        best = key;
                        least = count;
                    }
                }
            }
            self.read_view_ids(view_query::compile_titles(
                &words,
                best,
                self.all_subscribed()?,
                limit,
            ))
        })();
        self.conn.progress_handler(0, None::<fn() -> bool>)?;
        result
    }

    pub(crate) fn search_pending(&self) -> Result<bool, StorageError> {
        Ok(self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM episode_search_pending)",
            [],
            |row| row.get(0),
        )?)
    }

    /// What is read while this lives is one version of the Library. Joins a transaction
    /// that is already open.
    pub(super) fn snapshot(&self) -> rusqlite::Result<Option<rusqlite::Transaction<'_>>> {
        self.conn
            .is_autocommit()
            .then(|| self.conn.unchecked_transaction())
            .transpose()
    }

    pub(super) fn read_view_ids(
        &self,
        compiled: view_query::CompiledQuery,
    ) -> Result<Vec<String>, StorageError> {
        let sql_params = to_rusqlite_params(&compiled.params);
        let _snapshot = self.snapshot()?;
        let mut stmt = self.conn.prepare(&current(&self.conn, &compiled.sql)?)?;
        let rows = stmt.query_map(params_from_iter(sql_params), |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn query_view_count(
        &self,
        input: &ViewQueryInput,
        now: i64,
        use_fts5: bool,
    ) -> Result<i64, StorageError> {
        let _snapshot = self.snapshot()?;
        let options = CompileOptions {
            use_fts5,
            all_subscribed: self.all_subscribed()?,
        };
        let few = self.few_have_state(input)?;
        let compiled = (few.then(|| view_query::compile_unplayed(input, now, &options)))
            .flatten()
            .unwrap_or_else(|| view_query::compile_local_count(input, now, &options, few));
        let sql_params = to_rusqlite_params(&compiled.params);
        let sql = current(&self.conn, &compiled.sql)?;
        Ok(self
            .conn
            .query_row(&sql, params_from_iter(sql_params), |r| r.get(0))?)
    }

    /// Whether it takes less to look up every Episode that has State or is an Entry than to read all
    /// Episodes, or all of the Podcasts that a list is limited to.
    pub(super) fn few_have_state(&self, input: &ViewQueryInput) -> Result<bool, StorageError> {
        if importing::without_dates(&self.conn)? {
            return Ok(false);
        }
        let podcasts = input.filter.podcasts.as_ref();
        let all = match podcasts.filter(|p| p.mode == PodcastFilterMode::Include) {
            Some(only) => {
                let sql = "SELECT COALESCE(sum(t.episodes), 0) FROM json_each(?) j
                    CROSS JOIN episode_totals t ON t.subscription_id = j.value";
                let ids = serde_json::json!(only.subscription_ids).to_string();
                let n: i64 = self.conn.query_row(sql, [ids], |r| r.get(0))?;
                n.max(0) as usize
            }
            None => self.catalogue_size()?,
        };
        let some = all / 8;
        let sql = "SELECT count(*) FROM (
            SELECT 1 FROM episode_state UNION ALL SELECT 1 FROM entry_index LIMIT ?)";
        let mut stmt = self.conn.prepare_cached(sql)?;
        let states: i64 = stmt.query_row([some as i64], |r| r.get(0))?;
        Ok(states < some as i64)
    }

    /// One bounded block of a View-like list, read without ordering the rest of it.
    pub fn page_view_ids(
        &self,
        input: &ViewQueryInput,
        now: i64,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<String>, StorageError> {
        let compiled = view_query::compile_ids(
            input,
            now,
            &CompileOptions {
                use_fts5: true,
                all_subscribed: self.all_subscribed()?,
            },
        );
        let mut params = to_rusqlite_params(&compiled.params);
        params.extend([
            SqlValue::Integer(limit as i64),
            SqlValue::Integer(offset as i64),
        ]);
        let sql = format!("SELECT * FROM ({}) LIMIT ? OFFSET ?", compiled.sql);
        let _snapshot = self.snapshot()?;
        let mut stmt = self.conn.prepare(&current(&self.conn, &sql)?)?;
        let rows = stmt.query_map(params_from_iter(params), |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Episodes in the catalogue, from the maintained per-Podcast totals.
    pub fn catalogue_size(&self) -> Result<usize, StorageError> {
        let n: i64 = self.conn.query_row(
            "SELECT COALESCE(sum(episodes), 0) FROM episode_totals",
            [],
            |r| r.get(0),
        )?;
        Ok(n.max(0) as usize)
    }

    /// The place of the first of these ids, a JSON array, whose folded title starts with `prefix`.
    #[cfg(feature = "desktop")]
    pub(crate) fn first_titled(
        &self,
        ids: &str,
        prefix: &str,
    ) -> Result<Option<u32>, StorageError> {
        let _snapshot = self.snapshot()?;
        let same = ById::now(&self.conn)?.is("e", "j.value");
        Ok(self.conn.query_row(
            &format!(
                "SELECT min(j.key) FROM json_each(?1) j CROSS JOIN episode e
                 ON {same} WHERE instr(e.title_folded, ?2)=1"
            ),
            [ids, prefix],
            |row| row.get(0),
        )?)
    }

    /// The GUIDs of a Podcast's Episodes.
    #[cfg(feature = "desktop")]
    pub(crate) fn guids_of(
        &self,
        podcast: &str,
    ) -> Result<std::collections::HashSet<String>, StorageError> {
        let _snapshot = self.snapshot()?;
        let these = ById::now(&self.conn)?.of_podcast("episode", "?");
        let mut stmt = self
            .conn
            .prepare_cached(&format!("SELECT guid FROM episode WHERE {these}"))?;
        let guids = stmt.query_map([podcast], |r| r.get(0))?;
        Ok(guids.collect::<rusqlite::Result<_>>()?)
    }

    /// Whether the catalogue is missing any of these Episodes.
    pub fn lacks_episodes(&self, ids: &[String]) -> Result<bool, StorageError> {
        let _snapshot = self.snapshot()?;
        let same = ById::now(&self.conn)?.is("e", "j.value");
        Ok(self
            .conn
            .query_row(
                &format!(
                    "SELECT 1 FROM json_each(?) j LEFT JOIN episode e ON {same}
                 WHERE e.id IS NULL LIMIT 1"
                ),
                [serde_json::to_string(ids)?],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
    }

    /// When most notes still need checking, walking the table once is cheaper
    /// than materializing and looking up nearly every rowid in the catalogue.
    fn mostly_unindexed(&self) -> Result<bool, StorageError> {
        let total = self.catalogue_size()?;
        Ok(self
            .conn
            .query_row(
                "SELECT 1 FROM episode_search_pending LIMIT 1 OFFSET ?",
                [(total / 2) as i64],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
    }

    pub fn list_episode_ids(&self, query: &EpisodeListQuery) -> Result<Vec<String>, StorageError> {
        if let Some((input, now)) = query.view_input() {
            let scan = matches!(query, EpisodeListQuery::Search { .. })
                && input.filter.text.is_some()
                && self.mostly_unindexed()?;
            return self.query_view_ids(&input, now, !scan);
        }
        match query {
            EpisodeListQuery::Search { .. }
            | EpisodeListQuery::View { .. }
            | EpisodeListQuery::Podcast { .. } => Ok(Vec::new()),
            EpisodeListQuery::Playlist {
                playlist_id,
                search,
            } => {
                let _snapshot = self.snapshot()?;
                let same = ById::now(&self.conn)?.is("e", "x.episode_id");
                let search_text = search.as_deref().map(str::trim).unwrap_or("");
                if search_text.is_empty() {
                    let mut stmt = self.conn.prepare(&format!(
                        "SELECT x.episode_id FROM entry_index x
                         JOIN episode e ON {same}
                         WHERE x.playlist_id = ?
                         ORDER BY x.ordinal ASC"
                    ))?;
                    let rows = stmt.query_map([playlist_id], |r| r.get::<_, String>(0))?;
                    return Ok(rows.collect::<rusqlite::Result<_>>()?);
                }
                let mut where_clauses = vec!["x.playlist_id = ?".to_string()];
                let mut params = vec![SqlParam::Text(playlist_id.clone())];
                for word in search_text.split_whitespace() {
                    let folded = mentions::fold(word);
                    let escaped = folded
                        .replace('\\', "\\\\")
                        .replace('%', "\\%")
                        .replace('_', "\\_");
                    let pattern = format!("%{escaped}%");
                    where_clauses.push(
                        "(e.title_folded LIKE ? ESCAPE '\\' OR e.description_folded LIKE ? ESCAPE '\\' OR s.title_folded LIKE ? ESCAPE '\\')"
                            .into(),
                    );
                    params.push(SqlParam::Text(pattern.clone()));
                    params.push(SqlParam::Text(pattern.clone()));
                    params.push(SqlParam::Text(pattern));
                }
                let sql = format!(
                    "SELECT x.episode_id FROM entry_index x
                     JOIN episode e ON {same}
                     JOIN subscription s ON s.id = e.subscription_id
                     WHERE {}
                     ORDER BY x.ordinal ASC",
                    where_clauses.join(" AND ")
                );
                let mut stmt = self.conn.prepare(&sql)?;
                let rows = stmt.query_map(params_from_iter(to_rusqlite_params(&params)), |r| {
                    r.get::<_, String>(0)
                })?;
                Ok(rows.collect::<rusqlite::Result<_>>()?)
            }
            EpisodeListQuery::History { playlist_id } => {
                let doc: Option<String> = self
                    .conn
                    .query_row(
                        "SELECT doc FROM playlist WHERE id = ?",
                        [playlist_id],
                        |r| r.get(0),
                    )
                    .optional()?;
                let Some(doc) = doc else {
                    return Ok(Vec::new());
                };
                let playlist: Playlist = serde_json::from_str(&doc)?;
                Ok(playlist.history.into_iter().map(|h| h.episode_id).collect())
            }
            EpisodeListQuery::Downloads { episode_ids } => Ok(episode_ids.clone()),
            EpisodeListQuery::RetainedPodcast { subscription_id } => {
                let _snapshot = self.snapshot()?;
                let sql = "SELECT e.id FROM episode e
                     JOIN subscription s ON s.id = e.subscription_id
                     WHERE s.id = ?
                     ORDER BY e.published DESC, e.id";
                let mut stmt = self.conn.prepare(&importing::for_lists(&self.conn, sql)?)?;
                let rows = stmt.query_map([subscription_id], |r| r.get::<_, String>(0))?;
                Ok(rows.collect::<rusqlite::Result<_>>()?)
            }
        }
    }

    pub fn summaries_by_ids(
        &self,
        ids: &[String],
        playlist_id: Option<&str>,
    ) -> Result<Vec<EpisodeSummary>, StorageError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let _snapshot = self.snapshot()?;
        let cursor_id: Option<String> = match playlist_id {
            Some(pid) => self
                .conn
                .query_row("SELECT doc FROM playlist WHERE id = ?", [pid], |r| {
                    r.get::<_, String>(0)
                })
                .optional()?
                .and_then(|raw| serde_json::from_str::<Playlist>(&raw).ok())
                .and_then(|p| p.cursor),
            None => None,
        };

        let placeholders = vec!["?"; ids.len()].join(", ");
        let these = ById::now(&self.conn)?.is_in("e", &placeholders);
        let (sql, params): (String, Vec<SqlValue>) = if let Some(pid) = playlist_id {
            let mut p = Vec::with_capacity(ids.len() + 1);
            p.push(SqlValue::Text(pid.to_string()));
            for id in ids {
                p.push(SqlValue::Text(id.clone()));
            }
            (
                format!(
                    "SELECT e.id, e.subscription_id, e.title, s.title, e.published, e.duration,
                            x.position, st.played_at, COALESCE(st.starred, 0),
                            COALESCE(e.artwork_url, s.artwork_url), e.website_url, e.audio_url
                     FROM episode e
                     JOIN subscription s ON s.id = e.subscription_id
                     LEFT JOIN episode_state st ON st.episode_id = e.id
                     LEFT JOIN entry_index x ON x.playlist_id = ? AND x.episode_id = e.id
                     WHERE {these}"
                ),
                p,
            )
        } else {
            let p: Vec<SqlValue> = ids.iter().cloned().map(SqlValue::Text).collect();
            (
                format!(
                    "SELECT e.id, e.subscription_id, e.title, s.title, e.published, e.duration,
                            NULL, st.played_at, COALESCE(st.starred, 0),
                            COALESCE(e.artwork_url, s.artwork_url), e.website_url, e.audio_url
                     FROM episode e
                     JOIN subscription s ON s.id = e.subscription_id
                     LEFT JOIN episode_state st ON st.episode_id = e.id
                     WHERE {these}"
                ),
                p,
            )
        };

        let mut stmt = self.conn.prepare(&sql)?;
        let mut by_id: HashMap<String, EpisodeSummary> = HashMap::with_capacity(ids.len());
        let mut rows = stmt.query(params_from_iter(params))?;
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            let played_at: Option<i64> = row.get(7)?;
            let starred: i64 = row.get(8)?;
            let summary = EpisodeSummary {
                is_cursor: cursor_id.as_deref() == Some(id.as_str()),
                id: id.clone(),
                subscription_id: row.get(1)?,
                title: row.get(2)?,
                podcast: row.get(3)?,
                published: row.get(4)?,
                duration: row.get(5)?,
                entry_position: row.get(6)?,
                played: played_at.is_some(),
                starred: starred != 0,
                artwork_url: row.get(9)?,
                website_url: row.get(10)?,
                audio_url: row.get(11)?,
            };
            by_id.insert(id, summary);
        }

        let mut ordered = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(summary) = by_id.get(id) {
                ordered.push(summary.clone());
            }
        }
        Ok(ordered)
    }

    // ---------- Downloads & Feed polling records ----------

    pub fn list_downloads(&self) -> Result<Vec<DownloadRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT episode_id, manual, bytes, saved_at FROM download ORDER BY saved_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(DownloadRecord {
                episode_id: r.get(0)?,
                manual: r.get::<_, i64>(1)? != 0,
                bytes: r.get(2)?,
                saved_at: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn record_download(&self, record: &DownloadRecord) -> Result<(), StorageError> {
        self.write(|conn| {
            Ok(conn.execute(
                "INSERT INTO download (episode_id, manual, bytes, saved_at) VALUES (?, ?, ?, ?)
             ON CONFLICT(episode_id) DO UPDATE SET
                manual = excluded.manual,
                bytes = excluded.bytes,
                saved_at = excluded.saved_at",
                rusqlite::params![
                    record.episode_id,
                    i64::from(record.manual),
                    record.bytes,
                    record.saved_at
                ],
            )?)
        })?;
        self.bump_revision();
        Ok(())
    }

    pub fn get_download(&self, episode_id: &str) -> Result<Option<DownloadRecord>, StorageError> {
        Ok(self
            .conn
            .query_row(
                "SELECT episode_id, manual, bytes, saved_at FROM download WHERE episode_id = ?",
                [episode_id],
                |r| {
                    Ok(DownloadRecord {
                        episode_id: r.get(0)?,
                        manual: r.get::<_, i64>(1)? != 0,
                        bytes: r.get(2)?,
                        saved_at: r.get(3)?,
                    })
                },
            )
            .optional()?)
    }

    pub fn mark_download_manual(&self, episode_id: &str) -> Result<(), StorageError> {
        self.write(|conn| {
            Ok(conn.execute(
                "UPDATE download SET manual = 1 WHERE episode_id = ?",
                [episode_id],
            )?)
        })?;
        self.bump_revision();
        Ok(())
    }

    pub fn delete_download(&self, episode_id: &str) -> Result<(), StorageError> {
        self.write(|conn| {
            Ok(conn.execute("DELETE FROM download WHERE episode_id = ?", [episode_id])?)
        })?;
        self.bump_revision();
        Ok(())
    }

    pub fn get_feed_poll(
        &self,
        subscription_id: &str,
    ) -> Result<Option<FeedPollRecord>, StorageError> {
        Ok(self
            .conn
            .query_row(
                "SELECT subscription_id, checked_at, failures, etag, last_modified
                 FROM feed_poll WHERE subscription_id = ?",
                [subscription_id],
                |r| {
                    Ok(FeedPollRecord {
                        subscription_id: r.get(0)?,
                        checked_at: r.get(1)?,
                        failures: r.get(2)?,
                        etag: r.get(3)?,
                        last_modified: r.get(4)?,
                    })
                },
            )
            .optional()?)
    }

    pub fn save_feed_poll(&self, record: &FeedPollRecord) -> Result<(), StorageError> {
        self.write(|conn| {
            Ok(conn.execute(
                "INSERT INTO feed_poll (subscription_id, checked_at, failures, etag, last_modified)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT(subscription_id) DO UPDATE SET
                checked_at = excluded.checked_at,
                failures = excluded.failures,
                etag = excluded.etag,
                last_modified = excluded.last_modified",
                rusqlite::params![
                    record.subscription_id,
                    record.checked_at,
                    record.failures,
                    record.etag,
                    record.last_modified
                ],
            )?)
        })?;
        Ok(())
    }
}

fn register_podlist_functions(conn: &Connection) -> rusqlite::Result<()> {
    let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    conn.create_scalar_function("podlist_fold", 1, flags, |ctx| {
        let text: Option<String> = ctx.get(0)?;
        Ok(text.map(|s| mentions::fold(&s)))
    })?;
    conn.create_scalar_function("podlist_contains", 2, flags, |ctx| {
        let haystack: Option<String> = ctx.get(0)?;
        let needle: Option<String> = ctx.get(1)?;
        match (haystack, needle) {
            (Some(h), Some(n)) => Ok(i64::from(h.contains(&n))),
            _ => Ok(0_i64),
        }
    })?;
    Ok(())
}

/// For new Libraries.
const PAGE_BYTES: i64 = 16_384;
/// SQLite's default for 4 KB pages. It would keep as many larger ones, in four times the memory.
const CACHE_KIB: i64 = 2_000;
/// When a commit copies the log back into the database: SQLite's default for 4 KB pages.
const SMALL_LOG: i64 = 4_096_000;
/// The same for connections that import or index.
#[cfg(feature = "desktop")]
const LARGE_LOG: i64 = 64 << 20;

/// SQLite counts the log in pages.
fn checkpoint_every(conn: &Connection, bytes: i64) -> rusqlite::Result<()> {
    let page: i64 = conn.pragma_query_value(None, "page_size", |r| r.get(0))?;
    conn.pragma_update(None, "wal_autocheckpoint", bytes / page)
}

fn configure_connection(conn: &mut Connection) -> rusqlite::Result<Claim> {
    // Switching to WAL rewrites the header of a rollback-journal backup.
    // Direct migration callers also need the guard in migrate_shared_up_to.
    let claim = Claim::preflight(conn)?;
    if conn.pragma_query_value(None, "page_count", |r| r.get::<_, i64>(0))? == 0 {
        // Only an empty file takes this. Most Episodes leave a fifth of a 4 KB page unused, and
        // writing four pages at a time costs SQLite and the system about a third as much.
        conn.pragma_update(None, "page_size", PAGE_BYTES)?;
    }
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA foreign_keys = ON;
         PRAGMA busy_timeout = 5000;",
    )?;
    conn.pragma_update(None, "cache_size", -CACHE_KIB)?;
    checkpoint_every(conn, SMALL_LOG)?;
    if claim.profile()?.is_some() {
        conn.execute_batch("PRAGMA synchronous = FULL;")?;
    }
    conn.busy_handler(Some(turns::wait))?;
    register_podlist_functions(conn)?;
    Ok(claim)
}

pub(super) fn to_rusqlite_params(params: &[SqlParam]) -> Vec<SqlValue> {
    params
        .iter()
        .map(|p| match p {
            SqlParam::Text(s) => SqlValue::Text(s.clone()),
            SqlParam::Int(i) => SqlValue::Integer(*i),
            SqlParam::Float(f) => SqlValue::Real(*f),
        })
        .collect()
}
