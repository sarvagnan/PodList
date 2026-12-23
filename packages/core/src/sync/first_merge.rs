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
//! Neither needs a guess, or a read that grows with the Library.

use super::SyncError;
use crate::domain::edit_history::inverse_changes;
use crate::domain::reducer::{apply_in_place, apply_operations};
use crate::domain::types::{Change, Operation, PlaybackSettings, PlayedSource, State};
use crate::storage::LocalDatabase;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// What undoes each edit that was waiting at the first merge. The session takes it.
const UNDO_KEY: &str = "firstMergeUndo";

/// Edits that put back what others replaced.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Undo {
    pub changes: Vec<Change>,
    /// When Episodes were Played before. Marking one Played again keeps that time.
    pub played_at: HashMap<String, i64>,
}

/// By operation. `None` for an edit that can't be undone from the State alone.
pub(crate) type UndoEach = HashMap<String, Option<Undo>>;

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
    changes
        .filter_map(|change| match change {
            Change::MarkPlayed { episode_id, .. } | Change::MarkUnplayed { episode_id } => {
                let played = before.episode_states.get(episode_id)?.played.as_ref()?;
                Some((episode_id.clone(), played.at))
            }
            _ => None,
        })
        .collect()
}

/// What undoes one edit. Marking an Episode Played again by the Playlist it's still in would
/// also list it as just finished in that Playlist's History, so its Entry steps out first.
/// The changes that follow put the Entry back anyway.
pub(crate) fn undo_one(before: &State, change: &Change, at: i64) -> Vec<Change> {
    let mut undo = inverse_changes(before, change, at);
    if let Some(Change::MarkPlayed {
        episode_id,
        source: PlayedSource::Playback { playlist_id },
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
    undo
}

/// What undoes each of these edits alone, given the State before the first of them.
pub(crate) fn undo_each(before: &State, edits: &[Operation]) -> UndoEach {
    let mut state = before.clone();
    edits
        .iter()
        .map(|op| {
            // A Rewind takes the State after it too.
            let undo = (!matches!(op.change, Change::Rewind { .. })).then(|| Undo {
                changes: undo_one(&state, &op.change, op.recorded_at),
                played_at: played_at(&state, std::iter::once(&op.change)),
            });
            apply_in_place(&mut state, &op.change, op.recorded_at);
            (op.id.clone(), undo)
        })
        .collect()
}

/// What undoes these edits together, the last one first.
pub(crate) fn undo_all(ids: &[String], each: &UndoEach) -> Option<Undo> {
    let mut all = Undo::default();
    for id in ids.iter().rev() {
        let undo = each.get(id)?.as_ref()?;
        all.changes.extend(undo.changes.iter().cloned());
        // An Episode edited twice was first Played when the earlier edit says.
        all.played_at.extend(undo.played_at.clone());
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
        let base = match db.get_meta("confirmedState")? {
            Some(raw) => serde_json::from_str(&raw)?,
            None => State::initial(PlaybackSettings::default()),
        };
        let state = apply_operations(&base, &left, None).state;
        db.forget_sent(ids.into_iter())?;
        db.write_state(&state, &[], None)?;
        Ok(Some(taken.into_iter().map(|op| op.change).collect()))
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::domain::types::{Entry, EpisodeState, Placement, Played};

    fn op(sequence: i64, change: Change) -> Operation {
        Operation {
            id: format!("op-{sequence}"),
            device_id: "desktop".into(),
            sequence,
            recorded_at: 1_000 + sequence,
            change,
        }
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
        assert_eq!(undo.played_at, HashMap::from([("x".into(), 7)]));

        let mut state = after;
        for change in &undo.changes {
            let at = match change {
                Change::MarkPlayed { episode_id, .. } => undo.played_at[episode_id],
                _ => 1_000,
            };
            apply_in_place(&mut state, change, at);
        }
        assert_eq!(state.episode_states, before.episode_states);
        let entries = |s: &State| -> Vec<_> {
            let entries = s.playlists[0].entries.iter();
            entries
                .map(|e| (e.episode_id.clone(), e.position))
                .collect()
        };
        assert_eq!(entries(&state), entries(&before));
        assert_eq!(state.playlists[0].cursor, before.playlists[0].cursor);
    }

    #[test]
    fn an_edit_with_no_known_undo_leaves_none_for_its_step() {
        let rewind = Change::Rewind {
            playlist_id: "default".into(),
            to: 0,
        };
        let edits = [op(0, played("a")), op(1, rewind)];
        let each = undo_each(&server(), &edits);
        let ids = ["op-0", "op-1"].map(String::from);
        assert!(undo_all(&ids[..1], &each).is_some());
        assert!(undo_all(&ids, &each).is_none());
        assert!(undo_all(&["elsewhere".into()], &each).is_none());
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
