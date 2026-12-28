//! Deterministic State reducer, Rewind, Trash expiry, and AudioSettings resolution.

use super::listening;
use super::play_choices;
use super::playlist;
use super::types::{
    AudioChoices, AudioSettings, Change, DEFAULT_PLAYLIST_ID, DownloadMode, DownloadRule,
    EnhanceSpeech, Entry, EpisodeState, Operation, Played, PlayedSource, Playlist,
    PlaylistEditKind, ResolvedAudioSettings, State, TrashedPlaylist, TrimSilence,
};
use std::collections::{BTreeMap, HashMap, HashSet};

const DAY_MILLIS: i64 = 86_400_000;

pub fn update_audio_settings(
    current: Option<&AudioSettings>,
    subscription_id: Option<&str>,
    choices: AudioChoices,
) -> AudioSettings {
    let mut next = current.cloned().unwrap_or_default();
    match subscription_id {
        None => next.defaults = choices,
        Some(id) => {
            if choices.is_empty() {
                next.subscriptions.remove(id);
            } else {
                next.subscriptions.insert(id.to_string(), choices);
            }
        }
    }
    next
}

pub fn resolve_audio_settings(
    current: Option<&AudioSettings>,
    subscription_id: &str,
    legacy_boost: bool,
) -> ResolvedAudioSettings {
    let defaults = current.map(|s| &s.defaults);
    let local = current.and_then(|s| s.subscriptions.get(subscription_id));
    let normalize_volume = local
        .and_then(|c| c.normalize_volume)
        .or_else(|| defaults.and_then(|c| c.normalize_volume))
        .unwrap_or(false);
    ResolvedAudioSettings {
        trim_silence: local
            .and_then(|c| c.trim_silence)
            .or_else(|| defaults.and_then(|c| c.trim_silence))
            .unwrap_or(TrimSilence::Off),
        normalize_volume,
        enhance_speech: local
            .and_then(|c| c.enhance_speech)
            .or_else(|| defaults.and_then(|c| c.enhance_speech))
            .unwrap_or(EnhanceSpeech::Off),
        mono_audio: local
            .and_then(|c| c.mono_audio)
            .or_else(|| defaults.and_then(|c| c.mono_audio))
            .unwrap_or(false),
        volume_boost: legacy_boost && !normalize_volume,
    }
}

fn trash_cutoff(state: &State, at: i64) -> i64 {
    // A valid day count can exceed i64 in milliseconds. All deletion times are nonnegative.
    at.saturating_sub(state.trash_days_or_default().saturating_mul(DAY_MILLIS))
}

pub fn available_trash(state: &State, at: i64) -> Vec<TrashedPlaylist> {
    let cutoff = trash_cutoff(state, at);
    state
        .trash_slice()
        .iter()
        .filter(|t| t.deleted_at >= cutoff)
        .cloned()
        .collect()
}

fn purge_trash(state: &mut State, at: i64) {
    let cutoff = trash_cutoff(state, at);
    let Some(trash) = state.trash.as_mut() else {
        return;
    };
    trash.retain(|t| t.deleted_at >= cutoff);
}

fn set_episode_state(
    episode_states: &mut BTreeMap<String, EpisodeState>,
    episode_id: &str,
    played_patch: Option<Option<Played>>,
    starred_patch: Option<bool>,
) {
    let current = episode_states.get(episode_id);
    let played = match played_patch {
        Some(p) => p,
        None => current.and_then(|c| c.played.clone()),
    };
    let starred = starred_patch.unwrap_or_else(|| current.is_some_and(|c| c.starred));
    if played.is_none() && !starred {
        episode_states.remove(episode_id);
    } else {
        episode_states.insert(
            episode_id.to_string(),
            EpisodeState {
                episode_id: episode_id.to_string(),
                played,
                starred,
            },
        );
    }
}

fn mark_played(
    state: &mut State,
    episode_id: &str,
    source: PlayedSource,
    at: i64,
    finish: playlist::Finish,
) {
    for p in &mut state.playlists {
        let here = match &source {
            PlayedSource::Playback { playlist_id } => (playlist_id == &p.id).then_some(finish),
            PlayedSource::User {} => {
                if p.entries.iter().any(|e| e.episode_id == episode_id) {
                    playlist::record_edit_of(p, PlaylistEditKind::MarkedPlayed, episode_id, at);
                }
                None
            }
        };
        playlist::on_played_in(p, episode_id, here, at);
    }
    set_episode_state(
        &mut state.episode_states,
        episode_id,
        Some(Some(Played { at, source })),
        None,
    );
}

/// Applies one change at timestamp `at`.
pub fn apply(state: &State, change: &Change, at: i64) -> State {
    let mut next = state.clone();
    apply_in_place(&mut next, change, at);
    next
}

pub(crate) fn apply_in_place(state: &mut State, change: &Change, at: i64) {
    apply_change_in_place(state, change, at);
    purge_trash(state, at);
}

fn apply_change_in_place(state: &mut State, change: &Change, at: i64) {
    match change {
        Change::AddEntry {
            playlist_id,
            episode_id,
            placement,
        } => {
            if let Some(p) = state.playlists.iter_mut().find(|p| p.id == *playlist_id)
                && playlist::add_entry_to(p, episode_id, *placement, at)
            {
                playlist::record_edit_of(p, PlaylistEditKind::Added, episode_id, at);
            }
        }
        Change::MoveEntry {
            playlist_id,
            episode_id,
            after,
        } => {
            if let Some(p) = state.playlists.iter_mut().find(|p| p.id == *playlist_id)
                && playlist::move_entry_in(p, episode_id, after.as_deref())
            {
                playlist::record_edit_of(p, PlaylistEditKind::Moved, episode_id, at);
            }
        }
        Change::RemoveEntry {
            playlist_id,
            episode_id,
        } => {
            if let Some(p) = state.playlists.iter_mut().find(|p| p.id == *playlist_id)
                && playlist::remove_entry_from(p, episode_id)
            {
                playlist::record_edit_of(p, PlaylistEditKind::Removed, episode_id, at);
            }
        }
        Change::SetCursor {
            playlist_id,
            episode_id,
        } => {
            if let Some(p) = state.playlists.iter_mut().find(|p| p.id == *playlist_id) {
                playlist::set_cursor_of(p, episode_id.as_deref());
            }
        }
        Change::CreatePlaylist {
            playlist_id,
            name,
            clear_on_played,
        } => {
            if !state.playlists.iter().any(|p| p.id == *playlist_id) {
                state.playlists.push(Playlist {
                    id: playlist_id.clone(),
                    name: name.clone(),
                    is_default: false,
                    clear_on_played: *clear_on_played,
                    entries: Vec::new(),
                    cursor: None,
                    rewind_history: false,
                    history: Vec::new(),
                    timeline: Vec::new(),
                    edits: None,
                });
            }
        }
        Change::RenamePlaylist { playlist_id, name } => {
            if let Some(p) = state.playlists.iter_mut().find(|p| p.id == *playlist_id)
                && !p.is_default
            {
                p.name = name.clone();
            }
        }
        Change::SetClearOnPlayed {
            playlist_id,
            clear_on_played,
        } => {
            if let Some(p) = state.playlists.iter_mut().find(|p| p.id == *playlist_id) {
                p.clear_on_played = *clear_on_played;
            }
        }
        Change::DeletePlaylist { playlist_id } => {
            let Some(idx) = state.playlists.iter().position(|p| p.id == *playlist_id) else {
                return;
            };
            if state.playlists[idx].is_default {
                return;
            }
            let playlist = state.playlists.remove(idx);
            if state.active_playlist_id == *playlist_id {
                state.active_playlist_id = DEFAULT_PLAYLIST_ID.into();
            }
            let trash = state.trash.get_or_insert_default();
            trash.retain(|t| t.playlist.id != *playlist_id);
            trash.push(TrashedPlaylist {
                playlist,
                deleted_at: at,
            });
        }
        Change::RestorePlaylist { playlist_id } => {
            let cutoff = trash_cutoff(state, at);
            let Some(trash) = state.trash.as_mut() else {
                return;
            };
            let Some(idx) = trash.iter().position(|t| t.playlist.id == *playlist_id) else {
                return;
            };
            if trash[idx].deleted_at < cutoff
                || state.playlists.iter().any(|p| p.id == *playlist_id)
            {
                return;
            }
            let restored = trash.remove(idx);
            state.playlists.push(restored.playlist);
        }
        Change::PurgePlaylist { playlist_id } => {
            if let Some(trash) = state.trash.as_mut() {
                trash.retain(|t| t.playlist.id != *playlist_id);
            }
        }
        Change::SetTrashDays { days } => {
            state.trash_days = Some(*days);
        }
        Change::SetFeedRefreshInterval { minutes } => {
            state.feed_refresh_minutes = Some(*minutes);
        }
        Change::SetActivePlaylist { playlist_id } => {
            if state.playlists.iter().any(|p| p.id == *playlist_id) {
                state.active_playlist_id = playlist_id.clone();
            }
        }
        Change::SetStar {
            episode_id,
            starred,
        } => {
            set_episode_state(&mut state.episode_states, episode_id, None, Some(*starred));
        }
        Change::MarkPlayed { episode_id, source } => {
            mark_played(
                state,
                episode_id,
                source.clone(),
                at,
                playlist::Finish::Legacy,
            );
        }
        Change::FinishEntry {
            episode_id,
            playlist_id,
        } => {
            let source = PlayedSource::Playback {
                playlist_id: playlist_id.clone(),
            };
            mark_played(state, episode_id, source, at, playlist::Finish::Entry);
        }
        Change::MarkUnplayed { episode_id } => {
            set_episode_state(&mut state.episode_states, episode_id, Some(None), None);
        }
        Change::SaveView { view } => {
            if let Some(existing) = state.views.iter_mut().find(|v| v.id == view.id) {
                *existing = view.clone();
            } else {
                state.views.push(view.clone());
            }
        }
        Change::DeleteView { view_id } => {
            state.views.retain(|v| v.id != *view_id);
        }
        Change::SetDownloadRule { rule } => {
            let previous = state.download_rules.iter().find(|r| {
                r.subscription_id == rule.subscription_id && r.device_id == rule.device_id
            });
            let since = match rule.mode {
                DownloadMode::AllNew => match previous {
                    Some(prev) if prev.mode == DownloadMode::AllNew => prev.since,
                    _ => Some(at),
                },
                DownloadMode::Never | DownloadMode::OnEntry => None,
            };
            let next_rule = DownloadRule {
                subscription_id: rule.subscription_id.clone(),
                device_id: rule.device_id.clone(),
                mode: rule.mode,
                keep_at_most: rule.keep_at_most,
                since,
            };
            state.download_rules.retain(|r| {
                !(r.subscription_id == rule.subscription_id && r.device_id == rule.device_id)
            });
            state.download_rules.push(next_rule);
        }
        Change::SetAudioSettings {
            subscription_id,
            settings,
        } => {
            state.audio_settings = Some(update_audio_settings(
                state.audio_settings.as_ref(),
                subscription_id.as_deref(),
                settings.clone(),
            ));
        }
        Change::SetPlayChoices { choices, if_unset } => {
            let current = state.play_choices.take();
            state.play_choices = play_choices::update(current, choices, *if_unset);
        }
        Change::SetPlaybackSettings { settings } => {
            state.playback_settings = settings.clone();
        }
        Change::RecordListening { amounts } => {
            if !amounts.is_empty() {
                listening::add_in_place(state.listening_log.get_or_insert_default(), amounts);
            }
        }
        Change::ReportPosition {
            playlist_id,
            episode_id,
            position,
            listened_at,
            listening,
        } => {
            if let Some(amounts) = listening
                && !amounts.is_empty()
            {
                listening::add_in_place(state.listening_log.get_or_insert_default(), amounts);
            }
            if let Some(p) = state.playlists.iter_mut().find(|p| p.id == *playlist_id) {
                let Some(entry_index) = p.entries.iter().position(|e| e.episode_id == *episode_id)
                else {
                    return;
                };
                let entry = &mut p.entries[entry_index];
                if *listened_at >= entry.position_at {
                    entry.position = *position;
                    entry.position_at = *listened_at;
                }
                playlist::record_timeline_of(p, episode_id, *position, *listened_at);
            }
        }
        Change::Rewind { playlist_id, to } => {
            rewind_in_place(state, playlist_id, *to, at);
        }
        // Server-only intentions that require the full catalogue table.
        Change::MarkSubscriptionPlayed { .. } | Change::SetSubscriptionOverrides { .. } => {}
    }
}

fn rewind_in_place(state: &mut State, playlist_id: &str, to: i64, at: i64) {
    let Some(playlist_index) = state.playlists.iter().position(|p| p.id == playlist_id) else {
        return;
    };
    let Some(point) = playlist::point_at(&state.playlists[playlist_index], to).cloned() else {
        return;
    };

    let finished: Vec<_> = state.playlists[playlist_index]
        .history
        .iter()
        .filter(|h| h.finished_at > to)
        .cloned()
        .rev()
        .collect();

    for item in &finished {
        if let Some(played) = state
            .episode_states
            .get(&item.episode_id)
            .and_then(|s| s.played.as_ref())
        {
            let by_this_playback = matches!(
                &played.source,
                PlayedSource::Playback { playlist_id: pid } if pid == playlist_id
            );
            if by_this_playback && played.at > to {
                set_episode_state(
                    &mut state.episode_states,
                    &item.episode_id,
                    Some(None),
                    None,
                );
            }
        }
    }

    let playlist = &mut state.playlists[playlist_index];
    let entries = &mut playlist.entries;
    let mut present: HashSet<String> = entries.iter().map(|e| e.episode_id.clone()).collect();
    let cursor = playlist.cursor.as_deref();

    let mut restore = |episode_id: &str, followed_by: Option<&str>| {
        if present.contains(episode_id) {
            return;
        }
        let anchor = [followed_by, cursor]
            .into_iter()
            .flatten()
            .find(|id| present.contains(*id))
            .and_then(|id| entries.iter().position(|e| e.episode_id == id))
            .unwrap_or(entries.len());
        entries.insert(
            anchor,
            Entry {
                episode_id: episode_id.to_string(),
                position: 0.0,
                position_at: at,
            },
        );
        present.insert(episode_id.to_string());
    };

    for item in finished.iter().rev() {
        let fb = item.followed_by.as_ref().and_then(|o| o.as_deref());
        restore(&item.episode_id, fb);
    }
    restore(&point.episode_id, None);

    let mut moved_since = HashSet::new();
    let mut earlier_position = HashMap::new();
    for t in &playlist.timeline {
        if t.at > to {
            moved_since.insert(t.episode_id.as_str());
        } else {
            earlier_position.insert(t.episode_id.as_str(), t.position);
        }
    }

    for entry in entries {
        if entry.episode_id == point.episode_id {
            entry.position = point.position;
            entry.position_at = at;
        } else if moved_since.contains(entry.episode_id.as_str()) {
            entry.position = earlier_position
                .get(entry.episode_id.as_str())
                .copied()
                .unwrap_or(0.0);
            entry.position_at = at;
        }
    }

    playlist.cursor = Some(point.episode_id);
    playlist.history.retain(|h| h.finished_at <= to);
}

#[derive(Debug, Clone)]
pub struct Replayed {
    pub state: State,
    pub applied: HashSet<String>,
}

/// Replay operations in order, skipping any already in `applied`.
pub fn apply_operations(
    state: &State,
    operations: &[Operation],
    applied: Option<&HashSet<String>>,
) -> Replayed {
    let mut seen: HashSet<String> = applied.cloned().unwrap_or_default();
    let mut current = state.clone();
    for op in operations {
        if !seen.insert(op.id.clone()) {
            continue;
        }
        apply_in_place(&mut current, &op.change, op.recorded_at);
    }
    Replayed {
        state: current,
        applied: seen,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::types::{HISTORY_LIMIT, Placement};

    #[test]
    fn a_queued_legacy_finish_cannot_erase_the_first_v14_finish_at_the_limit()
    -> serde_json::Result<()> {
        let mut state = State::default();
        let playlist_id = String::from(DEFAULT_PLAYLIST_ID);
        let episode_id = String::from("ep_repeated");
        state.playlists[0].clear_on_played = false;
        let add = Change::AddEntry {
            episode_id: episode_id.clone(),
            playlist_id: playlist_id.clone(),
            placement: Placement::Last,
        };
        apply_in_place(&mut state, &add, 0);
        assert!(
            serde_json::json!(&state.playlists[0])
                .get("rewindHistory")
                .is_none()
        );
        let finish = Change::FinishEntry {
            episode_id: episode_id.clone(),
            playlist_id: playlist_id.clone(),
        };
        apply_in_place(&mut state, &finish, 1);
        let legacy = Change::MarkPlayed {
            episode_id,
            source: PlayedSource::Playback { playlist_id },
        };
        for at in (2..).take(HISTORY_LIMIT - 1) {
            apply_in_place(&mut state, &legacy, at);
        }
        let snapshot = serde_json::json!(&state);
        assert_eq!(snapshot["playlists"][0]["rewindHistory"], true);
        let mut restored: State = serde_json::from_value(snapshot)?;
        apply_in_place(&mut restored, &legacy, 501);
        assert_eq!(restored.playlists[0].history.len(), HISTORY_LIMIT + 1);
        assert_eq!(restored.playlists[0].history[HISTORY_LIMIT].finished_at, 1);
        Ok(())
    }

    #[test]
    fn old_finishes_obey_their_cap_but_do_not_truncate_extended_history() {
        let playlist_id = String::from(DEFAULT_PLAYLIST_ID);
        let mut state = State::default();
        state.playlists[0].clear_on_played = false;
        let episode_id = String::from("ep_repeat");
        let add = Change::AddEntry {
            playlist_id: playlist_id.clone(),
            episode_id: episode_id.clone(),
            placement: Placement::Last,
        };
        apply_in_place(&mut state, &add, 0);
        let legacy = Change::MarkPlayed {
            episode_id: episode_id.clone(),
            source: PlayedSource::Playback {
                playlist_id: playlist_id.clone(),
            },
        };
        for at in (0..).take(HISTORY_LIMIT + 1) {
            apply_in_place(&mut state, &legacy, at);
        }
        assert_eq!(state.playlists[0].history.len(), HISTORY_LIMIT);
        let finish = Change::FinishEntry {
            playlist_id: playlist_id.clone(),
            episode_id: episode_id.clone(),
        };
        let newest = playlist::TIMELINE_RETENTION_MILLIS + 1;
        apply_in_place(&mut state, &finish, newest);
        apply_in_place(&mut state, &legacy, 0);
        let history = &state.playlists[0].history;
        assert_eq!(history.len(), HISTORY_LIMIT + 2);
        assert_eq!(history.last().map(|h| h.finished_at), Some(1));
        let position = Change::ReportPosition {
            playlist_id,
            episode_id,
            position: 5.0,
            listened_at: newest + 1,
            listening: None,
        };
        apply_in_place(&mut state, &position, newest + 1);
        let history = &state.playlists[0].history;
        assert_eq!(history.len(), HISTORY_LIMIT + 1);
        assert_eq!(history.last().map(|h| h.finished_at), Some(2));
        assert_eq!(history[0].finished_at, 0);
    }

    #[test]
    fn large_trash_retention_keeps_deleted_playlists_visible_and_restorable() {
        let now = 1_800_000_000_000;
        let created = apply(
            &State::default(),
            &Change::CreatePlaylist {
                playlist_id: "morning".into(),
                name: "Morning".into(),
                clear_on_played: true,
            },
            now,
        );
        let deleted = apply(
            &created,
            &Change::DeletePlaylist {
                playlist_id: "morning".into(),
            },
            now + 1,
        );
        for days in [120_000_000_000, 9_007_199_254_740_991] {
            let retained = apply(&deleted, &Change::SetTrashDays { days }, now + 2);
            assert_eq!(retained.trash_days, Some(days));
            assert_eq!(retained.trash, deleted.trash);
            assert_eq!(available_trash(&retained, now + 3), deleted.trash_slice());
            let restored = apply(
                &retained,
                &Change::RestorePlaylist {
                    playlist_id: "morning".into(),
                },
                now + 4,
            );
            assert_eq!(restored.playlists, created.playlists);
            assert!(restored.trash_slice().is_empty());
        }
    }
}
