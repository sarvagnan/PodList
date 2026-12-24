//! Paged Episode lists for Swift and Kotlin, over the shared [`LibraryPager`].
//!
//! ```text
//! open / want / refresh ─▶ requests ─▶ load (blocks, any thread, any order) ─▶ apply ─▶ update
//!                             ▲                                                          │
//!                             └──────────────── requests of the update ──────────────────┘
//! ```
//!
//! The host owns threads and UI. It sends every request of an update to
//! [`CoreLibraryBrowser::load`] and brings the answer to [`CoreLibraryBrowser::apply`].
//! An answer that arrives too late changes nothing, so order never matters.
//!
//! `load` holds no lock while the network or a long query runs. It reads on one of the Library's
//! [`Readers`](crate::readers::Readers), and the rest takes short reads on another read-only
//! connection, so an import, an index or a feed refresh never holds up scrolling. Lock order:
//! `inner`, then `CoreLibrary::view`.

use crate::cancel::{Cancel, CoreCancelToken};
use crate::server_reads::{ServerReads, Stoppable};
use crate::{CoreFfiError, CoreLibrary, err_msg};
use podlist_core::domain::types::{State, View};
use podlist_core::domain::view_query::ViewQueryInput;
use podlist_core::storage::{
    BLOCK_SIZE, BatchSelection, EpisodeListQuery, EpisodeOrder, EpisodeSummary, FirstPage,
    LocalDatabase, OrderStamp, PAGE_SIZE, StorageError,
};
use podlist_core::sync::{
    BatchUpdate, HttpTransport, LibraryPager, ListPage, ListReader, ListRequest, ListUpdate,
    ListWindow, RangeUpdate, ServerAddress, SyncError, Want, WindowSource, read_titles,
    show_local_state,
};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

/// Above this many Episodes the first rows are shown before the complete order is read.
const LARGE: usize = 20_000;
/// Largest edit by position that reads its Episodes from the server first.
const SELECTION_LIMIT: usize = 5_000;

fn block_of(row: usize) -> usize {
    row / BLOCK_SIZE * BLOCK_SIZE
}

/// Row numbers from the host, kept where adding a page can't overflow.
fn index(row: u64) -> usize {
    row.min(u64::from(u32::MAX)) as usize
}

/// Rows per [`CoreEpisodeBlock`].
#[uniffi::export]
pub fn core_list_block_size() -> u64 {
    BLOCK_SIZE as u64
}

/// The server a connected Library follows. Its credential stays in the host's
/// [`CoreSecretsStore`](crate::CoreSecretsStore).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CoreBrowserServer {
    pub origin: String,
    pub user_agent: String,
    pub allow_insecure_localhost: bool,
}

#[derive(Debug, Clone, uniffi::Enum)]
pub enum CoreEpisodeList {
    /// The whole Library, newest first. An empty query lists everything.
    Search {
        query: String,
    },
    View {
        /// A `View` as the State holds it.
        view_json: String,
        /// The clock for relative dates, in milliseconds.
        now: i64,
        search: Option<String>,
    },
    Podcast {
        subscription_id: String,
        search: String,
    },
    Playlist {
        playlist_id: String,
        search: Option<String>,
    },
    History {
        playlist_id: String,
    },
    Downloads {
        episode_ids: Vec<String>,
    },
    /// Every Episode of a Podcast that this Device has, newest first, whatever
    /// Unsubscribe took out of the Library. Never asks the server, so during the first
    /// import it's only what has arrived.
    RetainedPodcast {
        subscription_id: String,
    },
}

impl CoreEpisodeList {
    fn query(self) -> Result<EpisodeListQuery, CoreFfiError> {
        Ok(match self {
            Self::Search { query } => EpisodeListQuery::Search { query },
            Self::View {
                view_json,
                now,
                search,
            } => EpisodeListQuery::View {
                view: serde_json::from_str::<View>(&view_json).map_err(err_msg)?,
                now,
                search,
            },
            Self::Podcast {
                subscription_id,
                search,
            } => EpisodeListQuery::Podcast {
                subscription_id,
                search,
            },
            Self::Playlist {
                playlist_id,
                search,
            } => EpisodeListQuery::Playlist {
                playlist_id,
                search: search.filter(|s| !s.trim().is_empty()),
            },
            Self::History { playlist_id } => EpisodeListQuery::History { playlist_id },
            Self::Downloads { episode_ids } => EpisodeListQuery::Downloads { episode_ids },
            Self::RetainedPodcast { subscription_id } => {
                EpisodeListQuery::RetainedPodcast { subscription_id }
            }
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum CoreListSource {
    /// The server until the first import finishes, then this Device.
    Automatic,
    Server,
    /// This Device, even while it has only part of the Library. For when the server
    /// can't be reached.
    Device,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CoreEpisodeRow {
    pub id: String,
    pub subscription_id: String,
    /// Empty when no one has a row for this Episode, such as one that was removed.
    pub title: String,
    pub podcast: String,
    pub published: i64,
    pub duration: Option<f64>,
    /// Only in a Playlist or its History.
    pub entry_position: Option<f64>,
    pub is_cursor: bool,
    pub played: bool,
    pub starred: bool,
    pub artwork_url: Option<String>,
    pub website_url: Option<String>,
    /// Empty for rows from the server. `episode_detail_json` has it after the import.
    pub audio_url: String,
}

impl From<EpisodeSummary> for CoreEpisodeRow {
    fn from(r: EpisodeSummary) -> Self {
        Self {
            id: r.id,
            subscription_id: r.subscription_id,
            title: r.title,
            podcast: r.podcast,
            published: r.published,
            duration: r.duration,
            entry_position: r.entry_position,
            is_cursor: r.is_cursor,
            played: r.played,
            starred: r.starred,
            artwork_url: r.artwork_url,
            website_url: r.website_url,
            audio_url: r.audio_url,
        }
    }
}

/// Consecutive rows from `offset`.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CoreEpisodeBlock {
    pub offset: u64,
    pub rows: Vec<CoreEpisodeRow>,
}

/// Rows `start` up to but not including `end`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct CoreRowRange {
    pub start: u64,
    pub end: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum CoreListStage {
    /// Nothing to show yet.
    Empty,
    /// The server's list.
    Server,
    /// Known Episodes in order, some without a row on this Device.
    Entries,
    /// The first rows, while this Device reads the complete order.
    Preview,
    /// This Device's complete order.
    Complete,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CoreListState {
    /// Rows, positions and selections are only valid for the generation they came with.
    pub generation: u64,
    pub stage: CoreListStage,
    /// In a search preview, only the matches so far.
    pub total: u64,
    pub search_preview: bool,
    /// Matches in names only. Always false unless the core has title previews.
    pub title_preview: bool,
    /// This Device still lacks part of the connected Library.
    pub importing: bool,
    /// A new version of the list is on its way.
    pub waiting: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum CoreListChange {
    /// The answer was for something no longer wanted. Nothing changed.
    Stale,
    /// Rows, scroll position and selection stay valid. `total` can still have changed.
    Kept,
    /// A new generation. Drop the rows and every selection by position.
    Replaced,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum CoreReadFailure {
    /// The server doesn't accept this Device's credential.
    PairingRequired,
    /// This app is older than the server or its Library allows.
    UpdateRequired {
        minimum_version: Option<i64>,
        detail: String,
    },
    /// The server is older than an edit made here needs.
    ServerTooOld {
        /// Missing only if the server refused the edit itself and didn't say.
        minimum_version: Option<i64>,
        server_version: Option<i64>,
        detail: String,
    },
    /// The server couldn't be reached.
    Offline { detail: String },
    /// The server answered with this HTTP status.
    Refused { status: u16 },
    /// The server's answer can't be used.
    Unusable { detail: String },
    /// The Library on this Device couldn't be read.
    Device { detail: String },
}

impl From<SyncError> for CoreReadFailure {
    fn from(error: SyncError) -> Self {
        let detail = error.to_string();
        match error {
            SyncError::Unauthorized => Self::PairingRequired,
            SyncError::Compatibility(c) if c.server_too_old() => Self::ServerTooOld {
                minimum_version: c.minimum_protocol_version,
                server_version: c.server_protocol_version,
                detail,
            },
            SyncError::Compatibility(c) => Self::UpdateRequired {
                minimum_version: c.minimum_protocol_version,
                detail,
            },
            SyncError::Network(_) => Self::Offline { detail },
            SyncError::HttpStatus(status) => Self::Refused { status },
            SyncError::InvalidResponse(_) | SyncError::Json(_) => Self::Unusable { detail },
            SyncError::Storage(_) => Self::Device { detail },
        }
    }
}

/// What to do next, whatever was called: apply `change`, fill in `blocks`, send
/// every request.
#[derive(uniffi::Record)]
pub struct CoreListUpdate {
    pub change: CoreListChange,
    pub list: CoreListState,
    pub blocks: Vec<CoreEpisodeBlock>,
    pub requests: Vec<Arc<CoreListRequest>>,
    /// What was shown stays usable. Call `want` or `refresh` to try again.
    pub failure: Option<CoreReadFailure>,
    /// The Episodes of [`CoreSelection::Read`]. Without them the edit must not be made.
    pub selection: Option<Vec<String>>,
}

#[derive(uniffi::Enum)]
pub enum CoreSelection {
    Ready {
        episode_ids: Vec<String>,
    },
    /// Some rows aren't here. Load and apply this, then use the update's `selection`.
    Read {
        request: Arc<CoreListRequest>,
    },
    /// These positions are from another generation or outside the list.
    Changed,
    /// Wait for [`CoreListStage::Complete`].
    NotReady,
    TooMany {
        limit: u64,
    },
}

/// What decides a list's order. See [`OrderStamp`].
#[derive(Clone)]
struct Stamp {
    order: Option<OrderStamp>,
    changes: u64,
}

impl Stamp {
    fn same(&self, other: &Self) -> bool {
        match (&self.order, &other.order) {
            (Some(a), Some(b)) => a.same(b),
            _ => self.changes == other.changes,
        }
    }
}

enum Job {
    /// The server's list.
    List(ListRequest),
    /// More of it.
    Page(ListRequest),
    /// The server's first matches, while this Device is still searching.
    Assist(ListRequest),
    Top {
        request: u64,
        input: Box<ViewQueryInput>,
        now: i64,
        offset: usize,
        global: bool,
    },
    Block {
        request: u64,
        input: Box<ViewQueryInput>,
        now: i64,
        offset: usize,
    },
    Titles {
        request: u64,
        offset: usize,
        ids: Vec<String>,
    },
    Order {
        query: EpisodeListQuery,
    },
    Selection {
        request: u64,
        input: Box<ViewQueryInput>,
        offsets: Vec<usize>,
        ranges: Vec<[usize; 2]>,
    },
}

/// Work for [`CoreLibraryBrowser::load`]. Dropping it unanswered cancels it.
#[derive(uniffi::Object)]
pub struct CoreListRequest {
    /// The browser it belongs to. Numbers inside `job` are only unique within one.
    browser: u64,
    job: Job,
    cancel: Arc<Cancel>,
}

#[uniffi::export]
impl CoreListRequest {
    /// A `load` in progress returns at once. Safe from any thread, at any time.
    pub fn cancel(&self) {
        self.cancel.stop();
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.stopped()
    }

    pub fn uses_network(&self) -> bool {
        matches!(
            self.job,
            Job::List(_)
                | Job::Page(_)
                | Job::Assist(_)
                | Job::Titles { .. }
                | Job::Selection { .. }
        )
    }
}

impl Drop for CoreListRequest {
    fn drop(&mut self) {
        self.cancel.stop();
    }
}

enum Loaded {
    Page(ListPage),
    Pages(Vec<ListPage>),
    Top(Option<FirstPage>),
    Rows(Vec<EpisodeSummary>),
    Order(Vec<String>),
    /// The list has Episodes this Device has no row for.
    Entries(Vec<String>),
}

/// The outcome of a `load`, failures included. Bring it to
/// [`CoreLibraryBrowser::apply`] once.
#[derive(uniffi::Object)]
pub struct CoreListAnswer {
    request: Arc<CoreListRequest>,
    /// `None` when cancelled or already applied.
    loaded: Mutex<Option<Result<Loaded, SyncError>>>,
}

type ServerWork = Box<dyn FnOnce(&mut ListReader, &Stoppable) -> Result<Loaded, SyncError> + Send>;

/// One list at a time from one Library, before and after its complete order is here.
#[derive(uniffi::Object)]
pub struct CoreLibraryBrowser {
    id: u64,
    /// Weak, so that closing the Library closes its file whatever the host still holds.
    library: Weak<CoreLibrary>,
    server: Option<CoreBrowserServer>,
    reads: Option<Arc<ServerReads>>,
    inner: Mutex<Browse>,
}

#[derive(Default)]
struct Browse {
    closed: bool,
    pager: LibraryPager,
    query: Option<EpisodeListQuery>,
    near: usize,
    generation: u64,
    order: Option<EpisodeOrder>,
    /// What the order or Entries on screen were read from.
    stamp: Option<Stamp>,
    source: Option<CoreListSource>,
    list_read: Option<Arc<Cancel>>,
    /// With what it reads from.
    order_read: Option<(Arc<Cancel>, Stamp)>,
    assist: Option<Arc<Cancel>>,
    /// By the offset asked for.
    pages: HashMap<usize, Arc<Cancel>>,
    /// The State, and the version of the file it was read from. Its Episodes are only those of
    /// the rows given out last: a large Library has too many to read again after each edit.
    state: Option<(i64, State)>,
}

static BROWSERS: AtomicU64 = AtomicU64::new(1);

#[uniffi::export]
impl CoreLibrary {
    /// The browser of this Library. There is one: asking again returns it, and asking for
    /// another server ends the first. It also ends when the Library is closed.
    pub fn browser(
        self: Arc<Self>,
        server: Option<CoreBrowserServer>,
    ) -> Result<Arc<CoreLibraryBrowser>, CoreFfiError> {
        let mut slot = self.browser.lock().map_err(err_msg)?;
        let open = slot.upgrade();
        if let Some(open) = &open
            && open.server == server
        {
            return Ok(Arc::clone(open));
        }
        let reads = match &server {
            Some(server) => {
                let address = ServerAddress::parse(&server.origin, server.allow_insecure_localhost)
                    .map_err(err_msg)?;
                let transport = HttpTransport::new(address, self.access.clone())
                    .with_user_agent(server.user_agent.clone());
                Some(ServerReads::new(Arc::new(transport)))
            }
            None => None,
        };
        if let Some(open) = open {
            open.close_reads();
        }
        let browser = CoreLibraryBrowser::new(&self, server, reads);
        *slot = Arc::downgrade(&browser);
        Ok(browser)
    }
}

/// An update being put together.
struct Draft {
    change: CoreListChange,
    blocks: Vec<CoreEpisodeBlock>,
    requests: Vec<Arc<CoreListRequest>>,
    failure: Option<CoreReadFailure>,
    selection: Option<Vec<String>>,
}

impl Draft {
    fn new(change: CoreListChange) -> Self {
        Self {
            change,
            blocks: Vec::new(),
            requests: Vec::new(),
            failure: None,
            selection: None,
        }
    }
}

/// The browser's lists and a snapshot of the Library, for one call.
struct Turn<'a> {
    browser: &'a CoreLibraryBrowser,
    db: &'a LocalDatabase,
    changes: u64,
    b: &'a mut Browse,
    out: Draft,
}

impl CoreLibraryBrowser {
    pub(crate) fn new(
        library: &Arc<CoreLibrary>,
        server: Option<CoreBrowserServer>,
        reads: Option<Arc<ServerReads>>,
    ) -> Arc<Self> {
        Arc::new(Self {
            id: BROWSERS.fetch_add(1, Ordering::Relaxed),
            library: Arc::downgrade(library),
            server,
            reads,
            inner: Mutex::default(),
        })
    }

    fn library(&self) -> Result<Arc<CoreLibrary>, CoreFfiError> {
        self.library
            .upgrade()
            .ok_or_else(|| err_msg("This Library is closed"))
    }

    fn lock(&self) -> MutexGuard<'_, Browse> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn request(&self, job: Job) -> Arc<CoreListRequest> {
        Arc::new(CoreListRequest {
            browser: self.id,
            job,
            cancel: Arc::default(),
        })
    }

    fn close_reads(&self) {
        let mut b = self.lock();
        b.closed = true;
        b.cancel_all();
    }

    fn turn(
        &self,
        work: impl FnOnce(&mut Turn<'_>) -> Result<(), StorageError>,
    ) -> Result<CoreListUpdate, CoreFfiError> {
        let library = self.library()?;
        let mut b = self.lock();
        if b.closed {
            return Err(err_msg("This browser was replaced by another"));
        }
        // Before the snapshot, so a change made in between is noticed rather than missed.
        let changes = library.changes();
        library.view(|db| {
            b.forget_cancelled();
            let mut turn = Turn {
                browser: self,
                db,
                changes,
                b: &mut b,
                out: Draft::new(CoreListChange::Kept),
            };
            work(&mut turn)?;
            let list = turn.state()?;
            let Draft {
                change,
                blocks,
                requests,
                failure,
                selection,
            } = turn.out;
            Ok(CoreListUpdate {
                change,
                list,
                blocks,
                requests,
                failure,
                selection,
            })
        })
    }

    fn local<T>(
        &self,
        cancel: &Cancel,
        read: impl FnOnce(&mut LocalDatabase) -> Result<T, StorageError>,
    ) -> Result<Option<Result<T, SyncError>>, CoreFfiError> {
        let read = self.library()?.long_read(cancel, read)?;
        Ok(read.map(|result| result.map_err(SyncError::from)))
    }

    fn run(
        &self,
        request: &CoreListRequest,
    ) -> Result<Option<Result<Loaded, SyncError>>, CoreFfiError> {
        let cancel = &request.cancel;
        let server = |work: ServerWork| self.reads.as_ref()?.read(cancel, work);
        Ok(match &request.job {
            Job::List(ask) | Job::Page(ask) | Job::Assist(ask) => {
                let ask = ask.clone();
                server(Box::new(move |reader, transport| {
                    reader
                        .read(transport, &ask.input, ask.offset)
                        .map(Loaded::Page)
                }))
            }
            Job::Selection { input, offsets, .. } => {
                let (input, offsets) = (input.clone(), offsets.clone());
                server(Box::new(move |reader, transport| {
                    offsets
                        .into_iter()
                        .map(|offset| reader.read(transport, &input, offset))
                        .collect::<Result<_, _>>()
                        .map(Loaded::Pages)
                }))
            }
            Job::Top {
                input,
                now,
                offset,
                global,
                ..
            } => self.local(cancel, |db| {
                Ok(Loaded::Top(FirstPage::read(
                    db, input, *now, *offset, *global,
                )))
            })?,
            Job::Block {
                input, now, offset, ..
            } => self.local(cancel, |db| {
                let ids = db.page_view_ids(input, *now, BLOCK_SIZE, *offset)?;
                db.summaries_by_ids(&ids, None).map(Loaded::Rows)
            })?,
            Job::Titles { ids, .. } => {
                let have = match self.local(cancel, |db| db.summaries_by_ids(ids, None))? {
                    Some(Ok(rows)) => rows,
                    Some(Err(error)) => return Ok(Some(Err(error))),
                    None => return Ok(None),
                };
                let mut rows: HashMap<String, EpisodeSummary> =
                    have.into_iter().map(|r| (r.id.clone(), r)).collect();
                let missing: Vec<String> = ids
                    .iter()
                    .filter(|id| !rows.contains_key(*id))
                    .cloned()
                    .collect();
                if !missing.is_empty() && self.reads.is_some() {
                    match server(Box::new(move |_, transport| {
                        read_titles(transport, &missing).map(Loaded::Rows)
                    })) {
                        Some(Ok(Loaded::Rows(more))) => {
                            rows.extend(more.into_iter().map(|r| (r.id.clone(), r)));
                        }
                        other => return Ok(other),
                    }
                }
                let rows = ids
                    .iter()
                    .map(|id| rows.remove(id).unwrap_or_else(|| unknown(id)))
                    .collect();
                Some(Ok(Loaded::Rows(rows)))
            }
            Job::Order { query } => self.local(cancel, |db| {
                let entries = match query {
                    EpisodeListQuery::Playlist {
                        playlist_id,
                        search: None,
                    } if self.reads.is_some() => db
                        .load_state_except_episodes()?
                        .playlists
                        .into_iter()
                        .find(|p| p.id == *playlist_id)
                        .map(|p| p.entries.into_iter().map(|e| e.episode_id).collect()),
                    EpisodeListQuery::History { .. } | EpisodeListQuery::Downloads { .. } => {
                        Some(db.list_episode_ids(query)?)
                    }
                    _ => None,
                };
                match entries {
                    Some(ids) if db.lacks_episodes(&ids)? => Ok(Loaded::Entries(ids)),
                    _ => db.list_episode_ids(query).map(Loaded::Order),
                }
            })?,
        })
    }
}

/// A row for an Episode that neither this Device nor the server knows.
fn unknown(id: &str) -> EpisodeSummary {
    EpisodeSummary {
        id: id.to_owned(),
        subscription_id: String::new(),
        title: String::new(),
        podcast: String::new(),
        published: 0,
        duration: None,
        entry_position: None,
        played: false,
        starred: false,
        is_cursor: false,
        artwork_url: None,
        website_url: None,
        audio_url: String::new(),
    }
}

/// The first rows of a list and the length of the complete list.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CoreListStart {
    pub episode_ids: Vec<String>,
    pub total: u64,
}

#[uniffi::export]
impl CoreLibrary {
    /// What this Device has of a list, for a host that shows no more than `limit` rows of it.
    /// Without the complete order this takes much less than a [`CoreLibraryBrowser`], whose list
    /// it doesn't change. `None` if only the browser can read this list, or that is as fast, and
    /// if this was cancelled. Blocks: call it off the main thread.
    pub fn list_start(
        &self,
        list: CoreEpisodeList,
        limit: u64,
        cancel: Arc<CoreCancelToken>,
    ) -> Result<Option<CoreListStart>, CoreFfiError> {
        let query = list.query()?;
        let start = match self.long_read(&cancel.job, |db| db.list_start(&query, index(limit)))? {
            Some(start) => start.map_err(err_msg)?,
            None => None,
        };
        Ok(start.map(|start| CoreListStart {
            episode_ids: start.ids,
            total: start.total as u64,
        }))
    }
}

#[uniffi::export]
impl CoreLibraryBrowser {
    /// Show another list. Everything still on its way for the last one is cancelled.
    /// `near` is the row to start around, such as a remembered scroll position.
    pub fn open(
        &self,
        list: CoreEpisodeList,
        near: u64,
        source: CoreListSource,
    ) -> Result<CoreListUpdate, CoreFfiError> {
        let query = list.query()?;
        if source == CoreListSource::Server && self.reads.is_none() {
            return Err(err_msg("This Library has no server"));
        }
        self.turn(|t| t.open(query, index(near), source))
    }

    /// Do the work of a request. Blocks, for up to the network timeout: call it off the
    /// main thread, on as many threads as there are requests. Holds no lock meanwhile.
    /// Fails only if the Library was closed. Other failures are in the answer.
    pub fn load(&self, request: Arc<CoreListRequest>) -> Result<Arc<CoreListAnswer>, CoreFfiError> {
        let loaded = if request.browser == self.id {
            self.run(&request)?
        } else {
            None
        };
        Ok(Arc::new(CoreListAnswer {
            request,
            loaded: Mutex::new(loaded),
        }))
    }

    /// Take in an answer. `keep` is a row that stays in memory however far the list
    /// scrolls, such as the selected one.
    pub fn apply(
        &self,
        answer: Arc<CoreListAnswer>,
        keep: u64,
    ) -> Result<CoreListUpdate, CoreFfiError> {
        let loaded = answer
            .loaded
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        self.turn(|t| {
            let request = &answer.request;
            if request.browser != self.id {
                t.out.change = CoreListChange::Stale;
                return Ok(());
            }
            t.b.pages
                .retain(|_, cancel| !Arc::ptr_eq(cancel, &request.cancel));
            match loaded.filter(|_| !request.cancel.stopped()) {
                Some(loaded) => t.apply(request, loaded, index(keep)),
                None => {
                    t.out.change = CoreListChange::Stale;
                    Ok(())
                }
            }
        })
    }

    /// The host needs the block that holds `row`. It comes at once if it's here, and
    /// otherwise from the request, unless one that brings it is already out. Asking
    /// again returns the rows with the edits made since.
    pub fn want(&self, row: u64) -> Result<CoreListUpdate, CoreFfiError> {
        self.turn(|t| t.want(block_of(index(row))))
    }

    /// The host scrolled past the block that holds `row`. Cancels its read if nothing
    /// else needs it.
    pub fn unwant(&self, row: u64) {
        let mut b = self.lock();
        let offset = block_of(index(row));
        let server = matches!(
            b.pager.window().map(ListWindow::source),
            Some(WindowSource::Server { .. })
        );
        if let Some(page) = b.pager.unwant(offset)
            && let Some(cancel) = b.pages.remove(if server { &page } else { &offset })
        {
            cancel.stop();
        }
    }

    /// The Library may have changed: call this after a sync, an edit or a feed refresh,
    /// and to retry after a failure. The list stays usable until a newer one is here.
    /// When the first import has finished this hands the server's list over to this
    /// Device's own. Rows already given out don't change: `want` the visible ones again.
    pub fn refresh(&self) -> Result<CoreListUpdate, CoreFfiError> {
        self.turn(|t| t.refresh())
    }

    /// The Episodes at these positions, for an edit. `generation` is the one they were
    /// chosen in. Never edit by position without this.
    pub fn select(
        &self,
        generation: u64,
        ranges: Vec<CoreRowRange>,
    ) -> Result<CoreSelection, CoreFfiError> {
        let ranges: Vec<[usize; 2]> = ranges
            .iter()
            .map(|r| [index(r.start), index(r.end)])
            .collect();
        let b = self.lock();
        if b.closed || generation != b.generation {
            return Ok(CoreSelection::Changed);
        }
        if let Some(order) = &b.order {
            let selection = BatchSelection {
                generation: order.generation,
                ranges,
                all_matches: false,
                target: String::new(),
                boundary: None,
            };
            return Ok(order
                .resolve_batch(&selection)
                .map_or(CoreSelection::Changed, |episode_ids| CoreSelection::Ready {
                    episode_ids,
                }));
        }
        let Some(window) = b.pager.window().filter(|w| w.accepts(&ranges)) else {
            return Ok(CoreSelection::Changed);
        };
        if let WindowSource::Server { .. } = window.source()
            && ranges.iter().map(|[a, b]| b - a).sum::<usize>() > SELECTION_LIMIT
        {
            return Ok(CoreSelection::TooMany {
                limit: SELECTION_LIMIT as u64,
            });
        }
        if let Some(episode_ids) = window.resolve(&ranges) {
            return Ok(CoreSelection::Ready { episode_ids });
        }
        let WindowSource::Server { input, .. } = window.source() else {
            return Ok(CoreSelection::NotReady);
        };
        let job = Job::Selection {
            request: window.request(),
            input: input.clone(),
            offsets: window.missing_pages(&ranges),
            ranges,
        };
        // Not cancelled by scrolling or opening another list: `apply` says it's stale.
        Ok(CoreSelection::Read {
            request: self.request(job),
        })
    }

    /// What is shown now, without changing it.
    pub fn list(&self) -> Result<CoreListState, CoreFfiError> {
        self.turn(|_| Ok(())).map(|update| update.list)
    }

    /// Cancel everything on its way, such as when the list leaves the screen. Rows in
    /// hand stay. `refresh` starts again.
    pub fn cancel_all(&self) {
        self.lock().cancel_all();
    }
}

impl Drop for CoreLibraryBrowser {
    fn drop(&mut self) {
        self.close_reads();
    }
}

fn stop(slot: &mut Option<Arc<Cancel>>) {
    if let Some(cancel) = slot.take() {
        cancel.stop();
    }
}

/// `read` is answered. Another one may be waited for by now.
fn finish(slot: &mut Option<Arc<Cancel>>, read: &Arc<Cancel>) {
    slot.take_if(|waiting| Arc::ptr_eq(waiting, read));
}

impl Browse {
    fn cancel_pages(&mut self) {
        for (_, cancel) in self.pages.drain() {
            cancel.stop();
        }
    }

    fn stop_order(&mut self) {
        if let Some((cancel, _)) = self.order_read.take() {
            cancel.stop();
        }
    }

    fn cancel_all(&mut self) {
        stop(&mut self.list_read);
        self.stop_order();
        stop(&mut self.assist);
        self.cancel_pages();
        self.pager.stop_waiting();
    }

    /// The host can cancel or drop a request without telling the browser.
    fn forget_cancelled(&mut self) {
        if self.list_read.take_if(|c| c.stopped()).is_some() {
            self.pager.stop_waiting();
        }
        self.order_read.take_if(|(c, _)| c.stopped());
        self.assist.take_if(|c| c.stopped());
        self.pages.retain(|_, c| !c.stopped());
    }

    fn next_generation(&mut self) {
        self.generation += 1;
        self.cancel_pages();
    }
}

impl Turn<'_> {
    fn connected(&self) -> bool {
        self.browser.reads.is_some()
    }

    fn importing(&self) -> Result<bool, StorageError> {
        Ok(self.connected() && !self.db.catalogue_complete()?)
    }

    fn state(&self) -> Result<CoreListState, StorageError> {
        let window = self.b.pager.window();
        let (stage, total) = match (&self.b.order, window) {
            (Some(order), _) => (CoreListStage::Complete, order.count()),
            (None, None) => (CoreListStage::Empty, 0),
            (None, Some(window)) => (
                match window.source() {
                    WindowSource::Server { .. } => CoreListStage::Server,
                    WindowSource::Entries(_) => CoreListStage::Entries,
                    WindowSource::Replica { .. } => CoreListStage::Preview,
                },
                window.total(),
            ),
        };
        Ok(CoreListState {
            generation: self.b.generation,
            stage,
            total: total as u64,
            search_preview: window.is_some_and(ListWindow::search_preview),
            title_preview: window.is_some_and(ListWindow::title_preview),
            importing: self.importing()?,
            waiting: self.b.pager.waiting() || self.b.order_read.is_some(),
        })
    }

    fn send(&mut self, job: Job) -> Arc<Cancel> {
        let request = self.browser.request(job);
        let cancel = Arc::clone(&request.cancel);
        self.out.requests.push(request);
        cancel
    }

    fn send_list(&mut self, ask: ListRequest) {
        stop(&mut self.b.list_read);
        let cancel = self.send(Job::List(ask));
        self.b.list_read = Some(cancel);
    }

    /// Unless a read that is still wanted already brings it.
    fn send_page(&mut self, at: usize, job: Job) {
        if !self.b.pages.contains_key(&at) {
            let cancel = self.send(job);
            self.b.pages.insert(at, cancel);
        }
    }

    fn stamp(&self, query: &EpisodeListQuery) -> Stamp {
        Stamp {
            order: OrderStamp::read(self.db, query, self.connected(), self.changes),
            changes: self.changes,
        }
    }

    fn send_order(&mut self) {
        let Some(query) = self.b.query.clone() else {
            return;
        };
        let stamp = self.stamp(&query);
        self.b.stop_order();
        let cancel = self.send(Job::Order { query });
        self.b.order_read = Some((cancel, stamp));
    }

    fn open(
        &mut self,
        query: EpisodeListQuery,
        near: usize,
        source: CoreListSource,
    ) -> Result<(), StorageError> {
        self.b.cancel_all();
        // Nothing can act by position on a list that was left.
        self.b.pager.hand_over(&[]);
        self.b.order = None;
        self.b.stamp = None;
        self.b.near = near;
        self.b.source = Some(source);
        self.b.next_generation();
        self.b.query = Some(query.clone());
        self.out.change = CoreListChange::Replaced;
        let server = match source {
            CoreListSource::Automatic => self.importing()?,
            CoreListSource::Server => true,
            CoreListSource::Device => false,
        };
        let Some((input, now)) = query.view_input() else {
            self.send_order();
            return Ok(());
        };
        let input = Box::new(input);
        if server {
            let ask = self.b.pager.open(input, near, false);
            self.send_list(ask);
            return Ok(());
        }
        let one_podcast =
            matches!(query, EpisodeListQuery::Podcast { .. }) && input.filter.text.is_none();
        if one_podcast || self.db.catalogue_size()? <= LARGE {
            self.send_order();
            return Ok(());
        }
        let request = self.b.pager.open_local(input.clone(), false);
        let searching = input.filter.text.is_some();
        let cancel = self.send(Job::Top {
            request,
            input,
            now,
            offset: if searching { 0 } else { block_of(near) },
            global: matches!(query, EpisodeListQuery::Search { .. }),
        });
        self.b.list_read = Some(cancel);
        Ok(())
    }

    fn refresh(&mut self) -> Result<(), StorageError> {
        let Some(query) = self.b.query.clone() else {
            return Ok(());
        };
        let serving = matches!(
            self.b.pager.window().map(ListWindow::source),
            Some(WindowSource::Server { .. })
        );
        if self.b.order.is_none() && self.importing()? {
            if serving {
                // One already out may have been answered before the change.
                if let Some(ask) = self.b.pager.recheck() {
                    self.send_list(ask);
                }
                return Ok(());
            }
            if self.b.pager.waiting_on_server() {
                return Ok(());
            }
        }
        let started = self.b.order.is_some()
            || self.b.pager.window().is_some()
            || self.b.pager.waiting()
            || self.b.order_read.is_some();
        if !started {
            let near = self.b.near;
            let source = self.b.source.unwrap_or(CoreListSource::Automatic);
            return self.open(query, near, source);
        }
        let current = self.stamp(&query);
        let newest = match &self.b.order_read {
            Some((_, stamp)) => Some(stamp),
            None => self.b.stamp.as_ref(),
        };
        let same = newest.is_some_and(|stamp| stamp.same(&current));
        // The Device's first rows send for the order themselves.
        let first = self.b.pager.waiting() && !self.b.pager.waiting_on_server();
        if !(first || same) {
            self.send_order();
        }
        Ok(())
    }

    fn apply(
        &mut self,
        request: &CoreListRequest,
        loaded: Result<Loaded, SyncError>,
        keep: usize,
    ) -> Result<(), StorageError> {
        let read = &request.cancel;
        match &request.job {
            Job::List(ask) => {
                finish(&mut self.b.list_read, read);
                self.list_loaded(ask.request, page(loaded), keep)
            }
            Job::Page(ask) => {
                match self
                    .b
                    .pager
                    .range_loaded(ask.request, ask.offset, page(loaded), keep)
                {
                    RangeUpdate::Stale => self.out.change = CoreListChange::Stale,
                    RangeUpdate::Ready => self.take(ask.offset, PAGE_SIZE)?,
                    RangeUpdate::Moved(ask) => self.send_list(ask),
                    RangeUpdate::Failed(error) => {
                        self.b.pager.take_wanted(ask.offset, PAGE_SIZE);
                        self.out.failure = Some(error.into());
                    }
                }
                Ok(())
            }
            Job::Assist(ask) => {
                finish(&mut self.b.assist, read);
                self.out.change = CoreListChange::Stale;
                let pager = &self.b.pager;
                // Only a shortcut. The Device's own search goes on whatever happened here.
                if pager.waiting_on(ask.request)
                    && !pager.waiting_on_server()
                    && let Ok(page) = page(loaded)
                    && let Some(window) =
                        ListWindow::search_assist(ask.request, ask.input.clone(), page, self.db)
                {
                    self.show(window)?;
                }
                Ok(())
            }
            Job::Top {
                request,
                input,
                now,
                ..
            } => {
                finish(&mut self.b.list_read, read);
                if !self.b.pager.waiting_on(*request) {
                    self.out.change = CoreListChange::Stale;
                    return Ok(());
                }
                match loaded {
                    Ok(Loaded::Top(Some(page))) => {
                        self.show(ListWindow::replica(*request, input.clone(), *now, page))?;
                    }
                    _ => self.send_assist(*request, input)?,
                }
                self.send_order();
                Ok(())
            }
            Job::Block {
                request, offset, ..
            }
            | Job::Titles {
                request, offset, ..
            } => {
                let current = self.b.pager.window().map(ListWindow::request) == Some(*request);
                match loaded {
                    _ if !current => self.out.change = CoreListChange::Stale,
                    Ok(Loaded::Rows(rows)) => {
                        self.b.pager.insert(*request, *offset, rows, keep);
                        self.take(*offset, BLOCK_SIZE)?;
                    }
                    other => {
                        self.b.pager.take_wanted(*offset, BLOCK_SIZE);
                        self.out.failure = Some(failure(other));
                    }
                }
                Ok(())
            }
            Job::Order { query } => {
                let order_read = &mut self.b.order_read;
                let Some((_, stamp)) = order_read.take_if(|(c, _)| Arc::ptr_eq(c, read)) else {
                    self.out.change = CoreListChange::Stale;
                    return Ok(());
                };
                match loaded {
                    Ok(Loaded::Order(ids)) => self.order_loaded(query, stamp, ids),
                    Ok(Loaded::Entries(ids)) => {
                        self.b.stamp = Some(stamp);
                        self.show_entries(ids)
                    }
                    other => {
                        self.b.pager.stop_waiting();
                        self.out.failure = Some(failure(other));
                        Ok(())
                    }
                }
            }
            Job::Selection {
                request, ranges, ..
            } => {
                let pages = match loaded {
                    Ok(Loaded::Pages(pages)) => pages,
                    other => {
                        self.out.failure = Some(failure(other));
                        return Ok(());
                    }
                };
                match self.b.pager.batch_loaded(*request, ranges, pages, keep) {
                    BatchUpdate::Stale => self.out.change = CoreListChange::Stale,
                    BatchUpdate::Ready(ids) => self.out.selection = Some(ids),
                    BatchUpdate::Moved(ask) => self.send_list(ask),
                }
                Ok(())
            }
        }
    }

    fn list_loaded(
        &mut self,
        request: u64,
        page: Result<ListPage, SyncError>,
        keep: usize,
    ) -> Result<(), StorageError> {
        match self.b.pager.list_loaded(request, page, keep) {
            ListUpdate::Stale => self.out.change = CoreListChange::Stale,
            ListUpdate::Failed(error) => self.out.failure = Some(error.into()),
            ListUpdate::Shrank(ask) => self.send_list(ask),
            ListUpdate::Unchanged { wanted } => {
                // Those reads were numbered for the version before.
                self.b.cancel_pages();
                for offset in wanted {
                    self.want(offset)?;
                }
            }
            ListUpdate::Replaced => self.replaced()?,
        }
        Ok(())
    }

    /// The window is new. Start with the rows it came with.
    fn replaced(&mut self) -> Result<(), StorageError> {
        self.b.order = None;
        self.b.next_generation();
        self.out.change = CoreListChange::Replaced;
        match self.b.pager.window().map(ListWindow::near) {
            Some(near) => self.want(near),
            None => Ok(()),
        }
    }

    fn show(&mut self, window: ListWindow) -> Result<(), StorageError> {
        self.b.pager.show(window);
        self.replaced()
    }

    fn show_entries(&mut self, ids: Vec<String>) -> Result<(), StorageError> {
        if let Some(WindowSource::Entries(shown)) = self.b.pager.window().map(ListWindow::source)
            && *shown == ids
        {
            return Ok(());
        }
        let request = self.b.pager.next_request();
        self.show(ListWindow::entries(request, ids, self.b.near))
    }

    /// The server's index can answer a search that this Device is still working through.
    fn send_assist(&mut self, request: u64, input: &ViewQueryInput) -> Result<(), StorageError> {
        let global = matches!(self.b.query, Some(EpisodeListQuery::Search { .. }));
        if !global
            || input.filter.text.is_none()
            || !self.connected()
            || self.importing()?
            || !self.db.connection().query_row(
                "SELECT EXISTS(SELECT 1 FROM episode_search_pending)
                    AND NOT EXISTS(SELECT 1 FROM outbox)",
                [],
                |r| r.get::<_, bool>(0),
            )?
        {
            return Ok(());
        }
        let cancel = self.send(Job::Assist(ListRequest {
            request,
            input: Box::new(input.clone()),
            offset: 0,
        }));
        self.b.assist = Some(cancel);
        Ok(())
    }

    fn order_loaded(
        &mut self,
        query: &EpisodeListQuery,
        stamp: Stamp,
        ids: Vec<String>,
    ) -> Result<(), StorageError> {
        let outdated = !self.stamp(query).same(&stamp);
        // During the first import every page changes the order. Show what there is.
        let again = outdated && !self.importing()?;
        if again && (self.b.order.is_some() || self.b.pager.window().is_some()) {
            self.send_order();
            return Ok(());
        }
        stop(&mut self.b.list_read);
        stop(&mut self.b.assist);
        let handoff = self.b.pager.hand_over(&ids);
        let in_place = match &self.b.order {
            Some(old) => old.ids == ids,
            None => handoff.in_place,
        };
        if in_place {
            self.b.cancel_pages();
        } else {
            self.b.next_generation();
            self.out.change = CoreListChange::Replaced;
        }
        self.b.stamp = Some(stamp);
        let last = ids.len().saturating_sub(1);
        self.b.order = Some(EpisodeOrder {
            generation: self.b.generation,
            revision: self.db.revision(),
            query: query.clone(),
            ids,
        });
        let wanted = if in_place {
            handoff.wanted
        } else {
            vec![block_of(self.b.near.min(last))]
        };
        for offset in wanted {
            self.want(offset)?;
        }
        if again {
            self.send_order();
        }
        Ok(())
    }

    fn want(&mut self, offset: usize) -> Result<(), StorageError> {
        self.b.near = offset;
        if let Some(order) = &self.b.order {
            let Some(ids) = order
                .ids
                .get(offset..order.count().min(offset + BLOCK_SIZE))
                .filter(|ids| !ids.is_empty())
            else {
                return Ok(());
            };
            let playlist = playlist_of(&order.query);
            let rows = self.db.summaries_by_ids(ids, playlist)?;
            if rows.len() == ids.len() {
                self.out.blocks.push(block(offset, rows));
            } else if self.b.order_read.is_none() {
                // An Episode was removed. Its neighbours would show at the wrong rows.
                self.send_order();
            }
            return Ok(());
        }
        match self.b.pager.want(offset) {
            Want::Outside => {}
            Want::Ready => self.take(offset, BLOCK_SIZE)?,
            Want::Server(ask) => self.send_page(ask.offset, Job::Page(ask)),
            Want::Entries { request, ids } => self.send_page(
                offset,
                Job::Titles {
                    request,
                    offset,
                    ids,
                },
            ),
            Want::Replica {
                request,
                input,
                now,
            } => self.send_page(
                offset,
                Job::Block {
                    request,
                    input,
                    now,
                    offset,
                },
            ),
        }
        Ok(())
    }

    /// Give out the blocks that are wanted and here, as this Device knows them.
    fn take(&mut self, offset: usize, span: usize) -> Result<(), StorageError> {
        let mut blocks = self.b.pager.take_wanted(offset, span);
        blocks.retain(|(_, rows)| !rows.is_empty());
        if blocks.is_empty() {
            return Ok(());
        }
        // Changes with every commit on another connection, and all writes are on others.
        // In memory there is no other, so read the State every time.
        let version: i64 = self
            .db
            .connection()
            .query_row("PRAGMA data_version", [], |r| r.get(0))?;
        let on_disk = self
            .browser
            .library
            .upgrade()
            .is_some_and(|library| library.path.is_some());
        if !on_disk || self.b.state.as_ref().is_none_or(|(at, _)| *at != version) {
            self.b.state = Some((version, self.db.load_state_except_episodes()?));
        }
        let connected = self.connected();
        let Some((_, state)) = &mut self.b.state else {
            return Ok(());
        };
        let shown = blocks.iter().flat_map(|(_, rows)| rows);
        state.episode_states = self.db.episode_states_of(shown.map(|r| r.id.as_str()))?;
        let state = &*state;
        let playlist = self
            .b
            .query
            .as_ref()
            .and_then(playlist_of)
            .and_then(|id| state.playlists.iter().find(|p| p.id == id));
        for (offset, mut rows) in blocks {
            if connected {
                self.b
                    .pager
                    .show_local_edits(&mut rows, self.db, state, playlist)?;
            } else {
                show_local_state(&mut rows, state, playlist);
            }
            self.out.blocks.push(block(offset, rows));
        }
        Ok(())
    }
}

fn playlist_of(query: &EpisodeListQuery) -> Option<&str> {
    match query {
        EpisodeListQuery::Playlist { playlist_id, .. }
        | EpisodeListQuery::History { playlist_id } => Some(playlist_id),
        _ => None,
    }
}

fn block(offset: usize, rows: Vec<EpisodeSummary>) -> CoreEpisodeBlock {
    CoreEpisodeBlock {
        offset: offset as u64,
        rows: rows.into_iter().map(Into::into).collect(),
    }
}

fn unexpected() -> SyncError {
    SyncError::InvalidResponse("Not the answer to this request".into())
}

fn page(loaded: Result<Loaded, SyncError>) -> Result<ListPage, SyncError> {
    match loaded? {
        Loaded::Page(page) => Ok(page),
        _ => Err(unexpected()),
    }
}

fn failure(loaded: Result<Loaded, SyncError>) -> CoreReadFailure {
    loaded.err().unwrap_or_else(unexpected).into()
}

#[cfg(test)]
mod tests;
