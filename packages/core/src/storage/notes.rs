//! What a Library keeps for search besides what the server sent, and where.

use super::database::StorageError;
use crate::domain::mentions;
use crate::domain::types::Episode;
use rusqlite::Connection;
use rusqlite::types::ToSqlOutput;

/// What is worked out from an Episode before it is saved, so that other threads can.
pub(crate) struct Derived {
    pub title_folded: String,
    pub notes: FoldedNotes,
    pub chapters: String,
}

/// Notes as search compares them.
pub(crate) enum FoldedNotes {
    /// What SQLite's `lower()` makes of them.
    Lower,
    Other(String),
}

impl Derived {
    pub fn of(episode: &Episode) -> Result<Self, StorageError> {
        Ok(Self {
            title_folded: mentions::fold(&episode.title),
            notes: FoldedNotes::of(&episode.description),
            chapters: serde_json::to_string(&episode.chapters)?,
        })
    }
}

impl FoldedNotes {
    fn of(notes: &str) -> Self {
        // `lower()` changes ASCII letters only, and folding also drops NUL.
        if notes.bytes().all(|b| b != 0 && b < 0x80) {
            return Self::Lower;
        }
        let folded = mentions::fold(notes);
        let lower = notes.bytes().map(|b| b.to_ascii_lowercase());
        if folded.len() == notes.len() && folded.bytes().eq(lower) {
            Self::Lower
        } else {
            Self::Other(folded)
        }
    }
}

/// Where a Library keeps [`FoldedNotes`].
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum NotesColumn {
    /// `description_folded` holds all of them.
    Every,
    /// `notes_folded` holds those that `lower()` can't make, and `description_folded` is computed.
    Exceptions,
}

impl NotesColumn {
    pub fn of(conn: &Connection) -> rusqlite::Result<Self> {
        let compact = conn
            .prepare_cached(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_xinfo('episode') WHERE name='notes_folded')",
            )?
            .query_row([], |r| r.get(0))?;
        Ok(if compact {
            Self::Exceptions
        } else {
            Self::Every
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Every => "description_folded",
            Self::Exceptions => "notes_folded",
        }
    }

    pub fn value<'a>(self, episode: &Episode, folded: &'a FoldedNotes) -> ToSqlOutput<'a> {
        match (self, folded) {
            (_, FoldedNotes::Other(folded)) => ToSqlOutput::from(folded.as_str()),
            (Self::Exceptions, FoldedNotes::Lower) => ToSqlOutput::from(rusqlite::types::Null),
            (Self::Every, FoldedNotes::Lower) => {
                ToSqlOutput::from(episode.description.to_ascii_lowercase())
            }
        }
    }
}
