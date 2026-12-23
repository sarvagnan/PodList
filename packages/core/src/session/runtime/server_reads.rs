//! Bounded reads from the connected server's `/api/reads/*`, used for the list while
//! this Device's replica can't answer. One thread asks one question at a time over a
//! kept connection, newest list first, so a burst of typing or scrolling never queues
//! work on the server that nobody is waiting for. A new list doesn't wait for the answer
//! to an old one: another thread takes over.

use super::{InternalMsg, SessionActor};
use crate::domain::view_query::ViewQueryInput;
use crate::sync::{ListReader, ListRequest, ServerPodcast, SyncTransport, reads};
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

type Apply = Box<dyn FnOnce(&mut SessionActor) + Send>;

pub(super) enum Job {
    /// A new or changed list. Replaces every list and range still waiting.
    List(ListRequest),
    Range(ListRequest),
    /// Pages a bulk edit needs, then the edit itself.
    Batch {
        request: u64,
        input: Box<ViewQueryInput>,
        offsets: Vec<usize>,
        command: (String, String),
    },
    /// Titles for known Episodes: Entries of a list window, or Up next without one.
    Titles {
        window: Option<(u64, usize)>,
        ids: Vec<String>,
    },
    /// Played and Starred for rows that came from the replica before the first merge.
    Facts {
        ids: Vec<String>,
    },
    Notes {
        id: String,
    },
    Podcasts {
        loaded: Vec<ServerPodcast>,
        continuation: Option<String>,
    },
}

#[derive(Default)]
struct Queue {
    jobs: VecDeque<Job>,
    stopped: bool,
    /// The thread that takes the next job. Earlier ones finish what they're on and end.
    worker: u64,
    /// That thread is reading a list.
    listing: bool,
    threads: usize,
}

pub(super) struct Reader {
    queue: Arc<(Mutex<Queue>, Condvar)>,
    /// Starts the numbered thread.
    start: Box<dyn Fn(u64) + Send>,
}

/// Searches a slow server can still be working on when a newer list goes ahead.
const MAX_THREADS: usize = 4;

impl Drop for Reader {
    fn drop(&mut self) {
        self.with(|q| {
            q.stopped = true;
            q.jobs.clear();
        });
    }
}

impl Reader {
    pub fn spawn(
        transport: impl SyncTransport + Clone + 'static,
        epoch: u64,
        msg_tx: async_channel::Sender<InternalMsg>,
    ) -> Self {
        let queue: Arc<(Mutex<Queue>, Condvar)> = Arc::default();
        let shared = queue.clone();
        let start = move |worker: u64| {
            let (shared, msg_tx, transport) = (shared.clone(), msg_tx.clone(), transport.clone());
            let _ = thread::Builder::new()
                .name("podlist-server-reads".into())
                .spawn(move || {
                    let mut reader = ListReader::default();
                    while let Some(job) = next(&shared, worker) {
                        let (run, again) = perform(&transport, &mut reader, job);
                        let _ = msg_tx.try_send(InternalMsg::Task {
                            profile_epoch: epoch,
                            run,
                        });
                        if let Some(job) = again
                            && let Ok(mut q) = shared.0.lock()
                            && !q.stopped
                        {
                            q.jobs.push_back(job);
                            shared.1.notify_all();
                        }
                    }
                });
        };
        if let Ok(mut q) = queue.0.lock() {
            q.threads = 1;
        }
        start(0);
        Self {
            queue,
            start: Box::new(start),
        }
    }

    fn with(&self, change: impl FnOnce(&mut Queue)) {
        if let Ok(mut q) = self.queue.0.lock() {
            change(&mut q);
        }
        self.queue.1.notify_all();
    }

    pub fn push(&self, job: Job) {
        let mut started = None;
        self.with(|q| {
            // The answer to an earlier list no longer matters, and it can take seconds.
            if matches!(job, Job::List(_)) && q.listing && q.threads < MAX_THREADS {
                q.worker += 1;
                q.threads += 1;
                q.listing = false;
                started = Some(q.worker);
            }
            match &job {
                Job::List(_) => q
                    .jobs
                    .retain(|j| !matches!(j, Job::List(_) | Job::Range(_))),
                Job::Range(ask) => {
                    if q.jobs.iter().any(|j| {
                        matches!(j, Job::Range(r) if (r.request, r.offset) == (ask.request, ask.offset))
                    }) {
                        return;
                    }
                }
                Job::Notes { .. } => q.jobs.retain(|j| !matches!(j, Job::Notes { .. })),
                _ => {}
            }
            // The sidebar fills in behind whatever the user asked for.
            let behind = q
                .jobs
                .iter()
                .position(|j| matches!(j, Job::Podcasts { .. }))
                .unwrap_or(q.jobs.len());
            q.jobs.insert(behind, job);
        });
        if let Some(worker) = started {
            (self.start)(worker);
        }
    }

    pub fn cancel_range(&self, page: usize) {
        self.with(|q| {
            q.jobs
                .retain(|j| !matches!(j, Job::Range(r) if r.offset == page));
        });
    }
}

fn next(shared: &(Mutex<Queue>, Condvar), worker: u64) -> Option<Job> {
    let mut q = shared.0.lock().ok()?;
    loop {
        if q.stopped || q.worker != worker {
            q.threads -= 1;
            return None;
        }
        if let Some(job) = q.jobs.pop_front() {
            q.listing = matches!(job, Job::List(_) | Job::Range(_));
            return Some(job);
        }
        q.listing = false;
        q = shared.1.wait(q).ok()?;
    }
}

fn perform(
    transport: &impl SyncTransport,
    reader: &mut ListReader,
    job: Job,
) -> (Apply, Option<Job>) {
    match job {
        Job::List(ask) => {
            let result = reader.read(transport, &ask.input, ask.offset);
            (
                Box::new(move |actor| actor.server_list_loaded(ask.request, result)),
                None,
            )
        }
        Job::Range(ask) => {
            let result = reader.read(transport, &ask.input, ask.offset);
            (
                Box::new(move |actor| actor.server_range_loaded(ask.request, ask.offset, result)),
                None,
            )
        }
        Job::Batch {
            request,
            input,
            offsets,
            command,
        } => {
            let result: Result<Vec<_>, _> = offsets
                .into_iter()
                .map(|offset| reader.read(transport, &input, offset))
                .collect();
            (
                Box::new(move |actor| actor.server_batch_loaded(request, result, command)),
                None,
            )
        }
        Job::Titles { window, ids } => {
            let result = reads::read_titles(transport, &ids);
            (
                Box::new(move |actor| actor.server_titles_loaded(window, ids, result)),
                None,
            )
        }
        Job::Facts { ids } => {
            let result = reads::read_titles(transport, &ids);
            (
                Box::new(move |actor| actor.server_facts_loaded(ids, result)),
                None,
            )
        }
        Job::Notes { id } => {
            let detail = super::stream::fetch(transport, &id);
            (
                Box::new(move |actor| actor.server_notes_loaded(id, detail)),
                None,
            )
        }
        Job::Podcasts {
            mut loaded,
            continuation,
        } => {
            let page = reads::read_podcasts(transport, continuation.as_deref());
            let Ok((podcasts, continuation)) = page else {
                // The replica supplies the sidebar as its own pages arrive.
                return (Box::new(|_| {}), None);
            };
            loaded.extend(podcasts);
            let again = continuation.map(|token| Job::Podcasts {
                loaded: loaded.clone(),
                continuation: Some(token),
            });
            (
                Box::new(move |actor| actor.server_podcasts_loaded(loaded)),
                again,
            )
        }
    }
}
