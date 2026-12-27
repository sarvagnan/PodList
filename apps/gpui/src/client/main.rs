// Keep stdout available to check.mjs in verification builds.
#![cfg_attr(
    all(windows, not(debug_assertions), not(feature = "verify")),
    windows_subsystem = "windows"
)]

// One running app per profile on Windows and Linux (pod-apx.47.6).
#[cfg(any(test, not(target_os = "macos")))]
#[cfg_attr(target_os = "macos", allow(dead_code))]
mod activation;
mod assets;
#[cfg(feature = "verify")]
mod desktop;
mod editors;
mod elsewhere;
mod feeds;
mod inspector;
mod keyboard;
mod menus;
mod notes;
mod panels;
mod player;
mod podcast;
mod prefs;
mod queue;
mod ranges;
mod selection;
mod text;
// Text fields, drafts and the View editor (pod-apx.44.8).
mod drafts;
mod fields;
mod filters;
mod input;
mod view_editor;
// Devices and Bring Over (pod-apx.44.9).
mod devices;
use panels::PromptState;
use podlist_core::domain::types::PodcastFilterMode;
use selection::Selection;
mod session;
mod settings;
mod ui;
#[cfg(feature = "verify")]
mod verify;

use base64::prelude::*;
use gpui::{prelude::*, *};
use session::{Event, Library, PanelState, Player, send};
use std::{
    cell::RefCell,
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};
use ui::Palette;

struct Client {
    #[cfg(feature = "verify")]
    event_number: usize,
    library: Library,
    ranges: ranges::Ranges,
    sections: [usize; 3],
    player: Player,
    selected: Option<usize>,
    notes: String,
    notes_cache: notes::NotesCache,
    resizing_panel: bool,
    message: String,
    focus: FocusHandle,
    dialog_start: FocusHandle,
    dialog_end: FocusHandle,
    keys: keyboard::ListKeys,
    created_view: Option<String>,
    scroll: UniformListScrollHandle,
    colors: Palette,
    covers: RefCell<HashMap<String, Option<Arc<Image>>>>,
    chooser: bool,
    timer: bool,
    multi: Selection,
    menu: bool,
    expanded: bool,
    sidebar_hidden: bool,
    inspector_hidden: bool,
    zoom: f32,
    swipe: Option<(usize, f32, f32)>,
    panel: PanelState,
    prompt: Option<PromptState>,
    subscribe_input: String,
    /// Text field values by name and the one receiving keys.
    fields: HashMap<&'static str, text::TextField>,
    editing: Option<&'static str>,
    menu_editing: bool,
    /// The Tools panel for the open item renders in the inspector column.
    dock: Option<String>,
    confirm: Option<editors::Confirm>,
    toast: Option<editors::Toast>,
    shortcuts: bool,
    speed_menu: bool,
    /// Keyboard focus for the player's Speed and Sleep menus.
    player_focus: RefCell<player::MenuFocus>,
    /// The speed picked next is for the playing Podcast only.
    speed_for_podcast: bool,
    elsewhere_focus: RefCell<elsewhere::ElsewhereFocus>,
    prefs: prefs::Prefs,
    display: prefs::Display,
    /// Unsubscribe armed for this Podcast until the time passes.
    armed: Option<(String, Instant)>,
    /// Include or exclude chosen in the View editor before any Podcast.
    pod_mode: Option<PodcastFilterMode>,
    /// Window width from the last render, for the web breakpoints.
    viewport: std::cell::Cell<f32>,
    /// An Episode was opened while browsing, so it replaces the target Playlist.
    opened: bool,
    /// The sidebar is open as a sheet over a narrow window.
    sidebar_sheet: bool,
    /// A sidebar section page (library, trash, views, playlists) fills the main area.
    page: Option<&'static str>,
    /// The Playlist header's Listening Timeline tab is chosen.
    timeline_tab: bool,
    queue: queue::QueueState,
    /// Text field geometry, drag selection, drafts and View editor state.
    input: input::InputState,
    /// Feed refresh and OPML import progress.
    feeds: feeds::FeedState,
    /// Podcasts ticked on the Library page for a bulk Download Rule change.
    library_ticks: podcast::Ticks,
    /// The Devices window and Bring Over.
    connection: devices::ConnectionState,
}

impl Client {
    fn new(
        events: async_channel::Receiver<Event>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle().tab_index(0).tab_stop(true);
        focus.focus(window, cx);
        let prefs = prefs::Prefs::load();
        // Expire toasts and the armed Unsubscribe without a timer per notice.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(500))
                    .await;
                if this
                    .update(cx, |c, cx| {
                        let display = prefs::Display::system();
                        if display != c.display {
                            c.display = display;
                            cx.notify();
                        }
                        if c.toast.as_ref().is_some_and(|t| {
                            t.at.elapsed() >= Duration::from_secs(editors::TOAST_SECONDS)
                        }) {
                            c.toast = None;
                            cx.notify();
                        }
                        // "2 minutes ago" goes on without an event.
                        let now = elsewhere::now();
                        let said = |now| elsewhere::recently_played(&c.player.elsewhere, now);
                        if said(now) != said(now - 500) {
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            while let Ok(event) = events.recv().await {
                if this
                    .update(cx, |client, cx| {
                        #[cfg(feature = "verify")]
                        {
                            client.event_number += 1;
                        }
                        match event {
                            Event::Sidebar => {
                                client.sidebar_hidden = !client.sidebar_hidden;
                                client.save_prefs();
                            }
                            Event::Inspector => {
                                client.toggle_inspector();
                            }
                            Event::Closed => cx.quit(),
                            Event::SelectAll => client.select_all(),
                            Event::Artwork { url, png } => {
                                if !png.is_empty()
                                    && let Ok(bytes) = BASE64_STANDARD.decode(png)
                                    && let Some(slot) = client.covers.get_mut().get_mut(&url)
                                {
                                    *slot =
                                        Some(Arc::new(Image::from_bytes(ImageFormat::Png, bytes)));
                                }
                            }
                            Event::Library(lib) => client.update_library(lib, cx),
                            Event::Rows {
                                generation,
                                offset,
                                rows,
                                error,
                            } => {
                                let selected_arrived = client
                                    .selected
                                    .is_some_and(|i| (offset..offset + rows.len()).contains(&i));
                                if client.ranges.accept(generation, offset, rows) {
                                    if selected_arrived {
                                        client.load_notes();
                                    }
                                    if !error.is_empty() {
                                        client.message = error;
                                    }
                                }
                            }
                            Event::TitleMatch {
                                generation,
                                request,
                                index,
                                scanned,
                            } => {
                                client.title_match(generation, request, index, scanned, cx);
                            }
                            Event::Player(player) => {
                                if player.speed != client.player.speed
                                    || player.sleep != client.player.sleep
                                    || player.sleep_mode != client.player.sleep_mode
                                    || player.elsewhere.is_worked()
                                        != client.player.elsewhere.is_worked()
                                    || player.elsewhere.moving != client.player.elsewhere.moving
                                    || player.chapter_list.is_empty()
                                        != client.player.chapter_list.is_empty()
                                {
                                    menus::update(
                                        cx,
                                        &client.library,
                                        &player,
                                        client.has_created_view(&client.library),
                                        client.feeds.refreshing(),
                                        client.can_show_restored(&client.library),
                                        client.editing.is_some(),
                                    );
                                }
                                if !player.elsewhere.is_worked() {
                                    client.speed_menu = false;
                                    client.timer = false;
                                }
                                client.player = player;
                            }
                            Event::Notes { id, notes } => {
                                client.queue.accept_notes(&id, &notes);
                                if client.current().is_some_and(|r| r.id == id) {
                                    client.notes = notes;
                                }
                            }
                            Event::Error { message } => client.message = message,
                            Event::Notice { message } => client.show_toast(message, false),
                            Event::Prompt {
                                prompt,
                                title,
                                value,
                                target_id,
                            } => {
                                client.confirm = None;
                                client.begin_edit("prompt", &value);
                                client.prompt = Some(PromptState {
                                    kind: prompt,
                                    title,
                                    value,
                                    target_id,
                                });
                            }
                            Event::Panel(panel) => client.accept_panel(panel),
                            Event::OwnPlayChoices(choices) => {
                                client.prefs.own_play = choices;
                                client.save_prefs();
                            }
                            Event::FeedRefresh(status) => {
                                let running = client.feeds.refreshing();
                                client.accept_feed_refresh(status, cx);
                                if running != client.feeds.refreshing() {
                                    menus::update(
                                        cx,
                                        &client.library,
                                        &client.player,
                                        client.has_created_view(&client.library),
                                        !running,
                                        client.can_show_restored(&client.library),
                                        client.editing.is_some(),
                                    );
                                }
                            }
                            Event::OpmlImport(status) => client.accept_opml(status),
                            Event::Clipboard { text } => {
                                cx.write_to_clipboard(ClipboardItem::new_string(text));
                            }
                            Event::OpenUrl { url } => {
                                cx.open_url(&url);
                            }
                            event @ (Event::Devices(_) | Event::BringOver(_)) => {
                                client.connection_event(event, cx)
                            }
                            #[allow(unreachable_patterns)]
                            other => client.queue_event(other, cx),
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        Self {
            #[cfg(feature = "verify")]
            event_number: 0,
            covers: Default::default(),
            player_focus: Default::default(),
            speed_for_podcast: false,
            elsewhere_focus: Default::default(),
            focus,
            dialog_start: cx.focus_handle().tab_index(isize::MIN),
            dialog_end: cx.focus_handle().tab_index(isize::MAX),
            keys: keyboard::ListKeys::new(cx),
            created_view: None,
            scroll: UniformListScrollHandle::new(),
            ranges: Default::default(),
            sections: [2, 3, 4],
            library: Library {
                busy: true,
                ..Default::default()
            },
            player: Player::default(),
            selected: None,
            notes: String::new(),
            notes_cache: Default::default(),
            resizing_panel: false,
            message: String::new(),
            colors: Palette::pick(window, prefs.appearance),
            chooser: false,
            timer: false,
            multi: Selection::default(),
            menu: false,
            expanded: false,
            sidebar_hidden: prefs.sidebar_hidden,
            inspector_hidden: prefs.inspector_hidden,
            zoom: prefs.zoom,
            swipe: None,
            panel: PanelState::None,
            prompt: None,
            subscribe_input: String::new(),
            fields: HashMap::new(),
            editing: None,
            menu_editing: false,
            dock: None,
            confirm: None,
            toast: None,
            shortcuts: false,
            speed_menu: false,
            prefs,
            display: prefs::Display::system(),
            armed: None,
            pod_mode: None,
            viewport: std::cell::Cell::new(1200.),
            opened: false,
            sidebar_sheet: false,
            page: None,
            timeline_tab: false,
            queue: Default::default(),
            input: input::InputState::load(),
            feeds: Default::default(),
            library_ticks: Default::default(),
            connection: Default::default(),
        }
    }

    fn current(&self) -> Option<&session::Episode> {
        self.selected.and_then(|i| self.ranges.get(i))
    }

    fn has_created_view(&self, library: &Library) -> bool {
        self.created_view.as_ref().is_some_and(|key| {
            library
                .items
                .iter()
                .any(|i| i.scope == "view" && i.key == *key)
        })
    }

    fn update_library(&mut self, mut next: Library, cx: &mut Context<Self>) {
        let lib = &self.library;
        let available = self.has_created_view(lib);
        let previously_restored = self.can_show_restored(lib);
        if lib.source != next.source {
            self.created_view = None;
            self.queue = Default::default();
        }
        let restored = self.can_show_restored(&next);
        let created = self.has_created_view(&next);
        if lib.undo_title != next.undo_title
            || lib.redo_title != next.redo_title
            || available != created
            || lib.source != next.source
            || previously_restored != restored
        {
            menus::update(
                cx,
                &next,
                &self.player,
                created,
                self.feeds.refreshing(),
                restored,
                self.editing.is_some(),
            );
        }
        let navigated = (&lib.scope, &lib.key, &lib.query, &lib.source)
            != (&next.scope, &next.key, &next.query, &next.source);
        let selected = (next.total > 0).then_some(next.selection);
        let same = !navigated
            && self.current().is_some_and(|old| {
                next.rows
                    .get(next.selection.saturating_sub(next.offset))
                    .is_some_and(|r| r.id == old.id)
            });
        if lib.source != next.source {
            self.covers.get_mut().clear();
            self.notes_cache = Default::default();
        }
        if lib.title_preview
            && !navigated
            && next.generation == lib.generation.wrapping_add(1)
            && next.title_positions.len() == lib.total
            && lib.total > 0
        {
            self.multi.follow_titles(&next.title_positions, next.total);
            if let Some(i) = selected {
                self.scroll.scroll_to_item(i, ScrollStrategy::Nearest);
            }
        } else if !navigated
            && next.generation == lib.generation.wrapping_add(1)
            && !next.taken_out.is_empty()
        {
            // The rest are still here, only further up.
            self.multi.lose(&next.taken_out);
            if !self.multi.is_batch() {
                self.multi = Selection::default();
                self.menu = false;
            }
            self.keep_place(&next.taken_out);
        } else if lib.search_preview && !navigated && next.generation == lib.generation {
            // A verified prefix keeps its generation. Explicit ranges stay put.
            if self.multi.all_matches {
                self.multi = Selection::all(next.total, next.search_preview);
            }
        } else if navigated
            || next.revision != lib.revision
            || next.total != lib.total
            || self.multi.all_matches
        {
            self.multi = Selection::default();
            self.menu = false;
        }
        if navigated {
            self.keys.clear();
            if self.dock.as_deref() != Some(next.key.as_str()) || next.key.is_empty() {
                self.close_dock();
            }
            self.pod_mode = None;
            self.armed = None;
            self.expanded = false;
            self.opened = false;
            self.leave_page();
            self.sidebar_sheet = false;
            if next.scope != "playlist" {
                self.timeline_tab = false;
            }
            self.scroll = UniformListScrollHandle::new();
            if let Some(i) = selected {
                self.scroll.scroll_to_item(i, ScrollStrategy::Nearest);
            }
        }
        // The Swift snapshot groups items by section. Headers occupy one slot each.
        let views = next.items.partition_point(|item| item.scope == "view");
        let lists = next.items.partition_point(|item| item.scope != "podcast");
        self.sections = [2, 3 + views, 4 + lists];
        self.ranges.reset(&mut next);
        self.library = next;
        self.message.clear();
        self.selected = selected;
        if !same {
            self.chooser = false;
            self.notes.clear();
            self.load_notes();
        }
        self.library_shown();
        cx.notify();
    }

    /// Keep the same row at the top while rows above it leave the list. Call this before
    /// the new list is in place.
    fn keep_place(&self, taken_out: &[usize]) {
        let state = self.scroll.0.borrow();
        let Some(size) = state.last_item_size.filter(|_| self.library.total > 0) else {
            return;
        };
        let row = size.contents.height / self.library.total as f32;
        if row <= px(0.) {
            return;
        }
        let mut offset = state.base_handle.offset();
        let top = (-offset.y / row).max(0.) as usize;
        offset.y += row * taken_out.partition_point(|&i| i < top) as f32;
        state.base_handle.set_offset(offset);
    }

    fn load_notes(&self) {
        if let (Some(index), Some(row)) = (self.selected, self.current()) {
            send(
                "select",
                &row.id,
                &self.library.generation.to_string(),
                index as f64,
            );
        }
    }

    fn choose(&mut self, index: usize, toggle: bool, extend: bool, cx: &mut Context<Self>) {
        let previous = self.selected.unwrap_or(index);
        let mut selected = std::mem::take(&mut self.multi);
        if toggle && selected.spans.is_empty() {
            selected = Selection::single(previous);
        }
        if extend {
            selected.extend(index, previous);
        } else if toggle {
            selected.toggle(index);
        } else {
            selected = Selection::default();
        }
        if selected.count() == 1 {
            self.select(selected.spans[0][0], cx);
        } else {
            self.select(index, cx);
            if selected.count() > 1 {
                self.inspector_hidden = false;
            }
            self.multi = selected;
        }
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.keys.clear();
        self.select_match(index, cx);
    }

    fn select_match(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.library.total {
            return;
        }
        self.menu = false;
        self.expanded = false;
        self.multi = Selection::default();
        self.close_inspected();
        self.selected = Some(index);
        self.chooser = false;
        self.notes.clear();
        self.scroll.scroll_to_item(index, ScrollStrategy::Nearest);
        self.ranges.ensure(index..index + 1, self.selected);
        self.load_notes();
        cx.notify();
    }

    fn select_all(&mut self) {
        if self.library.total > 0 {
            self.expanded = false;
            self.inspector_hidden = false;
            self.multi = Selection::all(self.library.total, self.library.search_preview);
        }
    }

    fn playlist(&self) -> &str {
        if self.library.scope == "playlist" {
            &self.library.key
        } else {
            ""
        }
    }

    /// Getting Started shows on the opening screen until a Subscription
    /// exists or it is skipped. Loading never counts as an empty Library.
    fn show_guide(&self) -> bool {
        !self.prefs.guide_dismissed
            && !self.library.busy
            && !self.library.source.is_empty()
            && !self.library.items.iter().any(|i| i.scope == "podcast")
    }

    pub(crate) fn save_prefs(&mut self) {
        self.prefs.zoom = self.zoom;
        self.prefs.sidebar_hidden = self.sidebar_hidden;
        self.prefs.inspector_hidden = self.inspector_hidden;
        self.prefs.save();
    }

    fn set_zoom(&mut self, zoom: f32, cx: &mut Context<Self>) {
        self.zoom = (zoom * 10.).round() / 10.;
        self.zoom = self.zoom.clamp(0.8, 1.5);
        self.save_prefs();
        cx.notify();
    }

    /// Accept a panel snapshot from the session, docking item editors.
    fn accept_panel(&mut self, panel: PanelState) {
        match &panel {
            PanelState::Subscribe { query, .. } => {
                if !matches!(self.panel, PanelState::Subscribe { .. }) || self.editing.is_none() {
                    let value = if query.is_empty() {
                        self.subscribe_input.clone()
                    } else {
                        query.clone()
                    };
                    self.begin_edit("subscribe", &value);
                    self.subscribe_input = value;
                }
            }
            PanelState::Tools(t)
                if !t.focus_key.is_empty()
                    && self.dock.as_deref() == Some(t.focus_key.as_str()) => {}
            PanelState::Tools(t) => {
                self.dock = None;
                self.page = Some(panels::tab_page(&t.tab));
                self.opened = false;
            }
            _ => {
                self.dock = None;
                if self
                    .editing
                    .is_some_and(|e| e == "subscribe" || fields::DOCK_FIELDS.contains(&e))
                {
                    self.editing = None;
                }
            }
        }
        self.panel = panel;
    }

    fn find_here(&mut self) {
        if matches!(self.library.scope.as_str(), "view" | "playlist" | "podcast") {
            send("prompt", "filter", &self.library.query, 0.)
        } else {
            send("prompt", "search", &self.library.query, 0.)
        }
    }

    fn go_active(&mut self) {
        let active = self
            .library
            .items
            .iter()
            .find(|i| i.scope == "playlist" && i.active)
            .map(|i| i.key.clone());
        if let Some(key) =
            active.or_else(|| (!self.player.key.is_empty()).then(|| self.player.key.clone()))
        {
            send("browse", "playlist", &key, 0.);
        }
    }

    fn toggle_now_playing(&mut self, cx: &mut Context<Self>) {
        if self.player.id.is_empty() {
            return;
        }
        self.expanded = !self.expanded;
        self.speed_menu = false;
        self.timer = false;
        self.menu = false;
        self.close_dock();
        cx.notify();
    }

    fn copy_selected_link(&mut self, cx: &mut Context<Self>) {
        if let Some(row) = self.current() {
            let text =
                podlist_core::domain::links::PodListLink::Episode(row.id.clone()).to_url_string();
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            self.show_toast("Copied episode link".into(), false);
            cx.notify();
        }
    }

    fn remove_selected(&mut self, cx: &mut Context<Self>) {
        if self.playlist().is_empty() || self.library.total == 0 {
            return;
        }
        let batch = self.batch();
        let n = batch.rows_count();
        if n == 0 {
            return;
        }
        batch.apply("remove", "", None);
        self.multi = Selection::default();
        self.menu = false;
        self.show_toast(
            if n == 1 {
                "Removed 1 Entry".into()
            } else {
                format!("Removed {n} Entries")
            },
            true,
        );
        cx.notify();
    }

    /// Whether keys should reach the Library bindings rather than a field or dialog.
    fn key_context(&self) -> &'static str {
        if self.editing.is_some() || self.dialog_open() || self.is_asked() {
            "Editing"
        } else {
            "Library"
        }
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.handle_overlay_key(event, window, cx) {
            cx.stop_propagation();
            return;
        }
        let k = &event.keystroke;
        if self.dialog_open() {
            if k.key == "tab" {
                self.dialog_tab(k.modifiers.shift, window, cx);
            }
            cx.stop_propagation();
            return;
        }
        if self.list_key(event, window, cx) {
            cx.stop_propagation();
            return;
        }
        let cmd = k.modifiers.platform || k.modifiers.control;
        let index = self.selected.unwrap_or_default();
        let last = self.library.total.saturating_sub(1);
        match k.key.as_str() {
            "tab" => {
                if k.modifiers.shift {
                    window.focus_prev(cx)
                } else {
                    window.focus_next(cx)
                }
            }
            "w" if cmd => close_window(window, cx),
            "q" if cmd => send("quit", "", "", 0.),
            "a" if cmd && self.library.total > 0 => {
                self.select_all();
                cx.notify();
            }
            "f10" if k.modifiers.shift && self.selected.is_some() => {
                self.expanded = false;
                self.inspector_hidden = false;
                self.menu = true;
                self.close_dock();
                cx.notify();
            }
            "escape" if self.speed_menu || self.timer || self.chooser => {
                self.speed_menu = false;
                self.timer = false;
                self.chooser = false;
                cx.notify();
            }
            "escape" if self.docked().is_some() => {
                self.close_dock();
                cx.notify();
            }
            "escape" if self.menu || self.expanded || self.multi.count() > 0 => {
                self.menu = false;
                self.expanded = false;
                self.multi = Selection::default();
                self.focus.focus(window, cx);
                cx.notify();
            }
            "escape" if self.page == Some("library") && self.library_ticks.any() => {
                self.library_ticks.clear();
                cx.notify();
            }
            "escape" if self.page.is_some() => {
                self.leave_page();
                cx.notify();
            }
            "escape" if self.sidebar_sheet => {
                self.sidebar_sheet = false;
                cx.notify();
            }
            "escape" if self.opened && (self.playlist().is_empty() || !self.three_pane()) => {
                self.opened = false;
                cx.notify();
            }
            "escape" if self.toast.is_some() => {
                self.toast = None;
                cx.notify();
            }
            "escape" if !self.message.is_empty() => {
                self.message.clear();
                cx.notify();
            }
            "up" | "down"
                if k.modifiers.alt
                    && !self.playlist().is_empty()
                    && self.library.query.is_empty() =>
            {
                if self.multi.count() > 1 {
                    self.batch().apply(k.key.as_str(), "", None);
                    return;
                }
                if let Some(row) = self.current() {
                    send(
                        "move",
                        &row.id,
                        self.playlist(),
                        if k.key == "down" { 1. } else { -1. },
                    );
                }
            }
            "up" => self.choose(index.saturating_sub(1), false, k.modifiers.shift, cx),
            "down" => self.choose((index + 1).min(last), false, k.modifiers.shift, cx),
            "home" => self.select(0, cx),
            "end" => self.select(last, cx),
            "pageup" => self.select(index.saturating_sub(10), cx),
            "pagedown" => self.select((index + 10).min(last), cx),
            "escape" if !self.library.query.is_empty() => send("filter", "", "", 0.),
            "backspace" | "delete"
                if !self.playlist().is_empty() && self.focus.is_focused(window) =>
            {
                self.remove_selected(cx)
            }
            "enter" | "space" if !self.focus.is_focused(window) => return,
            "space" if !self.player.id.is_empty() => send("toggle", "", "", 0.),
            "enter" | "space" => {
                if let Some(row) = self.current() {
                    send("playRow", &row.id, self.playlist(), 0.);
                }
            }
            "left" | "right" if !cmd => {
                send("skip", "", "", if k.key == "left" { -15. } else { 30. })
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    /// Window-local menu commands and key bindings.
    fn actions(&self, root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.key_context(self.key_context())
            .on_action(|_: &menus::Minimize, w, _| w.minimize_window())
            .on_action(|_: &menus::ZoomWindow, w, _| w.zoom_window())
            .on_action(|_: &menus::FullScreen, w, _| w.toggle_fullscreen())
            .on_action(|_: &menus::CloseWindow, w, cx| close_window(w, cx))
            .on_action(
                cx.listener(|this, _: &menus::ZoomIn, _, cx| this.set_zoom(this.zoom + 0.1, cx)),
            )
            .on_action(
                cx.listener(|this, _: &menus::ZoomOut, _, cx| this.set_zoom(this.zoom - 0.1, cx)),
            )
            .on_action(cx.listener(|this, _: &menus::ResetZoom, _, cx| this.set_zoom(1., cx)))
            .on_action(cx.listener(|this, _: &menus::FindHere, _, _| this.find_here()))
            .on_action(cx.listener(|this, _: &menus::UndoText, window, cx| {
                this.edit_menu("z", false, window, cx)
            }))
            .on_action(cx.listener(|this, _: &menus::RedoText, window, cx| {
                this.edit_menu("z", true, window, cx)
            }))
            .on_action(cx.listener(|this, _: &menus::CutText, window, cx| {
                this.edit_menu("x", false, window, cx)
            }))
            .on_action(cx.listener(|this, _: &menus::CopyText, window, cx| {
                this.edit_menu("c", false, window, cx)
            }))
            .on_action(cx.listener(|this, _: &menus::PasteText, window, cx| {
                this.edit_menu("v", false, window, cx)
            }))
            .on_action(cx.listener(|this, _: &menus::SelectText, window, cx| {
                this.edit_menu("a", false, window, cx)
            }))
            .on_action(cx.listener(|this, _: &menus::GoActive, _, _| this.go_active()))
            .on_action(cx.listener(|this, _: &menus::ShowRestored, window, cx| {
                this.show_restored(window, cx)
            }))
            .on_action(cx.listener(|this, _: &menus::OpenCreatedView, _, _| {
                if let Some(id) = &this.created_view
                    && this
                        .library
                        .items
                        .iter()
                        .any(|i| i.scope == "view" && i.key == *id)
                {
                    send("browse", "view", id, 0.);
                }
            }))
            .on_action(cx.listener(|this, _: &menus::NewView, _, cx| {
                this.new_view();
                cx.notify();
            }))
            .on_action(
                cx.listener(|this, _: &menus::NowPlaying, _, cx| this.toggle_now_playing(cx)),
            )
            .on_action(cx.listener(|this, _: &menus::CopyLink, _, cx| this.copy_selected_link(cx)))
            .on_action(cx.listener(|this, _: &menus::KeyboardShortcuts, _, cx| {
                this.shortcuts = !this.shortcuts;
                cx.notify();
            }))
    }
}

/// Desktop identity: the Wayland app id, X11 WM_CLASS and desktop file name.
#[cfg(not(target_os = "macos"))]
const APP_ID: &str = "app.podlist.gpui";

/// Closing keeps PodList playing. macOS hides the app; GPUI cannot hide a
/// window on Windows or Linux, so it is minimized and a relaunch restores it.
fn close_window(window: &mut Window, cx: &mut App) {
    if cfg!(target_os = "macos") {
        cx.hide()
    } else {
        window.minimize_window()
    }
}

fn main() {
    // Metal reads our own hidden window. X11 needs a visible test window for captures.
    let hidden = cfg!(feature = "verify")
        && (cfg!(target_os = "macos") || std::env::var_os("GPUI_SHOTS").is_none());
    // Before any window: a second launch for this profile hands its request to
    // the running PodList and exits.
    #[cfg(not(target_os = "macos"))]
    let launch = activation::Request::from_args(std::env::args().skip(1));
    #[cfg(not(target_os = "macos"))]
    let instance = match activation::claim(
        &podlist_core::storage::cache::default_data_dir(),
        &launch,
    ) {
        Ok(activation::Claim::Primary(instance)) => Some(instance),
        Ok(activation::Claim::Forwarded) => return,
        Ok(activation::Claim::Unreachable(error)) => {
            eprintln!("PodList is already running for this profile but did not respond: {error}");
            std::process::exit(1);
        }
        Err(error) => {
            eprintln!(
                "PodList could not claim its profile, so later launches open another window: {error}"
            );
            None
        }
    };
    let app = gpui_platform::application().with_assets(assets::Assets);
    app.on_reopen(|cx| cx.activate(true));
    app.on_open_urls(|urls| {
        for url in urls {
            send("open", "", &url, 0.);
        }
    });
    app.run(move |cx| {
        #[cfg(not(target_os = "macos"))]
        cx.set_app_identity(APP_ID, "PodList");
        menus::install(cx);
        let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let window = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(480.), px(520.))),
                show: !hidden,
                focus: !hidden,
                #[cfg(not(target_os = "macos"))]
                app_id: Some(APP_ID.into()),
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title("PodList");
                #[cfg(not(target_os = "macos"))]
                window.set_app_id(APP_ID);
                let events = session::open(window, cx);
                // Closing hides the Library. Quit still flushes playback before teardown.
                window.on_window_should_close(cx, |window, cx| {
                    close_window(window, cx);
                    false
                });
                if !hidden {
                    cx.activate(false)
                }
                cx.new(|cx| {
                    // A connection that died unnoticed isn't waited for once someone looks.
                    cx.observe_window_activation(window, |_, window, _| {
                        if window.is_window_active() {
                            send("lookedAt", "", "", 0.);
                        }
                    })
                    .detach();
                    Client::new(events, window, cx)
                })
            },
        );
        // Act on this launch's own request, then on those later launches forward.
        #[cfg(not(target_os = "macos"))]
        let window: Task<Result<WindowHandle<Client>>> = {
            let opening = window;
            cx.spawn(async move |cx| {
                let handle = opening.await?;
                if launch != activation::Request::Activate {
                    cx.update(|cx| activation::perform(launch, handle, cx));
                }
                if let Some(instance) = instance {
                    // Keep the lock and endpoint for the life of the app.
                    let instance = std::rc::Rc::new(instance);
                    let quitting = instance.clone();
                    cx.update(|cx| {
                        cx.on_app_quit(move |_| {
                            quitting.release();
                            async {}
                        })
                        .detach()
                    });
                    cx.spawn(async move |cx| {
                        while let Ok(request) = instance.requests.recv().await {
                            cx.update(|cx| activation::perform(request, handle, cx));
                        }
                    })
                    .detach();
                }
                Ok(handle)
            })
        };
        #[cfg(feature = "verify")]
        verify::run(window, cx);
        #[cfg(not(feature = "verify"))]
        window.detach_and_log_err(cx);
    });
}
