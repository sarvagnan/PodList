//! UniFFI Swift & Kotlin bindings over `podlist-core` (`storage` + `sync` + `domain`).
//!
//! Apple (`apps/apple`) and Android (`apps/android`) keep their native audio
//! engines (`AVFoundation` / `Media3`) and OS secure storage (`Keychain` /
//! `Keystore` via [`CoreSecretsStore`]) while sharing one Rust core and one
//! bundled SQLite engine ([`CoreSqliteDb`] / [`CoreLibrary`]).

use podlist_core::domain::artwork;
use podlist_core::domain::downloads::{EpisodeFacts, RuleFacts, StoredFacts, plan_downloads};
use podlist_core::domain::edit_history::inverse_changes;
use podlist_core::domain::episode_identity::{
    EpisodeCandidateIndex, EpisodeIdentity, match_episode,
};
use podlist_core::domain::feeds::{feed_poll_decision, parse_duration, parse_feed};
use podlist_core::domain::id3_chapters::{
    MAX_TAG_BYTES, id3_tag_byte_length, lookup_counts, lookup_time, parse_json_chapters,
    picture_in_audio, read_tag,
};
use podlist_core::domain::links::PodListLink;
use podlist_core::domain::listening;
use podlist_core::domain::mentions;
use podlist_core::domain::opml::{self, OpmlPodcast};
use podlist_core::domain::play_choices::{PlayChoices, settle};
use podlist_core::domain::playback_session::{
    at_audio_end, hold_loaded, should_report, source_candidates,
};
use podlist_core::domain::playlist::is_finished;
use podlist_core::domain::protocol::{
    PROTOCOL_VERSION, minimum_version, required_version, unknown_operations,
};
use podlist_core::domain::reducer::{apply, apply_operations, resolve_audio_settings};
use podlist_core::domain::show_notes::plain_show_notes;
use podlist_core::domain::types::{
    Artwork, AudioSettings, Change, Chapter, DeviceKind, ListeningLog, Operation, Played, State,
    ViewFilter, ViewSort,
};
use podlist_core::domain::view_query::{self, CompileOptions, SqlParam, ViewQueryInput};
use podlist_core::platform::{SecretError, SecretsStore};
use podlist_core::storage::{
    DownloadRecord, LocalDatabase, SqlBridgeValue, SqliteBridge, StorageError,
};
use podlist_core::sync::{
    FeedRefresh, HttpTransport, PairingLink, ServerAccess, ServerAddress, StandaloneError,
    SyncClient, SyncError, SyncTransport, bring_episode_with_db_mutex, export_opml,
    refresh_due_feeds_with_db_mutex, refresh_feed_with_db_mutex, search_directory,
    subscribe_feed_with_db_mutex, unsubscribe_feed,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};

mod browse;
mod cancel;
mod edit;
mod index;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod library_tests;
mod playback;
mod playing;
mod readers;
mod server_reads;
mod sync;

pub use browse::*;
pub use cancel::CoreCancelToken;
pub use edit::CoreEdit;
pub use index::{CoreSearchIndexListener, CoreSearchIndexProgress};
pub use playback::*;
pub use playing::*;
pub use sync::{CoreSyncEnd, CoreSyncListener, CoreSyncProgress, CoreSyncStep};

uniffi::setup_scaffolding!();

/// Error bridged across UniFFI to Swift `Error` / Kotlin `Exception`.
#[derive(Debug, Clone, uniffi::Error)]
pub enum CoreFfiError {
    Message {
        detail: String,
    },
    /// This app is older than the server or its Library allows.
    UpdateRequired {
        minimum_version: Option<i64>,
        detail: String,
    },
    /// The server is older than an edit made here needs. An edit refused with this wasn't
    /// recorded. The version is the one the server gave when it was last asked.
    ServerTooOld {
        /// Missing only if the server refused the edit itself and didn't say.
        minimum_version: Option<i64>,
        server_version: Option<i64>,
        detail: String,
    },
}

impl fmt::Display for CoreFfiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Message { detail }
            | Self::UpdateRequired { detail, .. }
            | Self::ServerTooOld { detail, .. } => f.write_str(detail),
        }
    }
}

impl std::error::Error for CoreFfiError {}

impl From<SyncError> for CoreFfiError {
    fn from(error: SyncError) -> Self {
        let detail = error.to_string();
        match error {
            SyncError::Compatibility(c) if c.server_too_old() => Self::ServerTooOld {
                minimum_version: c.minimum_protocol_version,
                server_version: c.server_protocol_version,
                detail,
            },
            SyncError::Compatibility(c) => Self::UpdateRequired {
                minimum_version: c.minimum_protocol_version,
                detail,
            },
            _ => Self::Message { detail },
        }
    }
}

fn err_msg(e: impl fmt::Display) -> CoreFfiError {
    CoreFfiError::Message {
        detail: e.to_string(),
    }
}

/// Host-supplied OS credential storage callback (Apple Keychain / Android Keystore).
#[uniffi::export(callback_interface)]
pub trait CoreSecretsStore: Send + Sync {
    fn read(&self, account: String) -> Result<Option<String>, CoreFfiError>;
    fn write(&self, account: String, secret: String) -> Result<(), CoreFfiError>;
    fn delete(&self, account: String) -> Result<(), CoreFfiError>;
}

struct SecretsBridge {
    inner: Box<dyn CoreSecretsStore>,
}

impl SecretsStore for SecretsBridge {
    fn read(&self, account: &str) -> Result<Option<String>, SecretError> {
        self.inner
            .read(account.to_owned())
            .map_err(|e| SecretError(e.to_string()))
    }

    fn write(&self, account: &str, secret: &str) -> Result<(), SecretError> {
        self.inner
            .write(account.to_owned(), secret.to_owned())
            .map_err(|e| SecretError(e.to_string()))
    }

    fn delete(&self, account: &str) -> Result<(), SecretError> {
        self.inner
            .delete(account.to_owned())
            .map_err(|e| SecretError(e.to_string()))
    }
}

// ============================================================================
// Pure Domain Functions
// ============================================================================

#[uniffi::export]
pub fn core_protocol_version() -> i64 {
    PROTOCOL_VERSION
}

#[uniffi::export]
pub fn core_minimum_protocol_version(tag: String) -> Option<i64> {
    minimum_version(&tag)
}

#[uniffi::export]
pub fn core_fold_mentions(text: String) -> String {
    mentions::fold(&text)
}

#[derive(uniffi::Record)]
pub struct CoreNoteTime {
    pub start: i32,
    pub end: i32,
    pub seconds: i32,
    pub title: Option<String>,
}

#[uniffi::export]
pub fn core_note_times(text: String, duration: Option<f64>) -> Vec<CoreNoteTime> {
    podlist_core::domain::show_notes::timestamps(&text, duration)
        .into_iter()
        .map(|m| CoreNoteTime {
            start: m.start as i32,
            end: m.end as i32,
            seconds: m.seconds as i32,
            title: m.title,
        })
        .collect()
}

#[uniffi::export]
pub fn core_matching_podcasts(query: String, titles: Vec<String>) -> Vec<i32> {
    mentions::matching_podcasts(&query, &titles)
        .into_iter()
        .map(|n| n as i32)
        .collect()
}

#[uniffi::export]
pub fn core_plain_show_notes(html: String) -> String {
    plain_show_notes(&html)
}

#[uniffi::export]
pub fn core_required_protocol_version(tags: Vec<String>) -> i64 {
    let refs: Vec<&str> = tags.iter().map(String::as_str).collect();
    required_version(&refs)
}

#[uniffi::export]
pub fn core_unknown_operations_json(operations_json: String) -> Result<Vec<String>, CoreFfiError> {
    let ops: Vec<Value> = serde_json::from_str(&operations_json).map_err(err_msg)?;
    Ok(unknown_operations(&ops))
}

#[uniffi::export]
pub fn core_is_finished(position: f64, duration: Option<f64>, threshold: Option<f64>) -> bool {
    is_finished(position, duration, threshold)
}

#[uniffi::export]
pub fn core_parse_duration(raw: String) -> Option<f64> {
    parse_duration(Some(&raw))
}

/// How long the tag is that audio starting with `bytes` has, if it has one. Fails for one that is
/// too long to read.
#[uniffi::export]
pub fn core_id3_tag_size(bytes: Vec<u8>) -> Result<Option<u64>, CoreFfiError> {
    match id3_tag_byte_length(&bytes) {
        Some(n) if n > MAX_TAG_BYTES => Err(err_msg("The tag is too long")),
        size => Ok(size.map(|n| n as u64)),
    }
}

#[uniffi::export]
pub fn core_parse_json_chapters_json(raw: String) -> Result<String, CoreFfiError> {
    let chapters = parse_json_chapters(&raw);
    serde_json::to_string(&chapters).map_err(err_msg)
}

#[uniffi::export]
pub fn core_playback_should_report(
    position: f64,
    last: f64,
    finished: bool,
    pending: bool,
) -> bool {
    should_report(position, last, finished, pending)
}

#[uniffi::export]
pub fn core_playback_hold_loaded(playing: bool, finished: bool, ended: bool) -> bool {
    hold_loaded(playing, finished, ended)
}

#[uniffi::export]
pub fn core_playback_at_audio_end(sleep_at_end: bool, has_next: bool) -> String {
    match at_audio_end(sleep_at_end, has_next) {
        podlist_core::domain::playback_session::AudioEndAction::Sleep => "sleep".into(),
        podlist_core::domain::playback_session::AudioEndAction::Advance => "advance".into(),
        podlist_core::domain::playback_session::AudioEndAction::Stop => "stop".into(),
    }
}

#[uniffi::export]
pub fn core_playback_source_candidates_json(
    url: String,
    proxy: Option<String>,
    boost: bool,
) -> Result<String, CoreFfiError> {
    let list = source_candidates(&url, proxy.as_deref(), boost);
    serde_json::to_string(&list).map_err(err_msg)
}

#[uniffi::export]
pub fn core_feed_poll_decision_json(
    checked_at: Option<i64>,
    failures: i64,
    now: i64,
    interval_millis: i64,
) -> Result<String, CoreFfiError> {
    let d = feed_poll_decision(checked_at, failures, now, interval_millis);
    serde_json::to_string(&d).map_err(err_msg)
}

#[uniffi::export]
pub fn core_match_episodes_json(
    incoming_json: String,
    stored_json: String,
    complete_feed: bool,
) -> Result<String, CoreFfiError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct StoredItem {
        id: String,
        #[serde(flatten)]
        identity: EpisodeIdentity,
    }
    impl podlist_core::domain::episode_identity::HasEpisodeIdentity for StoredItem {
        fn guid(&self) -> &str {
            &self.identity.guid
        }
        fn audio_url(&self) -> &str {
            &self.identity.audio_url
        }
        fn title(&self) -> &str {
            &self.identity.title
        }
        fn published(&self) -> i64 {
            self.identity.published
        }
    }
    let incoming: Vec<EpisodeIdentity> = serde_json::from_str(&incoming_json).map_err(err_msg)?;
    let stored: Vec<StoredItem> = serde_json::from_str(&stored_json).map_err(err_msg)?;
    let guids: Option<HashSet<String>> =
        complete_feed.then(|| incoming.iter().map(|e| e.guid.clone()).collect());
    let index = EpisodeCandidateIndex::new(&stored);
    let matched: Vec<Option<String>> = incoming
        .iter()
        .map(|ep| {
            let cands = index.candidates(ep);
            match_episode(ep, cands, guids.as_ref()).map(|m| m.id.clone())
        })
        .collect();
    serde_json::to_string(&matched).map_err(err_msg)
}

#[uniffi::export]
pub fn core_listening_sample_json(
    before_json: Option<String>,
    after_json: String,
    speed: f64,
    offset_minutes: i64,
) -> Result<String, CoreFfiError> {
    let before: Option<listening::Sample> = match before_json {
        Some(ref s) if !s.is_empty() => Some(serde_json::from_str(s).map_err(err_msg)?),
        _ => None,
    };
    let after: listening::Sample = serde_json::from_str(&after_json).map_err(err_msg)?;
    let out = listening::sample(before, after, speed, offset_minutes);
    serde_json::to_string(&out).map_err(err_msg)
}

#[uniffi::export]
pub fn core_chapter_at_position_json(
    chapters_json: String,
    position: Option<f64>,
) -> Result<Option<String>, CoreFfiError> {
    let chapters: Vec<Chapter> = serde_json::from_str(&chapters_json).map_err(err_msg)?;
    let found = artwork::chapter_at_position(&chapters, position);
    match found {
        Some(ch) => Ok(Some(serde_json::to_string(ch).map_err(err_msg)?)),
        None => Ok(None),
    }
}

#[uniffi::export]
pub fn core_parse_server_address(
    input: String,
    allow_insecure_localhost: bool,
) -> Result<String, CoreFfiError> {
    let addr = ServerAddress::parse(&input, allow_insecure_localhost).map_err(err_msg)?;
    Ok(addr.origin().to_string())
}

#[uniffi::export]
pub fn core_parse_pairing_link_json(input: String) -> Option<String> {
    PairingLink::parse(&input).map(|l| {
        json!({
            "origin": l.origin,
            "code": l.code,
            "serverId": l.server_id,
        })
        .to_string()
    })
}

#[uniffi::export]
pub fn core_apply_change_json(
    state_json: String,
    change_json: String,
    at: i64,
) -> Result<String, CoreFfiError> {
    let state: State = serde_json::from_str(&state_json).map_err(err_msg)?;
    let change: Change = serde_json::from_str(&change_json).map_err(err_msg)?;
    let next = apply(&state, &change, at);
    serde_json::to_string(&next).map_err(err_msg)
}

#[uniffi::export]
pub fn core_apply_operations_json(
    state_json: String,
    operations_json: String,
) -> Result<String, CoreFfiError> {
    let state: State = serde_json::from_str(&state_json).map_err(err_msg)?;
    let ops: Vec<Operation> = serde_json::from_str(&operations_json).map_err(err_msg)?;
    let replayed = apply_operations(&state, &ops, None);
    serde_json::to_string(&replayed.state).map_err(err_msg)
}

#[uniffi::export]
pub fn core_inverse_changes_json(
    before_json: String,
    change_json: String,
    at: i64,
) -> Result<String, CoreFfiError> {
    let before: State = serde_json::from_str(&before_json).map_err(err_msg)?;
    let change: Change = serde_json::from_str(&change_json).map_err(err_msg)?;
    let inv = inverse_changes(&before, &change, at);
    serde_json::to_string(&inv).map_err(err_msg)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ViewInputWire {
    filter: ViewFilter,
    sort: ViewSort,
    limit: Option<i64>,
}

fn compile_view_inner(
    input_json: &str,
    now: i64,
    use_fts5: bool,
    all_subscribed: bool,
    count: bool,
) -> Result<String, CoreFfiError> {
    let wire: ViewInputWire = serde_json::from_str(input_json).map_err(err_msg)?;
    let input = ViewQueryInput {
        filter: wire.filter,
        sort: wire.sort,
        limit: wire.limit,
    };
    let opts = CompileOptions {
        use_fts5,
        all_subscribed,
    };
    let compiled = if count {
        view_query::compile_count(&input, now, &opts)
    } else {
        view_query::compile(&input, now, &opts)
    };
    let params: Vec<Value> = compiled
        .params
        .into_iter()
        .map(|p| match p {
            SqlParam::Text(s) => Value::String(s),
            SqlParam::Int(i) => json!(i),
            SqlParam::Float(f) => json!(f),
        })
        .collect();
    Ok(json!({ "sql": compiled.sql, "params": params }).to_string())
}

#[uniffi::export]
pub fn core_compile_view_json(
    input_json: String,
    now: i64,
    use_fts5: bool,
    all_subscribed: bool,
) -> Result<String, CoreFfiError> {
    compile_view_inner(&input_json, now, use_fts5, all_subscribed, false)
}

#[uniffi::export]
pub fn core_compile_view_count_json(
    input_json: String,
    now: i64,
    use_fts5: bool,
    all_subscribed: bool,
) -> Result<String, CoreFfiError> {
    compile_view_inner(&input_json, now, use_fts5, all_subscribed, true)
}

#[uniffi::export]
pub fn core_parse_feed_json(xml: String) -> Result<String, CoreFfiError> {
    let parsed = parse_feed(&xml).map_err(err_msg)?;
    serde_json::to_string(&parsed).map_err(err_msg)
}

#[uniffi::export]
pub fn core_parse_opml_bytes_json(bytes: Vec<u8>) -> Result<String, CoreFfiError> {
    let xml = opml::decode(&bytes).map_err(err_msg)?;
    let podcasts = opml::read(&xml).map_err(err_msg)?;
    serde_json::to_string(&podcasts).map_err(err_msg)
}

#[uniffi::export]
pub fn core_write_opml_xml(podcasts_json: String) -> Result<String, CoreFfiError> {
    let podcasts: Vec<OpmlPodcast> = serde_json::from_str(&podcasts_json).map_err(err_msg)?;
    Ok(opml::write(&podcasts))
}

/// What the tag at the start of the audio at `audio_url` says, as `{"chapters", "artwork"}`. Their
/// pictures are addresses for [`core_picture_in_audio`]. Fails if `bytes` ends before the tag does:
/// its chapters wouldn't be all of them. Audio without a tag has no chapters.
#[uniffi::export]
pub fn core_read_id3_tag_json(bytes: Vec<u8>, audio_url: String) -> Result<String, CoreFfiError> {
    let tag = read_tag(&bytes, &audio_url).ok_or_else(|| err_msg("The tag is cut off"))?;
    serde_json::to_string(&tag).map_err(err_msg)
}

/// Bytes of an audio file.
#[derive(uniffi::Record)]
pub struct PictureInAudio {
    pub audio_url: String,
    pub offset: u64,
    pub length: u64,
}

/// Where the picture at this artwork address is, if it is one inside an audio file.
#[uniffi::export]
pub fn core_picture_in_audio(url: String) -> Option<PictureInAudio> {
    picture_in_audio(&url).map(|(audio, range)| PictureInAudio {
        audio_url: audio.into(),
        offset: range.start as u64,
        length: range.len() as u64,
    })
}

/// Whether a chapter lookup saved at this time still answers. If not, it is made again at the next
/// play.
#[uniffi::export]
pub fn core_chapter_lookup_counts(fetched_at: Option<i64>) -> bool {
    lookup_counts(fetched_at)
}

/// What to save as the time of a chapter lookup made now, so that it counts.
#[uniffi::export]
pub fn core_chapter_lookup_time(now: i64) -> i64 {
    lookup_time(now)
}

fn serialize_stats(stats: listening::ListeningStats) -> Result<String, CoreFfiError> {
    #[derive(Serialize)]
    struct StatsOut {
        totals: Vec<Value>,
        days: Vec<Value>,
        streak: usize,
        podcasts: Vec<(String, f64)>,
    }
    let out = StatsOut {
        totals: stats
            .totals
            .into_iter()
            .map(|t| json!({ "seconds": t.seconds, "finished": t.finished }))
            .collect(),
        days: stats
            .days
            .into_iter()
            .map(|d| json!({ "day": d.day, "seconds": d.seconds }))
            .collect(),
        streak: stats.streak,
        podcasts: stats.podcasts,
    };
    serde_json::to_string(&out).map_err(err_msg)
}

#[uniffi::export]
pub fn core_listening_stats_json(
    log_json: String,
    played_json: String,
    local_now: String,
    offset_minutes: i64,
) -> Result<String, CoreFfiError> {
    let log: ListeningLog = serde_json::from_str(&log_json).map_err(err_msg)?;
    let played: Vec<Played> = serde_json::from_str(&played_json).map_err(err_msg)?;
    let dt: jiff::civil::DateTime = local_now.parse().map_err(err_msg)?;
    serialize_stats(listening::stats(&log, &played, dt, offset_minutes))
}

#[uniffi::export]
pub fn core_listening_stats_with_bounds_json(
    log_json: String,
    played_json: String,
    local_now: String,
    now_ms: i64,
    week_start_ms: i64,
    month_start_ms: i64,
) -> Result<String, CoreFfiError> {
    let log: ListeningLog = serde_json::from_str(&log_json).map_err(err_msg)?;
    let played: Vec<Played> = serde_json::from_str(&played_json).map_err(err_msg)?;
    let dt: jiff::civil::DateTime = local_now.parse().map_err(err_msg)?;
    serialize_stats(listening::stats_with_bounds(
        &log,
        &played,
        dt,
        now_ms,
        week_start_ms,
        month_start_ms,
    ))
}

#[uniffi::export]
pub fn core_resolve_audio_settings_json(
    current_json: Option<String>,
    subscription_id: String,
    legacy_boost: bool,
) -> Result<String, CoreFfiError> {
    let current: Option<AudioSettings> = match current_json {
        Some(ref s) if !s.is_empty() => Some(serde_json::from_str(s).map_err(err_msg)?),
        _ => None,
    };
    let resolved = resolve_audio_settings(current.as_ref(), &subscription_id, legacy_boost);
    serde_json::to_string(&resolved).map_err(err_msg)
}

/// What this Device goes by for the shared Play choices, and what to carry over from before
/// they were shared: `{"carry": PlayChoices | null, "replaced": [{setting, from, to}],
/// "now": PlayChoices}`. `own_json` holds only the choices a person changed on this Device.
#[uniffi::export]
pub fn core_settle_play_choices_json(
    shared_json: Option<String>,
    own_json: String,
) -> Result<String, CoreFfiError> {
    let shared: Option<PlayChoices> = shared_json
        .map(|s| serde_json::from_str(&s))
        .transpose()
        .map_err(err_msg)?;
    let own = serde_json::from_str(&own_json).map_err(err_msg)?;
    serde_json::to_string(&settle(shared.as_ref(), &own)).map_err(err_msg)
}

#[uniffi::export]
pub fn core_parse_podlist_link_json(raw: String) -> Option<String> {
    PodListLink::parse(&raw).map(|link| {
        match link {
            PodListLink::Episode(id) => json!({ "kind": "episode", "id": id }),
            PodListLink::View(id) => json!({ "kind": "view", "id": id }),
            PodListLink::Playlist(id) => json!({ "kind": "playlist", "id": id }),
            PodListLink::Podcast(feed) => json!({ "kind": "podcast", "feedUrl": feed }),
        }
        .to_string()
    })
}

#[uniffi::export]
pub fn core_plan_downloads_json(
    rules_json: String,
    episodes_json: String,
    stored_json: String,
) -> Result<String, CoreFfiError> {
    let rules: Vec<RuleFacts> = serde_json::from_str(&rules_json).map_err(err_msg)?;
    let episodes: Vec<EpisodeFacts> = serde_json::from_str(&episodes_json).map_err(err_msg)?;
    let stored: Vec<StoredFacts> = serde_json::from_str(&stored_json).map_err(err_msg)?;
    let plan = plan_downloads(&rules, &episodes, &stored);
    serde_json::to_string(&plan).map_err(err_msg)
}

// ============================================================================
// Bundled Rust SQLite Engine Bridge (`CoreSqliteDb`)
// Replaces duplicate native SQLite drivers (androidx.sqlite / -lsqlite3) on
// Android and Apple while preserving statement caching, `podlist_fold`,
// `sqlite3_interrupt` cancellation, and `update_hook` change tracking.
// ============================================================================

#[derive(Debug, Clone, uniffi::Enum)]
pub enum CoreSqlValue {
    Null,
    Integer { value: i64 },
    Real { value: f64 },
    Text { value: String },
    Blob { value: Vec<u8> },
}

impl From<CoreSqlValue> for SqlBridgeValue {
    fn from(v: CoreSqlValue) -> Self {
        match v {
            CoreSqlValue::Null => Self::Null,
            CoreSqlValue::Integer { value } => Self::Integer(value),
            CoreSqlValue::Real { value } => Self::Real(value),
            CoreSqlValue::Text { value } => Self::Text(value),
            CoreSqlValue::Blob { value } => Self::Blob(value),
        }
    }
}

impl From<SqlBridgeValue> for CoreSqlValue {
    fn from(v: SqlBridgeValue) -> Self {
        match v {
            SqlBridgeValue::Null => Self::Null,
            SqlBridgeValue::Integer(value) => Self::Integer { value },
            SqlBridgeValue::Real(value) => Self::Real { value },
            SqlBridgeValue::Text(value) => Self::Text { value },
            SqlBridgeValue::Blob(value) => Self::Blob { value },
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct CoreSqlResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<CoreSqlValue>>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct CoreTableChange {
    pub action: String,
    pub table: String,
    pub rowid: i64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct CoreWalCheckpoint {
    pub busy: i32,
    pub log_frames: i32,
    pub checkpointed_frames: i32,
}

/// For the app's own SQLite connections: call this each time one of them finds the Library locked.
/// Rust's background work then lets it write. True while an index is being built, which may keep the
/// lock for longer than anything else: go on waiting then, whatever the usual limit is.
#[uniffi::export]
pub fn waiting_for_library_lock() -> bool {
    podlist_core::storage::waiting_for_lock()
}

#[derive(uniffi::Object)]
pub struct CoreCancelHandle {
    handle: Arc<podlist_core::storage::sqlite_bridge::InterruptHandleReexport>,
}

#[uniffi::export]
impl CoreCancelHandle {
    pub fn cancel(&self) {
        self.handle.interrupt();
    }
}

#[derive(uniffi::Object)]
pub struct CoreSqliteDb {
    inner: Mutex<SqliteBridge>,
    interrupt: Arc<podlist_core::storage::sqlite_bridge::InterruptHandleReexport>,
}

#[uniffi::export]
impl CoreSqliteDb {
    #[uniffi::constructor]
    pub fn open(path: String, read_only: bool) -> Result<Arc<Self>, CoreFfiError> {
        let bridge = SqliteBridge::open(&path, read_only).map_err(err_msg)?;
        let interrupt = Arc::new(bridge.interrupt_handle());
        Ok(Arc::new(Self {
            inner: Mutex::new(bridge),
            interrupt,
        }))
    }

    #[uniffi::constructor]
    pub fn open_in_memory() -> Result<Arc<Self>, CoreFfiError> {
        let bridge = SqliteBridge::open_in_memory().map_err(err_msg)?;
        let interrupt = Arc::new(bridge.interrupt_handle());
        Ok(Arc::new(Self {
            inner: Mutex::new(bridge),
            interrupt,
        }))
    }

    pub fn cancel_handle(&self) -> Arc<CoreCancelHandle> {
        Arc::new(CoreCancelHandle {
            handle: Arc::clone(&self.interrupt),
        })
    }

    pub fn execute(&self, sql: String, params: Vec<CoreSqlValue>) -> Result<u64, CoreFfiError> {
        let guard = self.inner.lock().map_err(err_msg)?;
        let converted: Vec<SqlBridgeValue> = params.into_iter().map(SqlBridgeValue::from).collect();
        let changed = guard.execute(&sql, &converted).map_err(err_msg)?;
        Ok(changed as u64)
    }

    pub fn execute_batch(&self, sql: String) -> Result<(), CoreFfiError> {
        let guard = self.inner.lock().map_err(err_msg)?;
        guard.execute_batch(&sql).map_err(err_msg)
    }

    pub fn query(
        &self,
        sql: String,
        params: Vec<CoreSqlValue>,
    ) -> Result<CoreSqlResult, CoreFfiError> {
        let guard = self.inner.lock().map_err(err_msg)?;
        let converted: Vec<SqlBridgeValue> = params.into_iter().map(SqlBridgeValue::from).collect();
        let res = guard.query(&sql, &converted).map_err(err_msg)?;
        Ok(CoreSqlResult {
            columns: res.columns,
            rows: res
                .rows
                .into_iter()
                .map(|r| r.into_iter().map(CoreSqlValue::from).collect())
                .collect(),
        })
    }

    pub fn last_insert_rowid(&self) -> Result<i64, CoreFfiError> {
        let guard = self.inner.lock().map_err(err_msg)?;
        Ok(guard.last_insert_rowid())
    }

    pub fn enable_update_log(&self, enabled: bool) -> Result<(), CoreFfiError> {
        let mut guard = self.inner.lock().map_err(err_msg)?;
        guard.enable_update_log(enabled).map_err(err_msg)
    }

    pub fn drain_update_log(&self) -> Result<Vec<CoreTableChange>, CoreFfiError> {
        let guard = self.inner.lock().map_err(err_msg)?;
        Ok(guard
            .drain_update_log()
            .into_iter()
            .map(|c| CoreTableChange {
                action: c.action,
                table: c.table,
                rowid: c.rowid,
            })
            .collect())
    }

    pub fn wal_checkpoint_passive(&self) -> Result<CoreWalCheckpoint, CoreFfiError> {
        let guard = self.inner.lock().map_err(err_msg)?;
        let cp = guard.wal_checkpoint_passive().map_err(err_msg)?;
        Ok(CoreWalCheckpoint {
            busy: cp.busy,
            log_frames: cp.log_frames,
            checkpointed_frames: cp.checkpointed_frames,
        })
    }
}

// ============================================================================
// Stateful Shared-Schema SQLite & Sync Core Object
// ============================================================================

/// What came of [`CoreLibrary::refresh_standalone_feed`].
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum CoreFeedRefresh {
    /// The publisher sent the feed, with `added` Episodes that are new here.
    Updated { added: u64 },
    /// The publisher says nothing changed.
    NotModified,
    /// It isn't due, or another job read it meanwhile.
    NotDue { checked_at: i64 },
    /// Not subscribed, perhaps only since the publisher was asked. Nothing was saved.
    NotSubscribed,
    /// The publisher gave no usable feed. The failure is saved, and delays the next check.
    Failed { message: String },
}

#[derive(uniffi::Object)]
pub struct CoreLibrary {
    db: Mutex<LocalDatabase>,
    sync_lock: Mutex<()>,
    /// One pass over the due feeds at a time. A second would ask every publisher again.
    feeds_lock: Mutex<()>,
    /// One index build at a time. A second would take over from the first.
    index_lock: Mutex<()>,
    access: ServerAccess,
    /// `None` in memory, where no other connection can read.
    path: Option<PathBuf>,
    /// A read-only connection for browsing, opened when first needed.
    view: Mutex<Option<LocalDatabase>>,
    /// The connections for long reads, which don't wait for each other.
    readers: readers::Readers,
    /// Counts what may have changed a list, after it is saved.
    changes: AtomicU64,
    browser: Mutex<Weak<CoreLibraryBrowser>>,
}

impl CoreLibrary {
    fn with(db: LocalDatabase, secrets: Box<dyn CoreSecretsStore>) -> Arc<Self> {
        let path = db
            .connection()
            .path()
            .filter(|path| !path.is_empty())
            .map(PathBuf::from);
        Arc::new(Self {
            db: Mutex::new(db),
            sync_lock: Mutex::default(),
            feeds_lock: Mutex::default(),
            index_lock: Mutex::default(),
            access: ServerAccess::new(Arc::new(SecretsBridge { inner: secrets })),
            path,
            view: Mutex::default(),
            readers: readers::Readers::default(),
            changes: AtomicU64::new(0),
            browser: Mutex::default(),
        })
    }

    pub(crate) fn changes(&self) -> u64 {
        self.changes.load(Ordering::Acquire)
    }

    /// Call after the change is saved, also if only part of it was.
    fn changed(&self) {
        self.changes.fetch_add(1, Ordering::AcqRel);
    }

    /// A short read of one snapshot. Never waits for a writer.
    pub(crate) fn view<T>(
        &self,
        read: impl FnOnce(&LocalDatabase) -> Result<T, StorageError>,
    ) -> Result<T, CoreFfiError> {
        let snapshot = |db: &LocalDatabase| {
            let _snapshot = db.connection().unchecked_transaction()?;
            read(db)
        };
        let Some(path) = &self.path else {
            return snapshot(&*self.db.lock().map_err(err_msg)?).map_err(err_msg);
        };
        let mut view = self.view.lock().map_err(err_msg)?;
        let db = match view.take() {
            Some(db) => db,
            None => LocalDatabase::open_read_only(path).map_err(err_msg)?,
        };
        snapshot(view.insert(db)).map_err(err_msg)
    }
}

fn parse_device_kind(kind: &str) -> DeviceKind {
    match kind {
        "android" => DeviceKind::Android,
        "pwa" => DeviceKind::Pwa,
        "web" => DeviceKind::Web,
        _ => DeviceKind::Desktop,
    }
}

#[uniffi::export]
impl CoreLibrary {
    #[uniffi::constructor]
    pub fn open(
        db_path: String,
        secrets: Box<dyn CoreSecretsStore>,
    ) -> Result<Arc<Self>, CoreFfiError> {
        let db = LocalDatabase::open(&db_path).map_err(err_msg)?;
        Ok(Self::with(db, secrets))
    }

    #[uniffi::constructor]
    pub fn open_in_memory(secrets: Box<dyn CoreSecretsStore>) -> Result<Arc<Self>, CoreFfiError> {
        let db = LocalDatabase::open_in_memory().map_err(err_msg)?;
        Ok(Self::with(db, secrets))
    }

    pub fn get_meta(&self, key: String) -> Result<Option<String>, CoreFfiError> {
        let db = self.db.lock().map_err(err_msg)?;
        db.get_meta(&key).map_err(err_msg)
    }

    pub fn set_meta(&self, key: String, value: String) -> Result<(), CoreFfiError> {
        let db = self.db.lock().map_err(err_msg)?;
        db.set_meta(&key, &value).map_err(err_msg)
    }

    pub fn delete_meta(&self, key: String) -> Result<(), CoreFfiError> {
        let db = self.db.lock().map_err(err_msg)?;
        db.delete_meta(&key).map_err(err_msg)
    }

    pub fn list_meta_by_prefix_json(&self, prefix: String) -> Result<String, CoreFfiError> {
        let db = self.db.lock().map_err(err_msg)?;
        let entries = db.list_meta_by_prefix(&prefix).map_err(err_msg)?;
        serde_json::to_string(&entries).map_err(err_msg)
    }

    pub fn load_state_json(&self) -> Result<String, CoreFfiError> {
        let db = self.db.lock().map_err(err_msg)?;
        let state = db.load_state().map_err(err_msg)?;
        serde_json::to_string(&state).map_err(err_msg)
    }

    pub fn save_state_json(&self, state_json: String) -> Result<(), CoreFfiError> {
        let state: State = serde_json::from_str(&state_json).map_err(err_msg)?;
        let mut db = self.db.lock().map_err(err_msg)?;
        let saved = db.save_state(&state).map_err(err_msg);
        self.changed();
        saved
    }

    pub fn record_edit_json(
        &self,
        device_id: String,
        change_json: String,
        at: i64,
        standalone: bool,
    ) -> Result<String, CoreFfiError> {
        let change: Change = serde_json::from_str(&change_json).map_err(err_msg)?;
        let mut db = self.db.lock().map_err(err_msg)?;
        let _ =
            SyncClient::<HttpTransport>::record_edit(&mut db, &device_id, change, at, standalone)?;
        self.changed();
        let state = db.load_state().map_err(err_msg)?;
        serde_json::to_string(&state).map_err(err_msg)
    }

    pub fn list_subscriptions_json(
        &self,
        include_unsubscribed: bool,
    ) -> Result<String, CoreFfiError> {
        let db = self.db.lock().map_err(err_msg)?;
        let subs = db
            .list_subscriptions(include_unsubscribed)
            .map_err(err_msg)?;
        serde_json::to_string(&subs).map_err(err_msg)
    }

    pub fn episode_detail_json(&self, episode_id: String) -> Result<Option<String>, CoreFfiError> {
        let db = self.db.lock().map_err(err_msg)?;
        let Some(detail) = db.episode_detail(&episode_id).map_err(err_msg)? else {
            return Ok(None);
        };
        let out = json!({
            "episode": detail.episode,
            "podcastTitle": detail.podcast_title,
            "podcastArtwork": detail.podcast_artwork,
            "playedThreshold": detail.played_threshold,
            "playbackSettings": detail.playback_settings,
        });
        Ok(Some(out.to_string()))
    }

    /// Save chapters that the host looked up for an Episode, as `core_parse_json_chapters_json`
    /// writes them, unless the Episode has changed since. `if_chapters_url` and `if_audio_url`
    /// are what it had when the lookup began. False, and nothing changed, if either is another
    /// one by now or the Episode is gone.
    ///
    /// Without `fetched_at` the chapters are saved, and the next lookup still asks again.
    /// `artwork_url` is the cover from inside the audio. It never replaces the feed's.
    pub fn save_chapters(
        &self,
        episode_id: String,
        chapters_json: String,
        artwork_url: Option<String>,
        fetched_at: Option<i64>,
        if_chapters_url: Option<String>,
        if_audio_url: String,
    ) -> Result<bool, CoreFfiError> {
        let chapters: Vec<Chapter> = serde_json::from_str(&chapters_json).map_err(err_msg)?;
        let mut db = self.db.lock().map_err(err_msg)?;
        let saved = db
            .save_fetched_chapters(
                &episode_id,
                &chapters,
                artwork_url.map(|url| Artwork { url }).as_ref(),
                fetched_at,
                if_chapters_url.as_deref(),
                &if_audio_url,
            )
            .map_err(err_msg)?;
        if saved {
            self.changed();
        }
        Ok(saved)
    }

    pub fn query_view_ids(
        &self,
        input_json: String,
        now: i64,
        use_fts5: bool,
    ) -> Result<Vec<String>, CoreFfiError> {
        let wire: ViewInputWire = serde_json::from_str(&input_json).map_err(err_msg)?;
        let input = ViewQueryInput {
            filter: wire.filter,
            sort: wire.sort,
            limit: wire.limit,
        };
        let db = self.db.lock().map_err(err_msg)?;
        db.query_view_ids(&input, now, use_fts5).map_err(err_msg)
    }

    pub fn query_view_count(
        &self,
        input_json: String,
        now: i64,
        use_fts5: bool,
    ) -> Result<i64, CoreFfiError> {
        let wire: ViewInputWire = serde_json::from_str(&input_json).map_err(err_msg)?;
        let input = ViewQueryInput {
            filter: wire.filter,
            sort: wire.sort,
            limit: wire.limit,
        };
        let db = self.db.lock().map_err(err_msg)?;
        db.query_view_count(&input, now, use_fts5).map_err(err_msg)
    }

    pub fn summaries_by_ids_json(
        &self,
        ids: Vec<String>,
        playlist_id: Option<String>,
    ) -> Result<String, CoreFfiError> {
        let db = self.db.lock().map_err(err_msg)?;
        let rows = db
            .summaries_by_ids(&ids, playlist_id.as_deref())
            .map_err(err_msg)?;
        let json_rows: Vec<Value> = rows
            .into_iter()
            .map(|r| {
                json!({
                    "id": r.id,
                    "subscriptionId": r.subscription_id,
                    "title": r.title,
                    "podcast": r.podcast,
                    "published": r.published,
                    "duration": r.duration,
                    "entryPosition": r.entry_position,
                    "played": r.played,
                    "starred": r.starred,
                    "isCursor": r.is_cursor,
                    "artworkUrl": r.artwork_url,
                    "websiteUrl": r.website_url,
                    "audioUrl": r.audio_url,
                })
            })
            .collect();
        serde_json::to_string(&json_rows).map_err(err_msg)
    }

    pub fn list_downloads_json(&self) -> Result<String, CoreFfiError> {
        let db = self.db.lock().map_err(err_msg)?;
        let items = db.list_downloads().map_err(err_msg)?;
        let out: Vec<Value> = items
            .into_iter()
            .map(|d| {
                json!({
                    "episodeId": d.episode_id,
                    "manual": d.manual,
                    "bytes": d.bytes,
                    "savedAt": d.saved_at,
                })
            })
            .collect();
        serde_json::to_string(&out).map_err(err_msg)
    }

    pub fn record_download(
        &self,
        episode_id: String,
        manual: bool,
        bytes: i64,
        saved_at: i64,
    ) -> Result<(), CoreFfiError> {
        let db = self.db.lock().map_err(err_msg)?;
        db.record_download(&DownloadRecord {
            episode_id,
            manual,
            bytes,
            saved_at,
        })
        .map_err(err_msg)
    }

    pub fn delete_download(&self, episode_id: String) -> Result<(), CoreFfiError> {
        let db = self.db.lock().map_err(err_msg)?;
        db.delete_download(&episode_id).map_err(err_msg)
    }

    pub fn pair_server(
        &self,
        origin: String,
        pairing_input: String,
        device_name: String,
        allow_insecure_localhost: bool,
    ) -> Result<String, CoreFfiError> {
        let addr = ServerAddress::parse(&origin, allow_insecure_localhost).map_err(err_msg)?;
        let transport = HttpTransport::new(addr.clone(), self.access.clone());
        let session = self
            .access
            .pair_with_transport(&addr, &pairing_input, &device_name, |body| {
                transport
                    .request("POST", "/api/access", Some(body))
                    .map_err(|e| e.to_string())
            })
            .map_err(err_msg)?;
        serde_json::to_string(&session).map_err(err_msg)
    }

    pub fn pairing_panel_url(
        &self,
        origin: String,
        allow_insecure_localhost: bool,
    ) -> Result<String, CoreFfiError> {
        let addr = ServerAddress::parse(&origin, allow_insecure_localhost).map_err(err_msg)?;
        let transport = HttpTransport::new(addr.clone(), self.access.clone());
        self.access
            .panel_url_with_transport(&addr, |body| {
                transport
                    .request("POST", "/api/access", Some(body))
                    .map_err(|e| e.to_string())
            })
            .map_err(err_msg)
    }

    pub fn server_bearer_token(&self, origin: String) -> Option<String> {
        self.access.lookup(&origin).map(|s| s.token)
    }

    /// Non-blocking sync pass: serializes overlapping syncs via `sync_lock` while
    /// acquiring `self.db` only for short SQLite commits (never across HTTP calls).
    pub fn sync_server(
        &self,
        origin: String,
        device_name: String,
        allow_insecure_localhost: bool,
    ) -> Result<String, CoreFfiError> {
        self.sync_server_as(
            origin,
            device_name,
            "desktop".into(),
            "PodList Desktop".into(),
            allow_insecure_localhost,
        )
    }

    pub fn sync_server_as(
        &self,
        origin: String,
        device_name: String,
        device_kind: String,
        user_agent: String,
        allow_insecure_localhost: bool,
    ) -> Result<String, CoreFfiError> {
        let _sync_guard = self
            .sync_lock
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let addr = ServerAddress::parse(&origin, allow_insecure_localhost).map_err(err_msg)?;
        let transport = HttpTransport::new(addr, self.access.clone()).with_user_agent(user_agent);
        let mut client =
            SyncClient::new(transport).with_device_kind(parse_device_kind(&device_kind));
        let synced = client.sync_with_db_mutex(&self.db, &device_name);
        self.changed();
        synced?;
        let db = self.db.lock().map_err(err_msg)?;
        let state = db.load_state().map_err(err_msg)?;
        serde_json::to_string(&state).map_err(err_msg)
    }

    /// Blocks while the publisher answers, and edits go ahead meanwhile. Fails if the Podcast
    /// was unsubscribed in that time: the later decision stands.
    pub fn subscribe_standalone_feed_json(&self, feed_url: String) -> Result<String, CoreFfiError> {
        let subscribed = subscribe_feed_with_db_mutex(&self.db, &feed_url);
        self.changed();
        let sub = subscribed.map_err(err_msg)?;
        serde_json::to_string(&sub).map_err(err_msg)
    }

    /// Store the one Episode of a feed that has this GUID, without subscribing, and return its
    /// id. A Podcast that is here already stays subscribed or not, and its other Episodes stay
    /// as they are. Blocks while the publisher answers, and edits go ahead meanwhile.
    ///
    /// Saves nothing if the feed can't be read or no longer has the Episode.
    ///
    /// For a Library without a server, which would know nothing of this id.
    pub fn bring_standalone_episode(
        &self,
        feed_url: String,
        guid: String,
    ) -> Result<String, CoreFfiError> {
        let brought = bring_episode_with_db_mutex(&self.db, &feed_url, &guid);
        self.changed();
        brought.map_err(err_msg)
    }

    /// Keeps the Podcast's settings, states and Entries, and never waits for a publisher. A feed
    /// being read or added meanwhile doesn't bring the Podcast back. Fails for an unknown id.
    ///
    /// For a Library without a server: nothing is sent to one.
    pub fn unsubscribe_standalone_feed(&self, subscription_id: String) -> Result<(), CoreFfiError> {
        let mut db = self.db.lock().map_err(err_msg)?;
        let unsubscribed = unsubscribe_feed(&mut db, &subscription_id);
        self.changed();
        unsubscribed.map_err(err_msg)
    }

    /// Check one feed, with `force` even if it isn't due. Blocks while the publisher answers,
    /// and edits go ahead meanwhile. Doesn't wait for [`Self::refresh_due_standalone_feeds`].
    ///
    /// Fails only when the Library can't be used. Other failures are in the answer.
    pub fn refresh_standalone_feed(
        &self,
        subscription_id: String,
        force: bool,
    ) -> Result<CoreFeedRefresh, CoreFfiError> {
        let refreshed = refresh_feed_with_db_mutex(&self.db, &subscription_id, force);
        self.changed();
        Ok(match refreshed {
            Ok(FeedRefresh::Updated { added }) => CoreFeedRefresh::Updated {
                added: added as u64,
            },
            Ok(FeedRefresh::NotModified) => CoreFeedRefresh::NotModified,
            Ok(FeedRefresh::NotDue { checked_at }) => CoreFeedRefresh::NotDue { checked_at },
            Ok(FeedRefresh::Gone) => CoreFeedRefresh::NotSubscribed,
            Err(error @ (StandaloneError::Network(_) | StandaloneError::Parse(_))) => {
                CoreFeedRefresh::Failed {
                    message: error.to_string(),
                }
            }
            Err(error) => return Err(err_msg(error)),
        })
    }

    /// Blocks while publishers answer, and edits go ahead meanwhile. A feed's answer is dropped
    /// if the Podcast was unsubscribed in that time.
    pub fn refresh_due_standalone_feeds(&self) -> Result<u64, CoreFfiError> {
        let _pass = self
            .feeds_lock
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let refreshed = refresh_due_feeds_with_db_mutex(&self.db);
        self.changed();
        Ok(refreshed.map_err(err_msg)? as u64)
    }

    pub fn search_directory_json(&self, query: String) -> Result<String, CoreFfiError> {
        let results = search_directory(&query).map_err(err_msg)?;
        serde_json::to_string(&results).map_err(err_msg)
    }

    pub fn export_opml_xml(&self) -> Result<String, CoreFfiError> {
        let db = self.db.lock().map_err(err_msg)?;
        export_opml(&db).map_err(err_msg)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct MemSecrets(Mutex<HashMap<String, String>>);

    impl CoreSecretsStore for MemSecrets {
        fn read(&self, account: String) -> Result<Option<String>, CoreFfiError> {
            Ok(self.0.lock().unwrap().get(&account).cloned())
        }
        fn write(&self, account: String, secret: String) -> Result<(), CoreFfiError> {
            self.0.lock().unwrap().insert(account, secret);
            Ok(())
        }
        fn delete(&self, account: String) -> Result<(), CoreFfiError> {
            self.0.lock().unwrap().remove(&account);
            Ok(())
        }
    }

    #[test]
    fn ffi_domain_sqlite_bridge_and_library_roundtrip() {
        assert_eq!(core_protocol_version(), 13);
        assert_eq!(
            core_minimum_protocol_version("SetAudioSettings".into()),
            Some(12)
        );
        assert_eq!(core_fold_mentions("Café".into()), "cafe");
        assert!(core_is_finished(95.0, Some(100.0), Some(10.0)));
        assert_eq!(core_parse_duration("01:02:03".into()), Some(3723.0));
        assert_eq!(
            core_parse_server_address("http://10.0.2.2:8787".into(), true).unwrap(),
            "http://10.0.2.2:8787"
        );

        // Verify CoreSqliteDb (bundled rusqlite engine bridge)
        let sql_db = CoreSqliteDb::open_in_memory().unwrap();
        sql_db.enable_update_log(true).unwrap();
        sql_db
            .execute_batch("CREATE TABLE items (id INTEGER PRIMARY KEY, name TEXT);".into())
            .unwrap();
        sql_db
            .execute(
                "INSERT INTO items (id, name) VALUES (?, podlist_fold(?))".into(),
                vec![
                    CoreSqlValue::Integer { value: 1 },
                    CoreSqlValue::Text {
                        value: "Café".into(),
                    },
                ],
            )
            .unwrap();
        let res = sql_db
            .query("SELECT id, name FROM items".into(), vec![])
            .unwrap();
        assert_eq!(res.columns, vec!["id", "name"]);
        assert_eq!(res.rows.len(), 1);
        assert!(matches!(res.rows[0][1], CoreSqlValue::Text { ref value } if value == "cafe"));
        let changes = sql_db.drain_update_log().unwrap();
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].table, "items");

        let lib =
            CoreLibrary::open_in_memory(Box::new(MemSecrets(Mutex::new(HashMap::new())))).unwrap();
        let state_json = lib
            .record_edit_json(
                "dev-1".into(),
                r#"{"_tag":"SetStar","episodeId":"ep-1","starred":true}"#.into(),
                1_700_000_000_000,
                true,
            )
            .unwrap();
        let state: State = serde_json::from_str(&state_json).unwrap();
        assert!(state.episode_states["ep-1"].starred);
    }
}
