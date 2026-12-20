//! UniFFI Swift & Kotlin bindings over `podlist-core` (`storage` + `sync` + `domain`).
//!
//! Apple (`apps/apple`) and Android (`apps/android`) keep their native audio
//! engines (`AVFoundation` / `Media3`) and OS secure storage (`Keychain` /
//! `Keystore` via [`CoreSecretsStore`]) while sharing one Rust core.

use podlist_core::domain::downloads::{EpisodeFacts, RuleFacts, StoredFacts, plan_downloads};
use podlist_core::domain::edit_history::inverse_changes;
use podlist_core::domain::feeds::parse_feed;
use podlist_core::domain::id3_chapters::from_id3;
use podlist_core::domain::links::PodListLink;
use podlist_core::domain::listening;
use podlist_core::domain::mentions;
use podlist_core::domain::opml::{self, OpmlPodcast};
use podlist_core::domain::playlist::is_finished;
use podlist_core::domain::protocol::{PROTOCOL_VERSION, required_version};
use podlist_core::domain::reducer::{apply, apply_operations, resolve_audio_settings};
use podlist_core::domain::types::{
    AudioSettings, Change, ListeningLog, Operation, Played, State, ViewFilter, ViewSort,
};
use podlist_core::domain::view_query::{self, CompileOptions, SqlParam, ViewQueryInput};
use podlist_core::platform::{SecretError, SecretsStore};
use podlist_core::storage::{LocalDatabase, plain_show_notes};
use podlist_core::sync::{
    HttpTransport, ServerAccess, ServerAddress, SyncClient, SyncTransport, export_opml,
    refresh_due_feeds, search_directory, subscribe_feed,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fmt;
use std::sync::{Arc, Mutex};

uniffi::setup_scaffolding!();

/// Error bridged across UniFFI to Swift `Error` / Kotlin `Exception`.
#[derive(Debug, Clone, uniffi::Error)]
pub enum CoreFfiError {
    Message { detail: String },
}

impl fmt::Display for CoreFfiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Message { detail } => f.write_str(detail),
        }
    }
}

impl std::error::Error for CoreFfiError {}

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
pub fn core_fold_mentions(text: String) -> String {
    mentions::fold(&text)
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
pub fn core_is_finished(position: f64, duration: Option<f64>, threshold: Option<f64>) -> bool {
    is_finished(position, duration, threshold)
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

#[uniffi::export]
pub fn core_parse_id3_chapters_json(bytes: Vec<u8>) -> Result<String, CoreFfiError> {
    let chapters = from_id3(&bytes);
    serde_json::to_string(&chapters).map_err(err_msg)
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
    let stats = listening::stats(&log, &played, dt, offset_minutes);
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
// Stateful Shared-Schema SQLite & Sync Core Object
// ============================================================================

#[derive(uniffi::Object)]
pub struct CoreLibrary {
    db: Mutex<LocalDatabase>,
    access: ServerAccess,
}

#[uniffi::export]
impl CoreLibrary {
    #[uniffi::constructor]
    pub fn open(
        db_path: String,
        secrets: Box<dyn CoreSecretsStore>,
    ) -> Result<Arc<Self>, CoreFfiError> {
        let db = LocalDatabase::open(&db_path).map_err(err_msg)?;
        let access = ServerAccess::new(Arc::new(SecretsBridge { inner: secrets }));
        Ok(Arc::new(Self {
            db: Mutex::new(db),
            access,
        }))
    }

    #[uniffi::constructor]
    pub fn open_in_memory(secrets: Box<dyn CoreSecretsStore>) -> Result<Arc<Self>, CoreFfiError> {
        let db = LocalDatabase::open_in_memory().map_err(err_msg)?;
        let access = ServerAccess::new(Arc::new(SecretsBridge { inner: secrets }));
        Ok(Arc::new(Self {
            db: Mutex::new(db),
            access,
        }))
    }

    pub fn load_state_json(&self) -> Result<String, CoreFfiError> {
        let db = self.db.lock().map_err(err_msg)?;
        let state = db.load_state().map_err(err_msg)?;
        serde_json::to_string(&state).map_err(err_msg)
    }

    pub fn save_state_json(&self, state_json: String) -> Result<(), CoreFfiError> {
        let state: State = serde_json::from_str(&state_json).map_err(err_msg)?;
        let mut db = self.db.lock().map_err(err_msg)?;
        db.save_state(&state).map_err(err_msg)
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
            SyncClient::<HttpTransport>::record_edit(&mut db, &device_id, change, at, standalone)
                .map_err(err_msg)?;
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

    pub fn sync_server(
        &self,
        origin: String,
        device_name: String,
        allow_insecure_localhost: bool,
    ) -> Result<String, CoreFfiError> {
        let addr = ServerAddress::parse(&origin, allow_insecure_localhost).map_err(err_msg)?;
        let transport = HttpTransport::new(addr, self.access.clone());
        let mut client = SyncClient::new(transport);
        let mut db = self.db.lock().map_err(err_msg)?;
        client.sync(&mut db, &device_name).map_err(err_msg)?;
        let state = db.load_state().map_err(err_msg)?;
        serde_json::to_string(&state).map_err(err_msg)
    }

    pub fn subscribe_standalone_feed_json(&self, feed_url: String) -> Result<String, CoreFfiError> {
        let mut db = self.db.lock().map_err(err_msg)?;
        let sub = subscribe_feed(&mut db, &feed_url).map_err(err_msg)?;
        serde_json::to_string(&sub).map_err(err_msg)
    }

    pub fn refresh_due_standalone_feeds(&self) -> Result<u64, CoreFfiError> {
        let mut db = self.db.lock().map_err(err_msg)?;
        let refreshed = refresh_due_feeds(&mut db).map_err(err_msg)?;
        Ok(refreshed as u64)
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
    fn ffi_domain_and_library_roundtrip() {
        assert_eq!(core_protocol_version(), 12);
        assert_eq!(core_fold_mentions("Café".into()), "cafe");
        assert!(core_is_finished(95.0, Some(100.0), Some(10.0)));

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
