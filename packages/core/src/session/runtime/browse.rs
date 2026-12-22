//! What the Episode list shows while its complete order isn't in memory.
//!
//! The list normally pages through an [`EpisodeOrder`]: every ID, in order, read from
//! this Device's replica. Two situations can't wait for that:
//!
//! - **The replica is still being built**. The connected
//!   server already has the whole Library, so a [`Window`] pages through the server's
//!   own list instead, with edits made here shown on top.
//! - **The Library is large.** Reading a million ordered IDs takes seconds from a cold
//!   disk. A window shows the first block at once while another thread reads the rest.
//!
//! Handover replaces the window with the replica's order. When both agree the shell
//! keeps its generation, so its rows, scroll position and selection stay as they are.
//! If the server can't be reached, the list falls back to the replica as it is.

use super::server_reads::{Cursors, Job, ListPage, PAGE, Reader, ServerPodcast};
use super::stream::PlaybackDetail;
use super::{NavLocation, SessionActor, UiEpisode, now_millis};
use crate::domain::mentions::fold;
use crate::domain::types::PublishedFilter;
use crate::domain::view_query::ViewQueryInput;
use crate::session::{Command, Event};
use crate::storage::database::PodcastCount;
use crate::storage::{
    BLOCK_SIZE, BatchSelection, EpisodeListQuery, EpisodeOrder, EpisodeSummary, LocalDatabase,
};
use crate::sync::{HttpTransport, SyncError};
use rusqlite::InterruptHandle;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

/// Above this many Episodes the replica's order is read off the session thread.
pub(super) const LARGE: usize = 20_000;
/// Blocks a window keeps, nearest the last one asked for.
const KEPT_BLOCKS: usize = 96;
/// Largest edit that fetches its Episodes from the server first.
const BATCH_LIMIT: usize = 5_000;
/// A list that answers sooner than this replaces the old one without a loading state.
const LOADING: Duration = Duration::from_millis(120);
/// How long the server may take before the replica's partial list is shown meanwhile.
const HEDGE: Duration = Duration::from_millis(1_500);
/// How long a large list may look for the selected Episode before showing its top.
const SEEK: Duration = Duration::from_millis(400);

impl Cursors {
    fn matches_replica(self, db: &LocalDatabase) -> bool {
        let cursor = |key| {
            db.get_meta(key)
                .ok()
                .flatten()
                .and_then(|v| v.parse::<i64>().ok())
        };
        cursor("libraryCursor") == Some(self.library)
            && cursor("userCursor") == Some(self.state)
            && !db.has_outbox().unwrap_or(true)
    }
}

enum Source {
    Server {
        input: Box<ViewQueryInput>,
        cursors: Cursors,
    },
    /// Known Episodes, such as a Playlist's Entries, some without a local row.
    Entries(Vec<String>),
    /// The replica, while its full order is read in the background.
    Replica {
        input: Box<ViewQueryInput>,
        now: i64,
    },
}

struct Window {
    request: u64,
    source: Source,
    total: usize,
    title_preview: bool,
    blocks: BTreeMap<usize, Vec<EpisodeSummary>>,
    /// Blocks the shell asked for that haven't arrived.
    wanted: HashSet<usize>,
    near: usize,
}

impl Window {
    fn new(request: u64, source: Source, total: usize) -> Self {
        Self {
            request,
            source,
            total,
            title_preview: false,
            blocks: BTreeMap::new(),
            wanted: HashSet::new(),
            near: 0,
        }
    }

    fn insert(&mut self, offset: usize, rows: Vec<EpisodeSummary>, selected: usize) {
        for (i, block) in rows.chunks(BLOCK_SIZE).enumerate() {
            self.blocks.insert(offset + i * BLOCK_SIZE, block.to_vec());
        }
        while self.blocks.len() > KEPT_BLOCKS {
            let far = self
                .blocks
                .keys()
                .copied()
                .filter(|&b| b != block_of(selected))
                .max_by_key(|b| b.abs_diff(self.near));
            let Some(far) = far else { break };
            self.blocks.remove(&far);
        }
    }

    fn at(&self, index: usize) -> Option<&EpisodeSummary> {
        self.blocks.get(&block_of(index))?.get(index % BLOCK_SIZE)
    }

    fn rows(&self) -> impl Iterator<Item = (usize, &EpisodeSummary)> {
        self.blocks
            .iter()
            .flat_map(|(start, rows)| rows.iter().enumerate().map(move |(i, r)| (start + i, r)))
    }

    fn search_preview(&self) -> bool {
        matches!(&self.source, Source::Replica { input, .. } if input.filter.text.is_some())
    }

    /// The complete, bounded title page must be a subsequence of the full
    /// search in the same order. Never reuse its row numbers after notes arrive.
    fn title_positions(&self, ids: &[String]) -> Option<Vec<usize>> {
        if !self.title_preview || self.total > PAGE {
            return None;
        }
        let mut full = ids.iter().enumerate();
        (0..self.total)
            .map(|i| {
                let id = &self.at(i)?.id;
                full.find(|(_, candidate)| *candidate == id)
                    .map(|(position, _)| position)
            })
            .collect()
    }

    /// Every row in hand sits at the same place in the replica's order.
    fn agrees(&self, ids: &[String]) -> bool {
        (self.total == ids.len() || (self.search_preview() && self.total < ids.len()))
            && self.rows().all(|(i, r)| ids.get(i) == Some(&r.id))
    }
}

/// What decides a large list's order. The same stamp means the same IDs.
struct Stamp {
    input: Box<ViewQueryInput>,
    library: Option<String>,
    revision: i64,
    catalogue: u64,
}

impl Stamp {
    fn same(&self, other: &Self) -> bool {
        same_list(&self.input, &other.input)
            && (&self.library, self.revision, self.catalogue)
                == (&other.library, other.revision, other.catalogue)
    }
}

struct Pending {
    request: u64,
    nav: NavLocation,
    server: bool,
    /// The top of a large list, held briefly while its selected Episode is looked for.
    held: Option<Window>,
}

/// A read on another thread that a newer list can interrupt.
#[derive(Default)]
struct Cancel {
    stopped: AtomicBool,
    handle: Mutex<Option<InterruptHandle>>,
}

impl Cancel {
    fn open(&self, path: &std::path::Path) -> Option<LocalDatabase> {
        let db = LocalDatabase::open_read_only(path).ok()?;
        if let Ok(mut slot) = self.handle.lock() {
            *slot = Some(db.interrupt_handle());
        }
        (!self.stopped.load(Ordering::Acquire)).then_some(db)
    }
    fn stop(&self) {
        self.stopped.store(true, Ordering::Release);
        if let Ok(slot) = self.handle.lock()
            && let Some(handle) = slot.as_ref()
        {
            handle.interrupt();
        }
    }
}

#[derive(Default)]
pub(super) struct Browse {
    request: u64,
    shown: Option<NavLocation>,
    pending: Option<Pending>,
    window: Option<Window>,
    reader: Option<Reader>,
    order_job: Option<(u64, Arc<Cancel>)>,
    /// What the large order on screen was read from.
    order_stamp: Option<Stamp>,
    /// Bumped when a list's rows change without a local edit, so the shell drops a
    /// selection made by position.
    changes: i64,
    /// The Episode being played or resumed, as the server described it.
    pub(super) detail: Option<PlaybackDetail>,
    /// The server failed to answer, so lists come from the replica until it's heard from.
    server_lost: bool,
    /// This list only, until it's left: the server refused it, or was slower.
    replica_for: Option<NavLocation>,
    podcasts: Vec<ServerPodcast>,
    podcasts_asked: bool,
    /// Rows of Episodes used here that the replica may not have yet.
    known: HashMap<String, EpisodeSummary>,
    titles_asked: HashSet<String>,
    /// Commands that need the full order, replayed when it arrives unchanged.
    deferred: Vec<Command>,
    /// Only valid for the single generation change from titles to full text.
    title_map: Option<(u64, Vec<usize>)>,
    /// The next Library event may keep the shell's rows: nothing in them changed.
    pub(super) keep_rows: bool,
    /// The server announced a change while a sync is running.
    pub(super) state_due: Arc<AtomicBool>,
}

impl Drop for Browse {
    fn drop(&mut self) {
        self.stop_order();
    }
}

impl Browse {
    pub(super) fn search_preview(&self) -> bool {
        self.window.as_ref().is_some_and(Window::search_preview)
    }

    pub(super) fn title_preview(&self) -> bool {
        self.window.as_ref().is_some_and(|w| w.title_preview)
    }

    pub(super) fn title_positions(&self, generation: u64) -> &[usize] {
        self.title_map
            .as_ref()
            .filter(|(from, _)| from.wrapping_add(1) == generation)
            .map_or(&[], |(_, positions)| positions.as_slice())
    }

    pub(super) fn published(&self) -> bool {
        self.shown.is_some()
    }

    pub(super) fn reading_order(&self) -> bool {
        self.order_job.is_some()
    }

    fn stop_order(&mut self) {
        if let Some((_, cancel)) = self.order_job.take() {
            cancel.stop();
        }
    }

    fn next_request(&mut self) -> u64 {
        self.request += 1;
        self.request
    }

    /// The complete order is on screen. Nothing outstanding applies to it.
    fn settle(&mut self) {
        self.stop_order();
        self.order_stamp = None;
        self.window = None;
        self.pending = None;
        self.next_request();
    }
}

pub(super) enum ListSource {
    Replica,
    Background(Box<ViewQueryInput>, i64),
    Server(Box<ViewQueryInput>),
    Entries(Vec<String>),
}

fn first_page(
    db: &mut LocalDatabase,
    input: &ViewQueryInput,
    now: i64,
    offset: usize,
    global: bool,
) -> Option<(usize, Vec<String>, bool)> {
    if input.filter.text.is_some() {
        if offset != 0 {
            return None;
        }
        let ids = db.recent_search_ids(input, now, PAGE).ok()?;
        // An empty prefix proves nothing about older episodes.
        if !ids.is_empty() {
            return Some((ids.len(), ids, false));
        }
        if cfg!(feature = "title-preview") && global && db.search_pending().ok()? {
            let text = input.filter.text.as_deref()?;
            let titles = db.title_search_ids(text, PAGE).ok()?;
            return (!titles.is_empty()).then_some((titles.len(), titles, true));
        }
        return None;
    }
    let total = db.query_view_count(input, now, true).ok()?;
    let ids = db.page_view_ids(input, now, BLOCK_SIZE, offset).ok()?;
    Some((total.max(0) as usize, ids, false))
}

fn block_of(index: usize) -> usize {
    index / BLOCK_SIZE * BLOCK_SIZE
}
fn page_of(index: usize) -> usize {
    index / PAGE * PAGE
}
fn same_list(a: &ViewQueryInput, b: &ViewQueryInput) -> bool {
    a.filter == b.filter && a.sort == b.sort && a.limit == b.limit
}
/// Edits can move Episodes in or out of the list.
fn follows_state(input: &ViewQueryInput) -> bool {
    let f = &input.filter;
    f.played.is_some() || f.starred.is_some() || f.not_in_any_playlist == Some(true)
}

impl SessionActor {
    fn nav(&self) -> NavLocation {
        NavLocation {
            scope: self.scope.clone(),
            key: self.key.clone(),
            query: self.query.clone(),
        }
    }

    pub(super) fn catalogue_complete(&self) -> bool {
        self.server.is_none()
            || self.db.as_ref().is_some_and(|db| {
                db.get_meta("librarySyncCompleted")
                    .is_ok_and(|v| v.as_deref() == Some("true"))
            })
    }

    pub(super) fn list_source(&self, db: &LocalDatabase, query: &EpisodeListQuery) -> ListSource {
        let usable = self.server.is_some()
            && !self.browse.server_lost
            && self.browse.replica_for.as_ref() != Some(&self.nav());
        let Some((input, now)) = query.view_input() else {
            let playlist = |id: &String| self.state.playlists.iter().find(|p| p.id == *id);
            let ids: Vec<String> = match query {
                EpisodeListQuery::Playlist {
                    playlist_id,
                    search: None,
                } if usable => playlist(playlist_id)
                    .map(|p| p.entries.iter().map(|e| e.episode_id.clone()).collect())
                    .unwrap_or_default(),
                EpisodeListQuery::History { playlist_id } => playlist(playlist_id)
                    .map(|p| p.history.iter().map(|h| h.episode_id.clone()).collect())
                    .unwrap_or_default(),
                EpisodeListQuery::Downloads { episode_ids } => episode_ids.clone(),
                _ => Vec::new(),
            };
            return if db.lacks_episodes(&ids).unwrap_or(false) {
                ListSource::Entries(ids)
            } else {
                ListSource::Replica
            };
        };
        let searching = input.filter.text.is_some();
        // A complete replica always tries the local search first.
        if usable && !self.catalogue_complete() {
            return ListSource::Server(Box::new(input));
        }
        let one_podcast = matches!(query, EpisodeListQuery::Podcast { .. }) && !searching;
        if !one_podcast && db.catalogue_size().is_ok_and(|n| n > LARGE) {
            ListSource::Background(Box::new(input), now)
        } else {
            ListSource::Replica
        }
    }

    // ---------- Showing a list ----------

    /// The sidebar, counts or status changed. The list didn't.
    pub(super) fn republish(&mut self) {
        let keep = std::mem::replace(&mut self.browse.keep_rows, true);
        if self.browse.shown != Some(self.nav()) {
            // A list on its way brings these with it.
            if self.browse.pending.is_none() {
                self.emit_library();
            }
        } else if self.order.is_some() {
            self.refresh_order();
        } else if self.browse.window.is_some() {
            self.publish_window();
        } else {
            self.publish_loading();
        }
        self.browse.keep_rows = keep;
    }

    /// State was merged from the server, by a whole sync if `synced`.
    pub(super) fn state_pulled(&mut self, synced: bool) {
        let before = std::mem::take(&mut self.state);
        self.state = before.clone();
        self.reload_state_from_db();
        if synced {
            self.busy = false;
        }
        if before == self.state {
            self.emit_library_keeping_rows();
        } else {
            self.emit_library();
        }
        // Even with nothing new here: the server may only now have an edit made here.
        if let Some(Window {
            source: Source::Server { input, .. },
            ..
        }) = &self.browse.window
            && follows_state(input)
        {
            self.recheck_server_list();
        }
    }

    /// More of the first import is in the replica.
    pub(super) fn catalogue_grew(&mut self) {
        self.queue.catalogue = self.queue.catalogue.wrapping_add(1);
        self.podcasts.catalogue_changed();
        self.emit_library_keeping_rows();
    }

    /// Emit without invalidating rows the shell already has.
    pub(super) fn emit_library_keeping_rows(&mut self) {
        self.browse.keep_rows = true;
        self.emit_library();
        self.browse.keep_rows = false;
    }

    fn next_generation(&mut self) {
        if !(self.browse.keep_rows && self.browse.shown == Some(self.nav())) {
            self.generation = self.generation.wrapping_add(1);
        }
    }

    /// The replica's complete order, read here because it's small.
    pub(super) fn show_replica(&mut self, query: EpisodeListQuery) {
        let Some(db) = self.db.as_ref() else { return };
        match EpisodeOrder::build(db, query, 0) {
            Ok(order) => self.adopt_order(order),
            Err(error) => self.emit_error(error.to_string()),
        }
    }

    /// Replace whatever is shown with a complete order. A window that agrees with it
    /// hands over without a new generation, so the shell keeps its place.
    fn adopt_order(&mut self, mut order: EpisodeOrder) {
        let same = self.browse.shown == Some(self.nav());
        let window = self.browse.window.take().filter(|_| same);
        let agrees = window.as_ref().is_some_and(|w| w.agrees(&order.ids));
        self.cancel_deferred();
        self.browse.settle();
        let keep = agrees && self.browse.keep_rows;
        let moved = match (&window, &self.order) {
            (Some(_), _) => !agrees,
            (None, Some(old)) => old.ids != order.ids,
            (None, None) => false,
        };
        self.browse.changes += i64::from(same && moved);
        if !keep {
            self.generation = self.generation.wrapping_add(1);
        }
        order.generation = self.generation;
        if order.count() == 0 {
            self.selected_index = 0;
        } else {
            self.selected_index = order.index_of(&self.selected_id, self.selected_index);
            self.selected_id = order.ids[self.selected_index].clone();
        }
        let wanted = window.filter(|_| keep).map(|w| w.wanted);
        self.publish_order(order);
        for offset in wanted.into_iter().flatten() {
            self.handle_range(&self.generation.to_string(), offset);
        }
    }

    fn publish_order(&mut self, order: EpisodeOrder) {
        let offset = block_of(self.selected_index);
        let rows = self
            .db
            .as_ref()
            .and_then(|db| order.rows(db, offset).ok().flatten())
            .unwrap_or_default()
            .into_iter()
            .map(|s| self.ui_episode_from_summary(s))
            .collect();
        let (revision, total) = (order.revision, order.count());
        self.order = Some(order);
        self.publish(revision, total, offset, rows, false);
    }

    fn publish_window(&mut self) {
        self.next_generation();
        let Some(window) = self.browse.window.as_mut() else {
            return;
        };
        if window.total == 0 {
            self.selected_index = 0;
        } else {
            self.selected_index = self.selected_index.min(window.total - 1);
            // The selected Episode can move within the rows in hand. Beyond them it
            // keeps its place until the replica's order can find it.
            if window.at(self.selected_index).map(|r| &r.id) != Some(&self.selected_id)
                && let Some((i, _)) = window.rows().find(|(_, r)| r.id == self.selected_id)
            {
                self.selected_index = i;
            }
            if let Some(row) = window.at(self.selected_index) {
                self.selected_id = row.id.clone();
            }
        }
        let offset = if window.blocks.contains_key(&block_of(self.selected_index)) {
            block_of(self.selected_index)
        } else {
            window.near
        };
        if !self.browse.keep_rows {
            window.wanted.clear();
        }
        let total = window.total;
        let rows = window.blocks.get(&offset).cloned().unwrap_or_default();
        let rows = self.window_rows(&rows);
        let revision = self.db.as_ref().map_or(0, LocalDatabase::revision);
        self.publish(revision, total, offset, rows, false);
    }

    fn publish_loading(&mut self) {
        self.next_generation();
        self.publish(0, 0, 0, Vec::new(), true);
    }

    fn publish(
        &mut self,
        revision: i64,
        total: usize,
        offset: usize,
        rows: Vec<UiEpisode>,
        loading: bool,
    ) {
        self.browse.shown = Some(self.nav());
        self.send_library(
            revision + (self.browse.changes << 32),
            total,
            offset,
            rows,
            loading,
        );
    }

    /// Rows as this Device knows them: its own Played and Starred facts, including edits
    /// the server hasn't received, and a Playlist's Positions.
    fn window_rows(&self, rows: &[EpisodeSummary]) -> Vec<UiEpisode> {
        let merged = self
            .db
            .as_ref()
            .is_some_and(|db| db.get_meta("userCursor").is_ok_and(|v| v.is_some()));
        let playlist = (matches!(self.scope.as_str(), "playlist" | "history"))
            .then(|| self.state.playlists.iter().find(|p| p.id == self.key))
            .flatten();
        let positions: HashMap<&str, f64> = playlist
            .iter()
            .flat_map(|p| &p.entries)
            .map(|e| (e.episode_id.as_str(), e.position))
            .collect();
        rows.iter()
            .map(|row| {
                let mut row = row.clone();
                match self.state.episode_states.get(&row.id) {
                    Some(state) => {
                        row.played = state.played.is_some();
                        row.starred = state.starred;
                    }
                    None if merged => {
                        row.played = false;
                        row.starred = false;
                    }
                    None => {}
                }
                if let Some(playlist) = playlist {
                    row.entry_position = positions.get(row.id.as_str()).copied();
                    row.is_cursor = playlist.cursor.as_deref() == Some(row.id.as_str());
                }
                self.ui_episode_from_summary(row)
            })
            .collect()
    }

    /// Leave the old list at once, so no command can act on it under the new name, and
    /// say so only if the new one takes long enough to notice.
    fn begin(&mut self, server: bool) -> u64 {
        let nav = self.nav();
        let request = self.browse.next_request();
        let replacing = self.browse.shown.as_ref() == Some(&nav);
        if !replacing {
            self.order = None;
            self.browse.window = None;
            self.cancel_deferred();
        }
        self.browse.pending = Some(Pending {
            request,
            nav,
            server,
            held: None,
        });
        if self.browse.shown.is_none() {
            self.publish_loading();
        } else if !replacing {
            self.after(LOADING, move |actor| {
                if actor.waiting_on(request) && actor.browse.shown.as_ref() != Some(&actor.nav()) {
                    actor.publish_loading();
                }
            });
        }
        request
    }

    fn waiting_on(&self, request: u64) -> bool {
        self.browse
            .pending
            .as_ref()
            .is_some_and(|p| p.request == request)
    }

    fn after(&self, wait: Duration, run: impl FnOnce(&mut SessionActor) + Send + 'static) {
        self.spawn_task(
            "podlist-list-wait",
            move || thread::sleep(wait),
            move |actor, ()| run(actor),
        );
    }

    /// Already waiting for this list: keep what's shown current. False when it isn't.
    fn still_waiting(&mut self, server: bool) -> bool {
        let nav = self.nav();
        if !self
            .browse
            .pending
            .as_ref()
            .is_some_and(|p| p.server == server && p.nav == nav)
        {
            return false;
        }
        if self.order.is_some() {
            self.refresh_order();
        } else if self.browse.window.is_some() {
            self.publish_window();
        } else if self.browse.shown.as_ref() == Some(&nav) {
            self.publish_loading();
        }
        true
    }

    /// Re-read the rows of the order in hand, for an edit that is already saved.
    fn refresh_order(&mut self) {
        let (Some(mut order), Some(db)) = (self.order.take(), self.db.as_ref()) else {
            return;
        };
        order.revision = db.revision();
        self.next_generation();
        order.generation = self.generation;
        self.publish_order(order);
    }

    // ---------- From the server ----------

    fn reader(&mut self) -> Option<&Reader> {
        if self.browse.reader.is_none() {
            let transport = HttpTransport::new(self.server.clone()?, self.access.clone());
            self.browse.reader = Some(Reader::spawn(
                transport,
                self.profile_epoch,
                self.msg_tx.clone(),
            ));
        }
        self.browse.reader.as_ref()
    }

    fn ask(&mut self, job: Job) {
        if let Some(reader) = self.reader() {
            reader.push(job);
        }
    }

    pub(super) fn show_server(&mut self, input: Box<ViewQueryInput>) {
        let same = self.browse.shown == Some(self.nav());
        let current = same
            && matches!(&self.browse.window, Some(Window { source: Source::Server { input: shown, .. }, .. })
                if same_list(shown, &input));
        if current {
            self.publish_window();
        } else if !self.still_waiting(true) {
            self.browse.stop_order();
            let request = self.begin(true);
            let offset = page_of(self.selected_index);
            self.ask(Job::List {
                request,
                input,
                offset,
            });
            self.after(HEDGE, move |actor| {
                // Only before anything is shown: never swap a list mid-use for a partial one.
                if actor.waiting_on(request)
                    && actor.order.is_none()
                    && actor.browse.window.is_none()
                {
                    actor.show_partial(request);
                }
            });
        }
        if !self.browse.podcasts_asked && !self.catalogue_complete() {
            self.browse.podcasts_asked = true;
            self.ask(Job::Podcasts {
                loaded: Vec::new(),
                continuation: None,
            });
        }
    }

    /// The replica as far as it got, while the server is slow to answer. If the replica
    /// has the whole catalogue, whichever answers first is as good as the other.
    fn show_partial(&mut self, request: u64) {
        let (Some(path), Some(db)) = (self.db_path.clone(), self.db.as_ref()) else {
            return;
        };
        let (query, _) = self.current_query(db, now_millis());
        let Some(stamp) = self.stamp(&query) else {
            return;
        };
        let complete = self.catalogue_complete();
        self.browse.stop_order();
        let cancel = Arc::new(Cancel::default());
        // Under the list's own number: leaving the list interrupts this too.
        self.browse.order_job = Some((request, cancel.clone()));
        self.spawn_task(
            "podlist-list-partial",
            move || {
                let db = cancel.open(&path)?;
                let ids = db.list_episode_ids(&query).ok()?;
                Some((query, ids))
            },
            move |actor, result| {
                if !actor.waiting_on(request) {
                    return;
                }
                if complete {
                    // Stay with it, rather than ask the server again on every change.
                    actor.browse.replica_for = Some(actor.nav());
                    actor.order_loaded(request, stamp, result);
                    return;
                }
                actor.browse.order_job = None;
                let Some((query, ids)) = result.filter(|(_, ids)| !ids.is_empty()) else {
                    return;
                };
                let Some(db) = actor.db.as_ref() else { return };
                actor.generation = actor.generation.wrapping_add(1);
                let order = EpisodeOrder {
                    generation: actor.generation,
                    revision: db.revision(),
                    query,
                    ids,
                };
                actor.selected_index = order.index_of(&actor.selected_id, actor.selected_index);
                actor.selected_id = order.ids[actor.selected_index].clone();
                actor.publish_order(order);
            },
        );
    }

    /// Ask again for the list on screen. It stays usable until the answer.
    pub(super) fn recheck_server_list(&mut self) {
        let Some(Window {
            source: Source::Server { input, .. },
            near,
            ..
        }) = &self.browse.window
        else {
            return;
        };
        let (input, near) = (input.clone(), *near);
        let nav = self.nav();
        let request = self.browse.next_request();
        self.browse.pending = Some(Pending {
            request,
            nav,
            server: true,
            held: None,
        });
        self.ask(Job::List {
            request,
            input,
            offset: page_of(near),
        });
    }

    /// A deep search miss during local indexing can use the paired server's index.
    /// Only global searches with no local edits qualify. The local read continues
    /// and remains authoritative for the order, total and any deferred edits.
    fn ask_for_search_prefix(&mut self, request: u64, input: Box<ViewQueryInput>) {
        if self.waiting_on(request)
            && self.server.is_some()
            && self.library_error.is_empty()
            && !self.browse.server_lost
            && self.browse.replica_for.as_ref() != Some(&self.nav())
            && self.catalogue_complete()
            && self
                .db
                .as_ref()
                .is_some_and(|db| db.has_outbox().is_ok_and(|pending| !pending))
        {
            self.ask(Job::List {
                request,
                input,
                offset: 0,
            });
        }
    }

    fn search_prefix_loaded(&mut self, request: u64, page: ListPage) {
        let Some(db) = self.db.as_ref() else { return };
        if page.offset != 0
            || page.rows.is_empty()
            || page.rows.len() > PAGE
            || page.rows.len() > page.total
            || !page.cursors.matches_replica(db)
        {
            return;
        }
        let Some(input) = self.current_input() else {
            return;
        };
        let mut window = Window::new(request, Source::Replica { input, now: 0 }, page.rows.len());
        window.insert(0, page.rows, 0);
        self.top_loaded(window);
    }

    pub(super) fn server_list_loaded(&mut self, request: u64, result: Result<ListPage, SyncError>) {
        if !self.waiting_on(request) {
            return;
        }
        if self.browse.pending.as_ref().is_some_and(|p| !p.server) {
            if let Ok(page) = result {
                self.search_prefix_loaded(request, page);
            }
            return;
        }
        let Some(pending) = self.browse.pending.take() else {
            return;
        };
        let page = match result {
            // The replica is already looking, and has everything the server does.
            Err(_) if self.browse.reading_order() && self.catalogue_complete() => {
                self.browse.pending = Some(pending);
                return;
            }
            Ok(page) => page,
            Err(error) => {
                if let Some(window) = &self.browse.window {
                    // A recheck. What's shown is still the latest we have.
                    for offset in window.wanted.clone() {
                        self.answer_wanted(offset, BLOCK_SIZE, Some(error.to_string()));
                    }
                    return;
                }
                // A search can be too much for the server when nothing else is.
                let only_this = !pending.nav.query.is_empty()
                    || matches!(
                        error,
                        SyncError::HttpStatus(400..=499) | SyncError::InvalidResponse(_)
                    );
                if only_this {
                    self.browse.replica_for = Some(pending.nav);
                } else {
                    self.browse.server_lost = true;
                }
                self.emit_library();
                return;
            }
        };
        let Some(input) = self.current_input() else {
            return;
        };
        if page.rows.is_empty() && page.total > 0 && page.offset > 0 {
            // The list shrank past this point.
            self.selected_index = 0;
            self.browse.pending = Some(pending);
            self.ask(Job::List {
                request,
                input,
                offset: 0,
            });
            return;
        }
        self.browse.stop_order();
        let source = Source::Server {
            input,
            cursors: page.cursors,
        };
        let mut window = Window::new(request, source, page.total);
        window.near = self
            .browse
            .window
            .as_ref()
            .map_or(page.offset, |w| w.near)
            .clamp(page.offset, page.offset + PAGE - BLOCK_SIZE);
        window.insert(page.offset, page.rows, self.selected_index);
        if !window.blocks.contains_key(&window.near) {
            window.near = page.offset;
        }
        // An unchanged answer to a recheck: keep every row in hand.
        if let Some(old) = &mut self.browse.window
            && old.total == window.total
            && window
                .rows()
                .all(|(i, r)| old.at(i).is_none_or(|o| o.id == r.id))
        {
            old.source = window.source;
            old.request = request;
            old.blocks.append(&mut window.blocks);
            let wanted: Vec<_> = old.wanted.drain().collect();
            for offset in wanted {
                self.window_range(offset);
            }
            return;
        }
        if self.order.is_some() || self.browse.window.is_some() {
            self.browse.changes += 1;
        }
        self.order = None;
        self.browse.server_lost = false;
        self.browse.window = Some(window);
        let keep = std::mem::take(&mut self.browse.keep_rows);
        self.publish_window();
        self.browse.keep_rows = keep;
        // Titles and pending rows elsewhere can use what just arrived.
        self.refresh_queues(false);
    }

    fn current_input(&self) -> Option<Box<ViewQueryInput>> {
        let db = self.db.as_ref()?;
        let (query, _) = self.current_query(db, now_millis());
        query.view_input().map(|(input, _)| Box::new(input))
    }

    pub(super) fn server_range_loaded(
        &mut self,
        request: u64,
        offset: usize,
        result: Result<ListPage, SyncError>,
    ) {
        let selected = self.selected_index;
        let Some(window) = self.browse.window.as_mut().filter(|w| w.request == request) else {
            return;
        };
        match result {
            Ok(page) => {
                let Source::Server { input, cursors } = &window.source else {
                    return;
                };
                let moved = page.total != window.total
                    || page.cursors.library != cursors.library
                    || (follows_state(input) && page.cursors.state != cursors.state);
                if moved {
                    // This page belongs to a newer list than the rows on screen.
                    self.recheck_server_list();
                    return;
                }
                window.insert(offset, page.rows, selected);
                self.answer_wanted(offset, PAGE, None);
            }
            // An older server's continuation belongs to one version of the list.
            Err(SyncError::HttpStatus(409 | 410)) => self.recheck_server_list(),
            Err(error) => self.answer_wanted(offset, PAGE, Some(error.to_string())),
        }
    }

    /// Send the blocks the shell is waiting for within `span` rows of `offset`.
    fn answer_wanted(&mut self, offset: usize, span: usize, error: Option<String>) {
        for start in (offset..offset + span).step_by(BLOCK_SIZE) {
            let Some(window) = self.browse.window.as_mut() else {
                return;
            };
            if !window.wanted.remove(&start) {
                continue;
            }
            let rows = window.blocks.get(&start).cloned().unwrap_or_default();
            let rows = self.window_rows(&rows);
            let _ = self.events.try_send(Event::Rows {
                generation: self.generation,
                offset: start,
                rows,
                error: error.clone().unwrap_or_default(),
            });
        }
    }

    /// `range` for a list without a complete order.
    pub(super) fn window_range(&mut self, offset: usize) {
        let path = self.db_path.clone();
        let Some(window) = self.browse.window.as_mut() else {
            return;
        };
        if offset >= window.total || !offset.is_multiple_of(BLOCK_SIZE) {
            return;
        }
        window.near = offset;
        window.wanted.insert(offset);
        if window.blocks.contains_key(&offset) {
            self.answer_wanted(offset, BLOCK_SIZE, None);
            return;
        }
        let request = window.request;
        match &window.source {
            Source::Server { input, .. } => {
                let input = input.clone();
                self.ask(Job::Range {
                    request,
                    input,
                    offset: page_of(offset),
                });
            }
            Source::Entries(ids) => {
                let ids = ids[offset..ids.len().min(offset + BLOCK_SIZE)].to_vec();
                let missing: Vec<String> = self
                    .entry_rows(&ids)
                    .into_iter()
                    .filter(|r| r.title.is_empty())
                    .map(|r| r.id)
                    .collect();
                if missing.is_empty() || self.server.is_none() || self.browse.server_lost {
                    self.fill_entries(offset, &ids);
                } else {
                    self.ask(Job::Titles {
                        window: Some((request, offset)),
                        ids: missing,
                    });
                }
            }
            Source::Replica { input, now } => {
                let (input, now) = (input.clone(), *now);
                let Some(path) = path else { return };
                self.spawn_task(
                    "podlist-list-range",
                    move || {
                        let db = LocalDatabase::open_read_only(path).ok()?;
                        let ids = db.page_view_ids(&input, now, BLOCK_SIZE, offset).ok()?;
                        db.summaries_by_ids(&ids, None).ok()
                    },
                    move |actor, rows| {
                        let selected = actor.selected_index;
                        let Some(window) = actor
                            .browse
                            .window
                            .as_mut()
                            .filter(|w| w.request == request)
                        else {
                            return;
                        };
                        let error = rows
                            .is_none()
                            .then(|| "Could not read these Episodes".into());
                        window.insert(offset, rows.unwrap_or_default(), selected);
                        actor.answer_wanted(offset, BLOCK_SIZE, error);
                    },
                );
            }
        }
    }

    pub(super) fn cancel_window_range(&mut self, offset: usize) {
        let Some(window) = self.browse.window.as_mut() else {
            return;
        };
        window.wanted.remove(&offset);
        let page = page_of(offset);
        if !window.wanted.iter().any(|&w| page_of(w) == page)
            && let Some(reader) = &self.browse.reader
        {
            reader.cancel_range(page);
        }
    }

    // ---------- Playlists, History and Downloads ahead of their catalogue ----------

    pub(super) fn show_entries(&mut self, ids: Vec<String>) {
        let same = self.browse.shown == Some(self.nav());
        let unchanged = matches!(&self.browse.window, Some(Window { source: Source::Entries(shown), .. })
            if *shown == ids);
        self.browse.stop_order();
        self.browse.pending = None;
        if !(same && unchanged) {
            if let Some(i) = ids.iter().position(|id| *id == self.selected_id) {
                self.selected_index = i;
            }
            let request = self.browse.next_request();
            let total = ids.len();
            let near = block_of(self.selected_index.min(total.saturating_sub(1)));
            let mut window = Window::new(request, Source::Entries(ids.clone()), total);
            window.near = near;
            // Rows already here show now. The shell asks for a block with any missing.
            let block = self.entry_rows(&ids[near..total.min(near + BLOCK_SIZE)]);
            if block.iter().all(|r| !r.title.is_empty()) {
                window.insert(near, block, self.selected_index);
            }
            self.order = None;
            self.browse.window = Some(window);
            let keep = std::mem::take(&mut self.browse.keep_rows);
            self.publish_window();
            self.browse.keep_rows = keep;
        } else {
            self.publish_window();
        }
    }

    /// Rows in Entry order. One with an empty title has no row anywhere yet.
    fn entry_rows(&self, ids: &[String]) -> Vec<EpisodeSummary> {
        let local: HashMap<String, EpisodeSummary> = self
            .db
            .as_ref()
            .and_then(|db| db.summaries_by_ids(ids, None).ok())
            .unwrap_or_default()
            .into_iter()
            .map(|r| (r.id.clone(), r))
            .collect();
        ids.iter()
            .map(|id| {
                local
                    .get(id)
                    .or_else(|| self.browse.known.get(id))
                    .cloned()
                    .unwrap_or_else(|| EpisodeSummary {
                        id: id.clone(),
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
                    })
            })
            .collect()
    }

    fn fill_entries(&mut self, offset: usize, ids: &[String]) {
        let mut rows = self.entry_rows(ids);
        for row in rows.iter_mut().filter(|r| r.title.is_empty()) {
            row.title = "Episode unavailable".into();
        }
        let selected = self.selected_index;
        if let Some(window) = self.browse.window.as_mut() {
            window.insert(offset, rows, selected);
        }
        self.answer_wanted(offset, BLOCK_SIZE, None);
    }

    pub(super) fn server_titles_loaded(
        &mut self,
        window: Option<(u64, usize)>,
        ids: Vec<String>,
        result: Result<Vec<EpisodeSummary>, SyncError>,
    ) {
        let failed = result.as_ref().err().map(ToString::to_string);
        for row in result.unwrap_or_default() {
            self.browse.known.insert(row.id.clone(), row);
        }
        let Some((request, offset)) = window else {
            if failed.is_some() {
                for id in &ids {
                    self.browse.titles_asked.remove(id);
                }
            } else {
                self.refresh_queues(true);
            }
            return;
        };
        let Some(shown) = self.browse.window.as_ref().filter(|w| w.request == request) else {
            return;
        };
        let Source::Entries(all) = &shown.source else {
            return;
        };
        let ids = all[offset..all.len().min(offset + BLOCK_SIZE)].to_vec();
        match failed {
            Some(error) => self.answer_wanted(offset, BLOCK_SIZE, Some(error)),
            None => self.fill_entries(offset, &ids),
        }
    }

    /// Look up Up next titles the replica doesn't have yet, once each.
    pub(super) fn want_titles(&mut self, ids: Vec<String>) {
        if self.server.is_none() || self.browse.server_lost || self.catalogue_complete() {
            return;
        }
        let ids: Vec<String> = ids
            .into_iter()
            .filter(|id| self.browse.titles_asked.insert(id.clone()))
            .collect();
        if !ids.is_empty() {
            self.ask(Job::Titles { window: None, ids });
        }
    }

    /// A row the server supplied, for an Episode the replica may not have.
    pub(super) fn known_row(&self, id: &str) -> Option<&EpisodeSummary> {
        self.browse.known.get(id).or_else(|| {
            let window = self.browse.window.as_ref()?;
            window.rows().find(|(_, r)| r.id == id).map(|(_, r)| r)
        })
    }

    /// Keep an Episode's row after its list is gone, because something now uses it.
    pub(super) fn remember(&mut self, id: &str) {
        if !self.browse.known.contains_key(id)
            && let Some(row) = self.known_row(id).cloned()
        {
            self.browse.known.insert(row.id.clone(), row);
        }
    }

    pub(super) fn request_notes(&mut self, id: &str) {
        self.ask(Job::Notes { id: id.to_owned() });
    }

    pub(super) fn server_notes_loaded(&mut self, id: String, detail: Option<PlaybackDetail>) {
        if let Some(detail) = detail {
            let _ = self.events.try_send(Event::Notes {
                id,
                notes: detail.description,
            });
        }
    }

    pub(super) fn server_podcasts_loaded(&mut self, podcasts: Vec<ServerPodcast>) {
        self.browse.podcasts = podcasts;
        if !self.catalogue_complete() {
            self.republish();
        }
    }

    /// Podcasts for the sidebar: what the replica has, completed by the server's list
    /// until the catalogue is all here.
    pub(super) fn sidebar_podcasts(
        &self,
        db: &LocalDatabase,
        counts: &HashMap<String, PodcastCount>,
    ) -> Vec<(String, String, usize)> {
        let mut local: Vec<_> = Vec::new();
        let mut left = HashSet::new();
        let filling = !self.browse.podcasts.is_empty() && !self.catalogue_complete();
        for sub in db.list_subscriptions(filling).unwrap_or_default() {
            if sub.unsubscribed_at.is_some() {
                left.insert(sub.id);
                continue;
            }
            let count = counts.get(&sub.id).map_or(0, |c| c.unplayed);
            local.push((sub.id, sub.title, count));
        }
        if !filling {
            return local;
        }
        let mut have: HashMap<&str, usize> = HashMap::new();
        for (i, row) in local.iter().enumerate() {
            have.insert(&row.0, i);
        }
        let mut more = Vec::new();
        let mut counted = Vec::new();
        for p in &self.browse.podcasts {
            match have.get(p.id.as_str()) {
                Some(&i) => counted.push((i, p.unplayed)),
                None if !left.contains(&p.id) => {
                    more.push((p.id.clone(), p.title.clone(), p.unplayed));
                }
                None => {}
            }
        }
        for (i, unplayed) in counted {
            local[i].2 = local[i].2.max(unplayed);
        }
        local.extend(more);
        local.sort_by_cached_key(|(id, title, _)| (title.to_ascii_lowercase(), id.clone()));
        local
    }

    pub(super) fn server_podcast_title(&self, id: &str) -> Option<String> {
        self.browse
            .podcasts
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.title.clone())
    }

    /// A sync got through, so lists can come from the server again.
    pub(super) fn server_heard(&mut self) {
        self.browse.server_lost = false;
    }

    /// Another list gets its own attempt at the server.
    pub(super) fn forget_other_lists(&mut self) {
        let nav = self.nav();
        self.browse.replica_for.take_if(|refused| *refused != nav);
    }

    // ---------- Large replicas ----------

    pub(super) fn show_background(
        &mut self,
        query: EpisodeListQuery,
        input: Box<ViewQueryInput>,
        now: i64,
    ) {
        let same = self.browse.shown == Some(self.nav());
        if same && self.order.is_some() {
            self.refresh_order();
            let current = self.stamp(&query);
            if !matches!((&self.browse.order_stamp, &current), (Some(a), Some(b)) if a.same(b)) {
                self.read_order(query, None);
            }
        } else if same && self.browse.window.is_some() {
            self.publish_window();
            if !self.browse.search_preview() || !self.browse.reading_order() {
                self.read_order(query, None);
            }
        } else if !self.still_waiting(false) {
            let request = self.begin(false);
            self.read_order(
                query,
                Some((request, input, now, block_of(self.selected_index))),
            );
        }
    }

    fn stamp(&self, query: &EpisodeListQuery) -> Option<Stamp> {
        let db = self.db.as_ref()?;
        let input = Box::new(query.view_input()?.0);
        // Edits and merged State only reorder lists that filter on them. Episodes of an
        // unsubscribed Podcast stay listed because of their state.
        let fixed = self.server.is_some()
            && !follows_state(&input)
            && !matches!(
                input.filter.published,
                Some(PublishedFilter::LastDays { .. })
            )
            && db.all_subscribed().unwrap_or(false);
        Some(Stamp {
            input,
            library: db.get_meta("libraryCursor").ok()?,
            revision: if fixed { 0 } else { db.revision() },
            catalogue: if fixed { 0 } else { self.queue.catalogue },
        })
    }

    fn read_order(
        &mut self,
        query: EpisodeListQuery,
        top: Option<(u64, Box<ViewQueryInput>, i64, usize)>,
    ) {
        self.browse.stop_order();
        let (Some(path), Some(stamp)) = (self.db_path.clone(), self.stamp(&query)) else {
            return;
        };
        let job = self.browse.next_request();
        if let (Some(pending), None) = (self.browse.pending.as_mut(), &top) {
            pending.request = job;
        }
        let cancel = Arc::new(Cancel::default());
        self.browse.order_job = Some((job, cancel.clone()));
        let msg_tx = self.msg_tx.clone();
        let epoch = self.profile_epoch;
        self.spawn_task(
            "podlist-list-order",
            move || {
                let mut db = cancel.open(&path)?;
                if let Some((request, input, now, offset)) = top {
                    let global = matches!(query, EpisodeListQuery::Search { .. });
                    if let Some((total, ids, titles)) =
                        first_page(&mut db, &input, now, offset, global)
                        && let Ok(rows) = db.summaries_by_ids(&ids, None)
                    {
                        let mut window =
                            Window::new(request, Source::Replica { input, now }, total);
                        window.title_preview = titles;
                        window.near = offset;
                        window.insert(offset, rows, offset);
                        let _ = msg_tx.try_send(super::InternalMsg::Task {
                            profile_epoch: epoch,
                            run: Box::new(move |actor| actor.top_loaded(window)),
                        });
                    } else if offset == 0
                        && global
                        && input.filter.text.is_some()
                        && db.search_pending().unwrap_or(false)
                    {
                        let _ = msg_tx.try_send(super::InternalMsg::Task {
                            profile_epoch: epoch,
                            run: Box::new(move |actor| actor.ask_for_search_prefix(request, input)),
                        });
                    }
                }
                if cancel.stopped.load(Ordering::Acquire) {
                    return None;
                }
                let ids = db.list_episode_ids(&query).ok()?;
                Some((query, ids))
            },
            move |actor, result| actor.order_loaded(job, stamp, result),
        );
    }

    fn top_loaded(&mut self, window: Window) {
        let request = window.request;
        if !self.waiting_on(request) {
            return;
        }
        let missing = !self.selected_id.is_empty()
            && window.total > 0
            && !window.rows().any(|(_, r)| r.id == self.selected_id);
        if missing {
            // The inspected Episode may be further down. Give the full order a moment.
            if let Some(pending) = self.browse.pending.as_mut() {
                pending.held = Some(window);
            }
            self.after(SEEK, move |actor| {
                if actor.waiting_on(request)
                    && let Some(window) = actor.browse.pending.as_mut().and_then(|p| p.held.take())
                {
                    actor.selected_id.clear();
                    actor.show_top(window);
                }
            });
        } else {
            self.show_top(window);
        }
    }

    fn show_top(&mut self, window: Window) {
        self.browse.pending = None;
        self.order = None;
        self.browse.window = Some(window);
        self.publish_window();
    }

    fn order_loaded(
        &mut self,
        job: u64,
        stamp: Stamp,
        result: Option<(EpisodeListQuery, Vec<String>)>,
    ) {
        if self.browse.order_job.as_ref().map(|(j, _)| *j) != Some(job) {
            return;
        }
        self.browse.order_job = None;
        let Some(db) = self.db.as_ref() else { return };
        let Some((query, ids)) = result else {
            // The second connection failed. The session's own can still read it.
            let (query, _) = self.current_query(db, now_millis());
            self.show_replica(query);
            return;
        };
        let revision = db.revision();
        if self.stamp(&query).is_none_or(|now| !now.same(&stamp)) {
            self.read_order(query, None);
            return;
        }
        if self.browse.shown == Some(self.nav())
            && let Some(order) = self.order.as_mut()
            && order.ids == ids
        {
            order.query = query;
            self.browse.pending = None;
            self.browse.order_stamp = Some(stamp);
            return;
        }
        let order = EpisodeOrder {
            generation: self.generation,
            revision,
            query,
            ids,
        };
        let same = self.browse.shown == Some(self.nav());
        if same
            && let Some(window) = self.browse.window.as_ref()
            && window.agrees(&order.ids)
        {
            // Same places. Only a provisional count needs to be replaced.
            let preview = window.search_preview();
            let wanted = window.wanted.clone();
            let deferred = std::mem::take(&mut self.browse.deferred);
            self.browse.settle();
            if preview {
                self.publish_order(order);
            } else {
                self.order = Some(order);
            }
            self.browse.order_stamp = Some(stamp);
            for offset in wanted {
                self.handle_range(&self.generation.to_string(), offset);
            }
            for command in deferred {
                self.handle_command(command);
            }
            return;
        }
        let mut deferred = Vec::new();
        if same
            && let Some(positions) = self
                .browse
                .window
                .as_ref()
                .and_then(|w| w.title_positions(&order.ids))
        {
            self.browse.title_map = Some((self.generation, positions));
            deferred = std::mem::take(&mut self.browse.deferred);
        }
        self.adopt_order(order);
        self.browse.order_stamp = Some(stamp);
        for command in deferred {
            self.handle_command(command);
        }
        self.refresh_queues(false);
    }

    // ---------- Commands on a list without a complete order ----------

    pub(super) fn stale_batch(&self) {
        self.emit_error(
            "The list changed. No edits were applied. Select the Episodes again.".into(),
        );
    }

    fn cancel_deferred(&mut self) {
        // Obsolete type-to-select requests can disappear quietly. Edits need feedback.
        if self.browse.deferred.iter().any(|c| c.action == "batch") {
            self.stale_batch();
        }
        self.browse.deferred.clear();
    }

    /// Resolve a bulk edit's rows, fetching the ones not in hand first.
    pub(super) fn window_batch(&mut self, op: &str, payload: &str, selection: &BatchSelection) {
        let Some(window) = self.browse.window.as_ref() else {
            self.stale_batch();
            return;
        };
        if selection.generation != self.generation
            || (selection.all_matches
                && (!window.search_preview() || selection.ranges != [[0, window.total]]))
            || selection
                .ranges
                .iter()
                .any(|&[a, b]| a >= b || b > window.total)
        {
            self.stale_batch();
            return;
        }
        let rows = || selection.ranges.iter().flat_map(|&[a, b]| a..b);
        let request = window.request;
        match &window.source {
            Source::Replica { .. } => {
                self.browse
                    .deferred
                    .push(Command::new("batch", op, payload, 0.0));
            }
            Source::Entries(ids) => {
                let ids: Vec<String> = rows().map(|i| ids[i].clone()).collect();
                self.apply_batch(op, selection, ids);
            }
            Source::Server { input, .. } => {
                if rows().count() > BATCH_LIMIT {
                    self.emit_error(format!(
                        "This Library is still syncing. Select up to {BATCH_LIMIT} Episodes, or wait for it to finish."
                    ));
                    return;
                }
                let ids: Option<Vec<String>> =
                    rows().map(|i| window.at(i).map(|r| r.id.clone())).collect();
                if let Some(ids) = ids {
                    for id in &ids {
                        self.remember(id);
                    }
                    self.apply_batch(op, selection, ids);
                    return;
                }
                let mut offsets: Vec<usize> = rows()
                    .filter(|&i| window.at(i).is_none())
                    .map(page_of)
                    .collect();
                offsets.dedup();
                let input = input.clone();
                self.ask(Job::Batch {
                    request,
                    input,
                    offsets,
                    command: (op.to_owned(), payload.to_owned()),
                });
            }
        }
    }

    pub(super) fn server_batch_loaded(
        &mut self,
        request: u64,
        result: Result<Vec<ListPage>, SyncError>,
        (op, payload): (String, String),
    ) {
        let selected = self.selected_index;
        let pages = match (result, self.browse.window.as_ref()) {
            (Ok(pages), Some(window))
                if window.request == request
                    && matches!(&window.source, Source::Server { cursors, .. }
                        if pages.iter().all(|p| p.total == window.total && p.cursors.library == cursors.library)) =>
            {
                pages
            }
            _ => {
                self.emit_error("The list changed before the edit could run. Try again.".into());
                return;
            }
        };
        let Ok(selection) = serde_json::from_str::<BatchSelection>(&payload) else {
            return;
        };
        // Collect before inserting: the window keeps fewer rows than an edit may need.
        let fetched: HashMap<usize, String> = pages
            .iter()
            .flat_map(|p| {
                p.rows
                    .iter()
                    .enumerate()
                    .map(|(i, r)| (p.offset + i, r.id.clone()))
            })
            .collect();
        let Some(window) = self.browse.window.as_mut() else {
            return;
        };
        let ids: Option<Vec<String>> = selection
            .ranges
            .iter()
            .flat_map(|&[a, b]| a..b)
            .map(|i| {
                fetched
                    .get(&i)
                    .cloned()
                    .or_else(|| window.at(i).map(|r| r.id.clone()))
            })
            .collect();
        for page in pages {
            window.insert(page.offset, page.rows, selected);
        }
        // The same window means the same rows, even if one of them was edited since.
        match ids {
            Some(ids) => self.apply_batch(&op, &selection, ids),
            None => {
                self.emit_error("The list changed before the edit could run. Try again.".into())
            }
        }
    }

    /// Type to select, among the rows in hand. The full order looks through every title.
    pub(super) fn window_title_jump(&mut self, command: &Command, request: u64) {
        let Some(window) = self.browse.window.as_ref() else {
            return;
        };
        if matches!(window.source, Source::Replica { .. }) {
            self.browse.deferred.retain(|c| c.action != "titleJump");
            self.browse.deferred.push(command.clone());
            return;
        }
        let prefix = fold(&command.value);
        let start = command.number as usize;
        let index = window
            .rows()
            .filter(|(_, r)| fold(&r.title).starts_with(&prefix))
            .map(|(i, _)| i)
            .min_by_key(|&i| (i < start, i));
        let _ = self.events.try_send(Event::TitleMatch {
            generation: self.generation,
            request,
            scanned: window.total,
            index,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::types::{PlayedFilter, ViewFilter, ViewSort};

    fn row(id: usize) -> EpisodeSummary {
        EpisodeSummary {
            id: id.to_string(),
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

    #[test]
    fn search_assist_requires_matching_snapshots()
    -> Result<(), crate::storage::database::StorageError> {
        let db = LocalDatabase::open_in_memory()?;
        let cursors = Cursors {
            library: 7,
            state: 4,
        };
        assert!(!cursors.matches_replica(&db));
        db.set_meta("libraryCursor", "7")?;
        db.set_meta("userCursor", "4")?;
        assert!(cursors.matches_replica(&db));
        assert!(
            !Cursors {
                library: 8,
                ..cursors
            }
            .matches_replica(&db)
        );
        assert!(
            !Cursors {
                state: 5,
                ..cursors
            }
            .matches_replica(&db)
        );
        Ok(())
    }

    #[test]
    fn windows_keep_nearby_and_selected_blocks_and_detect_disagreement() {
        let mut w = Window::new(1, Source::Entries(Vec::new()), 100_000);
        for start in (0..60_000).step_by(PAGE) {
            w.near = start;
            w.insert(start, (start..start + PAGE).map(row).collect(), 3);
        }
        assert!(w.blocks.len() <= KEPT_BLOCKS);
        assert_eq!(w.at(3).map(|r| r.id.as_str()), Some("3"));
        assert_eq!(w.at(59_900).map(|r| r.id.as_str()), Some("59900"));
        assert!(w.at(30_000).is_none());
        let mut ids: Vec<String> = (0..100_000).map(|i| i.to_string()).collect();
        assert!(w.agrees(&ids));
        ids.swap(59_900, 59_901);
        assert!(!w.agrees(&ids));
        ids.pop();
        assert!(!w.agrees(&ids));
    }

    #[test]
    fn only_state_dependent_views_follow_state_changes() {
        let input = |filter| ViewQueryInput {
            filter,
            sort: ViewSort::PublishedDesc,
            limit: None,
        };
        assert!(!follows_state(&input(ViewFilter {
            text: Some("x".into()),
            ..Default::default()
        })));
        assert!(follows_state(&input(ViewFilter {
            played: Some(PlayedFilter::Unplayed),
            ..Default::default()
        })));
    }
}
