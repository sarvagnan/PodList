//! Pure Up next, Listening Timeline and Rewind rules behind the session's Queue,
//! Timeline and Rewind snapshots. Ported from `packages/web/src/lib/timeline.ts` and the
//! web Target panel so every desktop shell reads the same events and moves.

use crate::domain::reducer;
use crate::domain::types::{Change, Entry, Playlist, PlaylistEditKind, State};
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

/// Points of one Episode further apart than this start a new listening stretch.
const GAP_MILLIS: i64 = 10 * 60_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimelineKind {
    Listened,
    Finished,
    Added,
    Moved,
    Removed,
    MarkedPlayed,
}

impl TimelineKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Listened => "listened",
            Self::Finished => "finished",
            Self::Added => "added",
            Self::Moved => "moved",
            Self::Removed => "removed",
            Self::MarkedPlayed => "markedPlayed",
        }
    }
}

/// One moment of a Playlist's Listening Timeline as people read it.
#[derive(Debug, Clone, PartialEq)]
pub struct TimelineEvent {
    pub kind: TimelineKind,
    pub episode_id: String,
    /// When it happened; a stretch of listening begins here.
    pub start: i64,
    /// When a stretch of listening ended; `start` otherwise.
    pub end: i64,
    pub from: f64,
    pub to: f64,
}

impl TimelineEvent {
    /// The moment a Rewind to this event returns to: just before an Episode finished.
    pub fn moment(&self) -> i64 {
        match self.kind {
            TimelineKind::Finished => self.start - 1,
            _ => self.start,
        }
    }
}

/// Stretches of listening, finished Episodes and the person's own edits, newest first;
/// at one moment, what was recorded last comes first.
pub fn timeline_events(playlist: &Playlist) -> Vec<TimelineEvent> {
    let mut events: Vec<TimelineEvent> = Vec::new();
    let mut run: Option<TimelineEvent> = None;
    for point in &playlist.timeline {
        if let Some(r) = run.as_mut()
            && r.episode_id == point.episode_id
            && point.at - r.end <= GAP_MILLIS
        {
            r.end = point.at;
            r.to = point.position;
            continue;
        }
        if let Some(r) = run.take() {
            events.push(r);
        }
        run = Some(TimelineEvent {
            kind: TimelineKind::Listened,
            episode_id: point.episode_id.clone(),
            start: point.at,
            end: point.at,
            from: point.position,
            to: point.position,
        });
    }
    if let Some(r) = run {
        events.push(r);
    }
    for h in &playlist.history {
        events.push(TimelineEvent {
            kind: TimelineKind::Finished,
            episode_id: h.episode_id.clone(),
            start: h.finished_at,
            end: h.finished_at,
            from: 0.0,
            to: 0.0,
        });
    }
    let mut seen = HashSet::new();
    for e in playlist.edits.iter().flatten() {
        let kind = match e.kind {
            PlaylistEditKind::Added => TimelineKind::Added,
            PlaylistEditKind::Moved => TimelineKind::Moved,
            PlaylistEditKind::Removed => TimelineKind::Removed,
            PlaylistEditKind::MarkedPlayed => TimelineKind::MarkedPlayed,
        };
        if !seen.insert((kind, e.episode_id.as_str(), e.at)) {
            continue;
        }
        events.push(TimelineEvent {
            kind,
            episode_id: e.episode_id.clone(),
            start: e.at,
            end: e.at,
            from: 0.0,
            to: 0.0,
        });
    }
    let mut indexed: Vec<(usize, TimelineEvent)> = events.into_iter().enumerate().collect();
    indexed.sort_by(|(ia, a), (ib, b)| b.start.cmp(&a.start).then(ib.cmp(ia)));
    indexed.into_iter().map(|(_, e)| e).collect()
}

/// A cheap fingerprint of what the Timeline shows, so a snapshot is only resent when a
/// stretch, finish or edit is added, not for every Position report.
pub fn timeline_fingerprint(playlist: &Playlist) -> u64 {
    let mut h = DefaultHasher::new();
    playlist.id.hash(&mut h);
    playlist.name.hash(&mut h);
    playlist.timeline.len().hash(&mut h);
    if let (Some(first), Some(last)) = (playlist.timeline.first(), playlist.timeline.last()) {
        first.at.hash(&mut h);
        last.at.hash(&mut h);
        last.episode_id.hash(&mut h);
    }
    playlist.history.len().hash(&mut h);
    playlist.history.last().map(|x| x.finished_at).hash(&mut h);
    playlist.edits.as_ref().map(Vec::len).hash(&mut h);
    playlist
        .edits
        .as_ref()
        .and_then(|e| e.last())
        .map(|e| e.at)
        .hash(&mut h);
    h.finish()
}

/// The Entry at the Cursor and the upcoming Entries after it. With no Cursor in the
/// Entries, every Entry is upcoming.
pub fn split_upcoming(playlist: &Playlist) -> (Option<&Entry>, &[Entry]) {
    let cursor = playlist
        .cursor
        .as_deref()
        .and_then(|c| playlist.entries.iter().position(|e| e.episode_id == c));
    match cursor {
        Some(i) => (Some(&playlist.entries[i]), &playlist.entries[i + 1..]),
        None => (None, &playlist.entries[..]),
    }
}

/// A fingerprint of what Up next shows. The Position of `playing` is left out: the shell
/// reads it from the Player, so playback ticks do not resend the snapshot.
pub fn queue_fingerprint(state: &State, playlist: &Playlist, playing: Option<&str>) -> u64 {
    let mut h = DefaultHasher::new();
    playlist.id.hash(&mut h);
    playlist.name.hash(&mut h);
    playlist.cursor.hash(&mut h);
    (playlist.id == state.active_playlist_id).hash(&mut h);
    for p in &state.playlists {
        p.id.hash(&mut h);
        p.name.hash(&mut h);
        p.entries.len().hash(&mut h);
    }
    state.active_playlist_id.hash(&mut h);
    for e in &playlist.entries {
        e.episode_id.hash(&mut h);
        if Some(e.episode_id.as_str()) != playing {
            (e.position.round() as i64).hash(&mut h);
        }
        state
            .episode_states
            .get(&e.episode_id)
            .is_some_and(|s| s.played.is_some())
            .hash(&mut h);
    }
    h.finish()
}

/// The `after` anchor for moving an upcoming Entry one place up (`delta < 0`) or down,
/// never above the Entry at the Cursor. `None` when it cannot move.
pub fn step_after(playlist: &Playlist, episode_id: &str, delta: f64) -> Option<Option<String>> {
    let entries = &playlist.entries;
    let from = entries.iter().position(|e| e.episode_id == episode_id)?;
    let current = playlist
        .cursor
        .as_deref()
        .and_then(|c| entries.iter().position(|e| e.episode_id == c));
    let floor = current.map_or(0, |c| c + 1);
    if from < floor {
        return None;
    }
    if delta < 0.0 {
        if from == floor {
            return None;
        }
        Some(from.checked_sub(2).map(|i| entries[i].episode_id.clone()))
    } else {
        if from + 1 >= entries.len() {
            return None;
        }
        Some(Some(entries[from + 1].episode_id.clone()))
    }
}

/// The `after` anchor to drop an upcoming Entry after `after`; an empty `after` means
/// first in Up next, just after the Entry at the Cursor. `None` for a move that cannot be
/// made or changes nothing.
pub fn place_after(playlist: &Playlist, episode_id: &str, after: &str) -> Option<Option<String>> {
    let entries = &playlist.entries;
    let from = entries.iter().position(|e| e.episode_id == episode_id)?;
    if playlist.cursor.as_deref() == Some(episode_id) || after == episode_id {
        return None;
    }
    let anchor = if after.is_empty() {
        playlist
            .cursor
            .clone()
            .filter(|c| entries.iter().any(|e| &e.episode_id == c))
    } else {
        entries
            .iter()
            .any(|e| e.episode_id == after)
            .then(|| after.to_owned())?;
        Some(after.to_owned())
    };
    let before = from.checked_sub(1).map(|i| entries[i].episode_id.clone());
    if before == anchor {
        return None;
    }
    Some(anchor)
}

/// The Entry ids of every Playlist, to find which Entries a later change brings back.
pub type EntrySets = HashMap<String, HashSet<String>>;

pub fn entry_sets(playlists: &[Playlist]) -> EntrySets {
    playlists
        .iter()
        .map(|p| {
            let ids = p.entries.iter().map(|e| e.episode_id.clone()).collect();
            (p.id.clone(), ids)
        })
        .collect()
}

/// Per Playlist, in Playlist order, the Entries in `after` that were not in `before`
/// (web `restoredBetween`). A Playlist that is new in `after` counts too.
pub fn restored_since(before: &EntrySets, after: &[Playlist]) -> Vec<(String, Vec<String>)> {
    after
        .iter()
        .filter_map(|p| {
            let had = before.get(&p.id);
            let ids: Vec<String> = p
                .entries
                .iter()
                .filter(|e| had.is_none_or(|h| !h.contains(&e.episode_id)))
                .map(|e| e.episode_id.clone())
                .collect();
            (!ids.is_empty()).then(|| (p.id.clone(), ids))
        })
        .collect()
}

/// The first of `ids` that is still an Entry of `playlist`, for Show Restored Entries.
pub fn first_live<'a>(
    playlist: &Playlist,
    ids: impl IntoIterator<Item = &'a str>,
) -> Option<String> {
    ids.into_iter()
        .find(|id| playlist.entries.iter().any(|e| e.episode_id == *id))
        .map(str::to_owned)
}

/// What a Rewind would do, computed by applying it to a copy of the State.
#[derive(Debug, Clone, PartialEq)]
pub struct RewindOutcome {
    pub after: State,
    pub cursor: Option<String>,
    pub position: f64,
    pub unplayed: Vec<String>,
    pub restored: Vec<String>,
}

pub fn rewind_change(playlist_id: &str, to: i64) -> Change {
    Change::Rewind {
        playlist_id: playlist_id.to_owned(),
        to,
    }
}

pub fn preview_rewind(state: &State, playlist_id: &str, to: i64, at: i64) -> Option<RewindOutcome> {
    let after = reducer::apply(state, &rewind_change(playlist_id, to), at);
    if after == *state {
        return None;
    }
    let before = state.playlists.iter().find(|p| p.id == playlist_id)?;
    let now = after.playlists.iter().find(|p| p.id == playlist_id)?;
    let had: HashSet<&str> = before
        .entries
        .iter()
        .map(|e| e.episode_id.as_str())
        .collect();
    let cursor = now.cursor.clone();
    let position = now
        .entries
        .iter()
        .find(|e| Some(&e.episode_id) == cursor.as_ref())
        .map_or(0.0, |e| e.position);
    let unplayed = state
        .episode_states
        .iter()
        .filter(|(id, s)| {
            s.played.is_some()
                && after
                    .episode_states
                    .get(*id)
                    .is_none_or(|a| a.played.is_none())
        })
        .map(|(id, _)| id.clone())
        .collect();
    let restored = now
        .entries
        .iter()
        .filter(|e| !had.contains(e.episode_id.as_str()))
        .map(|e| e.episode_id.clone())
        .collect();
    Some(RewindOutcome {
        cursor,
        position,
        unplayed,
        restored,
        after,
    })
}

/// The Changes that take a Rewind back: Positions, the Cursor, Played again and the
/// restored Entries out.
pub fn undo_rewind(before: &State, after: &State, playlist_id: &str, at: i64) -> Vec<Change> {
    let (Some(was), Some(now)) = (
        before.playlists.iter().find(|p| p.id == playlist_id),
        after.playlists.iter().find(|p| p.id == playlist_id),
    ) else {
        return Vec::new();
    };
    let had: HashSet<&str> = was.entries.iter().map(|e| e.episode_id.as_str()).collect();
    let mut ops = Vec::new();
    for e in &was.entries {
        if let Some(moved) = now.entries.iter().find(|n| n.episode_id == e.episode_id)
            && moved.position != e.position
        {
            ops.push(Change::ReportPosition {
                playlist_id: playlist_id.to_owned(),
                episode_id: e.episode_id.clone(),
                position: e.position,
                listened_at: at,
                listening: None,
            });
        }
    }
    if was.cursor.is_some() {
        ops.push(Change::SetCursor {
            playlist_id: playlist_id.to_owned(),
            episode_id: was.cursor.clone(),
        });
    }
    for (id, s) in &before.episode_states {
        if let Some(played) = &s.played
            && after
                .episode_states
                .get(id)
                .is_none_or(|a| a.played.is_none())
        {
            ops.push(Change::MarkPlayed {
                episode_id: id.clone(),
                source: played.source.clone(),
            });
        }
    }
    for e in &now.entries {
        if !had.contains(e.episode_id.as_str()) {
            ops.push(Change::RemoveEntry {
                playlist_id: playlist_id.to_owned(),
                episode_id: e.episode_id.clone(),
            });
        }
    }
    ops
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::domain::types::{
        HistoryItem, PlaybackSettings, PlayedSource, PlaylistEdit, TimelinePoint,
    };

    const MIN: i64 = 60_000;

    fn entry(id: &str, position: f64) -> Entry {
        Entry {
            episode_id: id.into(),
            position,
            position_at: 0,
        }
    }

    fn playlist(ids: &[&str], cursor: Option<&str>) -> Playlist {
        Playlist {
            id: "p".into(),
            name: "Queue".into(),
            is_default: false,
            clear_on_played: false,
            entries: ids.iter().map(|i| entry(i, 0.0)).collect(),
            cursor: cursor.map(Into::into),
            history: Vec::new(),
            timeline: Vec::new(),
            edits: None,
        }
    }

    fn point(at: i64, id: &str, position: f64) -> TimelinePoint {
        TimelinePoint {
            at,
            episode_id: id.into(),
            position,
        }
    }

    #[test]
    fn timeline_groups_stretches_and_sorts_newest_first() {
        let mut p = playlist(&["a", "b"], Some("b"));
        p.timeline = vec![
            point(0, "a", 0.0),
            point(MIN, "a", 60.0),
            point(2 * MIN, "a", 120.0),
            // A gap longer than ten minutes starts a new stretch of the same Episode.
            point(20 * MIN, "a", 130.0),
            point(21 * MIN, "b", 5.0),
        ];
        p.history = vec![HistoryItem {
            episode_id: "a".into(),
            finished_at: 21 * MIN - 1000,
            followed_by: None,
        }];
        let edit = PlaylistEdit {
            at: 30 * MIN,
            kind: PlaylistEditKind::Added,
            episode_id: "c".into(),
        };
        p.edits = Some(vec![edit.clone(), edit]);

        let events = timeline_events(&p);
        let kinds: Vec<_> = events
            .iter()
            .map(|e| (e.kind, e.episode_id.as_str()))
            .collect();
        assert_eq!(
            kinds,
            vec![
                (TimelineKind::Added, "c"),
                (TimelineKind::Listened, "b"),
                (TimelineKind::Finished, "a"),
                (TimelineKind::Listened, "a"),
                (TimelineKind::Listened, "a"),
            ]
        );
        let first_stretch = &events[4];
        assert_eq!((first_stretch.start, first_stretch.end), (0, 2 * MIN));
        assert_eq!((first_stretch.from, first_stretch.to), (0.0, 120.0));
        assert_eq!(events[2].moment(), 21 * MIN - 1001);
        assert_eq!(events[1].moment(), 21 * MIN);
    }

    #[test]
    fn timeline_fingerprint_ignores_position_updates_within_a_point() {
        let mut p = playlist(&["a"], Some("a"));
        p.timeline = vec![point(0, "a", 0.0)];
        let before = timeline_fingerprint(&p);
        p.timeline[0].position = 50.0;
        assert_eq!(before, timeline_fingerprint(&p));
        p.timeline.push(point(MIN, "a", 60.0));
        assert_ne!(before, timeline_fingerprint(&p));
    }

    #[test]
    fn split_upcoming_starts_after_the_cursor() {
        let p = playlist(&["a", "b", "c"], Some("b"));
        let (current, upcoming) = split_upcoming(&p);
        assert_eq!(current.unwrap().episode_id, "b");
        assert_eq!(upcoming.len(), 1);
        let none = playlist(&["a", "b"], None);
        let (current, upcoming) = split_upcoming(&none);
        assert!(current.is_none());
        assert_eq!(upcoming.len(), 2);
    }

    #[test]
    fn queue_fingerprint_skips_the_playing_position_only() {
        let mut state = State::initial(PlaybackSettings::default());
        state.playlists.push(playlist(&["a", "b"], Some("a")));
        let fp = |s: &State| queue_fingerprint(s, s.playlists.last().unwrap(), Some("a"));
        let before = fp(&state);
        state.playlists.last_mut().unwrap().entries[0].position = 99.0;
        assert_eq!(before, fp(&state));
        state.playlists.last_mut().unwrap().entries[1].position = 99.0;
        assert_ne!(before, fp(&state));
    }

    #[test]
    fn step_after_stays_below_the_current_entry() {
        let p = playlist(&["a", "b", "c", "d"], Some("a"));
        assert_eq!(step_after(&p, "b", -1.0), None);
        assert_eq!(step_after(&p, "c", -1.0), Some(Some("a".into())));
        assert_eq!(step_after(&p, "b", 1.0), Some(Some("c".into())));
        assert_eq!(step_after(&p, "d", 1.0), None);
        assert_eq!(step_after(&p, "a", 1.0), None);
        let no_cursor = playlist(&["a", "b"], None);
        assert_eq!(step_after(&no_cursor, "b", -1.0), Some(None));
    }

    #[test]
    fn place_after_defaults_to_just_after_the_cursor() {
        let p = playlist(&["a", "b", "c", "d"], Some("a"));
        assert_eq!(place_after(&p, "d", ""), Some(Some("a".into())));
        assert_eq!(place_after(&p, "b", ""), None);
        assert_eq!(place_after(&p, "b", "d"), Some(Some("d".into())));
        assert_eq!(place_after(&p, "a", "d"), None);
        assert_eq!(place_after(&p, "b", "missing"), None);
        let no_cursor = playlist(&["a", "b"], None);
        assert_eq!(place_after(&no_cursor, "b", ""), Some(None));
    }

    #[test]
    fn restored_since_lists_new_entries_in_playlist_order() {
        let before = entry_sets(&[playlist(&["a", "b"], Some("a"))]);
        let mut after = playlist(&["c", "a", "b", "d"], Some("a"));
        assert_eq!(
            restored_since(&before, std::slice::from_ref(&after)),
            vec![("p".to_string(), vec!["c".to_string(), "d".to_string()])]
        );
        after
            .entries
            .retain(|e| e.episode_id != "c" && e.episode_id != "d");
        assert!(restored_since(&before, std::slice::from_ref(&after)).is_empty());
        let mut other = playlist(&["x"], None);
        other.id = "new".into();
        assert_eq!(
            restored_since(&before, &[after.clone(), other]),
            vec![("new".to_string(), vec!["x".to_string()])]
        );
        assert_eq!(first_live(&after, ["gone", "b", "a"]), Some("b".into()));
        assert_eq!(first_live(&after, ["gone"]), None);
    }

    #[test]
    fn rewind_preview_and_undo_round_trip() {
        let mut state = State::initial(PlaybackSettings::default());
        let mut p = playlist(&["b"], Some("b"));
        p.entries[0].position = 30.0;
        p.timeline = vec![point(MIN, "a", 100.0), point(5 * MIN, "b", 30.0)];
        p.history = vec![HistoryItem {
            episode_id: "a".into(),
            finished_at: 4 * MIN,
            followed_by: Some(Some("b".into())),
        }];
        state.playlists.push(p);
        state.episode_states.insert(
            "a".into(),
            crate::domain::types::EpisodeState {
                episode_id: "a".into(),
                played: Some(crate::domain::types::Played {
                    at: 4 * MIN,
                    source: PlayedSource::Playback {
                        playlist_id: "p".into(),
                    },
                }),
                starred: false,
            },
        );

        let at = 10 * MIN;
        let outcome = preview_rewind(&state, "p", 2 * MIN, at).expect("rewind changes state");
        assert_eq!(outcome.cursor.as_deref(), Some("a"));
        assert_eq!(outcome.position, 100.0);
        assert_eq!(outcome.unplayed, vec!["a".to_string()]);
        assert_eq!(outcome.restored, vec!["a".to_string()]);

        let undo = undo_rewind(&state, &outcome.after, "p", at + 1);
        let mut back = outcome.after.clone();
        for change in &undo {
            back = reducer::apply(&back, change, at + 1);
        }
        let restored = back.playlists.iter().find(|p| p.id == "p").unwrap();
        assert_eq!(restored.cursor.as_deref(), Some("b"));
        assert!(!restored.entries.iter().any(|e| e.episode_id == "a"));
        assert_eq!(
            restored
                .entries
                .iter()
                .find(|e| e.episode_id == "b")
                .unwrap()
                .position,
            30.0
        );
        assert!(back.episode_states["a"].played.is_some());

        assert!(preview_rewind(&state, "p", 0, at).is_none());
        assert!(preview_rewind(&state, "missing", 2 * MIN, at).is_none());
    }
}
