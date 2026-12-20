//! Pure Playlist, Played, and Listening Timeline rules.

use super::types::{
    DEFAULT_PLAYED_THRESHOLD, Entry, HISTORY_LIMIT, HistoryItem, Placement, Playlist, PlaylistEdit,
    PlaylistEditKind, TimelinePoint,
};

pub const TIMELINE_RETENTION_MILLIS: i64 = 30 * 24 * 60 * 60 * 1000;
pub const TIMELINE_SPACING_MILLIS: i64 = 60 * 1000;
pub const TIMELINE_EDIT_LIMIT: usize = 300;

fn index_of(entries: &[Entry], episode_id: &str) -> Option<usize> {
    entries.iter().position(|e| e.episode_id == episode_id)
}

/// Returns `(next_playlist, changed)`.
pub fn add_entry(
    playlist: &Playlist,
    episode_id: &str,
    placement: Placement,
    at: i64,
) -> (Playlist, bool) {
    if placement == Placement::Now && playlist.cursor.as_deref() == Some(episode_id) {
        return (playlist.clone(), false);
    }

    let old_index = index_of(&playlist.entries, episode_id);
    let entry = old_index
        .map(|i| playlist.entries[i].clone())
        .unwrap_or_else(|| Entry {
            episode_id: episode_id.into(),
            position: 0.0,
            position_at: at,
        });

    let mut cursor = playlist.cursor.clone();
    if cursor.as_deref() == Some(episode_id) {
        cursor = old_index
            .and_then(|i| playlist.entries.get(i + 1))
            .map(|e| e.episode_id.clone());
    }

    let mut rest: Vec<Entry> = playlist
        .entries
        .iter()
        .filter(|e| e.episode_id != episode_id)
        .cloned()
        .collect();

    let cursor_index = cursor.as_deref().and_then(|c| index_of(&rest, c));

    let (entries, next_cursor) = match cursor_index {
        None => {
            rest.push(entry);
            (rest, Some(episode_id.to_string()))
        }
        Some(ci) => match placement {
            Placement::Now => {
                rest.insert(ci, entry);
                (rest, Some(episode_id.to_string()))
            }
            Placement::Next => {
                rest.insert(ci + 1, entry);
                (rest, cursor)
            }
            Placement::Last => {
                rest.push(entry);
                (rest, cursor)
            }
        },
    };

    let mut next = playlist.clone();
    next.entries = entries;
    next.cursor = next_cursor;
    (next, true)
}

/// Returns `(next_playlist, changed)`.
pub fn move_entry(playlist: &Playlist, episode_id: &str, after: Option<&str>) -> (Playlist, bool) {
    let Some(old_index) = index_of(&playlist.entries, episode_id) else {
        return (playlist.clone(), false);
    };
    if after == Some(episode_id) {
        return (playlist.clone(), false);
    }
    let entry = playlist.entries[old_index].clone();
    let mut rest: Vec<Entry> = playlist
        .entries
        .iter()
        .filter(|e| e.episode_id != episode_id)
        .cloned()
        .collect();

    match after {
        None => {
            rest.insert(0, entry);
        }
        Some(anchor) => {
            let Some(after_index) = index_of(&rest, anchor) else {
                return (playlist.clone(), false);
            };
            rest.insert(after_index + 1, entry);
        }
    }

    let mut next = playlist.clone();
    next.entries = rest;
    (next, true)
}

/// Returns `(next_playlist, changed)`.
pub fn remove_entry(playlist: &Playlist, episode_id: &str) -> (Playlist, bool) {
    let Some(index) = index_of(&playlist.entries, episode_id) else {
        return (playlist.clone(), false);
    };
    let cursor = if playlist.cursor.as_deref() == Some(episode_id) {
        playlist
            .entries
            .get(index + 1)
            .map(|e| e.episode_id.clone())
    } else {
        playlist.cursor.clone()
    };
    let entries = playlist
        .entries
        .iter()
        .filter(|e| e.episode_id != episode_id)
        .cloned()
        .collect();
    let mut next = playlist.clone();
    next.entries = entries;
    next.cursor = cursor;
    (next, true)
}

pub fn set_cursor(playlist: &Playlist, episode_id: Option<&str>) -> (Playlist, bool) {
    if let Some(id) = episode_id
        && index_of(&playlist.entries, id).is_none()
    {
        return (playlist.clone(), false);
    }
    let mut next = playlist.clone();
    next.cursor = episode_id.map(str::to_string);
    (next, true)
}

pub fn is_finished(position: f64, duration: Option<f64>, threshold: Option<f64>) -> bool {
    let Some(duration) = duration else {
        return false;
    };
    position >= (duration - threshold.unwrap_or(DEFAULT_PLAYED_THRESHOLD)).max(0.0)
}

/// Returns `(next_playlist, changed)`.
pub fn on_played(
    playlist: &Playlist,
    episode_id: &str,
    finished_here: bool,
    at: i64,
) -> (Playlist, bool) {
    let Some(index) = index_of(&playlist.entries, episode_id) else {
        return (playlist.clone(), false);
    };
    let mut next = playlist.clone();
    let mut changed = false;
    if finished_here {
        let followed_by = playlist
            .entries
            .get(index + 1)
            .map(|e| e.episode_id.clone());
        let mut history = Vec::with_capacity((playlist.history.len() + 1).min(HISTORY_LIMIT));
        history.push(HistoryItem {
            episode_id: episode_id.into(),
            finished_at: at,
            followed_by: Some(followed_by),
        });
        for item in playlist.history.iter().take(HISTORY_LIMIT - 1) {
            history.push(item.clone());
        }
        next.history = history;
        changed = true;
        if !playlist.clear_on_played {
            for entry in &mut next.entries {
                if entry.episode_id == episode_id {
                    entry.position = 0.0;
                    entry.position_at = at;
                }
            }
            if next.cursor.as_deref() == Some(episode_id) {
                next.cursor = next.entries.get(index + 1).map(|e| e.episode_id.clone());
            }
        }
    }
    if playlist.clear_on_played {
        let (removed, removed_changed) = remove_entry(&next, episode_id);
        (removed, changed || removed_changed)
    } else {
        (next, changed)
    }
}

pub fn record_timeline(playlist: &Playlist, episode_id: &str, position: f64, at: i64) -> Playlist {
    let existing = &playlist.timeline;
    if existing.is_empty() {
        let mut next = playlist.clone();
        next.timeline = vec![TimelinePoint {
            at,
            episode_id: episode_id.into(),
            position,
        }];
        return next;
    }

    let sorted = existing.windows(2).all(|w| w[1].at >= w[0].at);
    let last_at = existing[existing.len() - 1].at;

    if sorted && at >= last_at {
        let min_spacing_at = at - TIMELINE_SPACING_MILLIS;
        for t in existing.iter().rev() {
            if t.at <= min_spacing_at {
                break;
            }
            if t.episode_id == episode_id {
                return playlist.clone();
            }
        }
        let cutoff = at - TIMELINE_RETENTION_MILLIS;
        let first_keep = existing
            .iter()
            .position(|t| t.at >= cutoff)
            .unwrap_or(existing.len());
        let mut timeline = existing[first_keep..].to_vec();
        timeline.push(TimelinePoint {
            at,
            episode_id: episode_id.into(),
            position,
        });
        let mut next = playlist.clone();
        next.timeline = timeline;
        return next;
    }

    let newest = existing.iter().map(|t| t.at).fold(at, i64::max);
    let cutoff = newest - TIMELINE_RETENTION_MILLIS;
    if at < cutoff {
        return playlist.clone();
    }
    if existing
        .iter()
        .any(|t| t.episode_id == episode_id && (t.at - at).abs() < TIMELINE_SPACING_MILLIS)
    {
        return playlist.clone();
    }

    let point = TimelinePoint {
        at,
        episode_id: episode_id.into(),
        position,
    };
    let mut timeline = Vec::with_capacity(existing.len() + 1);
    if sorted {
        let mut inserted = false;
        for t in existing {
            if t.at < cutoff {
                continue;
            }
            if !inserted && at < t.at {
                timeline.push(point.clone());
                inserted = true;
            }
            timeline.push(t.clone());
        }
        if !inserted {
            timeline.push(point);
        }
    } else {
        for t in existing {
            if t.at >= cutoff {
                timeline.push(t.clone());
            }
        }
        timeline.push(point);
        timeline.sort_by_key(|t| t.at);
    }

    let mut next = playlist.clone();
    next.timeline = timeline;
    next
}

pub fn point_at(playlist: &Playlist, to: i64) -> Option<&TimelinePoint> {
    playlist.timeline.iter().rev().find(|t| t.at <= to)
}

pub fn record_edit(
    playlist: &Playlist,
    kind: PlaylistEditKind,
    episode_id: &str,
    at: i64,
) -> Playlist {
    let existing = playlist.edits.as_deref().unwrap_or(&[]);
    let edit = PlaylistEdit {
        at,
        kind,
        episode_id: episode_id.into(),
    };
    let cutoff = at - TIMELINE_RETENTION_MILLIS;
    let edits = if existing.is_empty() {
        vec![edit]
    } else {
        let sorted = existing.windows(2).all(|w| w[1].at >= w[0].at);
        if sorted && at >= existing[existing.len() - 1].at {
            let mut first_keep = existing
                .iter()
                .position(|e| e.at >= cutoff)
                .unwrap_or(existing.len());
            let total = existing.len() - first_keep + 1;
            if total > TIMELINE_EDIT_LIMIT {
                first_keep += total - TIMELINE_EDIT_LIMIT;
            }
            let mut list = existing[first_keep..].to_vec();
            list.push(edit);
            list
        } else {
            let mut list: Vec<PlaylistEdit> = existing
                .iter()
                .filter(|e| e.at >= cutoff)
                .cloned()
                .collect();
            list.push(edit);
            list.sort_by_key(|e| e.at);
            if list.len() > TIMELINE_EDIT_LIMIT {
                list = list.split_off(list.len() - TIMELINE_EDIT_LIMIT);
            }
            list
        }
    };
    let mut next = playlist.clone();
    next.edits = Some(edits);
    next
}
