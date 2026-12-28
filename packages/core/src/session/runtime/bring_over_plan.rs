//! Pure Bring Over planning: preview counts, the operations that rebuild a
//! Standalone Library's State, and the rewrite of their ids into the connected
//! Library.
//!
//! Bring Over replays the standalone Playlist journal over a snapshot of older
//! Libraries. Other preferences, Views, downloads and listening totals come
//! from the current State. Identities follow the web and Mac clients: Podcasts match by
//! feed address and Episodes by (feed address, GUID). Playlists and Views keep
//! their ids unless the target already uses one, and take unique names there.

use super::super::BringOverPreview;
use crate::domain::protocol::required_version;
use crate::domain::reducer::available_trash;
use crate::domain::types::{
    Change, DEFAULT_PLAYLIST_ID, DownloadRule, ListeningAmount, Operation, Placement,
    PlaybackSettings, PlaybackSettingsOverride, PlayedSource, Playlist, State, Subscription, View,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Name the source Device registers under on the server, as Electron does.
pub(super) const SOURCE_DEVICE_NAME: &str = "PodList Standalone";

pub(super) const UNMATCHED: &str =
    "Some Episodes have not arrived from the server yet. Retry after the Library syncs.";
pub(super) const UPDATE_SERVER: &str = "Update the PodList server to bring over this Library.";

/// Identity of a source Episode that an operation or download refers to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct EpisodeRef {
    pub id: String,
    pub subscription_id: String,
    pub guid: String,
}

/// A stored download in the source Library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SourceDownload {
    pub episode_id: String,
    pub bytes: i64,
}

/// What Bring Over moves, captured once when the person accepts so every retry
/// sends the same operation ids. Episode metadata is read from the retained
/// source Library per Podcast, so this stays small.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SourceSnapshot {
    pub device_id: String,
    pub subscriptions: Vec<Subscription>,
    pub episodes: Vec<EpisodeRef>,
    pub state: State,
    pub operations: Vec<Operation>,
    pub downloads: Vec<SourceDownload>,
}

impl SourceSnapshot {
    /// The source holds nothing worth moving.
    pub fn is_empty(&self) -> bool {
        self.subscriptions.is_empty() && self.operations.is_empty() && self.downloads.is_empty()
    }

    pub fn required_version(&self) -> i64 {
        let tags: Vec<&str> = self.operations.iter().map(|op| op.change.tag()).collect();
        required_version(&tags)
    }
}

/// Saved progress, rewritten after every step so an interrupted transfer
/// resumes where it stopped.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Checkpoint {
    /// Source Subscription ids whose catalogue the server has.
    pub imported: Vec<String>,
    /// Source Subscription ids that are subscribed on the server.
    pub subscribed: Vec<String>,
    /// The mapped operations are in the outbox.
    pub queued: bool,
    /// Downloads to copy: source Episode id, target Episode id and size.
    pub downloads: Vec<MappedDownload>,
    /// Source Episode ids whose download was copied.
    pub copied: Vec<String>,
    pub complete: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct MappedDownload {
    pub source: String,
    pub target: String,
    pub bytes: i64,
}

/// Preview counts that come from the source State alone; the catalogue counts
/// are filled in by the caller after matching against the target.
pub(super) fn preview(state: &State, downloads: usize, now: i64) -> BringOverPreview {
    let trash = available_trash(state, now);
    let playlists: Vec<&Playlist> = state
        .playlists
        .iter()
        .chain(trash.iter().map(|t| &t.playlist))
        .collect();
    let entries: Vec<_> = playlists.iter().flat_map(|p| p.entries.iter()).collect();
    BringOverPreview {
        playlists: playlists.iter().filter(|p| !p.is_default).count(),
        entries: entries.len(),
        positions: entries.iter().filter(|e| e.position > 0.0).count(),
        played: state
            .episode_states
            .values()
            .filter(|s| s.played.is_some())
            .count(),
        starred: state.episode_states.values().filter(|s| s.starred).count(),
        listening_seconds: state
            .listening_log
            .iter()
            .flat_map(|days| days.values())
            .flat_map(|subs| subs.values())
            .sum(),
        views: state.views.len(),
        downloads,
        ..Default::default()
    }
}

/// Build the operations that rebuild `state` on an empty or existing Library.
/// References to Episodes or Podcasts missing from the source catalogue are
/// already dangling there and are left out.
pub(super) fn synthesize(
    state: &State,
    episodes: &HashSet<String>,
    podcasts: &[Subscription],
    device_id: &str,
    now: i64,
    mut next_id: impl FnMut() -> String,
) -> Vec<Operation> {
    let subscriptions: HashSet<String> = podcasts.iter().map(|s| s.id.clone()).collect();
    let mut changes: Vec<(i64, Change)> = Vec::new();
    let mut push = |at: i64, change: Change| changes.push((at, change));

    if state.playback_settings != PlaybackSettings::default() {
        push(
            now,
            Change::SetPlaybackSettings {
                settings: state.playback_settings.clone(),
            },
        );
    }
    if let Some(audio) = &state.audio_settings {
        if !audio.defaults.is_empty() {
            push(
                now,
                Change::SetAudioSettings {
                    subscription_id: None,
                    settings: audio.defaults.clone(),
                },
            );
        }
        for (id, choices) in &audio.subscriptions {
            if subscriptions.contains(id) && !choices.is_empty() {
                push(
                    now,
                    Change::SetAudioSettings {
                        subscription_id: Some(id.clone()),
                        settings: choices.clone(),
                    },
                );
            }
        }
    }
    if let Some(choices) = &state.play_choices {
        push(
            now,
            Change::SetPlayChoices {
                choices: choices.clone(),
                if_unset: true,
            },
        );
    }
    if let Some(days) = state.trash_days {
        push(now, Change::SetTrashDays { days });
    }
    if let Some(minutes) = state.feed_refresh_minutes {
        push(now, Change::SetFeedRefreshInterval { minutes });
    }
    // New Podcasts arrive with these; merged ones take the source's choices.
    for podcast in podcasts {
        if podcast.played_threshold.is_some()
            || podcast.playback_settings != PlaybackSettingsOverride::default()
        {
            push(
                now,
                Change::SetSubscriptionOverrides {
                    subscription_id: podcast.id.clone(),
                    playback_settings: podcast.playback_settings.clone(),
                    played_threshold: podcast.played_threshold,
                },
            );
        }
    }

    // Played before Entries, so a Playlist that clears Played Entries keeps the
    // ones the person added back after playing them.
    let mut states: Vec<_> = state
        .episode_states
        .values()
        .filter(|s| episodes.contains(&s.episode_id))
        .collect();
    states.sort_by_key(|s| (s.played.as_ref().map(|p| p.at), s.episode_id.clone()));
    let trash = available_trash(state, now);
    let playlist_known = |id: &str| {
        state.playlists.iter().any(|p| p.id == id) || trash.iter().any(|t| t.playlist.id == id)
    };
    for s in &states {
        if let Some(played) = &s.played {
            let source = match &played.source {
                PlayedSource::Playback { playlist_id } if playlist_known(playlist_id) => {
                    played.source.clone()
                }
                _ => PlayedSource::User {},
            };
            push(
                played.at,
                Change::MarkPlayed {
                    episode_id: s.episode_id.clone(),
                    source,
                },
            );
        }
        if s.starred {
            push(
                now,
                Change::SetStar {
                    episode_id: s.episode_id.clone(),
                    starred: true,
                },
            );
        }
    }

    let playlist_changes = |playlist: &Playlist, push: &mut dyn FnMut(i64, Change)| {
        if playlist.is_default {
            if !playlist.clear_on_played {
                push(
                    now,
                    Change::SetClearOnPlayed {
                        playlist_id: DEFAULT_PLAYLIST_ID.into(),
                        clear_on_played: false,
                    },
                );
            }
        } else {
            push(
                now,
                Change::CreatePlaylist {
                    playlist_id: playlist.id.clone(),
                    name: playlist.name.clone(),
                    clear_on_played: playlist.clear_on_played,
                },
            );
        }
        for entry in playlist
            .entries
            .iter()
            .filter(|e| episodes.contains(&e.episode_id))
        {
            // An Entry is never added after its Position was saved, and a later
            // add would hide the older Position.
            let at = entry.position_at.min(now);
            push(
                at,
                Change::AddEntry {
                    playlist_id: playlist.id.clone(),
                    episode_id: entry.episode_id.clone(),
                    placement: Placement::Last,
                },
            );
            if entry.position > 0.0 {
                push(
                    at,
                    Change::ReportPosition {
                        playlist_id: playlist.id.clone(),
                        episode_id: entry.episode_id.clone(),
                        position: entry.position,
                        listened_at: at,
                        listening: None,
                    },
                );
            }
        }
        let cursor = playlist.cursor.clone().filter(|id| {
            episodes.contains(id) && playlist.entries.iter().any(|e| &e.episode_id == id)
        });
        // The Default Playlist keeps the server's Cursor unless this one had one.
        if !playlist.is_default || cursor.is_some() {
            push(
                now,
                Change::SetCursor {
                    playlist_id: playlist.id.clone(),
                    episode_id: cursor,
                },
            );
        }
    };
    for playlist in &state.playlists {
        playlist_changes(playlist, &mut push);
    }
    for item in &trash {
        if item.playlist.is_default {
            continue;
        }
        playlist_changes(&item.playlist, &mut push);
        push(
            item.deleted_at,
            Change::DeletePlaylist {
                playlist_id: item.playlist.id.clone(),
            },
        );
    }
    if state.active_playlist_id != DEFAULT_PLAYLIST_ID
        && state
            .playlists
            .iter()
            .any(|p| p.id == state.active_playlist_id)
    {
        push(
            now,
            Change::SetActivePlaylist {
                playlist_id: state.active_playlist_id.clone(),
            },
        );
    }

    for view in &state.views {
        let mut view = view.clone();
        if let Some(podcasts) = view.filter.podcasts.as_mut() {
            podcasts
                .subscription_ids
                .retain(|id| subscriptions.contains(id));
            if podcasts.subscription_ids.is_empty() {
                view.filter.podcasts = None;
            }
        }
        push(now, Change::SaveView { view });
    }

    for rule in &state.download_rules {
        if rule.device_id == device_id && subscriptions.contains(&rule.subscription_id) {
            push(
                rule.since.unwrap_or(now).min(now),
                Change::SetDownloadRule {
                    rule: DownloadRule {
                        since: None,
                        ..rule.clone()
                    },
                },
            );
        }
    }

    if let Some(log) = &state.listening_log {
        for (day, subs) in log {
            let amounts: Vec<ListeningAmount> = subs
                .iter()
                .filter(|(id, seconds)| subscriptions.contains(*id) && **seconds > 0.0)
                .map(|(id, seconds)| ListeningAmount {
                    day: day.clone(),
                    subscription_id: id.clone(),
                    seconds: *seconds,
                })
                .collect();
            if !amounts.is_empty() {
                push(now, Change::RecordListening { amounts });
            }
        }
    }

    changes
        .into_iter()
        .enumerate()
        .map(|(sequence, (recorded_at, change))| Operation {
            id: next_id(),
            device_id: device_id.to_owned(),
            sequence: sequence as i64,
            recorded_at,
            change,
        })
        .collect()
}

/// How source ids land in the connected Library.
#[derive(Debug, Clone, Default)]
pub(super) struct Target {
    pub subscriptions: HashMap<String, String>,
    pub episodes: HashMap<String, String>,
    pub device_id: String,
    pub server_version: i64,
    /// The target Library's State, for taken ids and names.
    pub state: State,
}

/// A name not already used by another list in the target, ignoring case and
/// surrounding spaces, adding " 2", " 3"... as the web client does.
pub(super) fn unique_name(name: &str, taken: &HashSet<String>) -> String {
    let fold = |value: &str| value.trim().to_lowercase();
    let mut candidate = name.to_owned();
    let mut suffix = 2;
    while taken.contains(&fold(&candidate)) {
        candidate = format!("{name} {suffix}");
        suffix += 1;
    }
    candidate
}

/// Rewrite the snapshot's operations and downloads into the target's ids.
pub(super) fn map_operations(
    snapshot: &SourceSnapshot,
    target: &Target,
) -> Result<(Vec<Operation>, Vec<MappedDownload>), String> {
    if snapshot.required_version() > target.server_version {
        return Err(UPDATE_SERVER.into());
    }
    let sub = |id: &str| target.subscriptions.get(id).cloned().ok_or(UNMATCHED);
    let ep = |id: &str| target.episodes.get(id).cloned().ok_or(UNMATCHED);
    for s in &snapshot.subscriptions {
        sub(&s.id)?;
    }

    let state = &target.state;
    let occupied: HashSet<&str> = state
        .playlists
        .iter()
        .map(|p| p.id.as_str())
        .chain(state.trash_slice().iter().map(|t| t.playlist.id.as_str()))
        .collect();
    let view_ids: HashSet<&str> = state.views.iter().map(|v| v.id.as_str()).collect();
    let mut playlists: HashMap<String, String> = HashMap::new();
    let mut views: HashMap<String, String> = HashMap::new();
    for op in &snapshot.operations {
        match &op.change {
            Change::CreatePlaylist { playlist_id, .. }
                if occupied.contains(playlist_id.as_str()) =>
            {
                playlists.insert(
                    playlist_id.clone(),
                    format!("bring-over:{}:{playlist_id}", snapshot.device_id),
                );
            }
            Change::SaveView { view } if view_ids.contains(view.id.as_str()) => {
                views.insert(
                    view.id.clone(),
                    format!("bring-over:{}:{}", snapshot.device_id, view.id),
                );
            }
            _ => {}
        }
    }
    let p = |id: &str| playlists.get(id).cloned().unwrap_or_else(|| id.to_owned());
    let fold = |value: &str| value.trim().to_lowercase();
    let mut playlist_names: HashSet<String> =
        state.playlists.iter().map(|p| fold(&p.name)).collect();
    let mut view_names: HashSet<String> = state.views.iter().map(|v| fold(&v.name)).collect();

    let mut out = Vec::with_capacity(snapshot.operations.len());
    for op in &snapshot.operations {
        let change = match &op.change {
            Change::AddEntry {
                playlist_id,
                episode_id,
                placement,
            } => Change::AddEntry {
                playlist_id: p(playlist_id),
                episode_id: ep(episode_id)?,
                placement: *placement,
            },
            Change::RemoveEntry {
                playlist_id,
                episode_id,
            } => Change::RemoveEntry {
                playlist_id: p(playlist_id),
                episode_id: ep(episode_id)?,
            },
            Change::MoveEntry {
                playlist_id,
                episode_id,
                after,
            } => Change::MoveEntry {
                playlist_id: p(playlist_id),
                episode_id: ep(episode_id)?,
                after: after.as_deref().map(ep).transpose()?,
            },
            Change::SetCursor {
                playlist_id,
                episode_id,
            } => Change::SetCursor {
                playlist_id: p(playlist_id),
                episode_id: episode_id.as_deref().map(ep).transpose()?,
            },
            Change::ReportPosition {
                playlist_id,
                episode_id,
                position,
                listened_at,
                listening,
            } => Change::ReportPosition {
                playlist_id: p(playlist_id),
                episode_id: ep(episode_id)?,
                position: *position,
                listened_at: *listened_at,
                listening: listening
                    .as_ref()
                    .map(|amounts| map_amounts(amounts, &sub))
                    .transpose()?,
            },
            Change::RecordListening { amounts } => Change::RecordListening {
                amounts: map_amounts(amounts, &sub)?,
            },
            Change::FinishEntry {
                episode_id,
                playlist_id,
            } => Change::FinishEntry {
                episode_id: ep(episode_id)?,
                playlist_id: p(playlist_id),
            },
            Change::MarkPlayed { episode_id, source } => Change::MarkPlayed {
                episode_id: ep(episode_id)?,
                source: match source {
                    PlayedSource::Playback { playlist_id } => PlayedSource::Playback {
                        playlist_id: p(playlist_id),
                    },
                    PlayedSource::User {} => PlayedSource::User {},
                },
            },
            Change::MarkUnplayed { episode_id } => Change::MarkUnplayed {
                episode_id: ep(episode_id)?,
            },
            Change::SetStar {
                episode_id,
                starred,
            } => Change::SetStar {
                episode_id: ep(episode_id)?,
                starred: *starred,
            },
            Change::MarkSubscriptionPlayed { subscription_id } => Change::MarkSubscriptionPlayed {
                subscription_id: sub(subscription_id)?,
            },
            Change::SetAudioSettings {
                subscription_id,
                settings,
            } => Change::SetAudioSettings {
                subscription_id: subscription_id.as_deref().map(sub).transpose()?,
                settings: settings.clone(),
            },
            Change::SetSubscriptionOverrides {
                subscription_id,
                playback_settings,
                played_threshold,
            } => Change::SetSubscriptionOverrides {
                subscription_id: sub(subscription_id)?,
                playback_settings: playback_settings.clone(),
                played_threshold: *played_threshold,
            },
            Change::CreatePlaylist {
                playlist_id,
                name,
                clear_on_played,
            } => {
                let name = unique_name(name, &playlist_names);
                playlist_names.insert(fold(&name));
                Change::CreatePlaylist {
                    playlist_id: p(playlist_id),
                    name,
                    clear_on_played: *clear_on_played,
                }
            }
            Change::RenamePlaylist { playlist_id, name } => {
                let name = unique_name(name, &playlist_names);
                playlist_names.insert(fold(&name));
                Change::RenamePlaylist {
                    playlist_id: p(playlist_id),
                    name,
                }
            }
            Change::SetClearOnPlayed {
                playlist_id,
                clear_on_played,
            } => Change::SetClearOnPlayed {
                playlist_id: p(playlist_id),
                clear_on_played: *clear_on_played,
            },
            Change::DeletePlaylist { playlist_id } => Change::DeletePlaylist {
                playlist_id: p(playlist_id),
            },
            Change::RestorePlaylist { playlist_id } => Change::RestorePlaylist {
                playlist_id: p(playlist_id),
            },
            Change::PurgePlaylist { playlist_id } => Change::PurgePlaylist {
                playlist_id: p(playlist_id),
            },
            Change::SetActivePlaylist { playlist_id } => Change::SetActivePlaylist {
                playlist_id: p(playlist_id),
            },
            Change::Rewind { playlist_id, to } => Change::Rewind {
                playlist_id: p(playlist_id),
                to: *to,
            },
            Change::SaveView { view } => {
                let name = unique_name(&view.name, &view_names);
                view_names.insert(fold(&name));
                let mut filter = view.filter.clone();
                if let Some(podcasts) = filter.podcasts.as_mut() {
                    podcasts.subscription_ids = podcasts
                        .subscription_ids
                        .iter()
                        .map(String::as_str)
                        .map(sub)
                        .collect::<Result<_, _>>()?;
                }
                Change::SaveView {
                    view: View {
                        id: views
                            .get(&view.id)
                            .cloned()
                            .unwrap_or_else(|| view.id.clone()),
                        name,
                        filter,
                        sort: view.sort,
                        limit: view.limit,
                    },
                }
            }
            Change::DeleteView { view_id } => Change::DeleteView {
                view_id: views
                    .get(view_id)
                    .cloned()
                    .unwrap_or_else(|| view_id.clone()),
            },
            Change::SetDownloadRule { rule } => Change::SetDownloadRule {
                rule: DownloadRule {
                    subscription_id: sub(&rule.subscription_id)?,
                    device_id: if rule.device_id == snapshot.device_id {
                        target.device_id.clone()
                    } else {
                        rule.device_id.clone()
                    },
                    ..rule.clone()
                },
            },
            // A choice made on the server already stays, as when a Device updates.
            Change::SetPlayChoices { choices, .. } => Change::SetPlayChoices {
                choices: choices.clone(),
                if_unset: true,
            },
            Change::SetTrashDays { .. }
            | Change::SetFeedRefreshInterval { .. }
            | Change::SetPlaybackSettings { .. } => op.change.clone(),
        };
        out.push(Operation {
            change,
            ..op.clone()
        });
    }

    let downloads = snapshot
        .downloads
        .iter()
        .map(|d| {
            Ok(MappedDownload {
                source: d.episode_id.clone(),
                target: ep(&d.episode_id)?,
                bytes: d.bytes,
            })
        })
        .collect::<Result<Vec<_>, &str>>()?;
    Ok((out, downloads))
}

fn map_amounts(
    amounts: &[ListeningAmount],
    sub: &impl Fn(&str) -> Result<String, &'static str>,
) -> Result<Vec<ListeningAmount>, &'static str> {
    amounts
        .iter()
        .map(|a| {
            Ok(ListeningAmount {
                subscription_id: sub(&a.subscription_id)?,
                ..a.clone()
            })
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::domain::reducer::apply_operations;
    use crate::domain::types::{
        AudioChoices, AudioSettings, DownloadMode, Entry, EpisodeState, Played, PodcastFilter,
        PodcastFilterMode, TrashedPlaylist, TrimSilence, ViewFilter, ViewSort,
    };
    use std::collections::BTreeMap;

    const NOW: i64 = 1_800_000_000_000;
    const DAY: i64 = 86_400_000;

    fn playlist(
        id: &str,
        name: &str,
        entries: &[(&str, f64, i64)],
        cursor: Option<&str>,
    ) -> Playlist {
        Playlist {
            id: id.into(),
            name: name.into(),
            is_default: id == DEFAULT_PLAYLIST_ID,
            clear_on_played: id == DEFAULT_PLAYLIST_ID,
            entries: entries
                .iter()
                .map(|(e, position, at)| Entry {
                    episode_id: (*e).into(),
                    position: *position,
                    position_at: *at,
                })
                .collect(),
            cursor: cursor.map(Into::into),
            rewind_history: false,
            history: Vec::new(),
            timeline: Vec::new(),
            edits: None,
        }
    }

    fn source_state() -> State {
        let mut state = State::default();
        state.playlists[0] = playlist(
            DEFAULT_PLAYLIST_ID,
            "Default",
            &[("e1", 0.0, NOW - 5 * DAY), ("e2", 312.5, NOW - DAY)],
            Some("e2"),
        );
        state.playlists.push(playlist(
            "pl-commute",
            "Commute",
            &[
                ("e3", 0.0, NOW - 2 * DAY),
                ("e4", 60.0, NOW - DAY),
                ("gone", 1.0, NOW),
            ],
            None,
        ));
        state.active_playlist_id = "pl-commute".into();
        state.trash = Some(vec![
            TrashedPlaylist {
                playlist: playlist("pl-old", "Old", &[("e1", 0.0, NOW - 3 * DAY)], Some("e1")),
                deleted_at: NOW - DAY,
            },
            TrashedPlaylist {
                playlist: playlist("pl-expired", "Expired", &[], None),
                deleted_at: NOW - 90 * DAY,
            },
        ]);
        state.episode_states.insert(
            "e5".into(),
            EpisodeState {
                episode_id: "e5".into(),
                played: Some(Played {
                    at: NOW - 4 * DAY,
                    source: PlayedSource::Playback {
                        playlist_id: DEFAULT_PLAYLIST_ID.into(),
                    },
                }),
                starred: true,
            },
        );
        state.episode_states.insert(
            "e3".into(),
            EpisodeState {
                episode_id: "e3".into(),
                played: None,
                starred: true,
            },
        );
        state.views.push(View {
            id: "view-a".into(),
            name: "Commute Shows".into(),
            filter: ViewFilter {
                podcasts: Some(PodcastFilter {
                    mode: PodcastFilterMode::Include,
                    subscription_ids: vec!["s1".into(), "s-missing".into()],
                }),
                ..Default::default()
            },
            sort: ViewSort::PublishedAsc,
            limit: Some(20),
        });
        state.download_rules.push(DownloadRule {
            subscription_id: "s1".into(),
            device_id: "standalone-device".into(),
            mode: DownloadMode::AllNew,
            keep_at_most: Some(3),
            since: Some(NOW - 10 * DAY),
        });
        state.playback_settings.speed = 1.5;
        state.audio_settings = Some(AudioSettings {
            defaults: AudioChoices {
                trim_silence: Some(TrimSilence::Gentle),
                ..Default::default()
            },
            subscriptions: BTreeMap::new(),
        });
        state.trash_days = Some(14);
        let mut day = BTreeMap::new();
        day.insert("s1".into(), 600.0);
        day.insert("s-missing".into(), 30.0);
        let mut log = BTreeMap::new();
        log.insert("2026-12-20".to_string(), day);
        state.listening_log = Some(log);
        state
    }

    fn podcast() -> Subscription {
        Subscription {
            id: "s1".into(),
            feed_url: "https://example.test/feed".into(),
            website_url: None,
            title: "Show".into(),
            author: None,
            description: None,
            artwork: None,
            subscribed_at: 0,
            unsubscribed_at: None,
            played_threshold: Some(90.0),
            playback_settings: Default::default(),
        }
    }

    fn known() -> (HashSet<String>, Vec<Subscription>) {
        (
            ["e1", "e2", "e3", "e4", "e5"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            vec![podcast()],
        )
    }

    fn ids() -> impl FnMut() -> String {
        let mut n = 0;
        move || {
            n += 1;
            format!("op-{n}")
        }
    }

    #[test]
    fn synthesized_operations_rebuild_the_source_state() {
        let source = source_state();
        let (episodes, subscriptions) = known();
        let ops = synthesize(
            &source,
            &episodes,
            &subscriptions,
            "standalone-device",
            NOW,
            ids(),
        );
        assert!(
            ops.iter()
                .enumerate()
                .all(|(i, op)| op.sequence == i as i64 && op.device_id == "standalone-device")
        );

        let rebuilt = apply_operations(&State::default(), &ops, None).state;
        let order = |s: &State, id: &str| -> Vec<(String, f64)> {
            s.playlists
                .iter()
                .find(|p| p.id == id)
                .map(|p| {
                    p.entries
                        .iter()
                        .map(|e| (e.episode_id.clone(), e.position))
                        .collect()
                })
                .unwrap_or_default()
        };
        assert_eq!(
            order(&rebuilt, "default"),
            vec![("e1".into(), 0.0), ("e2".into(), 312.5)]
        );
        assert_eq!(
            order(&rebuilt, "pl-commute"),
            vec![("e3".into(), 0.0), ("e4".into(), 60.0)]
        );
        let cursor = |s: &State, id: &str| {
            s.playlists
                .iter()
                .find(|p| p.id == id)
                .and_then(|p| p.cursor.clone())
        };
        assert_eq!(cursor(&rebuilt, "default").as_deref(), Some("e2"));
        assert_eq!(cursor(&rebuilt, "pl-commute"), None);
        assert_eq!(rebuilt.active_playlist_id, "pl-commute");

        let trash: Vec<_> = rebuilt
            .trash_slice()
            .iter()
            .map(|t| (t.playlist.id.as_str(), t.deleted_at))
            .collect();
        assert_eq!(trash, vec![("pl-old", NOW - DAY)]);

        let e5 = &rebuilt.episode_states["e5"];
        assert!(e5.starred);
        assert_eq!(e5.played.as_ref().map(|p| p.at), Some(NOW - 4 * DAY));
        assert!(rebuilt.episode_states["e3"].starred);

        assert_eq!(rebuilt.views.len(), 1);
        assert_eq!(
            rebuilt.views[0]
                .filter
                .podcasts
                .as_ref()
                .map(|p| p.subscription_ids.clone()),
            Some(vec!["s1".to_string()])
        );
        assert_eq!(rebuilt.download_rules.len(), 1);
        assert_eq!(rebuilt.download_rules[0].since, Some(NOW - 10 * DAY));
        assert_eq!(rebuilt.playback_settings.speed, 1.5);
        assert_eq!(rebuilt.trash_days, Some(14));
        assert_eq!(
            rebuilt
                .audio_settings
                .as_ref()
                .and_then(|a| a.defaults.trim_silence),
            Some(TrimSilence::Gentle)
        );
        let log = rebuilt.listening_log.unwrap_or_default();
        assert_eq!(log["2026-12-20"].get("s1"), Some(&600.0));
        assert!(!log["2026-12-20"].contains_key("s-missing"));
    }

    #[test]
    fn preview_counts_match_the_web_definition() {
        let source = source_state();
        let counts = preview(&source, 2, NOW);
        // Commute and the recent Trash item; the expired one is gone.
        assert_eq!(counts.playlists, 2);
        assert_eq!(counts.entries, 6);
        assert_eq!(counts.positions, 3);
        assert_eq!(counts.played, 1);
        assert_eq!(counts.starred, 2);
        assert_eq!(counts.listening_seconds, 630.0);
        assert_eq!(counts.views, 1);
        assert_eq!(counts.downloads, 2);
    }

    fn target() -> Target {
        let mut state = State::default();
        state
            .playlists
            .push(playlist("pl-commute", "commute ", &[], None));
        state.views.push(View {
            id: "view-other".into(),
            name: "Commute Shows".into(),
            filter: ViewFilter::default(),
            sort: ViewSort::PublishedDesc,
            limit: None,
        });
        Target {
            subscriptions: [("s1", "sub_9")]
                .iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect(),
            episodes: (1..=5)
                .map(|i| (format!("e{i}"), format!("ep_{i}")))
                .collect(),
            device_id: "server-device".into(),
            server_version: 12,
            state,
        }
    }

    fn snapshot() -> SourceSnapshot {
        let source = source_state();
        let (episodes, subscriptions) = known();
        let operations = synthesize(
            &source,
            &episodes,
            &subscriptions,
            "standalone-device",
            NOW,
            ids(),
        );
        SourceSnapshot {
            device_id: "standalone-device".into(),
            subscriptions,
            episodes: Vec::new(),
            state: source,
            operations,
            downloads: vec![SourceDownload {
                episode_id: "e2".into(),
                bytes: 42,
            }],
        }
    }

    #[test]
    fn mapping_rewrites_ids_and_keeps_names_unique() {
        let snap = snapshot();
        let (ops, downloads) = map_operations(&snap, &target()).unwrap();
        assert_eq!(ops.len(), snap.operations.len());
        assert!(
            ops.iter()
                .zip(&snap.operations)
                .all(|(a, b)| a.id == b.id && a.sequence == b.sequence)
        );
        let created: Vec<_> = ops
            .iter()
            .filter_map(|op| match &op.change {
                Change::CreatePlaylist {
                    playlist_id, name, ..
                } => Some((playlist_id.clone(), name.clone())),
                _ => None,
            })
            .collect();
        assert_eq!(
            created,
            vec![
                (
                    "bring-over:standalone-device:pl-commute".to_string(),
                    "Commute 2".to_string()
                ),
                ("pl-old".to_string(), "Old".to_string()),
            ]
        );
        assert!(ops.iter().any(|op| matches!(&op.change,
            Change::SetActivePlaylist { playlist_id } if playlist_id == "bring-over:standalone-device:pl-commute")));
        assert!(
            ops.iter().any(|op| matches!(&op.change,
            Change::SaveView { view } if view.id == "view-a" && view.name == "Commute Shows 2"
                && view.filter.podcasts.as_ref().is_some_and(|p| p.subscription_ids == ["sub_9"])))
        );
        assert!(ops.iter().any(|op| matches!(&op.change,
            Change::SetSubscriptionOverrides { subscription_id, played_threshold: Some(t), .. }
                if subscription_id == "sub_9" && *t == 90.0)));
        assert!(ops.iter().any(|op| matches!(&op.change,
            Change::SetDownloadRule { rule } if rule.device_id == "server-device" && rule.subscription_id == "sub_9")));
        assert!(ops.iter().all(|op| match &op.change {
            Change::AddEntry { episode_id, .. } | Change::SetStar { episode_id, .. } =>
                episode_id.starts_with("ep_"),
            _ => true,
        }));
        assert_eq!(
            downloads,
            vec![MappedDownload {
                source: "e2".into(),
                target: "ep_2".into(),
                bytes: 42
            }]
        );
    }

    #[test]
    fn unmatched_episodes_and_old_servers_stop_the_transfer() {
        let snap = snapshot();
        let mut missing = target();
        missing.episodes.remove("e4");
        assert_eq!(map_operations(&snap, &missing).unwrap_err(), UNMATCHED);
        let mut old = target();
        old.server_version = 4;
        assert_eq!(map_operations(&snap, &old).unwrap_err(), UPDATE_SERVER);
    }

    #[test]
    fn unique_names_add_a_number() {
        let taken: HashSet<String> = ["news", "news 2"].iter().map(|s| s.to_string()).collect();
        assert_eq!(unique_name("News", &taken), "News 3");
        assert_eq!(unique_name("Sports", &taken), "Sports");
    }
}
