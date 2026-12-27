//! Edits that a host can undo.

use crate::{CoreFfiError, CoreLibrary, err_msg};
use podlist_core::domain::edit_history::{Restoring, undo_rewind};
use podlist_core::sync::{Edit, EditError, HttpTransport, SyncClient};

type Client = SyncClient<HttpTransport>;

/// One edit of a step for [`CoreLibrary::record_edits`] or [`CoreLibrary::undo_edits`].
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CoreEdit {
    pub change_json: String,
    /// The id of its Operation. Without one, Rust makes one up.
    #[uniffi(default = None)]
    pub id: Option<String>,
    /// When to record it, if that isn't when the step is made. An Episode that is marked Played
    /// again keeps the time it was Played.
    #[uniffi(default = None)]
    pub at: Option<i64>,
}

impl From<EditError> for CoreFfiError {
    fn from(error: EditError) -> Self {
        match error {
            EditError::Failed(error) => error.into(),
            EditError::Refused(_) => err_msg(error),
        }
    }
}

fn parse(edits: Vec<CoreEdit>) -> Result<Vec<Edit>, CoreFfiError> {
    edits
        .into_iter()
        .map(|edit| {
            Ok(Edit {
                change: serde_json::from_str(&edit.change_json).map_err(err_msg)?,
                id: edit.id,
                at: edit.at,
            })
        })
        .collect()
}

fn to_core(undo: Vec<Restoring>) -> Result<Vec<CoreEdit>, CoreFfiError> {
    undo.into_iter()
        .map(|(change, at)| {
            Ok(CoreEdit {
                change_json: serde_json::to_string(&change).map_err(err_msg)?,
                id: None,
                at,
            })
        })
        .collect()
}

/// Plan an exact Rewind undo for hosts that own their write transaction.
/// Absent if the original finishes or queue cannot be reconstructed.
#[uniffi::export]
pub fn core_undo_rewind(
    before_json: String,
    after_json: String,
    playlist_id: String,
    at: i64,
) -> Result<Option<Vec<CoreEdit>>, CoreFfiError> {
    let before = serde_json::from_str(&before_json).map_err(err_msg)?;
    let after = serde_json::from_str(&after_json).map_err(err_msg)?;
    undo_rewind(&before, &after, &playlist_id, at)
        .map(|undo| to_core(undo.changes))
        .transpose()
}

#[uniffi::export]
impl CoreLibrary {
    /// Record all of these edits as one step, or none of them if this fails. Returns what undoes
    /// the step, for [`CoreLibrary::undo_edits`].
    ///
    /// Refuses a Playlist name that is taken and an id that is used twice or still in the
    /// history or the queue. An id isn't checked against edits that the server has already.
    /// Fails with [`CoreFfiError::ServerTooOld`] if the server can't take one of the edits.
    ///
    /// A Playlist restored under another name, because its own is taken, records that name under
    /// the id of the edit followed by `:name`.
    ///
    /// `MarkSubscriptionPlayed`, `RecordListening` and what empties the Trash have no undo. Mark
    /// a Podcast's Episodes instead of the Podcast if the step must have one.
    pub fn record_edits(
        &self,
        device_id: String,
        edits: Vec<CoreEdit>,
        at: i64,
        standalone: bool,
    ) -> Result<Vec<CoreEdit>, CoreFfiError> {
        let edits = parse(edits)?;
        let mut db = self.db.lock().map_err(err_msg)?;
        let edited = Client::record_reversible(&mut db, &device_id, edits, at, standalone)?;
        self.changed();
        to_core(edited.undo)
    }

    /// Undo or redo a step, all of it or none. Takes what [`CoreLibrary::record_edits`] or this
    /// returned, with ids if the host wants its own, and returns what reverses it.
    pub fn undo_edits(
        &self,
        device_id: String,
        edits: Vec<CoreEdit>,
        at: i64,
        standalone: bool,
    ) -> Result<Vec<CoreEdit>, CoreFfiError> {
        let edits = parse(edits)?;
        let mut db = self.db.lock().map_err(err_msg)?;
        let edited = Client::undo_reversible(&mut db, &device_id, edits, at, standalone)?;
        self.changed();
        to_core(edited.undo)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use crate::CoreSecretsStore;
    use podlist_core::domain::types::State;

    struct NoSecrets;
    impl CoreSecretsStore for NoSecrets {
        fn read(&self, _: String) -> Result<Option<String>, CoreFfiError> {
            Ok(None)
        }
        fn write(&self, _: String, _: String) -> Result<(), CoreFfiError> {
            panic!("an edit wrote a credential")
        }
        fn delete(&self, _: String) -> Result<(), CoreFfiError> {
            panic!("an edit deleted a credential")
        }
    }

    fn edit(change: &str, id: &str) -> CoreEdit {
        CoreEdit {
            change_json: change.into(),
            id: Some(id.into()),
            at: None,
        }
    }

    #[test]
    fn a_host_records_undoes_and_redoes_a_step() {
        let library = CoreLibrary::open_in_memory(Box::new(NoSecrets)).unwrap();
        library
            .set_meta("serverProtocolVersion".into(), "12".into())
            .unwrap();
        let state =
            || -> State { serde_json::from_str(&library.load_state_json().unwrap()).unwrap() };
        let starred = || {
            state()
                .episode_states
                .values()
                .filter(|s| s.starred)
                .count()
        };
        let queued = || -> Vec<String> {
            let db = library.db.lock().unwrap();
            let outbox = db.load_outbox().unwrap();
            outbox.into_iter().map(|op| op.id).collect()
        };
        let star = |id: &str| format!(r#"{{"_tag":"SetStar","episodeId":"{id}","starred":true}}"#);

        let taken = r#"{"_tag":"CreatePlaylist","playlistId":"new","name":"Default","clearOnPlayed":false}"#;
        for broken in [taken, "{}"] {
            let (before, changes) = (state(), library.changes());
            let edits = vec![edit(&star("a"), "one"), edit(broken, "two")];
            assert!(
                library
                    .record_edits("phone".into(), edits, 5, false)
                    .is_err()
            );
            assert_eq!(
                (state(), library.changes(), queued().len()),
                (before, changes, 0)
            );
        }

        let edits = vec![edit(&star("a"), "one"), edit(&star("b"), "two")];
        let changes = library.changes();
        let undo = library
            .record_edits("phone".into(), edits, 5, false)
            .unwrap();
        // An open list finds out from this.
        assert!(library.changes() > changes);
        assert_eq!(starred(), 2);
        let undo = undo.iter().zip(["three", "four"]);
        let undo = undo.map(|(e, id)| edit(&e.change_json, id)).collect();
        let redo = library.undo_edits("phone".into(), undo, 6, false).unwrap();
        assert_eq!(starred(), 0);
        assert_eq!(queued(), ["one", "two", "three", "four"]);
        library.undo_edits("phone".into(), redo, 7, false).unwrap();
        assert_eq!(starred(), 2);
    }
}
