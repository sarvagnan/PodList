//! Edits made on a connected Device before the server's State is first merged into its
//! replica.
//!
//! Until then nothing here knows what an edit replaces. The server may have the Episode as
//! Played, when and by what, or in a Playlist whose Entry goes once it's marked Played. A
//! client that [merges first](super::SyncClient::merging_first) sends no edit until it has
//! the server's State as it was without them:
//!
//! - An edit undone before the merge is withdrawn. The server never sees it.
//! - The merge works out what undoes each edit still waiting, from the State that edit
//!   replaced, and leaves it for the session in the same transaction.
//!
//! Neither needs a guess, or a read that grows with the Library. A Rewind is undone like
//! any other edit. One that covers more once the server's Listening Timeline is known
//! undoes to all of what it then replaced.
//!
//! What can't wait for the merge is refused instead: marking a whole Podcast Played reads
//! which Episodes aren't Played yet, so the session offers it only once that is known.
//!
//! The server's rows do say which Episodes are Played and Starred. [`FactKeeper`] saves
//! that, so a restart without a server still shows it. The merge replaces it.

use super::SyncError;
use crate::domain::edit_history::{Restoring, inverse_changes, undo_rewind};
use crate::domain::reducer::{apply, apply_in_place, apply_operations};
use crate::domain::types::{Change, HistoryItem, Operation, PlaybackSettings, State};
use crate::storage::LocalDatabase;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
#[cfg(feature = "desktop")]
use {
    crate::storage::Facts,
    std::path::PathBuf,
    std::sync::{Arc, Mutex, MutexGuard, PoisonError},
    std::thread,
};

/// What undoes each edit that was waiting at the first merge. The session takes it.
const UNDO_KEY: &str = "firstMergeUndo";

/// Edits that put back what others replaced.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Undo {
    pub changes: Vec<Restoring>,
    /// The History items that taking back a Rewind puts back.
    pub finishes: Vec<HistoryItem>,
}

impl Undo {
    /// These changes, where marking an Episode Played again keeps the time it was.
    pub fn dated(changes: Vec<Change>, played_at: &HashMap<String, i64>) -> Self {
        let date = |change: Change| {
            let at = match &change {
                Change::MarkPlayed { episode_id, .. } | Change::FinishEntry { episode_id, .. } => {
                    played_at.get(episode_id).copied()
                }
                _ => None,
            };
            (change, at)
        };
        Self {
            changes: changes.into_iter().map(date).collect(),
            finishes: Vec::new(),
        }
    }

    /// Then do what undoes an earlier edit.
    pub fn then(&mut self, earlier: Self) {
        self.changes.extend(earlier.changes);
        self.finishes.extend(earlier.finishes);
    }
}

/// By operation.
pub(crate) type UndoEach = HashMap<String, Undo>;

/// An edit as it was recorded.
#[derive(Debug)]
pub(crate) enum Recorded {
    /// The server's State is merged, as the caller knew.
    Known,
    /// It isn't merged yet. The edits wait in the outbox under these ids.
    Waiting(Vec<String>),
    /// It was merged before this edit without the caller knowing. `None` if the edit can't
    /// be undone.
    Merged(Option<Undo>),
}

pub(crate) fn merged(db: &LocalDatabase) -> Result<bool, SyncError> {
    Ok(db.get_meta("userCursor")?.is_some())
}

/// When the Episodes of these changes were Played, where a change replaces that.
pub(crate) fn played_at<'a>(
    before: &State,
    changes: impl Iterator<Item = &'a Change>,
) -> HashMap<String, i64> {
    let mut times = HashMap::new();
    for change in changes {
        match change {
            Change::MarkPlayed { episode_id, .. }
            | Change::FinishEntry { episode_id, .. }
            | Change::MarkUnplayed { episode_id } => {
                let known = before.episode_states.get(episode_id);
                if let Some(played) = known.and_then(|s| s.played.as_ref()) {
                    times.insert(episode_id.clone(), played.at);
                }
            }
            _ => {}
        }
    }
    times
}

/// What undoes one edit. Marking an Episode Played again by the Playlist it's still in would
/// also list it as just finished in that Playlist's History, so its Entry steps out first.
/// The changes that follow put the Entry back anyway.
///
/// Empty if the edit can't be undone, or not to all of what it replaced.
pub(crate) fn undo_one(before: &State, change: &Change, at: i64) -> Undo {
    if let Change::Rewind { playlist_id, .. } = change {
        let undo = undo_rewind(before, &apply(before, change, at), playlist_id, at);
        let undo = undo.unwrap_or_default();
        return Undo {
            changes: undo.changes,
            finishes: undo.finishes,
        };
    }
    let mut undo = inverse_changes(before, change, at);
    if let Some(Change::FinishEntry {
        episode_id,
        playlist_id,
    }) = undo.first()
        && let Some(playlist) = before.playlists.iter().find(|p| p.id == *playlist_id)
        && playlist.entries.iter().any(|e| e.episode_id == *episode_id)
    {
        let out = Change::RemoveEntry {
            playlist_id: playlist_id.clone(),
            episode_id: episode_id.clone(),
        };
        undo.insert(0, out);
    }
    Undo::dated(undo, &played_at(before, std::iter::once(change)))
}

/// What undoes each of these edits alone, given the State before the first of them.
pub(crate) fn undo_each(before: &State, edits: &[Operation]) -> UndoEach {
    let mut state = before.clone();
    edits
        .iter()
        .map(|op| {
            let undo = undo_one(&state, &op.change, op.recorded_at);
            apply_in_place(&mut state, &op.change, op.recorded_at);
            (op.id.clone(), undo)
        })
        .collect()
}

/// What undoes these edits together, the last one first. `None` if one is missing.
pub(crate) fn undo_all(ids: &[String], each: &UndoEach) -> Option<Undo> {
    let mut all = Undo::default();
    for id in ids.iter().rev() {
        all.then(each.get(id)?.clone());
    }
    Some(all)
}

/// Call this in the transaction that merges, with what it leaves in the outbox.
pub(super) fn keep_undo(
    db: &LocalDatabase,
    server: &State,
    waiting: &[Operation],
) -> Result<(), SyncError> {
    if !waiting.is_empty() {
        let each = serde_json::to_string(&undo_each(server, waiting))?;
        db.set_meta(UNDO_KEY, &each)?;
    }
    Ok(())
}

pub(crate) fn take_undo(db: &LocalDatabase) -> UndoEach {
    let Ok(Some(raw)) = db.get_meta(UNDO_KEY) else {
        return UndoEach::new();
    };
    let _ = db.delete_meta(UNDO_KEY);
    serde_json::from_str(&raw).unwrap_or_default()
}

/// Take back edits the server hasn't seen, and return them in order. `None`, with nothing
/// changed, once the server's State is merged: they may be on their way by then.
pub(crate) fn withdraw(
    db: &mut LocalDatabase,
    ids: &[String],
) -> Result<Option<Vec<Change>>, SyncError> {
    db.atomically(|db| {
        if merged(db)? {
            return Ok(None);
        }
        let ids: HashSet<&str> = ids.iter().map(String::as_str).collect();
        let (taken, left): (Vec<_>, Vec<_>) = db
            .load_outbox()?
            .into_iter()
            .partition(|op| ids.contains(op.id.as_str()));
        if taken.len() != ids.len() {
            return Err(SyncError::InvalidResponse(
                "An edit is missing from the outbox".into(),
            ));
        }
        db.settle_confirmed()?;
        let base = match db.get_meta("confirmedState")? {
            Some(raw) => serde_json::from_str(&raw)?,
            None => State::initial(PlaybackSettings::default()),
        };
        let state = apply_operations(&base, &left, None).state;
        db.forget_sent(ids.into_iter())?;
        db.replace_state(&state)?;
        Ok(Some(taken.into_iter().map(|op| op.change).collect()))
    })
}

/// Saves what the server says is Played and Starred until its State is merged. A page
/// that just arrived shouldn't wait for the import to let go of the database, so another
/// thread writes it.
#[cfg(feature = "desktop")]
pub(crate) struct FactKeeper {
    path: PathBuf,
    /// Told which Episodes' facts are now in the database, by the thread that wrote them.
    saved: Box<dyn Fn(Vec<String>) + Send + Sync>,
    unsaved: Mutex<Facts>,
    /// Held while writing. A newer fact is never overtaken by an older one.
    writing: Mutex<()>,
}

#[cfg(feature = "desktop")]
impl FactKeeper {
    pub fn new(path: PathBuf, saved: impl Fn(Vec<String>) + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            path,
            saved: Box::new(saved),
            unsaved: Mutex::default(),
            writing: Mutex::default(),
        })
    }

    pub fn keep(self: &Arc<Self>, facts: impl Iterator<Item = (String, (bool, bool))>) {
        let mut unsaved = lock(&self.unsaved);
        let idle = unsaved.is_empty();
        unsaved.extend(facts);
        // Facts still waiting have a thread that hasn't taken them yet.
        if idle && !unsaved.is_empty() {
            let keeper = self.clone();
            let _ = thread::Builder::new()
                .name("podlist-first-facts".into())
                .spawn(move || keeper.flush());
        }
    }

    /// Returns once everything kept so far is saved. A failed write costs only what a
    /// later start without a server could have shown.
    pub fn flush(&self) {
        let _writing = lock(&self.writing);
        let facts = std::mem::take(&mut *lock(&self.unsaved));
        if facts.is_empty() {
            return;
        }
        let saved = LocalDatabase::open(&self.path)
            .map_err(SyncError::from)
            .and_then(|mut db| save_facts(&mut db, &facts));
        match saved {
            Ok(()) => (self.saved)(facts.into_keys().collect()),
            Err(error) => eprintln!("Could not keep what the server says is Played: {error}"),
        }
    }
}

#[cfg(feature = "desktop")]
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Nothing once the State is merged: these are older.
#[cfg(feature = "desktop")]
fn save_facts(db: &mut LocalDatabase, facts: &Facts) -> Result<(), SyncError> {
    db.atomically(|db| {
        if !merged(db)? {
            db.write_provisional(facts)?;
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::domain::types::{
        Entry, EpisodeState, HISTORY_LIMIT, Placement, Played, PlayedSource, Playlist,
        PlaylistEditKind,
    };

    fn op(sequence: i64, change: Change) -> Operation {
        Operation {
            id: format!("op-{sequence}"),
            device_id: "desktop".into(),
            sequence,
            recorded_at: 1_000 + sequence,
            change,
        }
    }

    fn entries(playlist: &Playlist) -> Vec<(String, f64)> {
        playlist
            .entries
            .iter()
            .map(|e| (e.episode_id.clone(), e.position))
            .collect()
    }

    fn played(id: &str) -> Change {
        Change::MarkPlayed {
            episode_id: id.into(),
            source: PlayedSource::User {},
        }
    }

    fn unplayed(id: &str) -> Change {
        Change::MarkUnplayed {
            episode_id: id.into(),
        }
    }

    /// `a`, `b` and `c` in a Playlist that clears Played Episodes, with `b` current, and
    /// `x` Played by it long ago.
    fn server() -> State {
        let mut state = State::initial(PlaybackSettings::default());
        let playlist = &mut state.playlists[0];
        playlist.clear_on_played = true;
        playlist.cursor = Some("b".into());
        playlist.entries = [("a", 5.0), ("b", 60.0), ("c", 0.0)]
            .map(|(id, position)| Entry {
                episode_id: id.into(),
                position,
                position_at: 10,
            })
            .into();
        let source = PlayedSource::Playback {
            playlist_id: playlist.id.clone(),
        };
        state.episode_states.insert(
            "x".into(),
            EpisodeState {
                episode_id: "x".into(),
                played: Some(Played { at: 7, source }),
                starred: true,
            },
        );
        state
    }

    #[test]
    fn edits_undo_together_to_what_the_first_of_them_replaced() {
        let before = server();
        let edits = [
            unplayed("x"),
            played("x"),
            played("a"),
            played("b"),
            Change::AddEntry {
                playlist_id: before.playlists[0].id.clone(),
                episode_id: "x".into(),
                placement: Placement::Next,
            },
        ];
        let edits: Vec<_> = (0..).zip(edits).map(|(i, c)| op(i, c)).collect();
        let after = apply_operations(&before, &edits, None).state;
        let ids: Vec<String> = edits.iter().map(|op| op.id.clone()).collect();
        let undo = undo_all(&ids, &undo_each(&before, &edits)).unwrap();
        let state = undone(after, &undo, 2_000);
        assert_eq!(state.episode_states, before.episode_states);
        assert_eq!(entries(&state.playlists[0]), entries(&before.playlists[0]));
        assert_eq!(state.playlists[0].cursor, before.playlists[0].cursor);
    }

    /// Undo as the session records it.
    fn undone(mut state: State, undo: &Undo, now: i64) -> State {
        for (change, at) in &undo.changes {
            let at = at.unwrap_or(now);
            let mut change = change.clone();
            if let Change::ReportPosition { listened_at, .. } = &mut change {
                *listened_at = now;
            }
            apply_in_place(&mut state, &change, at);
        }
        state
    }

    /// `a` and then `b` finished by `default` after 100, where `a` was at 40 seconds. `c` is
    /// current. `a` is in another Playlist too, and `b` came back to this one by hand.
    fn finished() -> State {
        let mut state = server();
        let mut other = state.playlists[0].clone();
        other.id = "other".into();
        other.is_default = false;
        other.cursor = None;
        state.playlists.push(other);
        let default = state.playlists[0].id.clone();
        let finish = |id: &str| Change::MarkPlayed {
            episode_id: id.into(),
            source: PlayedSource::Playback {
                playlist_id: default.clone(),
            },
        };
        let add = |playlist: &str, id: &str| Change::AddEntry {
            playlist_id: playlist.into(),
            episode_id: id.into(),
            placement: Placement::Last,
        };
        let listen = |id: &str, position: f64, at: i64| Change::ReportPosition {
            playlist_id: default.clone(),
            episode_id: id.into(),
            position,
            listened_at: at,
            listening: None,
        };
        for (at, change) in [
            (100, listen("a", 40.0, 100)),
            (400, finish("a")),
            (900, finish("b")),
            (950, listen("c", 12.0, 950)),
            (960, add("other", "a")),
            (970, add(&default, "b")),
        ] {
            apply_in_place(&mut state, &change, at);
        }
        state
    }

    #[test]
    fn a_rewind_undoes_to_the_same_history_and_played_times() {
        let before = finished();
        let playlist_id = before.playlists[0].id.clone();
        for clear_on_played in [true, false] {
            let mut before = before.clone();
            before.playlists[0].clear_on_played = clear_on_played;
            let rewind = Change::Rewind {
                playlist_id: playlist_id.clone(),
                to: 200,
            };
            let edits = [op(0, played("x")), op(1, rewind)];
            let each = undo_each(&before, &edits);
            let after = apply_operations(&before, &edits, None).state;
            assert!(after.playlists[0].history.is_empty());
            assert!(!after.episode_states.contains_key("a"));
            assert_eq!(after.playlists[0].cursor.as_deref(), Some("a"));

            let ids = ["op-0", "op-1"].map(String::from);
            let undo = undo_all(&ids, &each).unwrap();
            assert_eq!(undo.finishes.len(), 2);
            let state = undone(after.clone(), &undo, 2_000);
            assert_eq!(state.episode_states, before.episode_states);
            for (now, was) in state.playlists.iter().zip(&before.playlists) {
                // `b` came back by hand and is last now, but `c` followed it then.
                assert_eq!(now.history, was.history, "{}", was.id);
                assert_eq!(now.cursor, was.cursor, "{}", was.id);
                assert_eq!(entries(now), entries(was), "{}", was.id);
            }
            assert!(undo_all(&["elsewhere".into()], &each).is_none());
        }
    }

    #[test]
    fn a_rewind_undoes_what_was_marked_and_moved_since_an_episode_finished() {
        let default = server().playlists[0].id.clone();
        let mark = |id: &str, source: PlayedSource| Change::MarkPlayed {
            episode_id: id.into(),
            source,
        };
        let by = |playlist: &str| PlayedSource::Playback {
            playlist_id: playlist.into(),
        };
        let add = |playlist: &str, id: &str| Change::AddEntry {
            playlist_id: playlist.into(),
            episode_id: id.into(),
            placement: Placement::Last,
        };
        let remove = |id: &str| Change::RemoveEntry {
            playlist_id: default.clone(),
            episode_id: id.into(),
        };
        let first = |id: &str| Change::MoveEntry {
            playlist_id: default.clone(),
            episode_id: id.into(),
            after: None,
        };
        // After `a` and `b` finished at 400 and 900. See `finished`.
        let since: Vec<Vec<(i64, Change)>> = vec![
            vec![(1_000, mark("a", PlayedSource::User {}))],
            vec![(1_000, unplayed("a")), (1_010, first("c"))],
            // What followed `a` and `b` is elsewhere, or gone.
            vec![(1_000, first("b")), (1_010, remove("c"))],
            // Marked by hand first, and an Entry again only then.
            vec![
                (1_000, remove("b")),
                (1_010, played("b")),
                (1_020, add(&default, "b")),
            ],
            // Finished here twice, the second time as the last Entry.
            vec![
                (1_000, add(&default, "a")),
                (1_010, mark("a", by(&default))),
            ],
            // Finished in the other Playlist since, and an Entry there again.
            vec![(1_000, mark("a", by("other"))), (1_010, add("other", "a"))],
        ];
        for (case, since) in since.into_iter().enumerate() {
            for clear_on_played in [true, false] {
                let mut before = finished();
                before.playlists[0].clear_on_played = clear_on_played;
                for (at, change) in &since {
                    apply_in_place(&mut before, change, *at);
                }
                let rewind = Change::Rewind {
                    playlist_id: default.clone(),
                    to: 200,
                };
                let after = apply(&before, &rewind, 1_500);
                assert!(after.playlists[0].history.is_empty());
                let undo = undo_one(&before, &rewind, 1_500);
                let state = undone(after, &undo, 2_000);
                let what = format!("{case} {clear_on_played}");
                assert_eq!(state.episode_states, before.episode_states, "{what}");
                for (now, was) in state.playlists.iter().zip(&before.playlists) {
                    assert_eq!(now.history, was.history, "{what}");
                    assert_eq!(now.cursor, was.cursor, "{what}");
                    assert_eq!(entries(now), entries(was), "{what}");
                    // Nothing is said to have been marked by hand when it wasn't.
                    let marks = |p: &crate::domain::types::Playlist| -> HashSet<_> {
                        let edits = p.edits.iter().flatten();
                        edits
                            .filter(|e| e.kind == PlaylistEditKind::MarkedPlayed)
                            .map(|e| (e.episode_id.clone(), e.at))
                            .collect()
                    };
                    assert_eq!(marks(now), marks(was), "{what}");
                }
            }
        }
    }

    /// Any mix of listening and edits undoes exactly, or the Rewind says it can't.
    #[test]
    fn every_rewind_undoes_exactly() {
        let mut random = 7_u64;
        let mut pick = |n: usize| {
            random ^= random << 13;
            random ^= random >> 7;
            random ^= random << 17;
            usize::try_from(random % n as u64).unwrap()
        };
        let mut rewound = 0;
        for round in 0..2_000 {
            let mut before = finished();
            before.playlists[0].clear_on_played = pick(2) == 0;
            before.playlists[1].clear_on_played = pick(2) == 0;
            let playlists = [0, 1].map(|i| before.playlists[i].id.clone());
            let mut at = 1_000;
            for _ in 0..pick(14) {
                at += 1 + i64::try_from(pick(90_000)).unwrap();
                let playlist_id = playlists[pick(2)].clone();
                let id = |n: usize| ["a", "b", "c", "x", "y"][n].to_owned();
                let (episode_id, other) = (id(pick(5)), id(pick(5)));
                let change = match pick(9) {
                    0 | 1 => Change::MarkPlayed {
                        episode_id,
                        source: PlayedSource::Playback { playlist_id },
                    },
                    2 => played(&episode_id),
                    3 => unplayed(&episode_id),
                    4 | 5 => Change::AddEntry {
                        playlist_id,
                        episode_id,
                        placement: [Placement::Now, Placement::Next, Placement::Last][pick(3)],
                    },
                    6 => Change::MoveEntry {
                        playlist_id,
                        episode_id,
                        after: (pick(3) > 0).then_some(other),
                    },
                    7 => Change::RemoveEntry {
                        playlist_id,
                        episode_id,
                    },
                    _ => Change::ReportPosition {
                        playlist_id,
                        episode_id,
                        position: 5.0 + pick(90) as f64,
                        listened_at: at,
                        listening: None,
                    },
                };
                apply_in_place(&mut before, &change, at);
            }
            let to = 100 + i64::try_from(pick(usize::try_from(at).unwrap())).unwrap();
            let rewind = Change::Rewind {
                playlist_id: playlists[0].clone(),
                to,
            };
            let after = apply(&before, &rewind, at + 10);
            rewound += usize::from(after != before);
            let undo = undo_one(&before, &rewind, at + 10);
            assert!(!undo.changes.is_empty(), "{round}: refused");
            let state = undone(after, &undo, at + 500);
            assert_eq!(state.episode_states, before.episode_states, "{round}");
            for (now, was) in state.playlists.iter().zip(&before.playlists) {
                assert_eq!(now.history, was.history, "{round}");
                assert_eq!(now.cursor, was.cursor, "{round}");
                assert_eq!(entries(now), entries(was), "{round}");
            }
        }
        assert!(rewound > 1_000, "{rewound}");
    }

    #[test]
    fn rewind_and_undo_restore_every_finish_beyond_the_history_display_limit() {
        let mut before = State::initial(PlaybackSettings::default());
        let playlist_id = before.playlists[0].id.clone();
        let ids: Vec<_> = (0..HISTORY_LIMIT + 2).map(|i| format!("ep_{i}")).collect();
        for id in &ids {
            let add = Change::AddEntry {
                playlist_id: playlist_id.clone(),
                episode_id: id.clone(),
                placement: Placement::Last,
            };
            apply_in_place(&mut before, &add, 10);
        }
        let position = Change::ReportPosition {
            playlist_id: playlist_id.clone(),
            episode_id: ids[0].clone(),
            position: 42.0,
            listened_at: 20,
            listening: None,
        };
        apply_in_place(&mut before, &position, 20);
        let start = entries(&before.playlists[0]);
        for (at, id) in (21..).zip(&ids) {
            let finish = Change::FinishEntry {
                episode_id: id.clone(),
                playlist_id: playlist_id.clone(),
            };
            // A finish from a Device with its clock ahead cannot expire the Timeline's anchors.
            let at = if Some(id) == ids.last() {
                at + crate::domain::playlist::TIMELINE_RETENTION_MILLIS
            } else {
                at
            };
            apply_in_place(&mut before, &finish, at);
        }
        apply_in_place(&mut before, &played(&ids[2]), 600);
        assert_eq!(before.playlists[0].history.len(), ids.len());
        let rewind = Change::Rewind {
            playlist_id,
            to: 20,
        };
        let after = apply(&before, &rewind, 700);
        assert_eq!(entries(&after.playlists[0]), start);
        assert!(after.playlists[0].history.is_empty() && after.playlists[0].rewind_history);
        assert_eq!(after.episode_states.len(), 1);
        assert_eq!(
            after.episode_states[&ids[2]],
            before.episode_states[&ids[2]]
        );
        let undo = undo_one(&before, &rewind, 700);
        assert_eq!(undo.finishes.len(), ids.len());
        let restored = undone(after, &undo, 800);
        assert_eq!(restored.playlists[0].history, before.playlists[0].history);
        assert_eq!(restored.episode_states, before.episode_states);
    }

    #[test]
    fn a_rewind_that_cannot_be_put_back_is_refused() {
        let mut before = finished();
        // Undo needs to report c's position again. By then the oldest finishes would expire.
        let old = (0..HISTORY_LIMIT).map(|_| HistoryItem {
            episode_id: "x".into(),
            finished_at: 90,
            followed_by: None,
        });
        before.playlists[0].history.extend(old);
        let rewind = Change::Rewind {
            playlist_id: before.playlists[0].id.clone(),
            to: 200,
        };
        let later = crate::domain::playlist::TIMELINE_RETENTION_MILLIS + 91;
        assert_eq!(undo_one(&before, &rewind, later), Undo::default());
    }

    #[test]
    fn a_withdrawn_edit_leaves_the_others_as_they_were() {
        let mut db = LocalDatabase::open_in_memory().unwrap();
        let edits = [played("a"), unplayed("b"), played("c")];
        let edits: Vec<_> = (0..).zip(edits).map(|(i, c)| op(i, c)).collect();
        for edit in &edits {
            db.append_outbox(edit).unwrap();
        }
        let base = State::initial(PlaybackSettings::default());
        let state = apply_operations(&base, &edits, None).state;
        db.save_state(&state).unwrap();

        let taken = withdraw(&mut db, &["op-0".into(), "op-1".into()]).unwrap();
        assert_eq!(taken, Some(vec![played("a"), unplayed("b")]));
        assert_eq!(db.load_outbox().unwrap(), edits[2..]);
        let left: Vec<_> = db
            .load_state()
            .unwrap()
            .episode_states
            .into_keys()
            .collect();
        assert_eq!(left, ["c"]);

        assert!(withdraw(&mut db, &["op-0".into()]).is_err());
        db.set_meta("userCursor", "1").unwrap();
        assert_eq!(withdraw(&mut db, &["op-2".into()]).unwrap(), None);
        assert_eq!(db.load_outbox().unwrap().len(), 1);
    }
}
