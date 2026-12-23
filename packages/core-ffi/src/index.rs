//! Search indexing that was left for later, with progress and cancellation.

use crate::cancel::CoreCancelToken;
use crate::{CoreFfiError, CoreLibrary, err_msg};
use podlist_core::storage::{LocalDatabase, StorageError};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

/// Episodes per write. Small enough that an edit never waits long for its turn.
const BATCH: u32 = 64;
/// Between writes. `std`'s mutex isn't fair, so without this an edit could starve.
const PAUSE: Duration = Duration::from_millis(1);

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CoreSearchIndexProgress {
    /// Episodes on this Device.
    pub episodes: u64,
    /// Those whose text isn't in the search index yet. Searches still find them, slower.
    pub waiting: u64,
    /// The first import has finished, so `episodes` is the whole Library.
    pub catalogue_complete: bool,
}

/// Called on the thread that runs [`CoreLibrary::index_search`], with no lock held.
#[uniffi::export(callback_interface)]
pub trait CoreSearchIndexListener: Send + Sync {
    fn progressed(&self, progress: CoreSearchIndexProgress);
}

fn progress(db: &LocalDatabase) -> Result<CoreSearchIndexProgress, StorageError> {
    let waiting: i64 =
        db.connection()
            .query_row("SELECT count(*) FROM episode_search_pending", [], |r| {
                r.get(0)
            })?;
    Ok(CoreSearchIndexProgress {
        episodes: db.catalogue_size()? as u64,
        waiting: waiting.max(0) as u64,
        catalogue_complete: db.catalogue_complete()?,
    })
}

#[uniffi::export]
impl CoreLibrary {
    /// Doesn't wait for a sync or an index that is running.
    pub fn search_index_progress(&self) -> Result<CoreSearchIndexProgress, CoreFfiError> {
        self.view(progress)
    }

    /// Index what is waiting, a few Episodes at a time. Blocks: call it off the main
    /// thread. Edits and syncs go ahead between batches. Cancelling keeps what was
    /// indexed, and the next call continues from there.
    pub fn index_search(
        &self,
        cancel: Arc<CoreCancelToken>,
        listener: Box<dyn CoreSearchIndexListener>,
    ) -> Result<CoreSearchIndexProgress, CoreFfiError> {
        let mut now = self.view(progress)?;
        while !cancel.is_cancelled() {
            let done = {
                let mut db = self.db.lock().map_err(err_msg)?;
                db.index_pending_episodes(BATCH).map_err(err_msg)?
            };
            if done == 0 {
                break;
            }
            // Counting them all again each time would make a large index quadratic.
            now.waiting = now.waiting.saturating_sub(done as u64);
            listener.progressed(now.clone());
            thread::sleep(PAUSE);
        }
        self.view(progress)
    }
}
