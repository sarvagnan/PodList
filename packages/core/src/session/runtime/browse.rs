//! What the Episode list shows while its complete order isn't in memory.
//!
//! The list normally pages through an [`EpisodeOrder`]: every ID, in order, read from
//! this Device's replica. Two situations can't wait for that:
//!
//! - **The replica is still being built**. The connected
//!   server already has the whole Library, so a [`ListWindow`] pages through the server's
//!   own list instead, with edits made here shown on top.
//! - **The Library is large.** Reading a million ordered IDs takes seconds from a cold
//!   disk. A window shows the first block at once while another thread reads the rest.
//!
//! Handover replaces the window with the replica's order. When both agree the shell
//! keeps its generation, so its rows, scroll position and selection stay as they are.
//! If the server can't be reached, the list falls back to the replica as it is.
//!
//! [`LibraryPager`] decides which answers still apply and what agrees. This file decides
//! what to ask for and when, and tells the shell.

use super::server_reads::{Job, Reader};
use super::stream::PlaybackDetail;
use super::{NavLocation, SessionActor, UiEpisode, UndoStep, now_millis};
use crate::domain::mentions::fold;
use crate::domain::types::{Change, Playlist};
use crate::domain::view_query::ViewQueryInput;
use crate::session::{Command, Event};
use crate::storage::database::PodcastCount;
use crate::storage::{
    BLOCK_SIZE, BatchSelection, EpisodeListQuery, EpisodeOrder, EpisodeSummary, FirstPage,
    LocalDatabase, OrderStamp, PAGE_SIZE,
};
use crate::sync::first_merge::{self, Undo};
use crate::sync::pager::block_of;
use crate::sync::{
    BatchUpdate, Handoff, HttpTransport, LibraryPager, ListPage, ListRequest, ListUpdate,
    ListWindow, RangeUpdate, ServerPodcast, SyncError, Want, WindowSource, show_local_state,
};
use rusqlite::InterruptHandle;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

/// Above this many Episodes the replica's order is read off the session thread.
pub(super) const LARGE: usize = 20_000;
/// Largest edit that fetches its Episodes from the server first.
const BATCH_LIMIT: usize = 5_000;
/// A list that answers sooner than this replaces the old one without a loading state.
const LOADING: Duration = Duration::from_millis(120);
/// How long the server may take before the replica's partial list is shown meanwhile.
const HEDGE: Duration = Duration::from_millis(1_500);
/// The same, once the replica has the whole catalogue and only Played and Starred to learn.
const LOCAL_HEDGE: Duration = Duration::from_millis(250);
/// How long a large list may look for the selected Episode before showing its top.
const SEEK: Duration = Duration::from_millis(400);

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

/// What is known about undoing the edit just recorded.
pub(super) enum LastEdit {
    /// The caller knew the State it replaced, and when its Episodes were Played.
    Known(HashMap<String, i64>),
    /// Nobody knows before the first merge. These wait for it.
    Waiting(Vec<String>),
    /// The first merge came before it, unnoticed.
    Merged(Undo),
    /// It wasn't recorded, or can't be undone.
    Lost,
}

impl Default for LastEdit {
    fn default() -> Self {
        Self::Known(HashMap::new())
    }
}

#[derive(Default)]
pub(super) struct Browse {
    pager: LibraryPager,
    shown: Option<NavLocation>,
    /// Where the list the pager waits for belongs.
    pending: Option<NavLocation>,
    /// The top of a large list, held briefly while its selected Episode is looked for.
    held: Option<ListWindow>,
    reader: Option<Reader>,
    order_job: Option<(u64, Arc<Cancel>)>,
    /// What the large order on screen was read from.
    order_stamp: Option<OrderStamp>,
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
    /// The session's State has the server's merged into it.
    pub(super) state_merged: bool,
    pub(super) last_edit: LastEdit,
    /// Played and Starred as the server last sent them, until then. One per row paged.
    facts: HashMap<String, (bool, bool)>,
    facts_asked: HashSet<String>,
    /// It was read again for that before the sync said so. Rows sent earlier are older.
    caught_up: bool,
}

impl Drop for Browse {
    fn drop(&mut self) {
        self.stop_order();
    }
}

impl Browse {
    /// The Undo step of the edit just recorded. `undo` is what the caller would undo it
    /// with. Empty if there is nothing to undo, or no knowing how.
    pub(super) fn step(&mut self, title: String, undo: Vec<Change>) -> UndoStep {
        let mut step = UndoStep {
            title,
            ..Default::default()
        };
        match std::mem::take(&mut self.last_edit) {
            LastEdit::Known(played_at) => (step.changes, step.played_at) = (undo, played_at),
            LastEdit::Merged(undo) => {
                (step.changes, step.played_at) = (undo.changes, undo.played_at);
            }
            LastEdit::Waiting(ids) => step.waiting = ids,
            LastEdit::Lost => {}
        }
        step
    }

    pub(super) fn search_preview(&self) -> bool {
        self.pager.window().is_some_and(ListWindow::search_preview)
    }

    pub(super) fn title_preview(&self) -> bool {
        self.pager.window().is_some_and(ListWindow::title_preview)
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

    /// The complete order replaces whatever is shown or waited for.
    fn hand_over(&mut self, ids: &[String]) -> Handoff {
        self.stop_order();
        self.order_stamp = None;
        self.held = None;
        self.pager.hand_over(ids)
    }
}

pub(super) fn state_merged(db: &LocalDatabase) -> bool {
    db.get_meta("userCursor")
        .is_ok_and(|cursor| cursor.is_some())
}

pub(super) enum ListSource {
    Replica,
    Background(Box<ViewQueryInput>, i64),
    Server(Box<ViewQueryInput>),
    Entries(Vec<String>),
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
            || self
                .db
                .as_ref()
                .is_some_and(|db| db.catalogue_complete().unwrap_or(false))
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
        // A complete replica always tries the local search first. Until the server's State is
        // merged it's missing Played and Starred, so it only steps in for a slow server.
        if usable && (self.unmerged() || !self.catalogue_complete()) {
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
            if !self.browse.pager.waiting() {
                self.emit_library();
            }
        } else if self.order.is_some() {
            self.refresh_order();
        } else if self.browse.pager.window().is_some() {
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
        let caught_up = std::mem::take(&mut self.browse.caught_up);
        if before == self.state && !caught_up {
            self.emit_library_keeping_rows();
        } else {
            self.emit_library();
        }
        // Even with nothing new here: the server may only now have an edit made here.
        if self.browse.pager.follows_state() {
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
        let windowed = same && self.browse.pager.window().is_some();
        self.cancel_deferred();
        let handoff = self.browse.hand_over(&order.ids);
        let agrees = windowed && handoff.in_place;
        let keep = agrees && self.browse.keep_rows;
        let moved = match &self.order {
            _ if windowed => !agrees,
            Some(old) => old.ids != order.ids,
            None => false,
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
        self.publish_order(order);
        if keep {
            for offset in handoff.wanted {
                self.handle_range(&self.generation.to_string(), offset);
            }
        }
    }

    fn publish_order(&mut self, order: EpisodeOrder) {
        let offset = block_of(self.selected_index);
        let rows = self
            .db
            .as_ref()
            .and_then(|db| order.rows(db, offset).ok().flatten())
            .unwrap_or_default();
        let rows = self.order_rows(rows);
        let (revision, total) = (order.revision, order.count());
        self.order = Some(order);
        self.publish(revision, total, offset, rows, false);
    }

    fn publish_window(&mut self) {
        self.next_generation();
        if !self.browse.keep_rows {
            self.browse.pager.forget_wanted();
        }
        let Some(window) = self.browse.pager.window() else {
            return;
        };
        if window.total() == 0 {
            self.selected_index = 0;
        } else {
            self.selected_index = self.selected_index.min(window.total() - 1);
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
        let offset = if window.block(block_of(self.selected_index)).is_some() {
            block_of(self.selected_index)
        } else {
            window.near()
        };
        let total = window.total();
        let rows = window.block(offset).unwrap_or_default().to_vec();
        let rows = self.window_rows(rows);
        if !self.browse.keep_rows {
            self.browse.caught_up = false;
        }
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
    fn window_rows(&mut self, rows: Vec<EpisodeSummary>) -> Vec<UiEpisode> {
        self.want_facts(&rows);
        let mut shown = self.with_local_facts(rows.clone(), self.listed_playlist());
        // Checked after, so a merge during the reads above is found too.
        if self.catch_up_with_merge() {
            shown = self.with_local_facts(rows, self.listed_playlist());
        }
        shown
            .into_iter()
            .map(|row| self.ui_episode_from_summary(row))
            .collect()
    }

    /// Rows of a complete order. The replica read them, so only what it doesn't know until
    /// the first merge is added.
    pub(super) fn order_rows(&mut self, rows: Vec<EpisodeSummary>) -> Vec<UiEpisode> {
        if self.unmerged() {
            return self.window_rows(rows);
        }
        rows.into_iter()
            .map(|row| self.ui_episode_from_summary(row))
            .collect()
    }

    fn listed_playlist(&self) -> Option<&Playlist> {
        (matches!(self.scope.as_str(), "playlist" | "history"))
            .then(|| self.state.playlists.iter().find(|p| p.id == self.key))
            .flatten()
    }

    pub(super) fn with_local_facts(
        &self,
        mut rows: Vec<EpisodeSummary>,
        playlist: Option<&Playlist>,
    ) -> Vec<EpisodeSummary> {
        match &self.db {
            // Once merged, the State decides every fact and nothing has to be looked up.
            Some(db) if self.unmerged() => {
                for row in &mut rows {
                    if let Some(&facts) = self.browse.facts.get(&row.id) {
                        (row.played, row.starred) = facts;
                    }
                }
                // Rows are filled in even if newer edits couldn't be read.
                let pager = &self.browse.pager;
                let _ = pager.show_local_edits(&mut rows, db, &self.state, playlist);
            }
            _ => show_local_state(&mut rows, &self.state, playlist),
        }
        rows
    }

    // ---------- Until the server's State is first merged ----------

    pub(super) fn read_state(&mut self) {
        let Some(db) = self.db.as_ref() else { return };
        // Asked first. A merge between the two reads is then found again later.
        let merged = state_merged(db);
        if let Ok(state) = db.load_state() {
            let first = merged && self.unmerged();
            self.state = state;
            self.browse.state_merged = merged;
            if first {
                self.settle_steps();
            }
        }
    }

    /// The sync thread commits the first merge before this one hears of it. In between,
    /// the database says every fact is decided here, by a State that lacks the server's.
    /// True if the State was read again for that. One lookup, and none once merged.
    pub(super) fn catch_up_with_merge(&mut self) -> bool {
        if self.server.is_none()
            || self.browse.state_merged
            || !self.db.as_ref().is_some_and(state_merged)
        {
            return false;
        }
        self.reload_state_from_db();
        self.browse.caught_up = self.browse.state_merged;
        self.browse.state_merged
    }

    /// The server's State isn't here yet, so what an edit replaces isn't known.
    pub(super) fn unmerged(&self) -> bool {
        self.server.is_some() && !self.browse.state_merged
    }

    /// The first merge says what undoes each edit that waited for it.
    fn settle_steps(&mut self) {
        let Some(db) = self.db.as_ref() else { return };
        let each = first_merge::take_undo(db);
        self.history.retain_mut(|step| {
            if step.waiting.is_empty() {
                return true;
            }
            // Without an answer the step goes. Undoing it by a guess could overwrite what
            // the server has.
            let undo = first_merge::undo_all(&std::mem::take(&mut step.waiting), &each);
            let undo = undo.unwrap_or_default();
            (step.changes, step.played_at) = (undo.changes, undo.played_at);
            !step.changes.is_empty()
        });
        if let LastEdit::Waiting(ids) = &self.browse.last_edit {
            let undo = first_merge::undo_all(ids, &each);
            self.browse.last_edit = undo.map_or(LastEdit::Lost, LastEdit::Merged);
        }
        self.browse.facts = HashMap::new();
        self.browse.facts_asked = HashSet::new();
    }

    /// Takes the last step back if its edits are still waiting for the first merge, which
    /// leaves nothing to undo. True if the step has to be undone with new edits instead.
    pub(super) fn ready_to_undo(&mut self, redo: bool) -> bool {
        let steps = self.history.depth();
        self.catch_up_with_merge();
        let waiting = self.history.undo_step().filter(|s| !s.waiting.is_empty());
        if !redo && let (Some(step), Some(db)) = (waiting.cloned(), self.db.as_mut()) {
            match first_merge::withdraw(db, &step.waiting) {
                Ok(Some(changes)) => {
                    self.taken_back(step.title, changes);
                    return false;
                }
                // The merge got there first.
                Ok(None) => {
                    self.catch_up_with_merge();
                }
                Err(_) => {
                    self.emit_error("Could not save changes to the Library.".into());
                    return false;
                }
            }
        }
        if self.history.depth() == steps {
            return true;
        }
        self.emit_error("This can't be undone now that the Library has synced.".into());
        self.emit_library();
        false
    }

    fn taken_back(&mut self, title: String, changes: Vec<Change>) {
        let entries = self.entry_sets();
        let redo = UndoStep {
            title,
            changes,
            ..Default::default()
        };
        self.history.complete_reverse(redo, false);
        self.browse.pager.forget_local_edits();
        self.queue.dirty = true;
        self.read_state();
        self.trigger_sync();
        self.emit_library();
        self.refresh_active_panel();
        self.offer_restored(&entries);
    }

    /// Before the first merge only the server's rows say what is Played and Starred. Keep
    /// that for when the same Episodes are shown from the replica.
    fn learn_facts(&mut self, rows: &[EpisodeSummary]) {
        if self.unmerged() {
            let facts = rows.iter().map(|r| (r.id.clone(), (r.played, r.starred)));
            self.browse.facts.extend(facts);
        }
    }

    /// Ask about the rows of one block the server hasn't described yet, once each.
    fn want_facts(&mut self, rows: &[EpisodeSummary]) {
        if !self.unmerged() || self.browse.server_lost {
            return;
        }
        let browse = &mut self.browse;
        let ids: Vec<String> = rows
            .iter()
            .filter(|r| !browse.facts.contains_key(&r.id))
            .filter(|r| browse.facts_asked.insert(r.id.clone()))
            .map(|r| r.id.clone())
            .collect();
        if !ids.is_empty() {
            self.ask(Job::Facts { ids });
        }
    }

    pub(super) fn server_facts_loaded(
        &mut self,
        ids: Vec<String>,
        result: Result<Vec<EpisodeSummary>, SyncError>,
    ) {
        let Ok(rows) = result else {
            for id in &ids {
                self.browse.facts_asked.remove(id);
            }
            return;
        };
        self.learn_facts(&rows);
        if !self.unmerged() || !rows.iter().any(|r| r.played || r.starred) {
            return;
        }
        // The shell takes only rows it asked for, so it has to ask again.
        if self.browse.search_preview() {
            // Its generation may have edits waiting for the complete order.
            self.republish();
        } else if self.browse.shown != Some(self.nav()) {
            return;
        } else if self.order.is_some() {
            self.refresh_order();
        } else if self.browse.pager.window().is_some() {
            self.publish_window();
        }
        self.refresh_queues(true);
    }

    /// Leave the old list at once, so no command can act on it under the new name, and
    /// say so only if the new one takes long enough to notice.
    fn begin(&mut self, server: bool, input: Box<ViewQueryInput>) -> ListRequest {
        let nav = self.nav();
        let replacing = self.browse.shown.as_ref() == Some(&nav);
        if !replacing {
            self.order = None;
            self.cancel_deferred();
        }
        self.browse.pending = Some(nav);
        self.browse.held = None;
        let pager = &mut self.browse.pager;
        let ask = if server {
            pager.open(input, self.selected_index, replacing)
        } else {
            ListRequest {
                request: pager.open_local(input.clone(), replacing),
                input,
                offset: block_of(self.selected_index),
            }
        };
        let request = ask.request;
        if self.browse.shown.is_none() {
            self.publish_loading();
        } else if !replacing {
            self.after(LOADING, move |actor| {
                if actor.waiting_on(request) && actor.browse.shown.as_ref() != Some(&actor.nav()) {
                    actor.publish_loading();
                }
            });
        }
        ask
    }

    fn waiting_on(&self, request: u64) -> bool {
        self.browse.pager.waiting_on(request)
    }

    fn after(&self, wait: Duration, run: impl FnOnce(&mut SessionActor) + Send + 'static) {
        self.spawn_task(
            "podlist-list-wait",
            move || thread::sleep(wait),
            move |actor, ()| run(actor),
        );
    }

    /// Already waiting for this list: keep what's shown current. False when it isn't.
    fn still_waiting(&mut self, server: bool, input: &ViewQueryInput) -> bool {
        let nav = self.nav();
        if self.browse.pending.as_ref() != Some(&nav)
            || !self.browse.pager.waiting_for(server, input)
        {
            return false;
        }
        if self.order.is_some() {
            self.refresh_order();
        } else if self.browse.pager.window().is_some() {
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
        if same && self.browse.pager.shows(&input) {
            self.publish_window();
        } else if !self.still_waiting(true, &input) {
            self.browse.stop_order();
            let ask = self.begin(true, input);
            let request = ask.request;
            self.ask(Job::List(ask));
            let wait = if self.catalogue_complete() {
                LOCAL_HEDGE
            } else {
                HEDGE
            };
            self.after(wait, move |actor| {
                // Only before anything is shown: never swap a list mid-use for a partial one.
                if actor.waiting_on(request)
                    && actor.order.is_none()
                    && actor.browse.pager.window().is_none()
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

    /// The replica as far as it got, while the server is slow to answer.
    fn show_partial(&mut self, request: u64) {
        if self.catalogue_complete() {
            // Stay with it, rather than ask the server again on every change.
            self.browse.replica_for = Some(self.nav());
            self.emit_library();
            return;
        }
        let (Some(path), Some(db)) = (self.db_path.clone(), self.db.as_ref()) else {
            return;
        };
        let (query, _) = self.current_query(db, now_millis());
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
        if let Some(ask) = self.browse.pager.recheck() {
            self.ask_again(ask);
        }
    }

    fn ask_again(&mut self, ask: ListRequest) {
        self.browse.pending = Some(self.nav());
        self.browse.held = None;
        self.ask(Job::List(ask));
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
            self.ask(Job::List(ListRequest {
                request,
                input,
                offset: 0,
            }));
        }
    }

    fn search_prefix_loaded(&mut self, request: u64, page: ListPage) {
        let (Some(db), Some(input)) = (self.db.as_ref(), self.current_input()) else {
            return;
        };
        if let Some(window) = ListWindow::search_assist(request, input, page, db) {
            self.top_loaded(window);
        }
    }

    pub(super) fn server_list_loaded(&mut self, request: u64, result: Result<ListPage, SyncError>) {
        self.learn_facts(result.as_ref().map_or(&[], |page| &page.rows));
        if !self.waiting_on(request) {
            return;
        }
        if !self.browse.pager.waiting_on_server() {
            if let Ok(page) = result {
                self.search_prefix_loaded(request, page);
            }
            return;
        }
        if result.is_err() && self.browse.reading_order() && self.catalogue_complete() {
            // The replica is already looking, and has everything the server does.
            return;
        }
        let had_rows = self.order.is_some() || self.browse.pager.window().is_some();
        match self
            .browse
            .pager
            .list_loaded(request, result, self.selected_index)
        {
            ListUpdate::Stale => {}
            ListUpdate::Failed(error) => self.server_list_failed(error),
            ListUpdate::Shrank(ask) => {
                self.selected_index = 0;
                self.ask(Job::List(ask));
            }
            ListUpdate::Unchanged { wanted } => {
                self.browse.stop_order();
                for offset in wanted {
                    self.window_range(offset);
                }
            }
            ListUpdate::Replaced => {
                self.browse.stop_order();
                self.browse.changes += i64::from(had_rows);
                self.order = None;
                self.browse.server_lost = false;
                let keep = std::mem::take(&mut self.browse.keep_rows);
                self.publish_window();
                self.browse.keep_rows = keep;
                // Titles and pending rows elsewhere can use what just arrived.
                self.refresh_queues(false);
            }
        }
    }

    fn server_list_failed(&mut self, error: SyncError) {
        if let Some(window) = self.browse.pager.window() {
            // A recheck. What's shown is still the latest we have.
            let total = window.total();
            self.answer_wanted(0, total, Some(error.to_string()));
            return;
        }
        // A search can be too much for the server when nothing else is.
        let nav = self.nav();
        let only_this = !nav.query.is_empty()
            || matches!(
                error,
                SyncError::HttpStatus(400..=499) | SyncError::InvalidResponse(_)
            );
        if only_this {
            self.browse.replica_for = Some(nav);
        } else {
            self.browse.server_lost = true;
        }
        self.emit_library();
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
        self.learn_facts(result.as_ref().map_or(&[], |page| &page.rows));
        let keep = self.selected_index;
        match self
            .browse
            .pager
            .range_loaded(request, offset, result, keep)
        {
            RangeUpdate::Stale => {}
            RangeUpdate::Ready => self.answer_wanted(offset, PAGE_SIZE, None),
            RangeUpdate::Moved(ask) => self.ask_again(ask),
            RangeUpdate::Failed(error) => {
                self.answer_wanted(offset, PAGE_SIZE, Some(error.to_string()));
            }
        }
    }

    /// Send the blocks the shell is waiting for within `span` rows of `offset`.
    fn answer_wanted(&mut self, offset: usize, span: usize, error: Option<String>) {
        for (offset, rows) in self.browse.pager.take_wanted(offset, span) {
            let rows = self.window_rows(rows);
            let _ = self.events.try_send(Event::Rows {
                generation: self.generation,
                offset,
                rows,
                error: error.clone().unwrap_or_default(),
            });
        }
    }

    /// `range` for a list without a complete order.
    pub(super) fn window_range(&mut self, offset: usize) {
        match self.browse.pager.want(offset) {
            Want::Outside => {}
            Want::Ready => self.answer_wanted(offset, BLOCK_SIZE, None),
            Want::Server(ask) => self.ask(Job::Range(ask)),
            Want::Entries { request, ids } => {
                let missing: Vec<String> = self
                    .entry_rows(&ids)
                    .into_iter()
                    .filter(|r| r.title.is_empty())
                    .map(|r| r.id)
                    .collect();
                if missing.is_empty() || self.server.is_none() || self.browse.server_lost {
                    self.fill_entries(request, offset, &ids);
                } else {
                    self.ask(Job::Titles {
                        window: Some((request, offset)),
                        ids: missing,
                    });
                }
            }
            Want::Replica {
                request,
                input,
                now,
            } => {
                let Some(path) = self.db_path.clone() else {
                    return;
                };
                self.spawn_task(
                    "podlist-list-range",
                    move || {
                        let db = LocalDatabase::open_read_only(path).ok()?;
                        let ids = db.page_view_ids(&input, now, BLOCK_SIZE, offset).ok()?;
                        db.summaries_by_ids(&ids, None).ok()
                    },
                    move |actor, rows| {
                        let error = rows
                            .is_none()
                            .then(|| "Could not read these Episodes".into());
                        let (rows, keep) = (rows.unwrap_or_default(), actor.selected_index);
                        if !actor.browse.pager.insert(request, offset, rows, keep) {
                            return;
                        }
                        actor.answer_wanted(offset, BLOCK_SIZE, error);
                    },
                );
            }
        }
    }

    pub(super) fn cancel_window_range(&mut self, offset: usize) {
        if let Some(page) = self.browse.pager.unwant(offset)
            && let Some(reader) = &self.browse.reader
        {
            reader.cancel_range(page);
        }
    }

    // ---------- Playlists, History and Downloads ahead of their catalogue ----------

    pub(super) fn show_entries(&mut self, ids: Vec<String>) {
        let same = self.browse.shown == Some(self.nav());
        let unchanged = matches!(self.browse.pager.window().map(ListWindow::source),
            Some(WindowSource::Entries(shown)) if *shown == ids);
        self.browse.stop_order();
        self.browse.pager.stop_waiting();
        if !(same && unchanged) {
            if let Some(i) = ids.iter().position(|id| *id == self.selected_id) {
                self.selected_index = i;
            }
            let request = self.browse.pager.next_request();
            let window = ListWindow::entries(request, ids.clone(), self.selected_index);
            let near = window.near();
            self.order = None;
            self.browse.pager.show(window);
            // Rows already here show now. The shell asks for a block with any missing.
            let block = self.entry_rows(&ids[near..ids.len().min(near + BLOCK_SIZE)]);
            if block.iter().all(|r| !r.title.is_empty()) {
                let keep = self.selected_index;
                self.browse.pager.insert(request, near, block, keep);
            }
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

    fn fill_entries(&mut self, request: u64, offset: usize, ids: &[String]) {
        let mut rows = self.entry_rows(ids);
        for row in rows.iter_mut().filter(|r| r.title.is_empty()) {
            row.title = "Episode unavailable".into();
        }
        let keep = self.selected_index;
        self.browse.pager.insert(request, offset, rows, keep);
        self.answer_wanted(offset, BLOCK_SIZE, None);
    }

    pub(super) fn server_titles_loaded(
        &mut self,
        window: Option<(u64, usize)>,
        ids: Vec<String>,
        result: Result<Vec<EpisodeSummary>, SyncError>,
    ) {
        self.learn_facts(result.as_deref().unwrap_or_default());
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
        let window = self.browse.pager.window();
        let Some(WindowSource::Entries(all)) = window
            .filter(|w| w.request() == request)
            .map(ListWindow::source)
        else {
            return;
        };
        let ids = all[offset..all.len().min(offset + BLOCK_SIZE)].to_vec();
        match failed {
            Some(error) => self.answer_wanted(offset, BLOCK_SIZE, Some(error)),
            None => self.fill_entries(request, offset, &ids),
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
            let window = self.browse.pager.window()?;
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
        } else if same && self.browse.pager.window().is_some() {
            self.publish_window();
            if !self.browse.search_preview() || !self.browse.reading_order() {
                self.read_order(query, None);
            }
        } else if !self.still_waiting(false, &input) {
            let top = self.begin(false, input);
            self.read_order(query, Some((top, now)));
        }
    }

    fn stamp(&self, query: &EpisodeListQuery) -> Option<OrderStamp> {
        let connected = self.server.is_some();
        OrderStamp::read(self.db.as_ref()?, query, connected, self.queue.catalogue)
    }

    fn read_order(&mut self, query: EpisodeListQuery, top: Option<(ListRequest, i64)>) {
        self.browse.stop_order();
        let (Some(path), Some(stamp)) = (self.db_path.clone(), self.stamp(&query)) else {
            return;
        };
        let pager = &mut self.browse.pager;
        let job = match top {
            // The list on its way is this one, read again.
            None => pager.renew(),
            Some(_) => pager.next_request(),
        };
        let cancel = Arc::new(Cancel::default());
        self.browse.order_job = Some((job, cancel.clone()));
        let msg_tx = self.msg_tx.clone();
        let epoch = self.profile_epoch;
        self.spawn_task(
            "podlist-list-order",
            move || {
                let mut db = cancel.open(&path)?;
                if let Some((top, now)) = top {
                    let ListRequest {
                        request,
                        input,
                        offset,
                    } = top;
                    let global = matches!(query, EpisodeListQuery::Search { .. });
                    if let Some(page) = FirstPage::read(&mut db, &input, now, offset, global) {
                        let window = ListWindow::replica(request, input, now, page);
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

    fn top_loaded(&mut self, window: ListWindow) {
        let request = window.request();
        if !self.waiting_on(request) {
            return;
        }
        let missing = !self.selected_id.is_empty()
            && window.total() > 0
            && !window.rows().any(|(_, r)| r.id == self.selected_id);
        if missing {
            // The inspected Episode may be further down. Give the full order a moment.
            self.browse.held = Some(window);
            self.after(SEEK, move |actor| {
                if actor.waiting_on(request)
                    && let Some(window) = actor.browse.held.take()
                {
                    actor.selected_id.clear();
                    actor.show_top(window);
                }
            });
        } else {
            self.show_top(window);
        }
    }

    fn show_top(&mut self, window: ListWindow) {
        self.order = None;
        self.browse.pager.show(window);
        self.publish_window();
    }

    fn order_loaded(
        &mut self,
        job: u64,
        stamp: OrderStamp,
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
            self.browse.pager.stop_waiting();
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
            && let Some(window) = self.browse.pager.window()
            && window.agrees(&order.ids)
        {
            // Same places. Only a provisional count needs to be replaced.
            let preview = window.search_preview();
            let deferred = std::mem::take(&mut self.browse.deferred);
            let wanted = self.browse.hand_over(&order.ids).wanted;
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
                .pager
                .window()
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
        let Some(window) = self.browse.pager.window() else {
            self.stale_batch();
            return;
        };
        if selection.generation != self.generation
            || (selection.all_matches
                && (!window.search_preview() || selection.ranges != [[0, window.total()]]))
            || !window.accepts(&selection.ranges)
        {
            self.stale_batch();
            return;
        }
        let request = window.request();
        match window.source() {
            WindowSource::Replica { .. } => {
                self.browse
                    .deferred
                    .push(Command::new("batch", op, payload, 0.0));
            }
            WindowSource::Entries(_) => {
                let ids = window.resolve(&selection.ranges).unwrap_or_default();
                self.apply_batch(op, selection, ids);
            }
            WindowSource::Server { input, .. } => {
                if selection.ranges.iter().map(|[a, b]| b - a).sum::<usize>() > BATCH_LIMIT {
                    self.emit_error(format!(
                        "This Library is still syncing. Select up to {BATCH_LIMIT} Episodes, or wait for it to finish."
                    ));
                    return;
                }
                if let Some(ids) = window.resolve(&selection.ranges) {
                    for id in &ids {
                        self.remember(id);
                    }
                    self.apply_batch(op, selection, ids);
                    return;
                }
                let offsets = window.missing_pages(&selection.ranges);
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
        let Ok(selection) = serde_json::from_str::<BatchSelection>(&payload) else {
            return;
        };
        for page in result.iter().flatten() {
            self.learn_facts(&page.rows);
        }
        let (ranges, keep) = (&selection.ranges, self.selected_index);
        // The window may let go of some of these as the pages go in.
        let mut rows: Vec<EpisodeSummary> = Vec::new();
        if let (Some(window), Ok(pages)) = (self.browse.pager.window(), &result) {
            let selected = |i: usize| {
                let next = ranges.partition_point(|&[_, end]| end <= i);
                ranges.get(next).is_some_and(|&[start, _]| start <= i)
            };
            let fetched = pages
                .iter()
                .flat_map(|page| (page.offset..).zip(page.rows.iter()));
            let chosen = fetched.chain(window.rows()).filter(|(i, _)| selected(*i));
            rows.extend(chosen.map(|(_, row)| row.clone()));
        }
        let update = result.map_or(BatchUpdate::Stale, |pages| {
            self.browse.pager.batch_loaded(request, ranges, pages, keep)
        });
        match update {
            BatchUpdate::Ready(ids) => {
                let rows = rows.into_iter().map(|r| (r.id.clone(), r));
                self.browse.known.extend(rows);
                self.apply_batch(&op, &selection, ids);
            }
            BatchUpdate::Stale | BatchUpdate::Moved(_) => {
                self.emit_error("The list changed before the edit could run. Try again.".into());
                if let BatchUpdate::Moved(ask) = update {
                    self.ask_again(ask);
                }
            }
        }
    }

    /// Type to select, among the rows in hand. The full order looks through every title.
    pub(super) fn window_title_jump(&mut self, command: &Command, request: u64) {
        let Some(window) = self.browse.pager.window() else {
            return;
        };
        if matches!(window.source(), WindowSource::Replica { .. }) {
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
            scanned: window.total(),
            index,
        });
    }
}

#[cfg(test)]
mod tests {
    //! The actor alone, on a database whose first merge the test commits itself.
    #![allow(clippy::unwrap_used, clippy::panic)]
    use super::*;
    use crate::domain::types::{
        EpisodeState, Operation, PlaybackSettings, Played, PlayedSource, State,
    };
    use crate::session::SessionConfig;
    use crate::sync::{ReadCursors, ServerAddress};
    use serde_json::json;
    use std::sync::atomic::AtomicUsize;

    struct Merging {
        actor: SessionActor,
        events: async_channel::Receiver<Event>,
        /// SQLite's own count of the work it does.
        steps: Arc<AtomicUsize>,
        dir: std::path::PathBuf,
    }

    impl Drop for Merging {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn state_of(id: usize, played: bool, starred: bool) -> EpisodeState {
        EpisodeState {
            episode_id: id.to_string(),
            played: played.then_some(Played {
                at: 1,
                source: PlayedSource::User {},
            }),
            starred,
        }
    }

    impl Merging {
        /// Two blocks from the server, where every Episode is Played and Starred, and
        /// `edits` waiting here for other Episodes.
        fn new(edits: usize) -> Self {
            let steps = Arc::new(AtomicUsize::new(0));
            let counted = steps.clone();
            let mut connection = rusqlite::Connection::open_in_memory().unwrap();
            let count = move || {
                counted.fetch_add(1, Ordering::Relaxed);
                false
            };
            connection.progress_handler(1, Some(count)).unwrap();
            let db = LocalDatabase::from_connection(connection).unwrap();
            for i in 0..edits {
                db.append_outbox(&Operation {
                    id: format!("op-{i}"),
                    device_id: "desktop".into(),
                    sequence: 0,
                    recorded_at: 0,
                    change: Change::SetStar {
                        episode_id: format!("other-{i}"),
                        starred: true,
                    },
                })
                .unwrap();
            }

            let dir =
                std::env::temp_dir().join(format!("podlist-merging-{}", uuid::Uuid::new_v4()));
            let config = SessionConfig {
                data_dir: Some(dir.clone()),
                muted: true,
                mcp_enabled: Some(false),
                cli_enabled: Some(false),
                use_memory_secrets: true,
            };
            let (msg_tx, _) = async_channel::unbounded();
            let (events_tx, events) = async_channel::unbounded();
            let (closed, _) = async_channel::bounded(1);
            let mut actor = SessionActor::new(config, msg_tx, events_tx, closed, None);
            actor.server = Some(ServerAddress::parse("http://127.0.0.1:9", true).unwrap());
            actor.db = Some(db);
            actor.read_state();
            let input = actor.current_input().unwrap();
            let request = actor.browse.pager.open(input, 0, false).request;
            let rows = (0..BLOCK_SIZE * 2).map(|i| EpisodeSummary {
                id: i.to_string(),
                subscription_id: "pod".into(),
                title: format!("Episode {i}"),
                podcast: "Podcast".into(),
                published: 0,
                duration: None,
                entry_position: None,
                played: true,
                starred: true,
                is_cursor: false,
                artwork_url: None,
                website_url: None,
                audio_url: String::new(),
            });
            let page = ListPage {
                offset: 0,
                total: BLOCK_SIZE * 2,
                cursors: ReadCursors {
                    state: 1,
                    library: 1,
                },
                rows: rows.collect(),
            };
            let update = actor.browse.pager.list_loaded(request, Ok(page), 0);
            assert!(matches!(update, ListUpdate::Replaced));
            actor.publish_window();
            Self {
                actor,
                events,
                steps,
                dir,
            }
        }

        /// As the sync thread commits it: the session only hears of it later.
        fn commit(&mut self, states: usize) {
            let mut state = State::initial(PlaybackSettings::default());
            for i in 0..states {
                let facts = state_of(i, true, i != 1);
                state.episode_states.insert(i.to_string(), facts);
            }
            let db = self.actor.db.as_mut().unwrap();
            db.save_state(&state).unwrap();
            db.set_meta("userCursor", "2").unwrap();
        }

        /// A block's facts, and the work it took to show them.
        fn block(&mut self, offset: usize) -> (Vec<(bool, bool)>, usize) {
            while self.events.try_recv().is_ok() {}
            self.steps.store(0, Ordering::Relaxed);
            self.actor.window_range(offset);
            let steps = self.steps.load(Ordering::Relaxed);
            let Ok(Event::Rows { rows, .. }) = self.events.try_recv() else {
                panic!("no rows at {offset}");
            };
            let facts = rows.iter().map(|r| (r.played, r.starred)).collect();
            (facts, steps)
        }
    }

    #[test]
    fn a_block_costs_the_same_however_much_waits_or_was_merged() {
        let mut all = vec![(true, true); BLOCK_SIZE];
        let mut merging = Merging::new(3_000);
        for offset in [0, BLOCK_SIZE] {
            let (facts, steps) = merging.block(offset);
            assert_eq!(facts, all);
            assert!((1..300).contains(&steps), "{steps} steps before the merge");
        }

        merging.commit(3_000);
        all[1] = (true, false);
        let (facts, reload) = merging.block(0);
        assert_eq!(facts, all, "shown as cleared, or as before the merge");
        assert!(reload > 3_000, "the State wasn't read: {reload} steps");
        for offset in [0, BLOCK_SIZE] {
            let (_, steps) = merging.block(offset);
            assert_eq!(steps, 0, "a lookup after the merge");
        }
    }

    #[test]
    fn automation_edits_undo_to_the_servers_facts() {
        let mut merging = Merging::new(0);
        let db = merging.actor.db.as_mut().unwrap();
        let podcast = json!({ "id": "pod", "feedUrl": "http://127.0.0.1:9/feed",
            "title": "Podcast", "subscribedAt": 0 });
        db.upsert_subscriptions(&[serde_json::from_value(podcast).unwrap()])
            .unwrap();
        let episode = json!({ "id": "0", "subscriptionId": "pod", "guid": "0", "title": "0",
            "description": "", "published": 0, "audioUrl": "http://127.0.0.1:9/0.mp3",
            "chapters": [] });
        db.upsert_episodes(&[serde_json::from_value(episode).unwrap()])
            .unwrap();
        for (tool, fact, cleared) in [
            ("set_starred", "starred", (true, false)),
            ("set_played", "played", (false, true)),
        ] {
            let edit = json!({ "episode_ids": ["0"], fact: false });
            merging.actor.handle_automation(tool, &edit).unwrap();
            assert_eq!(merging.block(0).0[0], cleared, "{tool}");
            let nothing = json!({});
            merging.actor.handle_automation("undo", &nothing).unwrap();
            assert_eq!(merging.block(0).0[0], (true, true), "{tool} undone");
            merging.actor.handle_automation("redo", &nothing).unwrap();
            assert_eq!(merging.block(0).0[0], cleared, "{tool} redone");
            merging.actor.handle_automation("undo", &nothing).unwrap();
        }
    }

    #[test]
    fn rows_sent_before_the_merge_are_replaced_even_if_a_block_found_it_first() {
        let mut merging = Merging::new(0);
        merging.commit(BLOCK_SIZE * 2);
        merging.block(BLOCK_SIZE);
        let shown = merging.actor.generation;
        merging.actor.state_pulled(false);
        assert_ne!(merging.actor.generation, shown, "the first block stays old");

        // With nothing new, the shell keeps its rows.
        let shown = merging.actor.generation;
        merging.actor.state_pulled(false);
        assert_eq!(merging.actor.generation, shown);
    }
}
