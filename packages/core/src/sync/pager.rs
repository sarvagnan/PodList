//! What an Episode list shows before this Device has its complete order, and the
//! handover to that order. No threads, no transport and no UI: the owner sends each
//! [`ListRequest`] through a [`ListReader`](super::ListReader) wherever it likes and
//! brings the answer back here, where one that arrives too late changes nothing.
//!
//! ```text
//! open ──▶ ListRequest ──▶ (read) ──▶ list_loaded ──▶ Replaced: publish the rows
//! want ──▶ Want::Server ─▶ (read) ──▶ range_loaded ─▶ Ready: take_wanted
//!                                                  └▶ Moved: send the new request
//! import finishes ──▶ hand_over_replica ──▶ in_place: keep rows, scroll and selection
//! ```
//!
//! Rows from the server don't know about edits made here. Pass every block through
//! [`LibraryPager::show_local_edits`] before showing it, or [`show_local_state`] in a
//! Library without a server.

use super::SyncError;
use super::reads::{ListPage, ReadCursors};
use crate::domain::types::{Change, Operation, Playlist, State};
use crate::domain::view_query::ViewQueryInput;
use crate::storage::order::same_list;
use crate::storage::{
    BLOCK_SIZE, EpisodeListQuery, EpisodeOrder, EpisodeSummary, FirstPage, LocalDatabase,
    PAGE_SIZE, StorageError,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Mutex, PoisonError};

/// Blocks a window keeps, nearest the last one asked for.
const KEPT_BLOCKS: usize = 96;

pub(crate) fn block_of(index: usize) -> usize {
    index / BLOCK_SIZE * BLOCK_SIZE
}
fn page_of(index: usize) -> usize {
    index / PAGE_SIZE * PAGE_SIZE
}

/// A page to read from the server. Return the answer under the same `request`.
#[derive(Debug, Clone)]
pub struct ListRequest {
    pub request: u64,
    pub input: Box<ViewQueryInput>,
    pub offset: usize,
}

/// Rows from `offset`, at most [`BLOCK_SIZE`] of them.
pub type Block = (usize, Vec<EpisodeSummary>);

#[derive(Debug, Clone)]
pub enum WindowSource {
    Server {
        input: Box<ViewQueryInput>,
        cursors: ReadCursors,
    },
    /// Known Episodes, such as a Playlist's Entries, some without a local row.
    Entries(Vec<String>),
    /// The replica, while its full order is read in the background.
    Replica {
        input: Box<ViewQueryInput>,
        now: i64,
    },
}

/// A list's total and the blocks of it in hand.
#[derive(Debug)]
pub struct ListWindow {
    request: u64,
    source: WindowSource,
    total: usize,
    title_preview: bool,
    blocks: BTreeMap<usize, Vec<EpisodeSummary>>,
    /// Blocks the shell asked for that haven't arrived.
    wanted: HashSet<usize>,
    near: usize,
}

impl ListWindow {
    fn new(request: u64, source: WindowSource, total: usize, near: usize) -> Self {
        Self {
            request,
            source,
            total,
            title_preview: false,
            blocks: BTreeMap::new(),
            wanted: HashSet::new(),
            near,
        }
    }

    /// Known Episodes in order, around row `near`. Their rows come through
    /// [`LibraryPager::insert`].
    pub fn entries(request: u64, ids: Vec<String>, near: usize) -> Self {
        let total = ids.len();
        let near = block_of(near.min(total.saturating_sub(1)));
        Self::new(request, WindowSource::Entries(ids), total, near)
    }

    /// The start of a list the replica is still reading the order of.
    pub fn replica(request: u64, input: Box<ViewQueryInput>, now: i64, page: FirstPage) -> Self {
        let source = WindowSource::Replica { input, now };
        let mut window = Self::new(request, source, page.total, page.offset);
        window.title_preview = page.title_preview;
        window.insert(page.offset, page.rows, page.offset);
        window
    }

    /// The server's first matches, for a search the replica is still working on. Only
    /// if both hold the same Library and no edit made here is waiting.
    pub fn search_assist(
        request: u64,
        input: Box<ViewQueryInput>,
        page: ListPage,
        db: &LocalDatabase,
    ) -> Option<Self> {
        if page.offset != 0
            || page.rows.is_empty()
            || page.rows.len() > PAGE_SIZE
            || page.rows.len() > page.total
            || !page.cursors.matches_replica(db)
        {
            return None;
        }
        let source = WindowSource::Replica { input, now: 0 };
        let mut window = Self::new(request, source, page.rows.len(), 0);
        window.insert(0, page.rows, 0);
        Some(window)
    }

    pub fn request(&self) -> u64 {
        self.request
    }
    pub fn source(&self) -> &WindowSource {
        &self.source
    }
    pub fn total(&self) -> usize {
        self.total
    }
    /// The block last asked for.
    pub fn near(&self) -> usize {
        self.near
    }
    /// Matches in names only, until the complete order arrives.
    pub fn title_preview(&self) -> bool {
        self.title_preview
    }
    /// The matches so far of a search that is still running.
    pub fn search_preview(&self) -> bool {
        matches!(&self.source, WindowSource::Replica { input, .. } if input.filter.text.is_some())
    }

    pub fn at(&self, index: usize) -> Option<&EpisodeSummary> {
        self.blocks.get(&block_of(index))?.get(index % BLOCK_SIZE)
    }

    pub fn block(&self, offset: usize) -> Option<&[EpisodeSummary]> {
        self.blocks.get(&offset).map(Vec::as_slice)
    }

    /// Every row in hand with its index.
    pub fn rows(&self) -> impl Iterator<Item = (usize, &EpisodeSummary)> {
        self.blocks
            .iter()
            .flat_map(|(start, rows)| rows.iter().enumerate().map(move |(i, r)| (start + i, r)))
    }

    /// `keep` is a row whose block stays however far it is, such as the selected one.
    fn insert(&mut self, offset: usize, rows: Vec<EpisodeSummary>, keep: usize) {
        for (i, block) in rows.chunks(BLOCK_SIZE).enumerate() {
            self.blocks.insert(offset + i * BLOCK_SIZE, block.to_vec());
        }
        while self.blocks.len() > KEPT_BLOCKS {
            let far = self
                .blocks
                .keys()
                .copied()
                .filter(|&b| b != block_of(keep))
                .max_by_key(|b| b.abs_diff(self.near));
            let Some(far) = far else { break };
            self.blocks.remove(&far);
        }
    }

    /// This page is from the list the rows in hand are from.
    fn continues(&self, page: &ListPage) -> bool {
        let WindowSource::Server { cursors, .. } = &self.source else {
            return false;
        };
        page.total == self.total && page.cursors == *cursors
    }

    /// With the same catalogue, State can add an Episode to All Episodes only
    /// by starring it or putting it in a Playlist. If all such Episodes were
    /// already visible, an unchanged total rules out removals too.
    fn retained_were_visible(&self, db: &LocalDatabase, state: i64) -> Result<bool, StorageError> {
        let snapshot = db.connection().unchecked_transaction()?;
        if db.get_meta("userCursor")? != Some(state.to_string()) || db.has_outbox()? {
            return Ok(false);
        }
        let known: HashSet<_> = self.rows().map(|(_, row)| row.id.as_str()).collect();
        let mut stmt = snapshot.prepare(
            "SELECT episode_id FROM episode_state WHERE starred = 1
             UNION ALL SELECT episode_id FROM entry_index",
        )?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            if !known.contains(row.get::<_, String>(0)?.as_str()) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The ranges are in order, apart, and inside the list.
    pub fn accepts(&self, ranges: &[[usize; 2]]) -> bool {
        let mut end = 0;
        ranges.iter().all(|&[a, b]| {
            let fits = a >= end && a < b && b <= self.total;
            end = b;
            fits
        })
    }

    /// The Episodes in these ranges, in order. `None` if any of them isn't in hand.
    pub fn resolve(&self, ranges: &[[usize; 2]]) -> Option<Vec<String>> {
        self.accepts(ranges).then_some(())?;
        indices(ranges)
            .map(|i| match &self.source {
                WindowSource::Entries(ids) => ids.get(i).cloned(),
                _ => self.at(i).map(|r| r.id.clone()),
            })
            .collect()
    }

    /// The pages to read before [`Self::resolve`] can answer.
    pub fn missing_pages(&self, ranges: &[[usize; 2]]) -> Vec<usize> {
        let mut pages: Vec<usize> = indices(ranges)
            .filter(|&i| self.at(i).is_none())
            .map(page_of)
            .collect();
        pages.dedup();
        pages
    }

    /// The complete, bounded title page must be a subsequence of the full
    /// search in the same order. Never reuse its row numbers after notes arrive.
    pub fn title_positions(&self, ids: &[String]) -> Option<Vec<usize>> {
        if !self.title_preview || self.total > PAGE_SIZE {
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
    pub fn agrees(&self, ids: &[String]) -> bool {
        (self.total == ids.len() || (self.search_preview() && self.total < ids.len()))
            && self.rows().all(|(i, r)| ids.get(i) == Some(&r.id))
    }
}

fn indices(ranges: &[[usize; 2]]) -> impl Iterator<Item = usize> {
    ranges.iter().flat_map(|&[a, b]| a..b)
}

/// The answer to [`LibraryPager::open`] or a recheck.
#[derive(Debug)]
pub enum ListUpdate {
    /// Something newer was asked for since. Nothing changed.
    Stale,
    /// The window is new. Rows, selections and ranges from the old one no longer apply.
    Replaced,
    /// The list is as it was. Every row stays. Ask for these blocks again.
    Unchanged { wanted: Vec<usize> },
    /// The list ends before the page asked for. Send this one, for its top.
    Shrank(ListRequest),
    /// Nothing changed. A window already there stays usable.
    Failed(SyncError),
}

/// The answer to a [`Want::Server`].
#[derive(Debug)]
pub enum RangeUpdate {
    /// Not for the window on screen. Nothing changed.
    Stale,
    /// Take the rows with [`LibraryPager::take_wanted`].
    Ready,
    /// The server's list changed, so this page doesn't fit the rows in hand and none of
    /// it was used. Send this request.
    Moved(ListRequest),
    /// Take the blocks with [`LibraryPager::take_wanted`] and offer to try again.
    Failed(SyncError),
}

/// The Episodes of an edit by position, once the pages it needed are here.
#[derive(Debug)]
pub enum BatchUpdate {
    Stale,
    Ready(Vec<String>),
    /// As [`RangeUpdate::Moved`]. The edit must not be applied.
    Moved(ListRequest),
}

/// Where a block comes from.
#[derive(Debug)]
pub enum Want {
    /// No such block.
    Outside,
    /// In hand. Take it with [`LibraryPager::take_wanted`].
    Ready,
    Server(ListRequest),
    /// These Episodes, from wherever the caller has rows for them, then
    /// [`LibraryPager::insert`].
    Entries {
        request: u64,
        ids: Vec<String>,
    },
    /// [`LocalDatabase::page_view_ids`], then [`LibraryPager::insert`].
    Replica {
        request: u64,
        input: Box<ViewQueryInput>,
        now: i64,
    },
}

/// The replica's order took over from a window.
#[derive(Debug, PartialEq, Eq)]
pub struct Handoff {
    /// Every row shown so far is at the same index in the order, so rows, scroll
    /// position and selection by index all stay valid.
    pub in_place: bool,
    /// Blocks still owed to the shell. Read them from the order if `in_place`.
    pub wanted: Vec<usize>,
}

#[derive(Debug)]
struct Pending {
    request: u64,
    server: bool,
    input: Box<ViewQueryInput>,
    offset: usize,
}

/// One list at a time, before its complete order is in memory. Requests are numbered,
/// and only the answer to the newest one can replace what's shown. Use one per Library.
#[derive(Debug, Default)]
pub struct LibraryPager {
    last: u64,
    pending: Option<Pending>,
    window: Option<ListWindow>,
    /// Locked so that showing rows needs only a shared borrow of the pager.
    unmerged: Mutex<UnmergedEdits>,
}

impl LibraryPager {
    pub fn window(&self) -> Option<&ListWindow> {
        self.window.as_ref()
    }

    // ---------- Requests ----------

    /// A number for work of the caller's own. Doesn't affect what is waited for.
    pub fn next_request(&mut self) -> u64 {
        self.last += 1;
        self.last
    }

    pub fn waiting(&self) -> bool {
        self.pending.is_some()
    }

    pub fn waiting_on(&self, request: u64) -> bool {
        self.pending.as_ref().is_some_and(|p| p.request == request)
    }

    /// What is waited for comes from the server.
    pub fn waiting_on_server(&self) -> bool {
        self.pending.as_ref().is_some_and(|p| p.server)
    }

    /// Exactly this list is already on its way. A View whose filter was edited since is
    /// another list: the answer on its way would show the wrong Episodes.
    pub fn waiting_for(&self, server: bool, input: &ViewQueryInput) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|p| p.server == server && same_list(&p.input, input))
    }

    /// Give up on what is waited for. Its answer will be stale.
    pub fn stop_waiting(&mut self) {
        self.pending = None;
    }

    /// Number what is waited for again, so answers to the old number are stale.
    pub fn renew(&mut self) -> u64 {
        let request = self.next_request();
        if let Some(pending) = self.pending.as_mut() {
            pending.request = request;
        }
        request
    }

    fn wait(&mut self, server: bool, input: Box<ViewQueryInput>, offset: usize) -> u64 {
        let request = self.next_request();
        self.pending = Some(Pending {
            request,
            server,
            input,
            offset,
        });
        request
    }

    /// Show the server's list, starting with the page around row `near`. `replacing`
    /// keeps the current window usable until the answer, for a newer version of the
    /// same list. Otherwise it goes at once, so nothing can act on it by position.
    pub fn open(
        &mut self,
        input: Box<ViewQueryInput>,
        near: usize,
        replacing: bool,
    ) -> ListRequest {
        if !replacing {
            self.window = None;
        }
        let offset = page_of(near);
        ListRequest {
            request: self.wait(true, input.clone(), offset),
            input,
            offset,
        }
    }

    /// As [`Self::open`], for a list the caller reads from the replica and brings to
    /// [`Self::show`].
    pub fn open_local(&mut self, input: Box<ViewQueryInput>, replacing: bool) -> u64 {
        if !replacing {
            self.window = None;
        }
        self.wait(false, input, 0)
    }

    /// Ask again for the server's list on screen, such as after its Library changed.
    pub fn recheck(&mut self) -> Option<ListRequest> {
        let window = self.window.as_ref()?;
        let WindowSource::Server { input, .. } = &window.source else {
            return None;
        };
        let (input, near) = (input.clone(), window.near);
        Some(self.open(input, near, true))
    }

    /// Even an unfiltered server list can include unsubscribed Episodes only
    /// because they are Starred or in a Playlist. The server doesn't report
    /// whether all podcasts are subscribed.
    pub fn follows_state(&self) -> bool {
        matches!(
            self.window.as_ref().map(ListWindow::source),
            Some(WindowSource::Server { .. })
        )
    }

    /// The window is the server's version of this list.
    pub fn shows(&self, list: &ViewQueryInput) -> bool {
        matches!(&self.window, Some(ListWindow { source: WindowSource::Server { input, .. }, .. })
            if same_list(input, list))
    }

    /// Show a window made here. Whatever was waited for no longer matters.
    pub fn show(&mut self, window: ListWindow) {
        self.pending = None;
        self.window = Some(window);
    }

    /// `keep` is the selected row, which stays in hand.
    pub fn list_loaded(
        &mut self,
        request: u64,
        result: Result<ListPage, SyncError>,
        keep: usize,
    ) -> ListUpdate {
        self.list_loaded_with_replica(request, result, keep, None)
    }

    pub(crate) fn list_loaded_with_replica(
        &mut self,
        request: u64,
        result: Result<ListPage, SyncError>,
        keep: usize,
        db: Option<&LocalDatabase>,
    ) -> ListUpdate {
        let Some(pending) = self.pending.take_if(|p| p.server && p.request == request) else {
            return ListUpdate::Stale;
        };
        let page = match result.and_then(|page| fits(page, pending.offset)) {
            Ok(page) => page,
            Err(error) => return ListUpdate::Failed(error),
        };
        if page.rows.is_empty() && page.total > 0 && page.offset > 0 {
            let input = pending.input.clone();
            self.pending = Some(Pending {
                offset: 0,
                ..pending
            });
            return ListUpdate::Shrank(ListRequest {
                request,
                input,
                offset: 0,
            });
        }
        let near = self
            .window
            .as_ref()
            .map_or(page.offset, |w| w.near)
            .clamp(page.offset, page.offset + PAGE_SIZE - BLOCK_SIZE);
        let source = WindowSource::Server {
            input: pending.input,
            cursors: page.cursors,
        };
        let mut window = ListWindow::new(request, source, page.total, near);
        window.insert(page.offset, page.rows, keep);
        if !window.blocks.contains_key(&window.near) {
            window.near = page.offset;
        }
        // Across versions the new page must cover every row we'd keep,
        // unless the replica can prove that the order hasn't changed.
        if let Some(old) = &mut self.window
            && let (
                WindowSource::Server { input: a, cursors },
                WindowSource::Server { input: b, .. },
            ) = (&old.source, &window.source)
            && same_list(a, b)
            && old.total == window.total
            && window
                .rows()
                .all(|(i, r)| old.at(i).is_none_or(|o| o.id == r.id))
            && (*cursors == page.cursors
                || old.rows().all(|(i, _)| window.at(i).is_some())
                || (cursors.library == page.cursors.library
                    && a.limit.is_none()
                    && a.filter == Default::default()
                    && db.is_some_and(|db| {
                        old.retained_were_visible(db, page.cursors.state)
                            .unwrap_or(false)
                    })))
        {
            old.source = window.source;
            old.request = request;
            old.blocks.append(&mut window.blocks);
            return ListUpdate::Unchanged {
                wanted: old.wanted.drain().collect(),
            };
        }
        self.window = Some(window);
        ListUpdate::Replaced
    }

    // ---------- Blocks ----------

    /// The shell needs the block at `offset`.
    pub fn want(&mut self, offset: usize) -> Want {
        let Some(window) = self.window.as_mut() else {
            return Want::Outside;
        };
        if offset >= window.total || !offset.is_multiple_of(BLOCK_SIZE) {
            return Want::Outside;
        }
        window.near = offset;
        window.wanted.insert(offset);
        if window.blocks.contains_key(&offset) {
            return Want::Ready;
        }
        let request = window.request;
        match &window.source {
            WindowSource::Server { input, .. } => Want::Server(ListRequest {
                request,
                input: input.clone(),
                offset: page_of(offset),
            }),
            WindowSource::Entries(ids) => Want::Entries {
                request,
                ids: ids[offset..ids.len().min(offset + BLOCK_SIZE)].to_vec(),
            },
            WindowSource::Replica { input, now } => Want::Replica {
                request,
                input: input.clone(),
                now: *now,
            },
        }
    }

    /// The shell no longer needs a block. Returns the page to cancel, if no other
    /// block of it is wanted.
    pub fn unwant(&mut self, offset: usize) -> Option<usize> {
        let window = self.window.as_mut()?;
        window.wanted.remove(&offset);
        let page = page_of(offset);
        (!window.wanted.iter().any(|&w| page_of(w) == page)).then_some(page)
    }

    /// The shell dropped its rows and will ask again for the ones it needs.
    pub fn forget_wanted(&mut self) {
        if let Some(window) = self.window.as_mut() {
            window.wanted.clear();
        }
    }

    /// The blocks the shell is waiting for within `span` rows of `offset`. One that
    /// couldn't be read is empty.
    pub fn take_wanted(&mut self, offset: usize, span: usize) -> Vec<Block> {
        let Some(window) = self.window.as_mut() else {
            return Vec::new();
        };
        (offset..offset + span)
            .step_by(BLOCK_SIZE)
            .filter(|start| window.wanted.remove(start))
            .map(|start| {
                (
                    start,
                    window.blocks.get(&start).cloned().unwrap_or_default(),
                )
            })
            .collect()
    }

    /// Rows the caller read for [`Want::Entries`] or [`Want::Replica`]. False, and
    /// unused, if they are for an earlier window.
    pub fn insert(
        &mut self,
        request: u64,
        offset: usize,
        rows: Vec<EpisodeSummary>,
        keep: usize,
    ) -> bool {
        let Some(window) = self.window.as_mut().filter(|w| w.request == request) else {
            return false;
        };
        window.insert(offset, rows, keep);
        true
    }

    pub fn range_loaded(
        &mut self,
        request: u64,
        offset: usize,
        result: Result<ListPage, SyncError>,
        keep: usize,
    ) -> RangeUpdate {
        let Some(window) = self.window.as_mut().filter(|w| w.request == request) else {
            return RangeUpdate::Stale;
        };
        match result.and_then(|page| fits(page, offset)) {
            Ok(page) if window.continues(&page) => {
                window.insert(offset, page.rows, keep);
                RangeUpdate::Ready
            }
            // This page belongs to a newer list than the rows on screen, or an older
            // server's continuation to an earlier one.
            Ok(_) | Err(SyncError::HttpStatus(409 | 410)) => self
                .recheck()
                .map_or(RangeUpdate::Stale, RangeUpdate::Moved),
            Err(error) => RangeUpdate::Failed(error),
        }
    }

    /// Resolve an edit by position with the pages from [`ListWindow::missing_pages`].
    /// Only against the list the positions were chosen in: a page of any other version
    /// could put the edit on Episodes nobody selected.
    pub fn batch_loaded(
        &mut self,
        request: u64,
        ranges: &[[usize; 2]],
        pages: Vec<ListPage>,
        keep: usize,
    ) -> BatchUpdate {
        let Some(window) = self.window.as_mut().filter(|w| w.request == request) else {
            return BatchUpdate::Stale;
        };
        // Collect before inserting: the window keeps fewer rows than an edit may need.
        let mut fetched: HashMap<usize, &str> = HashMap::new();
        let mut same = window.accepts(ranges);
        for page in &pages {
            same &= window.continues(page);
            for (i, row) in page.rows.iter().enumerate() {
                let index = page.offset + i;
                same &= window.at(index).is_none_or(|shown| shown.id == row.id);
                fetched.insert(index, &row.id);
            }
        }
        let ids: Option<Vec<String>> = indices(ranges)
            .take_while(|_| same)
            .map(|i| match window.at(i) {
                Some(row) => Some(row.id.clone()),
                None => fetched.get(&i).map(|&id| id.to_owned()),
            })
            .collect();
        match ids {
            Some(ids) if same => {
                for page in pages {
                    window.insert(page.offset, page.rows, keep);
                }
                BatchUpdate::Ready(ids)
            }
            _ => self
                .recheck()
                .map_or(BatchUpdate::Stale, BatchUpdate::Moved),
        }
    }

    // ---------- Handover ----------

    /// The complete order, `ids`, is about to replace the window. Every request still
    /// out is stale from here, so a late page can't put the server's list back.
    pub fn hand_over(&mut self, ids: &[String]) -> Handoff {
        self.pending = None;
        self.next_request();
        let window = self.window.take();
        Handoff {
            in_place: window.as_ref().is_some_and(|w| w.agrees(ids)),
            wanted: window
                .map(|w| w.wanted.into_iter().collect())
                .unwrap_or_default(),
        }
    }

    /// Hand the server's list over to this Device's own order of it, read here. `None`
    /// while the first import is unfinished, when that order would be missing Episodes:
    /// the window stays. The order includes edits the server hasn't received. Its
    /// generation is `generation` if in place, and the next one if rows moved.
    pub fn hand_over_replica(
        &mut self,
        db: &LocalDatabase,
        query: EpisodeListQuery,
        generation: u64,
    ) -> Result<Option<(EpisodeOrder, Handoff)>, StorageError> {
        if !db.catalogue_complete()? {
            return Ok(None);
        }
        let mut order = EpisodeOrder::build(db, query, generation)?;
        let handoff = self.hand_over(&order.ids);
        if !handoff.in_place {
            order.generation = generation.wrapping_add(1);
        }
        Ok(Some((order, handoff)))
    }
}

/// A page that isn't where it was asked for would put Episodes at the wrong index.
fn fits(page: ListPage, offset: usize) -> Result<ListPage, SyncError> {
    if page.offset != offset
        || page.rows.len() > PAGE_SIZE
        || (!page.rows.is_empty() && offset + page.rows.len() > page.total)
    {
        return Err(SyncError::InvalidResponse(
            "The server sent a different part of the list".into(),
        ));
    }
    Ok(page)
}

/// Which facts were edited here before the server's State was first merged. Until then
/// the local State can't say: it leaves out an Episode whose facts are both cleared, and
/// one with a single edit looks as if both of its facts were known. The edits waiting in
/// the outbox can: before that merge one leaves it only if it's undone, and then
/// [`LibraryPager::forget_local_edits`] is called.
#[derive(Debug, Default)]
struct UnmergedEdits {
    merged: bool,
    /// The newest edit read. Later calls read only what follows it.
    last: Option<(i64, String)>,
    facts: HashMap<String, EditedFacts>,
}

#[derive(Debug, Default, Clone, Copy)]
struct EditedFacts {
    played: bool,
    starred: bool,
}

impl UnmergedEdits {
    fn refresh(&mut self, db: &LocalDatabase) -> Result<(), StorageError> {
        if !self.read_new(db)? {
            // Another Library, or edits were removed.
            *self = Self::default();
            self.read_new(db)?;
        }
        Ok(())
    }

    /// False if the newest edit read before is gone.
    fn read_new(&mut self, db: &LocalDatabase) -> Result<bool, StorageError> {
        // One statement, so a merge on another connection can't empty the outbox
        // between finding that there was none and reading the edits.
        let mut stmt = db.connection().prepare_cached(
            "SELECT m.key IS NOT NULL, o.seq, o.id, o.operation
             FROM (SELECT 1)
             LEFT JOIN sync_meta m ON m.key = 'userCursor'
             LEFT JOIN outbox o ON m.key IS NULL AND o.seq >= ?1",
        )?;
        let from = self.last.as_ref().map_or(0, |(seq, _)| *seq);
        let mut found = self.last.is_none();
        let mut newest = None;
        let mut rows = stmt.query([from])?;
        while let Some(row) = rows.next()? {
            self.merged = row.get(0)?;
            if self.merged {
                self.last = None;
                self.facts = HashMap::new();
                return Ok(true);
            }
            let Some(seq) = row.get::<_, Option<i64>>(1)? else {
                break;
            };
            let id: String = row.get(2)?;
            if self.last.as_ref().is_some_and(|last| last.0 == seq) {
                found = self.last.as_ref().is_some_and(|last| last.1 == id);
                continue;
            }
            // One this version can't read stops the sync, which reports it. The others
            // still count.
            if let Ok(edit) = serde_json::from_str::<Operation>(&row.get::<_, String>(3)?) {
                self.add(edit.change);
            }
            if newest.as_ref().is_none_or(|(at, _)| *at < seq) {
                newest = Some((seq, id));
            }
        }
        if newest.is_some() {
            self.last = newest;
        }
        Ok(found)
    }

    /// Only which facts an edit decides. The State has their values, with every edit
    /// applied in order. A rewind also clears Played, but before the merge only where
    /// a playback finish from here set it.
    fn add(&mut self, change: Change) {
        match change {
            Change::SetStar { episode_id, .. } => {
                self.facts.entry(episode_id).or_default().starred = true;
            }
            Change::MarkPlayed { episode_id, .. }
            | Change::FinishEntry { episode_id, .. }
            | Change::MarkUnplayed { episode_id } => {
                self.facts.entry(episode_id).or_default().played = true;
            }
            _ => {}
        }
    }

    fn decides(&self, id: &str) -> EditedFacts {
        if self.merged {
            return EditedFacts {
                played: true,
                starred: true,
            };
        }
        self.facts.get(id).copied().unwrap_or_default()
    }
}

impl LibraryPager {
    /// Edits were taken back before the first merge. Newer ones may still be waiting, so
    /// what was read can't show it: call this to have them all read again.
    pub fn forget_local_edits(&mut self) {
        self.unmerged = Mutex::default();
    }

    /// Rows of a connected Library as this Device knows them: Played and Starred with
    /// the edits made here, including ones the server hasn't received, and `playlist`'s
    /// Positions when it is the list. `state` is `db`'s, read after the last edit.
    ///
    /// Until the server's State is first merged, Played and Starred each stay as the
    /// server has them unless that one was edited here. From then on `state` decides
    /// both. Reads only edits made since the last call. If that fails the rows are still
    /// filled in from what was read before.
    pub fn show_local_edits(
        &self,
        rows: &mut [EpisodeSummary],
        db: &LocalDatabase,
        state: &State,
        playlist: Option<&Playlist>,
    ) -> Result<(), StorageError> {
        let mut edits = self.unmerged.lock().unwrap_or_else(PoisonError::into_inner);
        let read = edits.refresh(db);
        show_facts(rows, state, |id| edits.decides(id));
        show_positions(rows, playlist);
        read
    }
}

/// As [`LibraryPager::show_local_edits`], for a Library without a server: `state` has
/// every fact there is.
pub fn show_local_state(rows: &mut [EpisodeSummary], state: &State, playlist: Option<&Playlist>) {
    show_facts(rows, state, |_| EditedFacts {
        played: true,
        starred: true,
    });
    show_positions(rows, playlist);
}

/// Replace the facts that `local` says this Device decides.
fn show_facts(rows: &mut [EpisodeSummary], state: &State, local: impl Fn(&str) -> EditedFacts) {
    for row in rows {
        let local = local(&row.id);
        let known = state.episode_states.get(&row.id);
        if local.played {
            row.played = known.is_some_and(|s| s.played.is_some());
        }
        if local.starred {
            row.starred = known.is_some_and(|s| s.starred);
        }
    }
}

fn show_positions(rows: &mut [EpisodeSummary], playlist: Option<&Playlist>) {
    let Some(playlist) = playlist else {
        return;
    };
    let positions: HashMap<&str, f64> = playlist
        .entries
        .iter()
        .map(|e| (e.episode_id.as_str(), e.position))
        .collect();
    for row in rows {
        row.entry_position = positions.get(row.id.as_str()).copied();
        row.is_cursor = playlist.cursor.as_deref() == Some(row.id.as_str());
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]
    use super::*;
    use crate::domain::types::{PlayedFilter, PlayedSource, ViewFilter, ViewSort};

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

    fn list(filter: ViewFilter) -> Box<ViewQueryInput> {
        Box::new(ViewQueryInput {
            filter,
            sort: ViewSort::PublishedDesc,
            limit: None,
        })
    }

    fn unplayed() -> Box<ViewQueryInput> {
        list(ViewFilter {
            played: Some(PlayedFilter::Unplayed),
            ..Default::default()
        })
    }

    const V1: ReadCursors = ReadCursors {
        state: 1,
        library: 1,
    };

    fn page(offset: usize, total: usize, cursors: ReadCursors) -> ListPage {
        ListPage {
            offset,
            total,
            cursors,
            rows: (offset..total.min(offset + PAGE_SIZE)).map(row).collect(),
        }
    }

    fn opened(input: Box<ViewQueryInput>, total: usize) -> (LibraryPager, u64) {
        let mut pager = LibraryPager::default();
        let ask = pager.open(input, 0, false);
        assert!(matches!(
            pager.list_loaded(ask.request, Ok(page(0, total, V1)), 0),
            ListUpdate::Replaced
        ));
        (pager, ask.request)
    }

    #[test]
    fn search_assist_requires_matching_snapshots() -> Result<(), StorageError> {
        let db = LocalDatabase::open_in_memory()?;
        let cursors = ReadCursors {
            library: 7,
            state: 4,
        };
        assert!(!cursors.matches_replica(&db));
        db.set_meta("libraryCursor", "7")?;
        db.set_meta("userCursor", "4")?;
        assert!(cursors.matches_replica(&db));
        assert!(
            !ReadCursors {
                library: 8,
                ..cursors
            }
            .matches_replica(&db)
        );
        assert!(
            !ReadCursors {
                state: 5,
                ..cursors
            }
            .matches_replica(&db)
        );
        Ok(())
    }

    #[test]
    fn windows_keep_nearby_and_selected_blocks_and_detect_disagreement() {
        let mut w = ListWindow::new(1, WindowSource::Entries(Vec::new()), 100_000, 0);
        for start in (0..60_000).step_by(PAGE_SIZE) {
            w.near = start;
            w.insert(start, (start..start + PAGE_SIZE).map(row).collect(), 3);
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
    fn only_the_newest_list_can_replace_what_is_shown() {
        let mut pager = LibraryPager::default();
        let first = pager.open(list(ViewFilter::default()), 0, false);
        let second = pager.open(unplayed(), 0, false);
        assert!(matches!(
            pager.list_loaded(first.request, Ok(page(0, 900, V1)), 0),
            ListUpdate::Stale
        ));
        assert!(pager.window().is_none() && pager.waiting_on(second.request));
        assert!(matches!(
            pager.list_loaded(second.request, Ok(page(0, 500, V1)), 0),
            ListUpdate::Replaced
        ));
        // The same answer twice, and a failure of the first.
        for (request, answer) in [
            (second.request, Ok(page(0, 1, V1))),
            (first.request, Err(SyncError::Unauthorized)),
        ] {
            assert!(matches!(
                pager.list_loaded(request, answer, 0),
                ListUpdate::Stale
            ));
        }
        assert!(pager.shows(&unplayed()));
        assert_eq!(pager.window().unwrap().total(), 500);
    }

    #[test]
    fn an_edited_filter_is_not_the_list_already_on_its_way() {
        let mut pager = LibraryPager::default();
        pager.open(unplayed(), 0, false);
        assert!(pager.waiting_for(true, &unplayed()));
        assert!(!pager.waiting_for(true, &list(ViewFilter::default())));
        assert!(!pager.waiting_for(false, &unplayed()));
    }

    #[test]
    fn a_misplaced_page_is_an_error_and_a_failed_recheck_keeps_the_rows() {
        let (mut pager, request) = opened(list(ViewFilter::default()), 1_000);
        assert!(matches!(pager.want(PAGE_SIZE), Want::Server(_)));
        assert!(matches!(
            pager.range_loaded(request, PAGE_SIZE, Ok(page(0, 1_000, V1)), 0),
            RangeUpdate::Failed(SyncError::InvalidResponse(_))
        ));
        assert!(pager.window().unwrap().at(PAGE_SIZE).is_none());

        let ask = pager.recheck().unwrap();
        assert!(matches!(
            pager.list_loaded(ask.request, Err(SyncError::HttpStatus(503)), 0),
            ListUpdate::Failed(_)
        ));
        assert_eq!(pager.window().unwrap().total(), 1_000);
        // The block still owed is answered rather than forgotten.
        assert_eq!(pager.take_wanted(0, 1_000), [(PAGE_SIZE, Vec::new())]);
    }

    #[test]
    fn a_page_of_another_version_is_never_mixed_in() {
        let edited = ReadCursors { state: 2, ..V1 };
        let (mut pager, request) = opened(list(ViewFilter::default()), 1_000);
        // Even an unfiltered list can trade one retained Episode for another
        // when the stars on two unsubscribed Episodes change.
        assert!(pager.follows_state());
        let mut next = page(PAGE_SIZE, 1_000, edited);
        next.rows[0] = row(PAGE_SIZE - 1);
        assert!(matches!(
            pager.range_loaded(request, PAGE_SIZE, Ok(next), 0),
            RangeUpdate::Moved(_)
        ));
        assert!(pager.window().unwrap().at(PAGE_SIZE).is_none());

        let (mut pager, request) = opened(list(ViewFilter::default()), 1_000);
        let grown = ReadCursors { library: 2, ..V1 };
        let far = PAGE_SIZE * 2;
        assert!(matches!(
            pager.range_loaded(request, far, Ok(page(far, 1_000, grown)), 0),
            RangeUpdate::Moved(_)
        ));
        assert!(pager.window().unwrap().at(far).is_none());

        let (mut pager, request) = opened(unplayed(), 1_000);
        let RangeUpdate::Moved(ask) =
            pager.range_loaded(request, PAGE_SIZE, Ok(page(PAGE_SIZE, 1_000, edited)), 0)
        else {
            panic!("a page from after the edit was used");
        };
        // The recheck finds nothing moved. The block asked for meanwhile is asked again,
        // and the first request's late answers no longer count.
        pager.want(PAGE_SIZE);
        let ListUpdate::Unchanged { wanted } =
            pager.list_loaded(ask.request, Ok(page(0, 1_000, edited)), 0)
        else {
            panic!("rows were dropped");
        };
        assert_eq!(wanted, [PAGE_SIZE]);
        assert!(matches!(
            pager.range_loaded(request, PAGE_SIZE, Ok(page(PAGE_SIZE, 1_000, V1)), 0),
            RangeUpdate::Stale
        ));
    }

    #[test]
    fn a_matching_recheck_cannot_confirm_another_page_after_an_edit() {
        let (mut pager, request) = opened(unplayed(), 1_000);
        let selected = [[PAGE_SIZE, PAGE_SIZE + 1]];
        assert!(matches!(
            pager.range_loaded(request, PAGE_SIZE, Ok(page(PAGE_SIZE, 1_000, V1)), 0),
            RangeUpdate::Ready
        ));
        let recheck = pager.recheck().unwrap();
        assert!(matches!(
            pager.list_loaded(recheck.request, Ok(page(0, 1_000, V1)), PAGE_SIZE),
            ListUpdate::Unchanged { .. }
        ));
        assert_eq!(
            pager.window().unwrap().resolve(&selected).unwrap(),
            [PAGE_SIZE.to_string()]
        );

        // Another Device played the selected Episode and unplayed an older one.
        // The first page and total still match, but the selection is obsolete.
        let edited = ReadCursors { state: 2, ..V1 };
        let recheck = pager.recheck().unwrap();
        assert!(matches!(
            pager.list_loaded(recheck.request, Ok(page(0, 1_000, edited)), PAGE_SIZE),
            ListUpdate::Replaced
        ));
        assert!(pager.window().unwrap().resolve(&selected).is_none());
        let mut next = page(PAGE_SIZE, 1_000, edited);
        next.rows = (PAGE_SIZE + 1..=2 * PAGE_SIZE).map(row).collect();
        assert!(matches!(
            pager.range_loaded(recheck.request, PAGE_SIZE, Ok(next), 0),
            RangeUpdate::Ready
        ));
        assert_eq!(
            pager.window().unwrap().resolve(&selected).unwrap(),
            [(PAGE_SIZE + 1).to_string()]
        );
    }

    #[test]
    fn a_star_on_a_visible_episode_can_keep_the_unfiltered_order() {
        let db = LocalDatabase::open_in_memory().unwrap();
        db.set_meta("userCursor", "2").unwrap();
        let edited = ReadCursors { state: 2, ..V1 };
        let recheck = |input, cursors| {
            let (mut pager, request) = opened(input, 1_000);
            assert!(matches!(
                pager.range_loaded(request, PAGE_SIZE, Ok(page(PAGE_SIZE, 1_000, V1)), 0),
                RangeUpdate::Ready
            ));
            let ask = pager.recheck().unwrap();
            pager.list_loaded_with_replica(ask.request, Ok(page(0, 1_000, cursors)), 0, Some(&db))
        };
        let all = || list(ViewFilter::default());
        db.connection()
            .execute(
                "INSERT INTO episode_state (episode_id, starred) VALUES ('200', 1)",
                [],
            )
            .unwrap();
        assert!(matches!(
            recheck(all(), edited),
            ListUpdate::Unchanged { .. }
        ));
        assert!(matches!(recheck(unplayed(), edited), ListUpdate::Replaced));
        assert!(matches!(
            recheck(all(), ReadCursors { state: 3, ..V1 }),
            ListUpdate::Replaced
        ));
        // An Entry outside the cached rows could have replaced another orphan.
        db.connection()
            .execute(
                "INSERT INTO entry_index (playlist_id, episode_id, ordinal, position)
                 VALUES ('default', '900', 0, 0)",
                [],
            )
            .unwrap();
        assert!(matches!(recheck(all(), edited), ListUpdate::Replaced));
        db.connection()
            .execute("DELETE FROM entry_index", [])
            .unwrap();
        queue(&db, "unsent", star("200"));
        assert!(matches!(recheck(all(), edited), ListUpdate::Replaced));
    }

    #[test]
    fn a_disjoint_recheck_cannot_confirm_rows_from_an_older_catalogue() {
        let (mut pager, _) = opened(list(ViewFilter::default()), 1_000);
        assert!(matches!(pager.want(PAGE_SIZE), Want::Server(_)));
        let ask = pager.recheck().unwrap();
        let changed = ReadCursors { library: 2, ..V1 };
        assert!(matches!(
            pager.list_loaded(ask.request, Ok(page(PAGE_SIZE, 1_000, changed)), 0),
            ListUpdate::Replaced
        ));
        assert!(pager.window().unwrap().at(0).is_none());
    }

    #[test]
    fn edits_by_position_only_reach_the_episodes_that_were_selected() {
        let ranges = [[190, 194], [400, 401]];
        let read = |cursors| vec![page(PAGE_SIZE, 1_000, cursors), page(384, 1_000, cursors)];
        let (mut pager, request) = opened(unplayed(), 1_000);
        let window = pager.window().unwrap();
        assert!(window.resolve(&ranges).is_none());
        assert_eq!(window.missing_pages(&ranges), [PAGE_SIZE, 384]);
        assert!(!window.accepts(&[[5, 9], [8, 10]]));
        assert!(!window.accepts(&[[999, 1_001]]));
        let BatchUpdate::Ready(ids) = pager.batch_loaded(request, &ranges, read(V1), 0) else {
            panic!("the same version was refused");
        };
        assert_eq!(ids, ["190", "191", "192", "193", "400"]);

        for changed in [
            ReadCursors { state: 2, ..V1 },
            ReadCursors { library: 2, ..V1 },
        ] {
            let (mut pager, request) = opened(unplayed(), 1_000);
            assert!(matches!(
                pager.batch_loaded(request, &ranges, read(changed), 0),
                BatchUpdate::Moved(_)
            ));
            assert!(pager.window().unwrap().at(PAGE_SIZE).is_none());
        }
        // Same counts and cursors, but not the row on screen.
        let (mut pager, request) = opened(unplayed(), 1_000);
        let mut wrong = page(0, 1_000, V1);
        wrong.rows.swap(3, 4);
        assert!(matches!(
            pager.batch_loaded(request, &[[3, 4]], vec![wrong], 0),
            BatchUpdate::Moved(_)
        ));
        assert!(matches!(
            pager.batch_loaded(request + 100, &ranges, read(V1), 0),
            BatchUpdate::Stale
        ));
    }

    #[test]
    fn nothing_that_arrives_after_the_handover_brings_the_window_back() {
        let (mut pager, request) = opened(list(ViewFilter::default()), 1_000);
        pager.want(PAGE_SIZE);
        let recheck = pager.recheck().unwrap();
        let ids: Vec<String> = (0..1_000).map(|i| i.to_string()).collect();
        assert_eq!(
            pager.hand_over(&ids),
            Handoff {
                in_place: true,
                wanted: vec![PAGE_SIZE]
            }
        );
        assert!(matches!(
            pager.list_loaded(recheck.request, Ok(page(0, 1_000, V1)), 0),
            ListUpdate::Stale
        ));
        assert!(matches!(
            pager.range_loaded(request, PAGE_SIZE, Ok(page(PAGE_SIZE, 1_000, V1)), 0),
            RangeUpdate::Stale
        ));
        assert!(!pager.insert(request, 0, vec![row(0)], 0));
        assert!(pager.window().is_none() && !pager.waiting());
    }

    fn queue(db: &LocalDatabase, name: &str, change: Change) {
        db.append_outbox(&Operation {
            id: name.into(),
            device_id: "phone".into(),
            sequence: 0,
            recorded_at: 0,
            change,
        })
        .unwrap();
    }

    fn star(id: &str) -> Change {
        Change::SetStar {
            episode_id: id.into(),
            starred: true,
        }
    }

    #[test]
    fn only_edits_made_since_the_last_block_are_read() {
        let db = LocalDatabase::open_in_memory().unwrap();
        let mut edits = UnmergedEdits::default();
        queue(&db, "a", star("1"));
        edits.refresh(&db).unwrap();
        assert!(edits.decides("1").starred && !edits.decides("1").played);
        // Were the first one read again, "9" would count too.
        db.connection()
            .execute(
                "UPDATE outbox SET operation = replace(operation, '\"1\"', '\"9\"')",
                [],
            )
            .unwrap();
        queue(
            &db,
            "b",
            Change::MarkPlayed {
                episode_id: "1".into(),
                source: PlayedSource::User {},
            },
        );
        db.connection()
            .execute("INSERT INTO outbox (id, operation) VALUES ('c', '{}')", [])
            .unwrap();
        queue(&db, "d", star("2"));
        edits.refresh(&db).unwrap();
        assert!(edits.decides("1").starred && edits.decides("1").played);
        assert!(
            edits.decides("2").starred,
            "an unreadable edit hid the next"
        );
        assert!(!edits.decides("9").starred);

        // Another Library, even with as many edits.
        let other = LocalDatabase::open_in_memory().unwrap();
        for name in ["e", "f", "g", "h"] {
            queue(&other, name, star("3"));
        }
        edits.refresh(&other).unwrap();
        assert!(edits.decides("3").starred && !edits.decides("1").starred);
        other
            .connection()
            .execute("DELETE FROM outbox", [])
            .unwrap();
        edits.refresh(&other).unwrap();
        assert!(!edits.decides("3").starred);

        other.set_meta("userCursor", "0").unwrap();
        edits.refresh(&other).unwrap();
        assert!(edits.decides("anything").played && edits.facts.is_empty());
    }

    #[test]
    fn new_edits_are_found_by_key_and_the_pager_stays_shareable() {
        fn shareable<T: Send + Sync>() {}
        shareable::<LibraryPager>();
        // SQLite's own count of the work it does.
        let steps = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = steps.clone();
        let mut connection = rusqlite::Connection::open_in_memory().unwrap();
        connection
            .progress_handler(
                1,
                Some(move || {
                    counted.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    false
                }),
            )
            .unwrap();
        let db = LocalDatabase::from_connection(connection).unwrap();
        for i in 0..5_000 {
            queue(&db, &format!("op-{i}"), star(&i.to_string()));
        }
        let mut edits = UnmergedEdits::default();
        edits.refresh(&db).unwrap();
        assert_eq!(edits.facts.len(), 5_000);
        steps.store(0, std::sync::atomic::Ordering::Relaxed);
        edits.refresh(&db).unwrap();
        let steps = steps.load(std::sync::atomic::Ordering::Relaxed);
        assert!((1..200).contains(&steps), "{steps} steps for no new edits");
    }
}
