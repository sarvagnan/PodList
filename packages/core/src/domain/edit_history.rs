//! Undo/redo edit stacks, Playlist naming helpers, and protocol-level inverses (`EditHistory.swift`).

use super::play_choices::{self, PlayChoices};
use super::playlist;
use super::reducer;
use super::types::{
    Change, DEFAULT_TRASH_DAYS, DownloadMode, DownloadRule, HistoryItem, Placement, PlayedSource,
    Playlist, PlaylistEditKind, State,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub struct EditHistory<Step> {
    past: Vec<Step>,
    future: Vec<Step>,
    group: Option<String>,
    recorded: u64,
}

impl<Step> Default for EditHistory<Step> {
    fn default() -> Self {
        Self {
            past: Vec::new(),
            future: Vec::new(),
            group: None,
            recorded: 0,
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

    /// How many edits were recorded, so work that finishes later can tell whether there has
    /// been another since it started.
    pub fn recorded(&self) -> u64 {
        self.recorded
    }

    pub fn record(&mut self, step: Step, typing_group: Option<&str>) {
        self.recorded += 1;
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

    /// Forget the step that is next to undo, or to redo.
    pub fn drop_step(&mut self, redo: bool) {
        if redo {
            self.future.pop();
        } else {
            self.past.pop();
        }
        self.end_typing();
    }

    /// Forget the latest matching step that can be undone, wherever it is.
    pub fn remove_last(&mut self, predicate: impl Fn(&Step) -> bool) {
        if let Some(index) = self.past.iter().rposition(predicate) {
            self.past.remove(index);
        }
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

/// Where Play puts an Episode. All Devices share the choice (`play_choices`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlayPlacement {
    #[default]
    BeforeCurrent,
    Top,
}

/// What Play records for an Episode that isn't started from a Playlist row. The Episode
/// becomes the Cursor either way. Playing the current Episode again leaves it where it is.
///
/// Record these together, as one step to Undo.
pub fn play_changes(playlist: &Playlist, episode_id: &str, place: PlayPlacement) -> Vec<Change> {
    let mut changes = vec![Change::AddEntry {
        playlist_id: playlist.id.clone(),
        episode_id: episode_id.to_owned(),
        placement: Placement::Now,
    }];
    if place == PlayPlacement::Top && playlist.cursor.as_deref() != Some(episode_id) {
        let added = playlist::add_entry(playlist, episode_id, Placement::Now, 0).0;
        // Moving an Entry that is first already would only add a line to the Listening Timeline.
        if added.entries.first().map(|e| e.episode_id.as_str()) != Some(episode_id) {
            changes.push(Change::MoveEntry {
                playlist_id: playlist.id.clone(),
                episode_id: episode_id.to_owned(),
                after: None,
            });
        }
    }
    changes
}

/// What playing an Episode from its row in a Playlist does to the order. All Devices
/// share the choice (`play_choices`). Play from Here, Up Next, and next and previous
/// always keep the order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlaylistPlay {
    #[default]
    Keep,
    BeforeCurrent,
    Top,
}

/// What playing from a row records, once its Playlist is the Active one: a move if the
/// order changes, then the Cursor. The current Episode never moves, and with no current
/// Episode there is nothing to go before, so the order stays.
///
/// Record these together. Only a move makes this a step to Undo.
pub fn row_play_changes(playlist: &Playlist, episode_id: &str, play: PlaylistPlay) -> Vec<Change> {
    let index = |id: &str| playlist.entries.iter().position(|e| e.episode_id == id);
    let Some(from) = index(episode_id) else {
        return Vec::new();
    };
    if playlist.cursor.as_deref() == Some(episode_id) {
        return Vec::new();
    }
    // Where it goes: right after this Entry, or first when there is none.
    let target = match play {
        PlaylistPlay::Keep => None,
        PlaylistPlay::BeforeCurrent => playlist
            .cursor
            .as_deref()
            .and_then(index)
            .map(|current| current.checked_sub(1)),
        PlaylistPlay::Top => (from > 0).then_some(None),
    };
    let mut changes = Vec::new();
    if let Some(after) = target.filter(|after| *after != Some(from)) {
        changes.push(Change::MoveEntry {
            playlist_id: playlist.id.clone(),
            episode_id: episode_id.to_owned(),
            after: after.map(|i| playlist.entries[i].episode_id.clone()),
        });
    }
    changes.push(Change::SetCursor {
        playlist_id: playlist.id.clone(),
        episode_id: Some(episode_id.to_owned()),
    });
    changes
}

pub fn add_many_changes(ids: &[String], playlist: &Playlist, placement: Placement) -> Vec<Change> {
    let mut seen = HashSet::new();
    let unique: Vec<&str> = ids
        .iter()
        .map(String::as_str)
        .filter(|&id| seen.insert(id))
        .collect();
    if unique.is_empty() {
        return Vec::new();
    }

    let mut order = unique.clone();
    let check_order = match placement {
        // Last always appends, even when it takes an existing Entry out first.
        Placement::Last => false,
        Placement::Next if unique.len() == 1 => false,
        Placement::Next => {
            let cursor = playlist
                .cursor
                .as_deref()
                .filter(|&c| playlist.entries.iter().any(|e| e.episode_id == c));
            // With no valid Cursor the first add establishes one. Reverse the
            // remaining adds so each insertion after the Cursor is in order.
            if cursor.is_some() {
                order.reverse();
            } else {
                order[1..].reverse();
            }
            // Only adding the Cursor itself can move the insertion point.
            cursor.is_some_and(|c| seen.contains(c))
        }
        Placement::Now => true,
    };

    let mut changes: Vec<Change> = order
        .iter()
        .map(|&id| Change::AddEntry {
            playlist_id: playlist.id.clone(),
            episode_id: id.into(),
            placement,
        })
        .collect();
    if !check_order {
        return changes;
    }

    let mut result = playlist.clone();
    for id in &order {
        playlist::add_entry_to(&mut result, id, placement, 0);
    }
    let resulting_order = result
        .entries
        .iter()
        .map(|e| e.episode_id.as_str())
        .filter(|id| seen.contains(id));
    if resulting_order.ne(unique.iter().copied())
        && let Some(first_idx) = result
            .entries
            .iter()
            .position(|e| seen.contains(e.episode_id.as_str()))
    {
        let mut anchor = if first_idx > 0 {
            Some(result.entries[first_idx - 1].episode_id.clone())
        } else {
            None
        };
        for &id in &unique {
            changes.push(Change::MoveEntry {
                playlist_id: playlist.id.clone(),
                episode_id: id.into(),
                after: anchor,
            });
            anchor = Some(id.into());
        }
    }

    if placement == Placement::Now
        && let Some(&first) = unique.first()
    {
        changes.push(Change::SetCursor {
            playlist_id: playlist.id.clone(),
            episode_id: Some(first.into()),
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

/// An edit that puts something back, and when to record it if that isn't now.
pub type Restoring = (Change, Option<i64>);

/// What takes a Rewind back, and the History items that puts back.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RewindUndo {
    pub changes: Vec<Restoring>,
    pub finishes: Vec<HistoryItem>,
}

/// What takes a Rewind back, given the State before and after it. `None` if edits can't put
/// all of it back.
///
/// Only an Episode finishing makes a History item, with whatever Entry is next at that
/// moment. So each item the Rewind took is finished again, at its own time and with the
/// Entry that was next then. What is known about the Episode since, such as a mark by hand,
/// follows with its own time too. Then the Entries, Positions and Cursors go back.
pub fn undo_rewind(
    before: &State,
    after: &State,
    playlist_id: &str,
    at: i64,
) -> Option<RewindUndo> {
    let was = before.playlists.iter().find(|p| p.id == playlist_id)?;
    let kept = &after
        .playlists
        .iter()
        .find(|p| p.id == playlist_id)?
        .history;
    // Both have the same order, so this pairs them even if an item is there twice.
    let mut kept = kept.iter().peekable();
    let mut finishes: Vec<HistoryItem> = was
        .history
        .iter()
        .filter(|&item| kept.next_if_eq(&item).is_none())
        .cloned()
        .collect();
    // Each finish goes in front of the ones before it.
    finishes.reverse();

    let mut undo = Restore {
        state: after.clone(),
        changes: Vec::new(),
        displaced: HashSet::new(),
        at,
    };
    for item in &finishes {
        undo.finish(playlist_id, item);
    }
    let mut seen = HashSet::new();
    for item in finishes.iter().filter(|h| seen.insert(&h.episode_id)) {
        undo.played(before, &item.episode_id);
    }
    for playlist in &before.playlists {
        undo.entries(playlist, playlist.id == playlist_id);
    }
    let Restore { state, changes, .. } = undo;
    (same_listening(&state, before)).then_some(RewindUndo { changes, finishes })
}

/// Whether a Playlist's History has each of these items, with the same Episode next.
pub fn has_finishes(state: &State, playlist_id: &str, finishes: &[HistoryItem]) -> bool {
    let playlist = state.playlists.iter().find(|p| p.id == playlist_id);
    let history = playlist.map_or(&[][..], |p| &p.history);
    let count = |items: &[HistoryItem], item: &HistoryItem| {
        let same = items.iter().filter(|h| finish(h) == finish(item));
        same.count()
    };
    finishes
        .iter()
        .all(|item| count(history, item) >= count(finishes, item))
}

/// A next Episode that wasn't recorded is read as none everywhere.
fn finish(item: &HistoryItem) -> (i64, &str, Option<&str>) {
    let next = item.followed_by.as_ref().and_then(|id| id.as_deref());
    (item.finished_at, &item.episode_id, next)
}

/// Everything a Rewind can replace is the same. History can differ in order only: an item
/// that reached this Library late was listed as new.
fn same_listening(left: &State, right: &State) -> bool {
    let entries = |p: &Playlist| -> Vec<(String, f64)> {
        let entries = p.entries.iter();
        entries
            .map(|e| (e.episode_id.clone(), e.position))
            .collect()
    };
    left.episode_states == right.episode_states
        && left.playlists.len() == right.playlists.len()
        && left.playlists.iter().zip(&right.playlists).all(|(l, r)| {
            l.id == r.id
                && l.cursor == r.cursor
                && l.history.len() == r.history.len()
                && has_finishes(left, &l.id, &r.history)
                && entries(l) == entries(r)
        })
}

/// Collects edits, and the State they lead to so that each is only made if it's needed.
struct Restore {
    state: State,
    changes: Vec<Restoring>,
    /// Entries, by Playlist, that these edits may have moved relative to the others.
    displaced: HashSet<(String, String)>,
    at: i64,
}

impl Restore {
    fn edit(&mut self, change: Change, at: Option<i64>) {
        reducer::apply_in_place(&mut self.state, &change, at.unwrap_or(self.at));
        self.changes.push((change, at));
    }

    fn playlist(&self, id: &str) -> Option<&Playlist> {
        self.state.playlists.iter().find(|p| p.id == id)
    }

    fn place(&self, playlist_id: &str, episode_id: &str) -> Option<usize> {
        let entries = &self.playlist(playlist_id)?.entries;
        entries.iter().position(|e| e.episode_id == episode_id)
    }

    fn next(&self, playlist_id: &str, episode_id: &str) -> Option<&str> {
        let place = self.place(playlist_id, episode_id)?;
        let next = self.playlist(playlist_id)?.entries.get(place + 1)?;
        Some(&next.episode_id)
    }

    fn add_last(&mut self, playlist_id: &str, episode_id: &str) {
        let key = (playlist_id.to_owned(), episode_id.to_owned());
        self.displaced.insert(key);
        let add = Change::AddEntry {
            playlist_id: playlist_id.into(),
            episode_id: episode_id.into(),
            placement: Placement::Last,
        };
        self.edit(add, None);
    }

    fn move_after(&mut self, playlist_id: &str, episode_id: &str, after: Option<&str>) {
        let key = (playlist_id.to_owned(), episode_id.to_owned());
        self.displaced.insert(key);
        let step = Change::MoveEntry {
            playlist_id: playlist_id.into(),
            episode_id: episode_id.into(),
            after: after.map(str::to_owned),
        };
        self.edit(step, None);
    }

    fn remove(&mut self, playlist_id: &str, episode_id: &str) {
        let remove = Change::RemoveEntry {
            playlist_id: playlist_id.into(),
            episode_id: episode_id.into(),
        };
        self.edit(remove, None);
    }

    /// Finish an Episode as it did before, with the same one next.
    fn finish(&mut self, playlist_id: &str, item: &HistoryItem) {
        let id = item.episode_id.as_str();
        let (_, _, next) = finish(item);
        if self.place(playlist_id, id).is_none() {
            self.add_last(playlist_id, id);
        }
        if let Some(next) = next
            && self.place(playlist_id, next).is_none()
        {
            self.add_last(playlist_id, next);
        }
        if self.next(playlist_id, id) != next {
            match next {
                Some(next) => self.move_after(playlist_id, next, Some(id)),
                None => {
                    let entries = self.playlist(playlist_id).map(|p| &p.entries);
                    let last = entries.and_then(|e| e.last()).map(|e| e.episode_id.clone());
                    self.move_after(playlist_id, id, last.as_deref());
                }
            }
        }
        let source = PlayedSource::Playback {
            playlist_id: playlist_id.into(),
        };
        let finished = Change::MarkPlayed {
            episode_id: id.into(),
            source,
        };
        self.edit(finished, Some(item.finished_at));
    }

    /// Played as it was known before: when, and by what.
    fn played(&mut self, before: &State, id: &str) {
        let known = |state: &State| state.episode_states.get(id).and_then(|s| s.played.clone());
        let was = known(before);
        if known(&self.state) == was {
            return;
        }
        let Some(played) = was else {
            let episode_id = id.into();
            self.edit(Change::MarkUnplayed { episode_id }, None);
            return;
        };
        // A Playlist that has the Episode as an Entry records the mark. Unless it already
        // did, the Entry steps out first.
        let records = |p: &&Playlist| {
            let edits = p.edits.iter().flatten();
            let marked = edits.filter(|e| e.kind == PlaylistEditKind::MarkedPlayed);
            p.entries.iter().any(|e| e.episode_id == id)
                && match &played.source {
                    PlayedSource::Playback { playlist_id } => *playlist_id == p.id,
                    PlayedSource::User {} => !marked
                        .into_iter()
                        .any(|e| e.episode_id == id && e.at == played.at),
                }
        };
        let recording = self.state.playlists.iter().filter(records);
        let recording: Vec<String> = recording.map(|p| p.id.clone()).collect();
        for playlist_id in recording {
            self.remove(&playlist_id, id);
        }
        let mark = Change::MarkPlayed {
            episode_id: id.into(),
            source: played.source,
        };
        self.edit(mark, Some(played.at));
    }

    /// The same Entries, in the same order, at the same Positions, with the same Cursor.
    fn entries(&mut self, was: &Playlist, rewound: bool) {
        let had: HashSet<&str> = was.entries.iter().map(|e| e.episode_id.as_str()).collect();
        let Some(now) = self.playlist(&was.id) else {
            return;
        };
        let now = now.entries.iter().map(|e| e.episode_id.clone());
        let (mut has, extra): (HashSet<_>, Vec<_>) = {
            let (has, extra): (Vec<_>, Vec<_>) = now.partition(|id| had.contains(id.as_str()));
            (has.into_iter().collect(), extra)
        };
        for id in extra {
            self.remove(&was.id, &id);
        }
        for entry in &was.entries {
            if has.insert(entry.episode_id.clone()) {
                self.add_last(&was.id, &entry.episode_id);
            }
        }
        // The others kept their order. In this order each goes after one that's in place.
        let mut previous: Option<&str> = None;
        for entry in &was.entries {
            let id = entry.episode_id.as_str();
            if self.displaced.contains(&(was.id.clone(), id.to_owned())) {
                let in_place = match previous {
                    Some(previous) => self.next(&was.id, previous) == Some(id),
                    None => self.place(&was.id, id) == Some(0),
                };
                if !in_place {
                    self.move_after(&was.id, id, previous);
                }
            }
            previous = Some(id);
        }
        let now = self.playlist(&was.id).map(|p| p.entries.clone());
        for (entry, now) in was.entries.iter().zip(now.into_iter().flatten()) {
            if now.position != entry.position {
                let report = Change::ReportPosition {
                    playlist_id: was.id.clone(),
                    episode_id: entry.episode_id.clone(),
                    position: entry.position,
                    listened_at: self.at.max(now.position_at),
                    listening: None,
                };
                self.edit(report, None);
            }
        }
        // Listening after the Rewind moves its Cursor, so that is always put back.
        if rewound
            || self
                .playlist(&was.id)
                .is_some_and(|p| p.cursor != was.cursor)
        {
            let cursor = Change::SetCursor {
                playlist_id: was.id.clone(),
                episode_id: was.cursor.clone(),
            };
            self.edit(cursor, None);
        }
    }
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
        // A choice can't become unset again, so what nobody had chosen goes back to its default.
        Change::SetPlayChoices { choices, .. } => {
            let was = play_choices::resolve(before.play_choices.as_ref(), &PlayChoices::default());
            vec![Change::SetPlayChoices {
                choices: PlayChoices {
                    play_placement: choices.play_placement.and(was.play_placement),
                    playlist_play: choices.playlist_play.and(was.playlist_play),
                    resume_context: choices.resume_context.and(was.resume_context),
                },
                if_unset: false,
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
