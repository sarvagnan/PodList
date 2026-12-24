//! Read-only connections that a Library keeps between two long reads.
//!
//! A new connection has to read the schema and every page again. Each list would pay for that,
//! and a search does for each letter.
//!
//! A connection in here has no transaction open. So it holds up no checkpoint, the log can start
//! again, and its next read sees every commit. All of them close with the Library.

use crate::cancel::Cancel;
use crate::{CoreFfiError, CoreLibrary, err_msg};
use podlist_core::storage::{LocalDatabase, StorageError};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Reads mostly follow each other. Each connection can keep 16 MB of the file in memory, so one
/// that was opened for a second read at the same time isn't kept.
const KEPT: usize = 1;

impl CoreLibrary {
    /// A read that can take long, without a lock. `None` if it was cancelled. Fails only if it
    /// couldn't begin.
    pub(crate) fn long_read<T>(
        &self,
        cancel: &Cancel,
        read: impl FnOnce(&mut LocalDatabase) -> Result<T, StorageError>,
    ) -> Result<Option<Result<T, StorageError>>, CoreFfiError> {
        if cancel.stopped() {
            return Ok(None);
        }
        let result = match &self.path {
            Some(path) => self.readers.read(path, |db| {
                let _interrupting = cancel.interrupts(db);
                if cancel.stopped() {
                    return Ok(None);
                }
                db.stop_when(Some(cancel.flag()))?;
                let result = read(db);
                db.stop_when(None)?;
                match result {
                    // The connection is as good as before.
                    Err(_) if cancel.stopped() => Ok(None),
                    result => result.map(Some),
                }
            }),
            // Only tests and previews keep a Library in memory.
            None => read(&mut *self.db.lock().map_err(err_msg)?).map(Some),
        };
        Ok(if cancel.stopped() {
            None
        } else {
            result.transpose()
        })
    }
}

#[derive(Default)]
pub(crate) struct Readers(Mutex<Vec<LocalDatabase>>);

impl Readers {
    /// Never waits for another read, or for a writer.
    fn read<T>(
        &self,
        path: &Path,
        read: impl FnOnce(&mut LocalDatabase) -> Result<T, StorageError>,
    ) -> Result<T, StorageError> {
        let kept = self.kept().pop();
        let mut db = match kept {
            Some(db) => db,
            None => LocalDatabase::open_read_only(path)?,
        };
        // A read that panics or fails takes its connection with it.
        let result = read(&mut db)?;
        if db.connection().is_autocommit() {
            let mut kept = self.kept();
            if kept.len() < KEPT {
                kept.push(db);
            }
        }
        Ok(result)
    }

    fn kept(&self) -> MutexGuard<'_, Vec<LocalDatabase>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.kept().len()
    }
}
