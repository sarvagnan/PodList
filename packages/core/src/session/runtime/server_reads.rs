//! Bounded reads from the connected server's `/api/reads/*`, used for the list while
//! this Device's replica can't answer. One thread asks one question at a time over a
//! kept connection, newest list first, so a burst of typing or scrolling never queues
//! work on the server that nobody is waiting for. A new list doesn't wait for the answer
//! to an old one: another thread takes over.

use super::{InternalMsg, SessionActor};
use crate::domain::view_query::ViewQueryInput;
use crate::storage::{BLOCK_SIZE, EpisodeSummary};
use crate::sync::{SyncError, SyncTransport};
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

/// Rows per list request. A multiple of the UI's block, within the server's 200.
pub(super) const PAGE: usize = BLOCK_SIZE * 3;
/// Pages to follow on a server that only pages forward before giving up on a far jump.
const MAX_WALK: usize = 25;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub(super) struct Cursors {
    pub state: i64,
    pub library: i64,
}

#[derive(Debug, Clone)]
pub(super) struct ListPage {
    pub offset: usize,
    pub total: usize,
    pub cursors: Cursors,
    pub rows: Vec<EpisodeSummary>,
}

/// A Podcast as the server lists it, for the sidebar until its own rows arrive.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub(super) struct ServerPodcast {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub unplayed: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: String,
    #[serde(default)]
    subscription_id: String,
    title: String,
    podcast: String,
    #[serde(default)]
    published: i64,
    duration: Option<f64>,
    artwork_url: Option<String>,
    #[serde(default)]
    website_url: Option<String>,
    #[serde(default)]
    played: bool,
    #[serde(default)]
    starred: bool,
}

impl From<Row> for EpisodeSummary {
    fn from(r: Row) -> Self {
        Self {
            id: r.id,
            subscription_id: r.subscription_id,
            title: r.title,
            podcast: r.podcast,
            published: r.published,
            duration: r.duration,
            entry_position: None,
            is_cursor: false,
            played: r.played,
            starred: r.starred,
            artwork_url: r.artwork_url,
            website_url: r.website_url,
            audio_url: String::new(),
        }
    }
}

#[derive(Deserialize)]
struct Page<T> {
    items: Vec<T>,
    total: usize,
    continuation: Option<String>,
    cursors: Cursors,
    offset: Option<usize>,
}

/// Follows one list. Servers that predate `offset` are walked with their continuations.
#[derive(Default)]
struct Walk {
    list: String,
    tokens: BTreeMap<usize, String>,
}

impl Walk {
    fn read(
        &mut self,
        transport: &impl SyncTransport,
        input: &ViewQueryInput,
        offset: usize,
    ) -> Result<ListPage, SyncError> {
        let base = json!({
            "filter": input.filter,
            "sort": input.sort,
            "limit": input.limit,
            "pageSize": PAGE,
        });
        let list = base.to_string();
        if self.list != list {
            *self = Self {
                list,
                tokens: BTreeMap::new(),
            };
        }
        let ask = |extra: (&str, serde_json::Value)| -> Result<Page<Row>, SyncError> {
            let mut body = base.clone();
            body[extra.0] = extra.1;
            let text = transport.request("POST", "/api/reads/filter", Some(&body.to_string()))?;
            Ok(serde_json::from_str(&text)?)
        };
        let done = |page: Page<Row>| ListPage {
            offset,
            total: page.total,
            cursors: page.cursors,
            rows: page.items.into_iter().map(Into::into).collect(),
        };
        if self.tokens.is_empty() {
            let page = ask(("offset", offset.into()))?;
            if page.offset == Some(offset) {
                return Ok(done(page));
            }
            // This is the first page, whatever was asked for.
            if let Some(token) = &page.continuation {
                self.tokens.insert(PAGE, token.clone());
            }
            if offset == 0 || offset >= page.total {
                return Ok(done(page));
            }
        } else if offset == 0 {
            let page = ask(("offset", 0.into()))?;
            self.tokens.clear();
            if let Some(token) = &page.continuation {
                self.tokens.insert(PAGE, token.clone());
            }
            return Ok(done(page));
        }
        for _ in 0..MAX_WALK {
            let Some((&at, token)) = self.tokens.range(..=offset).next_back() else {
                break;
            };
            let page = match ask(("continuation", token.clone().into())) {
                Ok(page) => page,
                Err(error) => {
                    // Changed or expired. The next read starts again from the top.
                    self.tokens.clear();
                    return Err(error);
                }
            };
            if let Some(token) = &page.continuation {
                self.tokens.insert(at + PAGE, token.clone());
            }
            if at == offset {
                return Ok(done(page));
            }
            if page.continuation.is_none() {
                break;
            }
        }
        Err(SyncError::InvalidResponse(
            "This part of the list opens when syncing finishes".into(),
        ))
    }
}

type Apply = Box<dyn FnOnce(&mut SessionActor) + Send>;

pub(super) enum Job {
    /// A new or changed list. Replaces every list and range still waiting.
    List {
        request: u64,
        input: Box<ViewQueryInput>,
        offset: usize,
    },
    Range {
        request: u64,
        input: Box<ViewQueryInput>,
        offset: usize,
    },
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
                    let mut walk = Walk::default();
                    while let Some(job) = next(&shared, worker) {
                        let (run, again) = perform(&transport, &mut walk, job);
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
            if matches!(job, Job::List { .. }) && q.listing && q.threads < MAX_THREADS {
                q.worker += 1;
                q.threads += 1;
                q.listing = false;
                started = Some(q.worker);
            }
            match &job {
                Job::List { .. } => q
                    .jobs
                    .retain(|j| !matches!(j, Job::List { .. } | Job::Range { .. })),
                Job::Range {
                    request, offset, ..
                } => {
                    if q.jobs.iter().any(|j| {
                        matches!(j, Job::Range { request: r, offset: o, .. } if r == request && o == offset)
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
                .retain(|j| !matches!(j, Job::Range { offset, .. } if *offset == page));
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
            q.listing = matches!(job, Job::List { .. } | Job::Range { .. });
            return Some(job);
        }
        q.listing = false;
        q = shared.1.wait(q).ok()?;
    }
}

/// One retry covers a kept connection the server had already closed.
fn retry<T>(mut read: impl FnMut() -> Result<T, SyncError>) -> Result<T, SyncError> {
    match read() {
        Err(SyncError::Network(_)) => {
            thread::sleep(Duration::from_millis(100));
            read()
        }
        other => other,
    }
}

fn titles(
    transport: &impl SyncTransport,
    ids: &[String],
) -> Result<Vec<EpisodeSummary>, SyncError> {
    let mut rows = Vec::with_capacity(ids.len());
    for ids in ids.chunks(200) {
        let body = json!({ "ids": ids }).to_string();
        let text = retry(|| transport.request("POST", "/api/reads/episodes", Some(&body)))?;
        let page: Vec<Row> = serde_json::from_str(&text)?;
        rows.extend(page.into_iter().map(EpisodeSummary::from));
    }
    Ok(rows)
}

fn perform(transport: &impl SyncTransport, walk: &mut Walk, job: Job) -> (Apply, Option<Job>) {
    match job {
        Job::List {
            request,
            input,
            offset,
        } => {
            let result = retry(|| walk.read(transport, &input, offset));
            (
                Box::new(move |actor| actor.server_list_loaded(request, result)),
                None,
            )
        }
        Job::Range {
            request,
            input,
            offset,
        } => {
            let result = retry(|| walk.read(transport, &input, offset));
            (
                Box::new(move |actor| actor.server_range_loaded(request, offset, result)),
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
                .map(|offset| retry(|| walk.read(transport, &input, offset)))
                .collect();
            (
                Box::new(move |actor| actor.server_batch_loaded(request, result, command)),
                None,
            )
        }
        Job::Titles { window, ids } => {
            let result = titles(transport, &ids);
            (
                Box::new(move |actor| actor.server_titles_loaded(window, ids, result)),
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
            let path = match &continuation {
                Some(token) => {
                    let token: String =
                        url::form_urlencoded::byte_serialize(token.as_bytes()).collect();
                    format!("/api/reads/subscriptions?pageSize=200&continuation={token}")
                }
                None => "/api/reads/subscriptions?pageSize=200".into(),
            };
            let page = retry(|| transport.request("GET", &path, None))
                .and_then(|text| Ok(serde_json::from_str::<Page<ServerPodcast>>(&text)?));
            let Ok(page) = page else {
                // The replica supplies the sidebar as its own pages arrive.
                return (Box::new(|_| {}), None);
            };
            loaded.extend(page.items);
            let again = page.continuation.map(|token| Job::Podcasts {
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]
    use super::*;
    use crate::domain::types::{ViewFilter, ViewSort};
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Server {
        rows: usize,
        random: bool,
        requests: AtomicUsize,
    }
    impl SyncTransport for Server {
        fn request(&self, _: &str, path: &str, body: Option<&str>) -> Result<String, SyncError> {
            assert_eq!(path, "/api/reads/filter");
            self.requests.fetch_add(1, Ordering::Relaxed);
            let body: serde_json::Value = serde_json::from_str(body.unwrap()).unwrap();
            let size = body["pageSize"].as_u64().unwrap() as usize;
            let token = body["continuation"].as_str().map(|t| t.parse().unwrap());
            let asked = body["offset"].as_u64().map(|n| n as usize);
            let start = token.or(asked.filter(|_| self.random)).unwrap_or(0);
            let end = self.rows.min(start + size);
            let items: Vec<_> = (start..end)
                .map(|n| {
                    json!({"id": n.to_string(), "title": "T", "podcast": "P", "published": 1,
                    "duration": null, "artworkUrl": null, "played": false, "starred": false})
                })
                .collect();
            let mut page = json!({"items": items, "total": self.rows,
                "cursors": {"state": 1, "library": 1},
                "continuation": (!self.random && end < self.rows).then(|| end.to_string())});
            if self.random && asked.is_some() {
                page["offset"] = json!(start);
            }
            Ok(page.to_string())
        }
    }

    fn all() -> ViewQueryInput {
        ViewQueryInput {
            filter: ViewFilter::default(),
            sort: ViewSort::PublishedDesc,
            limit: None,
        }
    }

    #[test]
    fn any_page_reads_directly_or_by_walking_an_older_server() {
        for (random, expected) in [(true, 3), (false, 7)] {
            let server = Server {
                rows: 1000,
                random,
                requests: AtomicUsize::new(0),
            };
            let mut walk = Walk::default();
            for offset in [PAGE * 4, PAGE * 2, 0] {
                let page = walk.read(&server, &all(), offset).unwrap();
                assert_eq!((page.offset, page.total), (offset, 1000));
                assert_eq!(page.rows[0].id, offset.to_string());
                assert_eq!(page.rows.len(), PAGE.min(1000 - offset));
            }
            // The older server answers the first page, then one page per step (5). The
            // tokens in hand make each later jump a single request.
            assert_eq!(server.requests.load(Ordering::Relaxed), expected);
        }
    }

    #[test]
    fn a_far_jump_on_an_older_server_is_refused_not_misplaced() {
        let server = Server {
            rows: 1_000_000,
            random: false,
            requests: AtomicUsize::new(0),
        };
        assert!(Walk::default().read(&server, &all(), PAGE * 2000).is_err());
        assert!(server.requests.load(Ordering::Relaxed) <= MAX_WALK + 1);
    }
}
