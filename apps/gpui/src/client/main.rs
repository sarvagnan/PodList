#[cfg(feature = "verify")]
mod desktop;
mod menus;
mod panels;
mod ranges;
mod selection;
use panels::PromptState;
use selection::Selection;
mod session;
mod ui;
#[cfg(feature = "verify")]
mod verify;

use base64::prelude::*;
use gpui::{prelude::*, *};
use session::{Event, Library, PanelState, Player, send};
use std::{cell::RefCell, collections::HashMap, sync::Arc};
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
    message: String,
    focus: FocusHandle,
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
}

impl Client {
    fn new(
        events: async_channel::Receiver<Event>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle().tab_index(0).tab_stop(true);
        focus.focus(window, cx);
        cx.spawn(async move |this, cx| {
            while let Ok(event) = events.recv().await {
                if this
                    .update(cx, |client, cx| {
                        #[cfg(feature = "verify")]
                        {
                            client.event_number += 1;
                        }
                        match event {
                            Event::Sidebar => client.sidebar_hidden = !client.sidebar_hidden,
                            Event::Inspector => client.inspector_hidden = !client.inspector_hidden,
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
                            Event::Player(player) => client.player = player,
                            Event::Notes { id, notes } => {
                                if client.current().is_some_and(|r| r.id == id) {
                                    client.notes = notes;
                                }
                            }
                            Event::Error { message } | Event::Notice { message } => {
                                client.message = message;
                            }
                            Event::Prompt {
                                prompt,
                                title,
                                value,
                                target_id,
                            } => {
                                client.prompt = Some(PromptState {
                                    kind: prompt,
                                    title,
                                    value,
                                    target_id,
                                });
                            }
                            Event::Panel(panel) => {
                                if let PanelState::Subscribe { ref query, .. } = panel
                                    && !query.is_empty()
                                {
                                    client.subscribe_input = query.clone();
                                }
                                client.panel = panel;
                            }
                            Event::Clipboard { text } => {
                                cx.write_to_clipboard(ClipboardItem::new_string(text));
                            }
                            Event::OpenUrl { url } => {
                                cx.open_url(&url);
                            }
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
            focus,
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
            message: String::new(),
            colors: Palette::new(window),
            chooser: false,
            timer: false,
            multi: Selection::default(),
            menu: false,
            expanded: false,
            sidebar_hidden: false,
            inspector_hidden: false,
            zoom: 1.,
            swipe: None,
            panel: PanelState::None,
            prompt: None,
            subscribe_input: String::new(),
        }
    }

    fn current(&self) -> Option<&session::Episode> {
        self.selected.and_then(|i| self.ranges.get(i))
    }

    fn update_library(&mut self, mut next: Library, cx: &mut Context<Self>) {
        let lib = &self.library;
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
        }
        if navigated || next.revision != lib.revision || next.total != lib.total {
            self.multi = Selection::default();
            self.menu = false;
        }
        if navigated {
            self.expanded = false;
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
        cx.notify();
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
        if index >= self.library.total {
            return;
        }
        self.menu = false;
        self.expanded = false;
        self.multi = Selection::default();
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
            self.multi = Selection::single(0);
            self.multi.extend(self.library.total - 1, 0);
        }
    }

    fn playlist(&self) -> &str {
        if self.library.scope == "playlist" {
            &self.library.key
        } else {
            ""
        }
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.handle_overlay_key(event, window, cx) {
            cx.stop_propagation();
            return;
        }
        let k = &event.keystroke;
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
            "w" if cmd => cx.hide(),
            "q" if cmd => send("quit", "", "", 0.),
            "=" | "+" | "-" | "0" if cmd => {
                self.zoom = match k.key.as_str() {
                    "0" => 1.,
                    "-" => self.zoom - 0.1,
                    _ => self.zoom + 0.1,
                }
                .clamp(0.8, 1.5);
                cx.notify();
            }
            "a" if cmd && self.library.total > 0 => {
                self.select_all();
                cx.notify();
            }
            "f10" if k.modifiers.shift && self.selected.is_some() => {
                self.expanded = false;
                self.inspector_hidden = false;
                self.menu = true;
                cx.notify();
            }
            "escape" if self.menu || self.expanded || self.multi.count() > 0 => {
                self.menu = false;
                self.expanded = false;
                self.multi = Selection::default();
                self.focus.focus(window, cx);
                cx.notify();
            }
            "f" if cmd
                && matches!(self.library.scope.as_str(), "view" | "playlist" | "podcast")
                && !k.modifiers.shift =>
            {
                send("prompt", "filter", &self.library.query, 0.)
            }
            "f" if cmd => send("prompt", "search", &self.library.query, 0.),
            "n" if cmd => send("prompt", "create", "", 0.),
            "r" if cmd => send("sync", "", "", 0.),
            "," if cmd => send("settings", "", "", 0.),
            "z" if cmd => send(if k.modifiers.shift { "redo" } else { "undo" }, "", "", 0.),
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
            "pageup" => self.select(index.saturating_sub(8), cx),
            "pagedown" => self.select((index + 8).min(last), cx),
            "escape" if self.chooser || self.timer => {
                self.chooser = false;
                self.timer = false;
                cx.notify();
            }
            "escape" if !self.library.query.is_empty() => send("filter", "", "", 0.),
            "enter" | "space" if !self.focus.is_focused(window) => return,
            "space" if !self.player.id.is_empty() => send("toggle", "", "", 0.),
            "enter" | "space" => {
                if let Some(row) = self.current() {
                    send("play", &row.id, self.playlist(), 0.);
                }
            }
            "left" | "right" => send("skip", "", "", if k.key == "left" { -15. } else { 30. }),
            _ => return,
        }
        cx.stop_propagation();
    }
}

fn main() {
    let hidden = cfg!(feature = "verify");
    let app = gpui_platform::application();
    app.on_reopen(|cx| cx.activate(true));
    app.on_open_urls(|urls| {
        for url in urls {
            send("open", "", &url, 0.);
        }
    });
    app.run(move |cx| {
        menus::install(cx);
        let events = session::open(cx);
        let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let window = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(1060.), px(590.))),
                show: !hidden,
                focus: !hidden,
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title("PodList");
                // Closing hides the Library. Quit still flushes playback before teardown.
                window.on_window_should_close(cx, |_, cx| {
                    cx.hide();
                    false
                });
                if !hidden {
                    cx.activate(false)
                }
                cx.new(|cx| Client::new(events, window, cx))
            },
        );
        #[cfg(feature = "verify")]
        verify::run(window, cx);
        #[cfg(not(feature = "verify"))]
        window.detach_and_log_err(cx);
    });
}
