//! Stopping a read or a long job from another thread.

use podlist_core::storage::LocalDatabase;
use podlist_core::storage::sqlite_bridge::InterruptHandleReexport;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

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

/// One read or job. Cancelling interrupts SQLite and releases every thread waiting for the network.
#[derive(Default)]
pub(crate) struct Cancel {
    stopped: Arc<AtomicBool>,
    interrupt: Mutex<Option<InterruptHandleReexport>>,
    /// With a number for each, and the last number given out.
    wakes: Mutex<(u64, Vec<(u64, Wake)>)>,
}

impl Cancel {
    pub fn stopped(&self) -> bool {
        self.stopped.load(Ordering::Acquire)
    }

    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Release);
        if let Some(handle) = &*self.interrupt() {
            handle.interrupt();
        }
        let wakes = std::mem::take(&mut self.waiting().1);
        for (_, wake) in wakes {
            wake();
        }
    }

    /// Stopping interrupts `db` until what this returns is dropped, and never after: the next
    /// read on the same connection isn't this one's to stop. Check [`Self::stopped`] after this.
    #[must_use]
    pub fn interrupts(&self, db: &LocalDatabase) -> Interrupting<'_> {
        *self.interrupt() = Some(db.interrupt_handle());
        Interrupting(self)
    }

    /// For what looks at it now and then, and may outlive this.
    pub fn flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.stopped)
    }

    /// Held while SQLite is interrupted.
    fn interrupt(&self) -> MutexGuard<'_, Option<InterruptHandleReexport>> {
        self.interrupt
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs `wake` when this stops, unless what it returns has been dropped by then. Check
    /// [`Self::stopped`] after this.
    #[must_use]
    pub fn wakes(&self, wake: impl FnOnce() + Send + 'static) -> Waiting<'_> {
        let mut waiting = self.waiting();
        waiting.0 += 1;
        let number = waiting.0;
        waiting.1.push((number, Box::new(wake)));
        Waiting(self, number)
    }

    fn waiting(&self) -> MutexGuard<'_, (u64, Vec<(u64, Wake)>)> {
        self.wakes.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A read on a connection that others use after it.
pub(crate) struct Interrupting<'a>(&'a Cancel);

impl Drop for Interrupting<'_> {
    fn drop(&mut self) {
        *self.0.interrupt() = None;
    }
}

/// A thread that waits until it has its answer or the job stops.
pub(crate) struct Waiting<'a>(&'a Cancel, u64);

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        self.0.waiting().1.retain(|(number, _)| *number != self.1);
    }
}
