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

/// What a rule makes of a Playlist, and whether it changed anything. The rules themselves work in
/// place: a Playlist has a long timeline, and a step can have hundreds of edits.
fn changed(playlist: &Playlist, rule: impl FnOnce(&mut Playlist) -> bool) -> (Playlist, bool) {
    let mut next = playlist.clone();
    let changed = rule(&mut next);
    (next, changed)
}

/// Returns `(next_playlist, changed)`.
pub fn add_entry(
    playlist: &Playlist,
    episode_id: &str,
    placement: Placement,
    at: i64,
) -> (Playlist, bool) {
    changed(playlist, |p| add_entry_to(p, episode_id, placement, at))
}

pub(super) fn add_entry_to(
    playlist: &mut Playlist,
    episode_id: &str,
    placement: Placement,
    at: i64,
) -> bool {
    if placement == Placement::Now && playlist.cursor.as_deref() == Some(episode_id) {
        return false;
    }

    let entries = &mut playlist.entries;
    let old_index = index_of(entries, episode_id);
    if playlist.cursor.as_deref() == Some(episode_id) {
        playlist.cursor = old_index
            .and_then(|i| entries.get(i + 1))
            .map(|e| e.episode_id.clone());
    }
    let entry = take_entry(entries, old_index, episode_id).unwrap_or_else(|| Entry {
        episode_id: episode_id.into(),
        position: 0.0,
        position_at: at,
    });

    let cursor = &mut playlist.cursor;
    let cursor_index = cursor.as_deref().and_then(|c| index_of(entries, c));
    match (cursor_index, placement) {
        (None, _) => {
            entries.push(entry);
            *cursor = Some(episode_id.to_string());
        }
        (Some(ci), Placement::Now) => {
            entries.insert(ci, entry);
            *cursor = Some(episode_id.to_string());
        }
        (Some(ci), Placement::Next) => entries.insert(ci + 1, entry),
        (Some(_), Placement::Last) => entries.push(entry),
    }
    true
}

/// Remove every Entry of this Episode, and return the first one, which is at `index`.
fn take_entry(entries: &mut Vec<Entry>, index: Option<usize>, episode_id: &str) -> Option<Entry> {
    let entry = entries.remove(index?);
    entries.retain(|e| e.episode_id != episode_id);
    Some(entry)
}

/// Returns `(next_playlist, changed)`.
pub fn move_entry(playlist: &Playlist, episode_id: &str, after: Option<&str>) -> (Playlist, bool) {
    changed(playlist, |p| move_entry_in(p, episode_id, after))
}

pub(super) fn move_entry_in(
    playlist: &mut Playlist,
    episode_id: &str,
    after: Option<&str>,
) -> bool {
    let entries = &mut playlist.entries;
    let index = index_of(entries, episode_id);
    if after == Some(episode_id) || after.is_some_and(|after| index_of(entries, after).is_none()) {
        return false;
    }
    let Some(entry) = take_entry(entries, index, episode_id) else {
        return false;
    };
    let to = after.and_then(|after| index_of(entries, after));
    entries.insert(to.map_or(0, |anchor| anchor + 1), entry);
    true
}

/// Returns `(next_playlist, changed)`.
pub fn remove_entry(playlist: &Playlist, episode_id: &str) -> (Playlist, bool) {
    changed(playlist, |p| remove_entry_from(p, episode_id))
}

pub(super) fn remove_entry_from(playlist: &mut Playlist, episode_id: &str) -> bool {
    let entries = &mut playlist.entries;
    let Some(index) = index_of(entries, episode_id) else {
        return false;
    };
    if playlist.cursor.as_deref() == Some(episode_id) {
        playlist.cursor = entries.get(index + 1).map(|e| e.episode_id.clone());
    }
    entries.retain(|e| e.episode_id != episode_id);
    true
}

pub fn set_cursor(playlist: &Playlist, episode_id: Option<&str>) -> (Playlist, bool) {
    changed(playlist, |p| set_cursor_of(p, episode_id))
}

pub(super) fn set_cursor_of(playlist: &mut Playlist, episode_id: Option<&str>) -> bool {
    if let Some(id) = episode_id
        && index_of(&playlist.entries, id).is_none()
    {
        return false;
    }
    playlist.cursor = episode_id.map(str::to_string);
    true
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
    changed(playlist, |p| {
        on_played_in(p, episode_id, finished_here.then_some(Finish::Entry), at)
    })
}

#[derive(Clone, Copy)]
pub(super) enum Finish {
    Legacy,
    Entry,
}

/// The display uses arrival order, but a late finish can be older than its neighbours.
fn retain_history(history: &mut Vec<HistoryItem>, timeline: &[TimelinePoint]) {
    if history.len() <= HISTORY_LIMIT {
        return;
    }
    // A Device's clock can be ahead. Only Timeline points advance the Rewind window.
    let newest = timeline
        .iter()
        .map(|p| p.at)
        .max()
        .or_else(|| history.iter().map(|h| h.finished_at).max())
        .unwrap_or_default();
    let cutoff = newest.saturating_sub(TIMELINE_RETENTION_MILLIS);
    let mut index = 0;
    history.retain(|h| {
        index += 1;
        index <= HISTORY_LIMIT || h.finished_at >= cutoff
    });
}

pub(super) fn on_played_in(
    playlist: &mut Playlist,
    episode_id: &str,
    finish: Option<Finish>,
    at: i64,
) -> bool {
    let entries = &mut playlist.entries;
    let Some(index) = index_of(entries, episode_id) else {
        return false;
    };
    if let Some(finish) = finish {
        let followed_by = entries.get(index + 1).map(|e| e.episode_id.clone());
        playlist.rewind_history |= matches!(finish, Finish::Entry);
        if !playlist.rewind_history {
            playlist.history.truncate(HISTORY_LIMIT - 1);
        }
        playlist.history.insert(
            0,
            HistoryItem {
                episode_id: episode_id.into(),
                finished_at: at,
                followed_by: Some(followed_by.clone()),
            },
        );
        retain_history(&mut playlist.history, &playlist.timeline);
        if !playlist.clear_on_played {
            for entry in entries.iter_mut().filter(|e| e.episode_id == episode_id) {
                entry.position = 0.0;
                entry.position_at = at;
            }
            if playlist.cursor.as_deref() == Some(episode_id) {
                playlist.cursor = followed_by;
            }
        }
    }
    if playlist.clear_on_played {
        remove_entry_from(playlist, episode_id);
        return true;
    }
    finish.is_some()
}

pub fn record_timeline(playlist: &Playlist, episode_id: &str, position: f64, at: i64) -> Playlist {
    let mut next = playlist.clone();
    record_timeline_of(&mut next, episode_id, position, at);
    next
}

pub(super) fn record_timeline_of(
    playlist: &mut Playlist,
    episode_id: &str,
    position: f64,
    at: i64,
) {
    let timeline = &mut playlist.timeline;
    let point = TimelinePoint {
        at,
        episode_id: episode_id.into(),
        position,
    };
    let sorted = timeline.windows(2).all(|w| w[1].at >= w[0].at);
    if sorted && timeline.last().is_none_or(|last| at >= last.at) {
        let min_spacing_at = at - TIMELINE_SPACING_MILLIS;
        let recent = timeline.iter().rev().take_while(|t| t.at > min_spacing_at);
        if recent.into_iter().any(|t| t.episode_id == episode_id) {
            return;
        }
        let cutoff = at - TIMELINE_RETENTION_MILLIS;
        let first_keep = timeline.iter().position(|t| t.at >= cutoff);
        timeline.drain(..first_keep.unwrap_or(timeline.len()));
        timeline.push(point);
        retain_history(&mut playlist.history, timeline);
        return;
    }

    let newest = timeline.iter().map(|t| t.at).fold(at, i64::max);
    let cutoff = newest - TIMELINE_RETENTION_MILLIS;
    if at < cutoff
        || timeline
            .iter()
            .any(|t| t.episode_id == episode_id && (t.at - at).abs() < TIMELINE_SPACING_MILLIS)
    {
        return;
    }
    timeline.retain(|t| t.at >= cutoff);
    if sorted {
        // After those of the same time.
        let to = timeline.partition_point(|t| t.at <= at);
        timeline.insert(to, point);
    } else {
        timeline.push(point);
        timeline.sort_by_key(|t| t.at);
    }
    retain_history(&mut playlist.history, timeline);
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
    let mut next = playlist.clone();
    record_edit_of(&mut next, kind, episode_id, at);
    next
}

pub(super) fn record_edit_of(
    playlist: &mut Playlist,
    kind: PlaylistEditKind,
    episode_id: &str,
    at: i64,
) {
    let edits = playlist.edits.get_or_insert_default();
    let cutoff = at - TIMELINE_RETENTION_MILLIS;
    let sorted = edits.windows(2).all(|w| w[1].at >= w[0].at);
    let last = edits.last().is_none_or(|last| at >= last.at);
    if sorted && last {
        let first_keep = edits.iter().position(|e| e.at >= cutoff);
        edits.drain(..first_keep.unwrap_or(edits.len()));
    } else {
        edits.retain(|e| e.at >= cutoff);
    }
    edits.push(PlaylistEdit {
        at,
        kind,
        episode_id: episode_id.into(),
    });
    if !(sorted && last) {
        edits.sort_by_key(|e| e.at);
    }
    edits.drain(..edits.len().saturating_sub(TIMELINE_EDIT_LIMIT));
}
