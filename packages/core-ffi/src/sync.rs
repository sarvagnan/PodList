//! A sync that a host can follow, stop and go on with later.

use crate::cancel::CoreCancelToken;
use crate::server_reads::unless_cancelled;
use crate::{
    CoreBrowserServer, CoreFfiError, CoreLibrary, CoreReadFailure, err_msg, parse_device_kind,
};
use podlist_core::domain::types::DeviceKind;
use podlist_core::sync::{
    HttpTransport, ImportStep, ServerAddress, SyncClient, SyncError, SyncTransport,
};
use std::sync::{Arc, MutexGuard, TryLockError};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum CoreSyncStep {
    /// Playlists, Views, Played and Starred are up to date, and edits made here were sent.
    State,
    /// Another page of Podcasts and Episodes is saved.
    Catalogue,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CoreSyncProgress {
    pub step: CoreSyncStep,
    /// Episodes this call has saved. A resumed import starts from zero again.
    pub received: u64,
    /// Episodes on this Device.
    pub episodes: u64,
}

/// Called on the thread that runs [`CoreLibrary::sync_in_pages`], with no lock held. What it
/// reports is saved, whatever happens next.
#[uniffi::export(callback_interface)]
pub trait CoreSyncListener: Send + Sync {
    fn progressed(&self, progress: CoreSyncProgress);
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum CoreSyncEnd {
    /// The whole Library is here. Its text may still wait for [`CoreLibrary::index_search`].
    Complete,
    /// Stopped by the token. The next sync goes on after the last page saved.
    Cancelled,
    /// As for `Cancelled`, the pages already saved stay.
    Failed { failure: CoreReadFailure },
}

/// Fails at once when cancelled, also while the server is still working on an answer. An edit
/// already sent may arrive all the same: it stays queued, and the server ignores it next time.
struct Cancellable {
    transport: Arc<dyn SyncTransport>,
    cancel: Arc<CoreCancelToken>,
}

impl SyncTransport for Cancellable {
    fn request(&self, method: &str, path: &str, body: Option<&str>) -> Result<String, SyncError> {
        let transport = Arc::clone(&self.transport);
        let (method, path) = (method.to_owned(), path.to_owned());
        let body = body.map(str::to_owned);
        unless_cancelled(&self.cancel.job, move || {
            Some(transport.request(&method, &path, body.as_deref()))
        })
        .unwrap_or_else(|| Err(SyncError::InvalidResponse("Cancelled".into())))
    }

    fn stopped(&self) -> bool {
        self.cancel.is_cancelled()
    }
}

impl CoreLibrary {
    /// One sync at a time. `None` if cancelled while waiting for another.
    fn sync_turn(&self, cancel: &CoreCancelToken) -> Option<MutexGuard<'_, ()>> {
        while !cancel.is_cancelled() {
            match self.sync_lock.try_lock() {
                Ok(turn) => return Some(turn),
                Err(TryLockError::Poisoned(turn)) => return Some(turn.into_inner()),
                Err(TryLockError::WouldBlock) => thread::sleep(Duration::from_millis(10)),
            }
        }
        None
    }

    pub(crate) fn sync_over(
        &self,
        transport: Arc<dyn SyncTransport>,
        device_name: &str,
        device_kind: DeviceKind,
        cancel: Arc<CoreCancelToken>,
        listener: &dyn CoreSyncListener,
    ) -> CoreSyncEnd {
        let Some(_turn) = self.sync_turn(&cancel) else {
            return CoreSyncEnd::Cancelled;
        };
        let mut episodes = 0;
        let transport = Cancellable {
            transport,
            cancel: Arc::clone(&cancel),
        };
        let synced = SyncClient::new(transport)
            .with_device_kind(device_kind)
            .import_with_db_mutex(&self.db, device_name, &mut |step, received| {
                self.changed();
                // Only a number to show, so a failed read keeps the last one.
                if let Ok(count) = self.view(|db| db.catalogue_size()) {
                    episodes = count as u64;
                }
                listener.progressed(CoreSyncProgress {
                    step: match step {
                        ImportStep::State => CoreSyncStep::State,
                        ImportStep::Catalogue => CoreSyncStep::Catalogue,
                    },
                    received: received as u64,
                    episodes,
                });
            });
        self.changed();
        match synced {
            Ok(()) => CoreSyncEnd::Complete,
            Err(_) if cancel.is_cancelled() => CoreSyncEnd::Cancelled,
            Err(error) => CoreSyncEnd::Failed {
                failure: error.into(),
            },
        }
    }
}

#[uniffi::export]
impl CoreLibrary {
    /// Sync, and for a first sync import the whole Library, a page at a time. Blocks: call it
    /// off the main thread. Browsing, edits and indexing go ahead meanwhile.
    ///
    /// Each page is saved with the place to go on from, so a sync that was cancelled, failed or
    /// killed continues there, also in a new process. Cancelling returns without waiting for
    /// the server. Edits made meanwhile are sent between pages.
    ///
    /// Search indexing is left for [`CoreLibrary::index_search`]: run that afterwards, whatever
    /// this returns. Episodes are found before they are indexed, only slower.
    ///
    /// A list open in the browser stays as it is until the host calls `refresh`. Do so once this
    /// returns, not for every page.
    ///
    /// Fails only for an address that can't be used. Other failures are in the answer.
    pub fn sync_in_pages(
        &self,
        server: CoreBrowserServer,
        device_name: String,
        device_kind: String,
        cancel: Arc<CoreCancelToken>,
        listener: Box<dyn CoreSyncListener>,
    ) -> Result<CoreSyncEnd, CoreFfiError> {
        let address = ServerAddress::parse(&server.origin, server.allow_insecure_localhost)
            .map_err(err_msg)?;
        let kind = parse_device_kind(&device_kind);
        let mut transport =
            HttpTransport::new(address, self.access.clone()).with_user_agent(server.user_agent);
        if kind == DeviceKind::Android {
            transport = transport.with_android_timeouts();
        }
        Ok(self.sync_over(Arc::new(transport), &device_name, kind, cancel, &*listener))
    }
}

#[cfg(target_os = "android")]
mod android;

#[cfg(test)]
mod tests;
