//! Protocol version rules (ADR 0014) and SyncRules replica state machine.

use super::reducer;
use super::types::{Operation, State};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeSet, HashSet};

pub const PROTOCOL_VERSION: i64 = 13;
pub const LEGACY_VERSION: i64 = 4;
pub const VERSION_HEADER: &str = "x-podlist-protocol-version";
pub const WEBSITE_URLS_VERSION: i64 = 6;
pub const REFERENCED_SUBSCRIPTIONS_VERSION: i64 = 7;
pub const FEED_REFRESH_INTERVAL_VERSION: i64 = 8;
pub const EPISODE_SUBSCRIPTION_ID_VERSION: i64 = 9;
pub const FORCE_REFRESH_VERSION: i64 = 10;
pub const SUMMARY_SUBSCRIPTION_ID_VERSION: i64 = 11;
pub const PLAYING_VERSION: i64 = 13;

pub const SUPPORTED_OPERATIONS: &[&str] = &[
    "AddEntry",
    "MoveEntry",
    "RemoveEntry",
    "SetCursor",
    "ReportPosition",
    "RecordListening",
    "MarkPlayed",
    "MarkUnplayed",
    "MarkSubscriptionPlayed",
    "SetStar",
    "CreatePlaylist",
    "RenamePlaylist",
    "SetClearOnPlayed",
    "DeletePlaylist",
    "RestorePlaylist",
    "PurgePlaylist",
    "SetTrashDays",
    "SetActivePlaylist",
    "Rewind",
    "SaveView",
    "DeleteView",
    "SetDownloadRule",
    "SetPlaybackSettings",
    "SetSubscriptionOverrides",
    "SetFeedRefreshInterval",
    "SetAudioSettings",
    "SetPlayChoices",
];

pub fn reader_version(declared: Option<&str>) -> i64 {
    let Some(raw) = declared else {
        return LEGACY_VERSION;
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return 0;
    }
    match trimmed.parse::<i64>() {
        Ok(v) if v >= 1 => v,
        _ => 0,
    }
}

pub fn minimum_version(operation: &str) -> Option<i64> {
    match operation {
        "AddEntry"
        | "MoveEntry"
        | "RemoveEntry"
        | "SetCursor"
        | "ReportPosition"
        | "MarkPlayed"
        | "MarkUnplayed"
        | "MarkSubscriptionPlayed"
        | "SetStar"
        | "CreatePlaylist"
        | "RenamePlaylist"
        | "SetClearOnPlayed"
        | "DeletePlaylist"
        | "SetActivePlaylist"
        | "Rewind"
        | "SaveView"
        | "DeleteView"
        | "SetDownloadRule"
        | "SetPlaybackSettings"
        | "SetSubscriptionOverrides" => Some(1),
        "RestorePlaylist" | "SetTrashDays" => Some(2),
        "RecordListening" => Some(4),
        "PurgePlaylist" => Some(5),
        "SetFeedRefreshInterval" => Some(8),
        "SetAudioSettings" => Some(12),
        "SetPlayChoices" => Some(13),
        _ => None,
    }
}

pub fn required_version(operations: &[&str]) -> i64 {
    operations
        .iter()
        .map(|name| minimum_version(name).unwrap_or(PROTOCOL_VERSION + 1))
        .fold(LEGACY_VERSION, i64::max)
}

pub fn unknown_operations(operations: &[Value]) -> Vec<String> {
    let mut unknown = BTreeSet::new();
    for operation in operations {
        if let Some(tag) = operation
            .get("change")
            .and_then(|c| c.get("_tag"))
            .and_then(Value::as_str)
            && minimum_version(tag).is_none()
        {
            unknown.insert(tag.to_string());
        }
    }
    unknown.into_iter().collect()
}

/// Commit a server pull, then replay only edits still in the local outbox.
pub fn rebuild(
    previous: &State,
    snapshot: Option<&State>,
    operations: &[Operation],
    pending: &[Operation],
) -> (State, State) {
    rebuild_with_seen(previous, snapshot, operations, pending, None)
}

/// Commit a server pull (replaying any post-snapshot operations and honoring optional
/// `seen` operation ID deduplication), then replay only edits still in the local outbox.
pub fn rebuild_with_seen(
    previous: &State,
    snapshot: Option<&State>,
    operations: &[Operation],
    pending: &[Operation],
    seen: Option<&HashSet<String>>,
) -> (State, State) {
    let base = snapshot.unwrap_or(previous);
    let confirmed_seen = if snapshot.is_some() { None } else { seen };
    let mut combined_seen: HashSet<String> = confirmed_seen.cloned().unwrap_or_default();
    let confirmed = if operations.is_empty() {
        base.clone()
    } else {
        let replayed = reducer::apply_operations(base, operations, confirmed_seen);
        combined_seen.extend(replayed.applied);
        replayed.state
    };
    let local = if pending.is_empty() {
        confirmed.clone()
    } else {
        reducer::apply_operations(&confirmed, pending, Some(&combined_seen)).state
    };
    (confirmed, local)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Replica {
    pub confirmed: State,
    pub local: State,
    pub outbox: Vec<Operation>,
    pub user: i64,
    pub library: i64,
}

pub enum ReplicaEvent<'a> {
    Edit {
        operation: Box<Operation>,
        server_version: i64,
    },
    Pull {
        cursor: i64,
        snapshot: Option<&'a State>,
        operations: &'a [Operation],
        sent: &'a [Operation],
    },
    Library {
        cursor: i64,
    },
}

impl Replica {
    pub fn commit(&self, event: ReplicaEvent<'_>) -> Self {
        match event {
            ReplicaEvent::Edit {
                operation,
                server_version,
            } => {
                if required_version(&[operation.change.tag()]) > server_version {
                    return self.clone();
                }
                let local = reducer::apply(&self.local, &operation.change, operation.recorded_at);
                let mut outbox = self.outbox.clone();
                outbox.push(*operation);
                Self {
                    confirmed: self.confirmed.clone(),
                    local,
                    outbox,
                    user: self.user,
                    library: self.library,
                }
            }
            ReplicaEvent::Pull {
                cursor,
                snapshot,
                operations,
                sent,
            } => {
                let sent_ids: BTreeSet<&str> = sent.iter().map(|op| op.id.as_str()).collect();
                let outbox: Vec<Operation> = self
                    .outbox
                    .iter()
                    .filter(|op| !sent_ids.contains(op.id.as_str()))
                    .cloned()
                    .collect();
                let (confirmed, local) = rebuild(&self.confirmed, snapshot, operations, &outbox);
                Self {
                    confirmed,
                    local,
                    outbox,
                    user: cursor,
                    library: self.library,
                }
            }
            ReplicaEvent::Library { cursor } => Self {
                confirmed: self.confirmed.clone(),
                local: self.local.clone(),
                outbox: self.outbox.clone(),
                user: self.user,
                library: cursor,
            },
        }
    }
}
