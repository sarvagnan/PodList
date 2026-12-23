//! Undo/redo edit stacks, Playlist naming helpers, and protocol-level inverses (`EditHistory.swift`).

use super::playlist;
use super::reducer;
use super::types::{
    Change, DEFAULT_TRASH_DAYS, DownloadMode, DownloadRule, Placement, Playlist, State,
};
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub struct EditHistory<Step> {
    past: Vec<Step>,
    future: Vec<Step>,
    group: Option<String>,
}

impl<Step> Default for EditHistory<Step> {
    fn default() -> Self {
        Self {
            past: Vec::new(),
            future: Vec::new(),
            group: None,
        }
    }
}

impl<Step> EditHistory<Step> {
    pub fn undo_step(&self) -> Option<&Step> {
        self.past.last()
    }

    pub fn redo_step(&self) -> Option<&Step> {
        self.future.last()
    }

    /// Undo and redo stack sizes, so a caller can tell whether a reverse ran.
    pub fn depth(&self) -> (usize, usize) {
        (self.past.len(), self.future.len())
    }

    pub fn record(&mut self, step: Step, typing_group: Option<&str>) {
        let same_group = typing_group.is_some()
            && self.group.as_deref() == typing_group
            && !self.past.is_empty();
        if !same_group {
            self.past.push(step);
        }
        self.group = typing_group.map(str::to_string);
        self.future.clear();
    }

    pub fn end_typing(&mut self) {
        self.group = None;
    }

    pub fn clear(&mut self) {
        self.past.clear();
        self.future.clear();
        self.end_typing();
    }

    pub fn contains(&self, predicate: impl Fn(&Step) -> bool) -> bool {
        self.past.iter().any(&predicate) || self.future.iter().any(&predicate)
    }

    pub fn remove_all(&mut self, predicate: impl Fn(&Step) -> bool) {
        self.past.retain(|s| !predicate(s));
        self.future.retain(|s| !predicate(s));
        self.end_typing();
    }

    /// Change every step, and drop those for which this is false.
    pub fn retain_mut(&mut self, mut keep: impl FnMut(&mut Step) -> bool) {
        self.past.retain_mut(&mut keep);
        self.future.retain_mut(&mut keep);
        self.end_typing();
    }

    pub fn complete_reverse(&mut self, inverse: Step, redo: bool) {
        if redo {
            if self.future.pop().is_some() {
                self.past.push(inverse);
            }
        } else if self.past.pop().is_some() {
            self.future.push(inverse);
        }
        self.end_typing();
    }
}

pub fn playlist_name_matches(left: &str, right: &str) -> bool {
    left.trim().eq_ignore_ascii_case(right.trim())
        || left.trim().to_lowercase() == right.trim().to_lowercase()
}

pub fn playlist_name_problem(
    name: &str,
    playlists: &[Playlist],
    excluding: Option<&str>,
) -> Option<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Some("Enter a Playlist name.".into());
    }
    if let Some(taken) = playlists
        .iter()
        .find(|p| excluding != Some(p.id.as_str()) && playlist_name_matches(&p.name, trimmed))
    {
        return Some(format!(
            "A Playlist named \u{201C}{}\u{201D} already exists.",
            taken.name
        ));
    }
    None
}

pub fn next_free_playlist_name(base: &str, playlists: &[Playlist]) -> String {
    let trimmed = base.trim();
    if !playlists
        .iter()
        .any(|p| playlist_name_matches(&p.name, trimmed))
    {
        return trimmed.to_string();
    }
    let mut suffix = 2usize;
    loop {
        let candidate = format!("{trimmed} {suffix}");
        if !playlists
            .iter()
            .any(|p| playlist_name_matches(&p.name, &candidate))
        {
            return candidate;
        }
        suffix += 1;
    }
}

pub fn restore_playlist_changes(state: &State, id: &str, at: i64) -> Vec<Change> {
    let restore = Change::RestorePlaylist {
        playlist_id: id.into(),
    };
    if state.playlists.iter().any(|p| p.id == id) {
        return vec![restore];
    }
    let Some(trashed) = reducer::available_trash(state, at)
        .into_iter()
        .find(|t| t.playlist.id == id)
    else {
        return vec![restore];
    };
    let name = next_free_playlist_name(&trashed.playlist.name, &state.playlists);
    if name == trashed.playlist.name {
        vec![restore]
    } else {
        vec![
            restore,
            Change::RenamePlaylist {
                playlist_id: id.into(),
                name,
            },
        ]
    }
}

pub fn add_many_changes(ids: &[String], playlist: &Playlist, placement: Placement) -> Vec<Change> {
    let mut seen = HashSet::new();
    let unique: Vec<String> = ids
        .iter()
        .filter(|id| seen.insert((*id).clone()))
        .cloned()
        .collect();
    let has_cursor = playlist
        .cursor
        .as_deref()
        .is_some_and(|c| playlist.entries.iter().any(|e| e.episode_id == c));
    let order: Vec<String> = if placement != Placement::Next {
        unique.clone()
    } else if has_cursor {
        unique.iter().rev().cloned().collect()
    } else {
        let mut o = Vec::with_capacity(unique.len());
        if let Some(first) = unique.first() {
            o.push(first.clone());
        }
        o.extend(unique.iter().skip(1).rev().cloned());
        o
    };

    let mut changes: Vec<Change> = order
        .iter()
        .map(|id| Change::AddEntry {
            playlist_id: playlist.id.clone(),
            episode_id: id.clone(),
            placement,
        })
        .collect();

    let mut result = playlist.clone();
    for id in &order {
        result = playlist::add_entry(&result, id, placement, 0).0;
    }
    let resulting_order: Vec<&str> = result
        .entries
        .iter()
        .filter(|e| seen.contains(&e.episode_id))
        .map(|e| e.episode_id.as_str())
        .collect();
    let wanted_order: Vec<&str> = unique.iter().map(String::as_str).collect();
    if resulting_order != wanted_order
        && let Some(first_idx) = result
            .entries
            .iter()
            .position(|e| seen.contains(&e.episode_id))
    {
        let mut anchor = if first_idx > 0 {
            Some(result.entries[first_idx - 1].episode_id.clone())
        } else {
            None
        };
        for id in &unique {
            changes.push(Change::MoveEntry {
                playlist_id: playlist.id.clone(),
                episode_id: id.clone(),
                after: anchor,
            });
            anchor = Some(id.clone());
        }
    }

    if placement == Placement::Now
        && let Some(first) = unique.first()
    {
        changes.push(Change::SetCursor {
            playlist_id: playlist.id.clone(),
            episode_id: Some(first.clone()),
        });
    }
    changes
}

pub fn undo_add_changes(before: &Playlist, ids: &[String]) -> Vec<Change> {
    let id_set: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let existing: HashSet<&str> = before
        .entries
        .iter()
        .map(|e| e.episode_id.as_str())
        .collect();
    let mut changes: Vec<Change> = ids
        .iter()
        .filter(|id| !existing.contains(id.as_str()))
        .map(|id| Change::RemoveEntry {
            playlist_id: before.id.clone(),
            episode_id: id.clone(),
        })
        .collect();

    for (idx, entry) in before.entries.iter().enumerate() {
        if id_set.contains(entry.episode_id.as_str()) {
            changes.push(Change::MoveEntry {
                playlist_id: before.id.clone(),
                episode_id: entry.episode_id.clone(),
                after: (idx > 0).then(|| before.entries[idx - 1].episode_id.clone()),
            });
        }
    }
    changes.push(Change::SetCursor {
        playlist_id: before.id.clone(),
        episode_id: before.cursor.clone(),
    });
    changes
}

pub fn undo_played_changes(before: &State, ids: &[String], at: i64) -> Vec<Change> {
    let id_set: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let mut changes: Vec<Change> = ids
        .iter()
        .map(|id| {
            match before
                .episode_states
                .get(id)
                .and_then(|s| s.played.as_ref())
            {
                Some(played) => Change::MarkPlayed {
                    episode_id: id.clone(),
                    source: played.source.clone(),
                },
                None => Change::MarkUnplayed {
                    episode_id: id.clone(),
                },
            }
        })
        .collect();

    for playlist in &before.playlists {
        for (idx, entry) in playlist.entries.iter().enumerate() {
            if id_set.contains(entry.episode_id.as_str()) {
                changes.push(Change::AddEntry {
                    playlist_id: playlist.id.clone(),
                    episode_id: entry.episode_id.clone(),
                    placement: Placement::Last,
                });
                changes.push(Change::MoveEntry {
                    playlist_id: playlist.id.clone(),
                    episode_id: entry.episode_id.clone(),
                    after: (idx > 0).then(|| playlist.entries[idx - 1].episode_id.clone()),
                });
                changes.push(Change::ReportPosition {
                    playlist_id: playlist.id.clone(),
                    episode_id: entry.episode_id.clone(),
                    position: entry.position,
                    listened_at: at,
                    listening: None,
                });
            }
        }
        if let Some(cursor) = playlist.cursor.as_deref()
            && id_set.contains(cursor)
        {
            changes.push(Change::SetCursor {
                playlist_id: playlist.id.clone(),
                episode_id: Some(cursor.to_string()),
            });
        }
    }
    changes
}

pub fn can_move_selection(ids: &HashSet<String>, playlist: &Playlist, down: bool) -> bool {
    playlist.entries.windows(2).any(|pair| {
        let first_sel = ids.contains(&pair[0].episode_id);
        let second_sel = ids.contains(&pair[1].episode_id);
        if down {
            first_sel && !second_sel
        } else {
            !first_sel && second_sel
        }
    })
}

pub fn move_selection_to_boundary(
    ids: &HashSet<String>,
    playlist: &Playlist,
    boundary: usize,
) -> Vec<Change> {
    let selected: Vec<&str> = playlist
        .entries
        .iter()
        .filter(|e| ids.contains(&e.episode_id))
        .map(|e| e.episode_id.as_str())
        .collect();
    let clamped = boundary.min(playlist.entries.len());
    let mut anchor = playlist.entries[..clamped]
        .iter()
        .rev()
        .find(|e| !ids.contains(&e.episode_id))
        .map(|e| e.episode_id.clone());
    let mut changes = Vec::with_capacity(selected.len());
    for id in selected {
        changes.push(Change::MoveEntry {
            playlist_id: playlist.id.clone(),
            episode_id: id.to_string(),
            after: anchor,
        });
        anchor = Some(id.to_string());
    }
    changes
}

pub fn inverse_changes(before: &State, change: &Change, at: i64) -> Vec<Change> {
    let find_playlist = |id: &str| before.playlists.iter().find(|p| p.id == id);
    match change {
        Change::SetStar { episode_id, .. } => vec![Change::SetStar {
            episode_id: episode_id.clone(),
            starred: before
                .episode_states
                .get(episode_id)
                .is_some_and(|s| s.starred),
        }],
        Change::MarkPlayed { episode_id, .. } | Change::MarkUnplayed { episode_id } => {
            undo_played_changes(before, std::slice::from_ref(episode_id), at)
        }
        Change::RenamePlaylist { playlist_id, .. } => find_playlist(playlist_id)
            .map(|p| {
                vec![Change::RenamePlaylist {
                    playlist_id: playlist_id.clone(),
                    name: p.name.clone(),
                }]
            })
            .unwrap_or_default(),
        Change::SetAudioSettings {
            subscription_id, ..
        } => {
            let prev = before
                .audio_settings
                .as_ref()
                .map(|s| match subscription_id.as_deref() {
                    None => s.defaults.clone(),
                    Some(id) => s.subscriptions.get(id).cloned().unwrap_or_default(),
                })
                .unwrap_or_default();
            vec![Change::SetAudioSettings {
                subscription_id: subscription_id.clone(),
                settings: prev,
            }]
        }
        Change::SetPlaybackSettings { .. } => vec![Change::SetPlaybackSettings {
            settings: before.playback_settings.clone(),
        }],
        Change::SetTrashDays { .. } => vec![Change::SetTrashDays {
            days: before.trash_days.unwrap_or(DEFAULT_TRASH_DAYS),
        }],
        Change::SetFeedRefreshInterval { .. } => vec![Change::SetFeedRefreshInterval {
            minutes: before.feed_refresh_minutes_or_default(),
        }],
        Change::SetDownloadRule { rule } => {
            let prev = before
                .download_rules
                .iter()
                .find(|r| {
                    r.subscription_id == rule.subscription_id && r.device_id == rule.device_id
                })
                .cloned()
                .unwrap_or(DownloadRule {
                    subscription_id: rule.subscription_id.clone(),
                    device_id: rule.device_id.clone(),
                    mode: DownloadMode::Never,
                    keep_at_most: None,
                    since: None,
                });
            vec![Change::SetDownloadRule { rule: prev }]
        }
        Change::SaveView { view } => {
            if let Some(prev) = before.views.iter().find(|v| v.id == view.id) {
                vec![Change::SaveView { view: prev.clone() }]
            } else {
                vec![Change::DeleteView {
                    view_id: view.id.clone(),
                }]
            }
        }
        Change::DeleteView { view_id } => before
            .views
            .iter()
            .find(|v| v.id == *view_id)
            .map(|v| vec![Change::SaveView { view: v.clone() }])
            .unwrap_or_default(),
        Change::CreatePlaylist { playlist_id, .. } => vec![Change::DeletePlaylist {
            playlist_id: playlist_id.clone(),
        }],
        Change::DeletePlaylist { playlist_id } => {
            let mut out = vec![Change::RestorePlaylist {
                playlist_id: playlist_id.clone(),
            }];
            if before.active_playlist_id == *playlist_id {
                out.push(Change::SetActivePlaylist {
                    playlist_id: playlist_id.clone(),
                });
            }
            out
        }
        Change::RestorePlaylist { playlist_id } => {
            let original_name = before
                .trash_slice()
                .iter()
                .find(|t| t.playlist.id == *playlist_id)
                .map(|t| t.playlist.name.clone());
            let renamed = restore_playlist_changes(before, playlist_id, at).len() > 1;
            let mut out = Vec::new();
            if renamed && let Some(name) = original_name {
                out.push(Change::RenamePlaylist {
                    playlist_id: playlist_id.clone(),
                    name,
                });
            }
            out.push(Change::DeletePlaylist {
                playlist_id: playlist_id.clone(),
            });
            out
        }
        Change::SetActivePlaylist { .. } => vec![Change::SetActivePlaylist {
            playlist_id: before.active_playlist_id.clone(),
        }],
        Change::SetClearOnPlayed { playlist_id, .. } => find_playlist(playlist_id)
            .map(|p| {
                vec![Change::SetClearOnPlayed {
                    playlist_id: playlist_id.clone(),
                    clear_on_played: p.clear_on_played,
                }]
            })
            .unwrap_or_default(),
        Change::AddEntry {
            playlist_id,
            episode_id,
            ..
        } => find_playlist(playlist_id)
            .map(|p| undo_add_changes(p, std::slice::from_ref(episode_id)))
            .unwrap_or_default(),
        Change::MoveEntry {
            playlist_id,
            episode_id,
            ..
        } => find_playlist(playlist_id)
            .and_then(|p| {
                let idx = p.entries.iter().position(|e| e.episode_id == *episode_id)?;
                Some(vec![Change::MoveEntry {
                    playlist_id: playlist_id.clone(),
                    episode_id: episode_id.clone(),
                    after: (idx > 0).then(|| p.entries[idx - 1].episode_id.clone()),
                }])
            })
            .unwrap_or_default(),
        Change::RemoveEntry {
            playlist_id,
            episode_id,
        } => find_playlist(playlist_id)
            .and_then(|p| {
                let idx = p.entries.iter().position(|e| e.episode_id == *episode_id)?;
                Some(vec![
                    Change::AddEntry {
                        playlist_id: playlist_id.clone(),
                        episode_id: episode_id.clone(),
                        placement: Placement::Last,
                    },
                    Change::MoveEntry {
                        playlist_id: playlist_id.clone(),
                        episode_id: episode_id.clone(),
                        after: (idx > 0).then(|| p.entries[idx - 1].episode_id.clone()),
                    },
                    Change::ReportPosition {
                        playlist_id: playlist_id.clone(),
                        episode_id: episode_id.clone(),
                        position: p.entries[idx].position,
                        listened_at: at,
                        listening: None,
                    },
                    Change::SetCursor {
                        playlist_id: playlist_id.clone(),
                        episode_id: p.cursor.clone(),
                    },
                ])
            })
            .unwrap_or_default(),
        Change::SetCursor { playlist_id, .. } => find_playlist(playlist_id)
            .map(|p| {
                vec![Change::SetCursor {
                    playlist_id: playlist_id.clone(),
                    episode_id: p.cursor.clone(),
                }]
            })
            .unwrap_or_default(),
        Change::ReportPosition {
            playlist_id,
            episode_id,
            ..
        } => find_playlist(playlist_id)
            .and_then(|p| p.entries.iter().find(|e| e.episode_id == *episode_id))
            .map(|e| {
                vec![Change::ReportPosition {
                    playlist_id: playlist_id.clone(),
                    episode_id: episode_id.clone(),
                    position: e.position,
                    listened_at: at,
                    listening: None,
                }]
            })
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}
