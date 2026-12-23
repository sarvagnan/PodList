//! Bounded server reads that a caller can stop waiting for.

use crate::cancel::Cancel;
use podlist_core::sync::{ListReader, SyncError, SyncTransport};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

/// Requests the server can be working on for one Library, counting abandoned ones.
const MAX_READS: usize = 4;

pub(crate) struct ServerReads {
    transport: Arc<dyn SyncTransport>,
    /// Each remembers the continuations of the list it last read from an older server.
    spare: Mutex<Vec<ListReader>>,
    running: Mutex<usize>,
    freed: Condvar,
}

/// No further request leaves once the read is cancelled. One already sent can't be recalled.
pub(crate) struct Stoppable {
    transport: Arc<dyn SyncTransport>,
    cancel: Arc<Cancel>,
}

impl SyncTransport for Stoppable {
    fn request(&self, method: &str, path: &str, body: Option<&str>) -> Result<String, SyncError> {
        if self.cancel.stopped() {
            return Err(SyncError::InvalidResponse("Cancelled".into()));
        }
        self.transport.request(method, path, body)
    }
}

/// Tells the waiting caller that the read ended, even if it panicked.
struct Done<T>(Sender<Option<T>>);

impl<T> Drop for Done<T> {
    fn drop(&mut self) {
        let _ = self.0.send(None);
    }
}

struct Slot<'a>(&'a ServerReads);

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        *self
            .0
            .running
            .lock()
            .unwrap_or_else(PoisonError::into_inner) -= 1;
        self.0.freed.notify_all();
    }
}

impl ServerReads {
    pub fn new(transport: Arc<dyn SyncTransport>) -> Arc<Self> {
        Arc::new(Self {
            transport,
            spare: Mutex::default(),
            running: Mutex::default(),
            freed: Condvar::new(),
        })
    }

    fn slot(&self, cancel: &Cancel) -> Option<Slot<'_>> {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        while *running >= MAX_READS {
            if cancel.stopped() {
                return None;
            }
            running = self
                .freed
                .wait_timeout(running, Duration::from_millis(50))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        *running += 1;
        Some(Slot(self))
    }

    /// `None` as soon as `cancel` stops, while the request itself runs out on a thread of
    /// its own. An HTTP call here can't be interrupted, and a client that waited for it
    /// would hold up the next search.
    pub fn read<T: Send + 'static>(
        self: &Arc<Self>,
        cancel: &Arc<Cancel>,
        work: impl FnOnce(&mut ListReader, &Stoppable) -> Result<T, SyncError> + Send + 'static,
    ) -> Option<Result<T, SyncError>> {
        let (tx, rx) = channel();
        let wake = tx.clone();
        cancel.wakes(move || {
            let _ = wake.send(None);
        });
        if cancel.stopped() {
            return None;
        }
        let (reads, watched) = (Arc::clone(self), Arc::clone(cancel));
        let started = thread::Builder::new()
            .name("podlist-server-read".into())
            .spawn(move || {
                let done = Done(tx);
                let Some(_slot) = reads.slot(&watched) else {
                    return;
                };
                let transport = Stoppable {
                    transport: Arc::clone(&reads.transport),
                    cancel: watched,
                };
                let spare =
                    |r: &ServerReads| r.spare.lock().unwrap_or_else(PoisonError::into_inner).pop();
                let mut reader = spare(&reads).unwrap_or_default();
                let result = work(&mut reader, &transport);
                reads
                    .spare
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(reader);
                let _ = done.0.send(Some(result));
            });
        if let Err(error) = started {
            return Some(Err(SyncError::Network(error.to_string())));
        }
        match rx.recv().ok().flatten() {
            None if !cancel.stopped() => Some(Err(SyncError::InvalidResponse(
                "The read stopped before it finished".into(),
            ))),
            _ if cancel.stopped() => None,
            answer => answer,
        }
    }
}
