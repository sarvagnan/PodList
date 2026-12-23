//! Stopping a read or a long job from another thread.

use podlist_core::storage::LocalDatabase;
use podlist_core::storage::sqlite_bridge::InterruptHandleReexport;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// Stops a long job between two of its steps, and frees it from a request it waits for.
/// Safe from any thread. Make a new one for each run: it can't be reset.
#[derive(Default, uniffi::Object)]
pub struct CoreCancelToken {
    pub(crate) job: Cancel,
}

#[uniffi::export]
impl CoreCancelToken {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::default()
    }

    pub fn cancel(&self) {
        self.job.stop();
    }

    pub fn is_cancelled(&self) -> bool {
        self.job.stopped()
    }
}

type Wake = Box<dyn FnOnce() + Send>;

/// One read or job. Cancelling interrupts SQLite and releases a caller waiting for the network.
#[derive(Default)]
pub(crate) struct Cancel {
    stopped: AtomicBool,
    interrupt: Mutex<Option<InterruptHandleReexport>>,
    wake: Mutex<Option<Wake>>,
}

impl Cancel {
    pub fn stopped(&self) -> bool {
        self.stopped.load(Ordering::Acquire)
    }

    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Release);
        if let Some(handle) = &*self
            .interrupt
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
        {
            handle.interrupt();
        }
        let wake = self
            .wake
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(wake) = wake {
            wake();
        }
    }

    /// `db` belongs to this read alone. Check [`Self::stopped`] after this.
    pub fn interrupts(&self, db: &LocalDatabase) {
        *self
            .interrupt
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(db.interrupt_handle());
    }

    /// Check [`Self::stopped`] after this.
    pub fn wakes(&self, wake: impl FnOnce() + Send + 'static) {
        *self.wake.lock().unwrap_or_else(PoisonError::into_inner) = Some(Box::new(wake));
    }
}
