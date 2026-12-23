//! Several edits as one step that can be undone, for clients that keep their own Undo history.
//!
//! The checks, what undoes the edits and the edits themselves all come from one write
//! transaction. So nothing can change between them, and a step that fails leaves no part of
//! itself behind.

use super::client::{SyncClient, SyncError};
use super::first_merge::undo_one;
use super::transport::SyncTransport;
use crate::domain::edit_history::{Restoring, playlist_name_problem, restore_playlist_changes};
use crate::domain::reducer::{apply_in_place, available_trash};
use crate::domain::types::{Change, Operation, PlaybackSettingsOverride, State};
use crate::storage::{LocalDatabase, StorageError};
use std::collections::{HashMap, HashSet};
use std::fmt;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq)]
pub struct Edit {
    pub change: Change,
    /// The id of its Operation. `None` makes one up.
    pub id: Option<String>,
    /// When to record it, if that isn't when the step is made.
    pub at: Option<i64>,
}

impl From<Change> for Edit {
    fn from(change: Change) -> Self {
        Self {
            change,
            id: None,
            at: None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Edited {
    pub operations: Vec<Operation>,
    /// What puts back everything the step replaced, in order.
    pub undo: Vec<Restoring>,
}

#[derive(Debug)]
pub enum EditError {
    /// A reason to show. The Library doesn't allow this step as it is now.
    Refused(String),
    Failed(SyncError),
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(why) => f.write_str(why),
            Self::Failed(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for EditError {}

impl From<SyncError> for EditError {
    fn from(error: SyncError) -> Self {
        Self::Failed(error)
    }
}

impl From<StorageError> for EditError {
    fn from(error: StorageError) -> Self {
        Self::Failed(error.into())
    }
}

fn refuse<T>(why: impl Into<String>) -> Result<T, EditError> {
    Err(EditError::Refused(why.into()))
}

impl<T: SyncTransport> SyncClient<T> {
    /// Record all of these edits, or none.
    ///
    /// A Playlist restored under another name, because its own is taken, records the new name
    /// under the id of the edit followed by `:name`.
    ///
    /// `MarkSubscriptionPlayed`, `RecordListening` and what empties the Trash have no undo. Mark
    /// a Podcast's Episodes instead of the Podcast if the step must have one.
    pub fn record_reversible(
        db: &mut LocalDatabase,
        device_id: &str,
        edits: Vec<Edit>,
        at: i64,
        standalone: bool,
    ) -> Result<Edited, EditError> {
        Self::record_step(db, device_id, edits, at, standalone, false)
    }

    /// Record what [`Self::record_reversible`] returned, or what this did, to redo it.
    ///
    /// Positions count as listened to `at`, or they would lose to the later ones they replace.
    /// A Playlist that is back already, or has its name back, is left as it is.
    pub fn undo_reversible(
        db: &mut LocalDatabase,
        device_id: &str,
        edits: Vec<Edit>,
        at: i64,
        standalone: bool,
    ) -> Result<Edited, EditError> {
        Self::record_step(db, device_id, edits, at, standalone, true)
    }

    fn record_step(
        db: &mut LocalDatabase,
        device_id: &str,
        edits: Vec<Edit>,
        at: i64,
        standalone: bool,
        undoing: bool,
    ) -> Result<Edited, EditError> {
        if edits.is_empty() {
            return Ok(Edited::default());
        }
        db.atomically(|db| {
            let before = db.state_for(edits.iter().map(|edit| &edit.change))?;
            let mut step = Step {
                db,
                state: before.state.clone(),
                overrides: HashMap::new(),
                records: Vec::new(),
                undo: Vec::new(),
                at,
                undoing,
            };
            for (index, edit) in edits.iter().enumerate() {
                step.add(edit, &edits[index + 1..])?;
            }
            let Step { records, undo, .. } = step;
            let mut ids = HashSet::new();
            if !records
                .iter()
                .all(|(id, ..)| !id.is_empty() && ids.insert(id))
            {
                return refuse("Each edit needs an id of its own.");
            }
            Self::check_supported(db, records.iter().map(|(_, change, _)| change), standalone)?;
            let operations = match records.is_empty() {
                true => Vec::new(),
                false => Self::record_in(db, device_id, records, standalone, Some(before))?.0,
            };
            Ok(Edited {
                operations,
                undo: undo.into_iter().rev().flatten().collect(),
            })
        })
    }
}

type Overrides = (PlaybackSettingsOverride, Option<f64>);

/// The edits so far, and the State they lead to, as far as they need it.
struct Step<'a> {
    db: &'a LocalDatabase,
    state: State,
    /// Podcasts whose settings this step changes. They aren't in the State.
    overrides: HashMap<String, Overrides>,
    records: Vec<(String, Change, i64)>,
    /// What undoes each edit.
    undo: Vec<Vec<Restoring>>,
    at: i64,
    undoing: bool,
}

impl Step<'_> {
    fn add(&mut self, edit: &Edit, later: &[Edit]) -> Result<(), EditError> {
        let at = edit.at.unwrap_or(self.at);
        let mut change = edit.change.clone();
        if let Change::ReportPosition { listened_at, .. } = &mut change
            && self.undoing
        {
            *listened_at = self.at;
        }
        // Undoing a restore under another name gives the Playlist its own name back and then
        // deletes it. Nobody sees that name, and the next restore picks one again.
        let passing = matches!(&change, Change::RenamePlaylist { playlist_id: renamed, .. }
            if later.iter().any(|e| matches!(&e.change, Change::DeletePlaylist { playlist_id } if playlist_id == renamed)));
        if !passing {
            if self.is_done(&change) {
                // The opposite step must still take it back.
                self.undo.push(vec![(opposite(&change), None)]);
                return Ok(());
            }
            self.check(&change)?;
            let undo = self.inverse(&change, at)?;
            self.undo.push(undo);
        }
        let changes = match &change {
            Change::RestorePlaylist { playlist_id } => {
                restore_playlist_changes(&self.state, playlist_id, self.at)
            }
            _ => vec![change],
        };
        let id = edit.id.clone();
        let id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
        for (index, change) in changes.into_iter().enumerate() {
            apply_in_place(&mut self.state, &change, at);
            let id = match index {
                0 => id.clone(),
                _ => format!("{id}:name"),
            };
            self.records.push((id, change, at));
        }
        Ok(())
    }

    /// Whether someone else did what this undoes.
    fn is_done(&self, change: &Change) -> bool {
        let live = |id: &str| self.state.playlists.iter().find(|p| p.id == id);
        self.undoing
            && match change {
                Change::RestorePlaylist { playlist_id } => live(playlist_id).is_some(),
                Change::RenamePlaylist { playlist_id, name } => {
                    live(playlist_id).is_some_and(|p| !p.is_default && p.name == *name)
                }
                _ => false,
            }
    }

    fn check(&self, change: &Change) -> Result<(), EditError> {
        let playlists = &self.state.playlists;
        let problem = match change {
            Change::CreatePlaylist { name, .. } => playlist_name_problem(name, playlists, None),
            Change::RenamePlaylist { playlist_id, name } => {
                if !playlists
                    .iter()
                    .any(|p| p.id == *playlist_id && !p.is_default)
                {
                    return refuse("This Playlist cannot be renamed.");
                }
                playlist_name_problem(name, playlists, Some(playlist_id))
            }
            Change::RestorePlaylist { playlist_id } => {
                let trash = available_trash(&self.state, self.at);
                (!trash.iter().any(|t| t.playlist.id == *playlist_id))
                    .then(|| "This Playlist is no longer in Trash.".into())
            }
            _ => None,
        };
        problem.map_or(Ok(()), refuse)
    }

    fn inverse(&mut self, change: &Change, at: i64) -> Result<Vec<Restoring>, EditError> {
        let Change::SetSubscriptionOverrides {
            subscription_id: id,
            playback_settings,
            played_threshold,
        } = change
        else {
            return Ok(undo_one(&self.state, change, at).changes);
        };
        let next = (playback_settings.clone(), *played_threshold);
        let previous = match self.overrides.insert(id.clone(), next) {
            Some(previous) => Some(previous),
            None => {
                let podcast = self.db.subscription(id)?;
                podcast.map(|p| (p.playback_settings, p.played_threshold))
            }
        };
        let undo = previous.map(|(playback_settings, played_threshold)| {
            let subscription_id = id.clone();
            let change = Change::SetSubscriptionOverrides {
                subscription_id,
                playback_settings,
                played_threshold,
            };
            (change, None)
        });
        Ok(undo.into_iter().collect())
    }
}

fn opposite(done: &Change) -> Change {
    match done {
        Change::RestorePlaylist { playlist_id } => Change::DeletePlaylist {
            playlist_id: playlist_id.clone(),
        },
        // The name it has, which is also the one it was to get.
        _ => done.clone(),
    }
}
