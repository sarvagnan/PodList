//! Up next beside a browsed list (the Playlist that Play Next and Play Last add to, with a
//! picker to switch it), Up next in Now Playing (the playing Playlist), and a Playlist's
//! Listening Timeline with Rewind to here. Matches the web Target panel, Now Playing
//! Up next and `PlaylistTimeline` (packages/web/src/components).
//!
//! Core sends a `Queue` snapshot per role only when what it shows changes, with the first
//! block of upcoming Entries; further blocks come from `queueRange` as the list scrolls,
//! so long Playlists stay virtualized and playback ticks copy nothing. The playing Entry's
//! time left reads the Player's Position.
//!
//! A plain click on a target panel title opens that Episode in the right panel beside
//! the browsed list, which keeps its selection (`inspect`). After an Undo, Redo or
//! Rewind brings Entries back, **Show Restored Entries** browses to the Playlist with
//! the first one selected (`reveal`). Reordering, removal and Rewind follow the
//! Library's `editable`, like the web's `useCanEdit`.

use super::*;
use podlist_core::session::{
    QueueEntry, QueueSnapshot, RestoredEntries, RewindPreview, TimelineRow, TimelineSnapshot,
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    ops::Range,
};

pub(super) const TARGET: &str = "target";
pub(super) const PLAYING: &str = "playing";
const ROW_HEIGHT: f32 = 56.;
const TIMELINE_ROW_HEIGHT: f32 = 52.;
/// Blocks kept around the viewport of one Up next list.
const KEEP_BLOCKS: usize = 8;

/// One Up next list: its last snapshot and the blocks of upcoming Entries fetched so far.
#[derive(Default)]
pub(super) struct Lane {
    snapshot: QueueSnapshot,
    cached: HashMap<usize, Vec<QueueEntry>>,
    pending: HashSet<usize>,
    scroll: UniformListScrollHandle,
}

impl Lane {
    fn accept(&mut self, mut snapshot: QueueSnapshot) {
        let rows = std::mem::take(&mut snapshot.rows);
        self.cached.clear();
        self.pending.clear();
        if !rows.is_empty() {
            self.cached.insert(snapshot.offset, rows);
        }
        self.snapshot = snapshot;
    }

    fn block(&self) -> usize {
        self.snapshot.block.max(1)
    }

    fn get(&self, index: usize) -> Option<&QueueEntry> {
        let start = index / self.block() * self.block();
        self.cached.get(&start)?.get(index - start)
    }

    /// Block offsets to request for the visible `range`, marked pending. Blocks far from
    /// it are dropped so a long Playlist keeps a bounded cache.
    fn missing(&mut self, range: Range<usize>) -> Vec<usize> {
        let block = self.block();
        let total = self.snapshot.upcoming;
        if range.is_empty() || total == 0 {
            return Vec::new();
        }
        let first = range.start / block * block;
        let last = range.end.min(total).saturating_sub(1) / block * block;
        let low = first.saturating_sub(KEEP_BLOCKS / 2 * block);
        let high = last + KEEP_BLOCKS / 2 * block;
        self.cached
            .retain(|&o, _| o == 0 || (low..=high).contains(&o));
        let mut out = Vec::new();
        let mut offset = first;
        while offset <= last {
            if !self.cached.contains_key(&offset) && self.pending.insert(offset) {
                out.push(offset);
            }
            offset += block;
        }
        out
    }

    fn accept_rows(&mut self, generation: u64, offset: usize, rows: Vec<QueueEntry>) -> bool {
        if generation != self.snapshot.generation || !self.pending.remove(&offset) {
            return false;
        }
        self.cached.insert(offset, rows);
        true
    }
}

#[cfg(test)]
thread_local! {
    static SENT: RefCell<Vec<(String, String, String, f64)>> = const { RefCell::new(Vec::new()) };
}

/// Every command Up next, the Timeline, the restored offer, the Speed menu and the line about
/// another Device send; recorded in tests.
pub(super) fn post(action: &str, id: &str, value: &str, number: f64) {
    #[cfg(test)]
    SENT.with(|s| {
        s.borrow_mut()
            .push((action.into(), id.into(), value.into(), number))
    });
    send(action, id, value, number);
}

/// Drag payload for reordering Up next.
#[derive(Clone)]
pub(super) struct QueueDrag {
    playlist: String,
    episode: String,
    title: String,
    index: usize,
}

impl Render for QueueDrag {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::new(window);
        div()
            .rounded_md()
            .bg(rgb(p.accent))
            .text_color(rgb(p.bg))
            .px_3()
            .py_2()
            .max_w(px(320.))
            .truncate()
            .child(self.title.clone())
    }
}

struct QueueTip(SharedString);
impl Render for QueueTip {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::new(window);
        div()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(rgb(p.ink))
            .text_color(rgb(p.bg))
            .text_size(px(12.))
            .child(self.0.clone())
    }
}

#[derive(Default)]
pub(super) struct QueueState {
    target: Lane,
    playing: Lane,
    timeline: TimelineSnapshot,
    timeline_scroll: UniformListScrollHandle,
    /// The Playlist whose Timeline was last asked for, so render asks once.
    requested: RefCell<String>,
    /// The target picker is open.
    picker: bool,
    /// The Episode opened from the target panel, until core sends it in full.
    inspect: Option<session::Episode>,
    inspect_notes: String,
    /// Entries an Undo, Redo or Rewind brought back, until shown or replaced.
    offer: Vec<RestoredEntries>,
    /// `reveal` was sent for this Playlist; scroll to its selection when it arrives.
    revealing: Option<String>,
}

impl QueueState {
    fn lane(&self, role: &str) -> &Lane {
        if role == PLAYING {
            &self.playing
        } else {
            &self.target
        }
    }
    fn lane_mut(&mut self, role: &str) -> &mut Lane {
        if role == PLAYING {
            &mut self.playing
        } else {
            &mut self.target
        }
    }

    /// Keep show notes that belong to the opened Episode.
    pub(super) fn accept_notes(&mut self, id: &str, notes: &str) {
        if self.inspect.as_ref().is_some_and(|e| e.id == id) {
            self.inspect_notes = notes.to_owned();
        }
    }
}

/// The restored Entries to offer while `here` (scope, key, on the Entries tab) is shown:
/// this Playlist's first, else the first offered, as the web picks them.
fn offered<'a>(
    offer: &'a [RestoredEntries],
    here: Option<&str>,
    exists: impl Fn(&str) -> bool,
) -> Option<&'a RestoredEntries> {
    let live = || offer.iter().filter(|r| exists(&r.playlist_id));
    live()
        .find(|r| Some(r.playlist_id.as_str()) == here)
        .or_else(|| live().next())
}

/// "12 min", "1 h 5 min".
fn length(seconds: f64) -> String {
    let minutes = (seconds / 60.).round().max(1.) as u64;
    if minutes >= 60 {
        let (h, m) = (minutes / 60, minutes % 60);
        if m == 0 {
            format!("{h} h")
        } else {
            format!("{h} h {m} min")
        }
    } else {
        format!("{minutes} min")
    }
}

fn clock_time(seconds: f64) -> String {
    let s = seconds.max(0.) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Time left for a started Entry, otherwise its length.
fn time_label(duration: f64, position: f64, approximate: bool) -> String {
    if duration <= 0. {
        String::new()
    } else if position > 0. {
        let left = clock_time(duration - position);
        super::ui::marked(approximate, format!("{left} left"))
    } else {
        length(duration)
    }
}

/// The words of one Timeline row and the line beneath it.
fn timeline_words(row: &TimelineRow) -> (String, String) {
    let title = &row.title;
    let main = match row.kind.as_str() {
        "listened" => format!("Listened to {title}"),
        "finished" => format!("Finished {title}"),
        "added" => format!("You added {title}"),
        "moved" => format!("You moved {title}"),
        "removed" => format!("You removed {title}"),
        "markedPlayed" => format!("You marked {title} Played"),
        _ => title.clone(),
    };
    let sub = if row.kind == "listened" {
        let place = if row.to.round() == row.from.round() {
            format!("At {} in the Episode", clock_time(row.from))
        } else {
            format!(
                "{} to {} in the Episode",
                clock_time(row.from),
                clock_time(row.to)
            )
        };
        if row.end_label.is_empty() {
            place
        } else {
            format!("{place} · until {}", row.end_label)
        }
    } else {
        String::new()
    };
    (main, sub)
}

fn timeline_glyph(kind: &str) -> &'static str {
    match kind {
        "listened" => "▶",
        "finished" | "markedPlayed" => "✓",
        "added" => "+",
        "moved" => "↕",
        "removed" => "−",
        _ => "",
    }
}

/// The confirmation text for a Rewind, as the web dialog words it.
fn rewind_detail(preview: &RewindPreview) -> String {
    let mut lines = vec![format!(
        "Back to {} at {}.",
        preview.cursor_title,
        clock_time(preview.position)
    )];
    if !preview.unplayed.is_empty() {
        lines.push(format!("Unplayed again: {}.", preview.unplayed.join(", ")));
    }
    if !preview.restored.is_empty() {
        lines.push(format!(
            "Back in the Playlist where they were: {}.",
            preview.restored.join(", ")
        ));
    }
    if preview.unverified {
        lines.push(
            "This Library hasn't synced yet. If you listened to this Playlist on another Device \
             since then, that is rewound too."
                .into(),
        );
    }
    lines.push(
        "Kept: Entries you added or moved since, and Episodes you marked Played yourself. \
         You can undo the Rewind afterwards."
            .into(),
    );
    lines.join("\n")
}

/// Whether upcoming row `i` of `upcoming` can move up and down one place.
fn step_allowed(editable: bool, i: usize, upcoming: usize) -> (bool, bool) {
    (editable && i > 0, editable && i + 1 < upcoming)
}

/// The `after` anchor for dropping the Entry dragged from `from` onto upcoming row `to`:
/// it takes that row's place. `None` when nothing moves.
fn drop_after(from: usize, to: usize, id_at: impl Fn(usize) -> Option<String>) -> Option<String> {
    if from == to {
        return None;
    }
    if from < to {
        id_at(to)
    } else if to == 0 {
        Some(String::new())
    } else {
        id_at(to - 1)
    }
}

fn move_payload(playlist: &str, after: &str) -> String {
    serde_json::json!({
        "playlist": playlist,
        "after": if after.is_empty() { serde_json::Value::Null } else { after.into() },
    })
    .to_string()
}

impl Client {
    pub(super) fn queue_event(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::Queue(snapshot) => {
                let role = snapshot.role.clone();
                self.queue.lane_mut(&role).accept(snapshot);
            }
            Event::QueueRows {
                role,
                generation,
                offset,
                rows,
            } => {
                self.queue
                    .lane_mut(&role)
                    .accept_rows(generation, offset, rows);
            }
            Event::Timeline(timeline) => self.queue.timeline = timeline,
            Event::RewindPreview(preview) => {
                if preview.changes {
                    self.ask(super::editors::Confirm {
                        title: format!("Rewind {} to {}?", preview.name, preview.label),
                        detail: rewind_detail(&preview),
                        button: "Rewind",
                        action: "rewind",
                        id: preview.playlist_id.clone(),
                        value: String::new(),
                        number: preview.to as f64,
                        done: format!("Rewound {} to {}", preview.name, preview.label),
                        undoable: true,
                    });
                } else {
                    self.show_toast("Nothing would change.".into(), false);
                }
            }
            Event::Inspected(episode) => {
                if let Some(open) = self.queue.inspect.as_mut()
                    && open.id == episode.id
                {
                    *open = episode;
                }
            }
            Event::Restored { entries } => {
                // Already on that Playlist's Entries: select them at once, as the web does.
                let here = self.entries_shown().map(str::to_owned);
                let mine = entries
                    .iter()
                    .find(|r| Some(&r.playlist_id) == here.as_ref())
                    .cloned();
                match mine {
                    Some(r) => {
                        self.queue.offer.clear();
                        self.reveal(&r);
                    }
                    None => self.queue.offer = entries,
                }
                self.refresh_edit_menu(cx);
            }
            _ => {}
        }
    }

    /// Edits are accepted (web `useCanEdit`).
    pub(super) fn can_edit(&self) -> bool {
        self.library.editable
    }

    /// The Playlist whose Entries list is on screen, if any.
    fn entries_shown(&self) -> Option<&str> {
        (self.library.scope == "playlist" && !self.timeline_tab && self.page.is_none())
            .then_some(self.library.key.as_str())
    }

    /// The Episode opened from the target panel, while it replaces the panel.
    pub(super) fn inspected(&self) -> Option<&session::Episode> {
        let browsing = matches!(
            self.library.scope.as_str(),
            "all" | "downloads" | "view" | "podcast"
        );
        self.queue
            .inspect
            .as_ref()
            .filter(|_| self.opened && browsing && !self.menu && !self.multi.is_batch())
    }

    /// What the Episode panel shows: the opened Entry, else the list's selection.
    pub(super) fn shown(&self) -> Option<&session::Episode> {
        self.inspected().or_else(|| self.current())
    }

    /// Show notes of what the Episode panel shows.
    pub(super) fn shown_notes(&self) -> &str {
        if self.inspected().is_some() {
            &self.queue.inspect_notes
        } else {
            &self.notes
        }
    }

    /// Open an Entry of the target Playlist beside the browsed list, keeping its selection.
    fn open_entry(&mut self, entry: &QueueEntry, playlist: &str) {
        self.queue.inspect = Some(session::Episode {
            id: entry.id.clone(),
            title: entry.title.clone(),
            podcast: entry.podcast.clone(),
            art: entry.art.clone(),
            duration: entry.duration,
            position: entry.position,
            played: entry.played,
            played_unknown: entry.played_unknown,
            ..Default::default()
        });
        self.queue.inspect_notes.clear();
        self.opened = true;
        self.inspector_hidden = false;
        self.menu = false;
        self.chooser = false;
        self.multi = Selection::default();
        self.close_dock();
        post("inspect", &entry.id, playlist, 0.);
    }

    /// The list's own selection takes the Episode panel back.
    pub(super) fn close_inspected(&mut self) {
        if self.queue.inspect.take().is_some() {
            self.queue.inspect_notes.clear();
            post("inspect", "", "", 0.);
        }
    }

    fn reveal(&mut self, offer: &RestoredEntries) {
        self.timeline_tab = false;
        self.queue.revealing = Some(offer.playlist_id.clone());
        post(
            "reveal",
            &offer.playlist_id,
            &offer.episode_ids.join("\n"),
            0.,
        );
    }

    /// After a Library snapshot: bring a revealed Entry into view.
    pub(super) fn library_shown(&mut self) {
        let lib = &self.library;
        if lib.scope != "playlist" || self.queue.revealing.as_deref() != Some(lib.key.as_str()) {
            return;
        }
        self.queue.revealing = None;
        self.timeline_tab = false;
        if let Some(i) = self.selected {
            self.scroll.scroll_to_item(i, ScrollStrategy::Center);
        }
    }

    fn current_offer(&self, library: &super::Library) -> Option<&RestoredEntries> {
        offered(&self.queue.offer, self.entries_shown(), |id| {
            library
                .items
                .iter()
                .any(|i| i.scope == "playlist" && i.key == id)
        })
    }

    pub(super) fn can_show_restored(&self, library: &super::Library) -> bool {
        self.current_offer(library).is_some()
    }

    pub(super) fn refresh_edit_menu(&self, cx: &mut Context<Self>) {
        super::menus::update(
            cx,
            &self.library,
            &self.player,
            self.has_created_view(&self.library),
            self.feeds.refreshing(),
            self.can_show_restored(&self.library),
            self.editing.is_some(),
        );
    }

    pub(super) fn show_restored(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(offer) = self.current_offer(&self.library).cloned() {
            self.queue.offer.clear();
            self.leave_page();
            self.expanded = false;
            self.reveal(&offer);
            self.refresh_edit_menu(cx);
            self.focus.focus(window, cx);
            cx.notify();
        }
    }

    /// **Show Restored Entries** under the list header while an offer stands.
    pub(super) fn restored_offer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let p = self.colors;
        let offer = self.current_offer(&self.library)?;
        let label = if offer.name.is_empty() {
            "Show Restored Entries".to_string()
        } else {
            format!("Show Restored Entries in {}", offer.name)
        };
        Some(
            div()
                .flex()
                .justify_end()
                .px_5()
                .py_1()
                .child(
                    div()
                        .id("show-restored")
                        .debug_selector(|| "show-restored".into())
                        .role(Role::Button)
                        .aria_label(label)
                        .tab_index(0)
                        .focus_visible(move |s| s.border_2().border_color(rgb(p.accent)))
                        .cursor_pointer()
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .text_size(p.small())
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(p.accent))
                        .hover(move |s| s.bg(rgb(p.rail)))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.show_restored(window, cx);
                        }))
                        .child("Show Restored Entries"),
                )
                .into_any_element(),
        )
    }

    /// The Playlist that Play Next and Play Last add to; empty until core has said.
    pub(super) fn target_playlist(&self) -> String {
        self.queue.target.snapshot.playlist_id.clone()
    }

    /// Beside All Episodes, Downloads, a View or a Podcast with no Episode open.
    pub(super) fn target_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.colors;
        let lane = &self.queue.target;
        let s = &lane.snapshot;
        let picker = self.queue.picker;
        let header = div()
            .flex()
            .items_end()
            .justify_between()
            .gap_2()
            .px_4()
            .pt_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(11. * p.zoom))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(p.secondary))
                            .child("UP NEXT IN"),
                    )
                    .child({
                        let id = s.playlist_id.clone();
                        div()
                            .id("queue-target-name")
                            .role(Role::Link)
                            .aria_label(format!("Open {}", s.name))
                            .tab_index(0)
                            .cursor_pointer()
                            .truncate()
                            .text_size(px(20. * p.zoom))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(p.ink))
                            .hover(|st| st.underline())
                            .on_click(move |_, _, _| post("browse", "playlist", &id, 0.))
                            .child(s.name.clone())
                    }),
            )
            .child(
                p.button_with("queue-switch", if picker { "Done" } else { "Switch" })
                    .debug_selector(|| "queue-switch".into())
                    .aria_label("Switch the Playlist Play Next and Play Last add to")
                    .aria_expanded(picker)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.queue.picker = !this.queue.picker;
                        cx.notify();
                    })),
            );
        let body = if picker {
            self.queue_picker(cx).into_any_element()
        } else {
            self.lane_body(TARGET, cx)
        };
        div()
            .id("queue-target")
            .role(Role::Complementary)
            .aria_label(format!("Up next in {}", s.name))
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .bg(rgb(p.bg))
            .child(header)
            .child(body)
            .into_any_element()
    }

    /// Up next in the playing Playlist, for Now Playing.
    pub(super) fn up_next(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.colors;
        let s = &self.queue.playing.snapshot;
        div()
            .id("queue-playing")
            .role(Role::Region)
            .aria_label(format!("Up next in {}", s.name))
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap_2()
                    .px_4()
                    .pt_3()
                    .child(
                        div()
                            .id("queue-playing-heading")
                            .role(Role::Heading)
                            .text_size(px(15. * p.zoom))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(p.ink))
                            .child("Up next"),
                    )
                    .child(p.sub(s.name.clone())),
            )
            .child(self.lane_body(PLAYING, cx))
            .into_any_element()
    }

    fn queue_picker(&self, cx: &mut Context<Self>) -> Div {
        let p = self.colors;
        let s = &self.queue.target.snapshot;
        let mut list = div()
            .id("queue-picker")
            .role(Role::RadioGroup)
            .aria_label("Play Next and Play Last add to")
            .flex()
            .flex_col()
            .gap_1()
            .px_3()
            .pt_3()
            .overflow_y_scroll();
        for (i, pl) in s.playlists.iter().enumerate() {
            let selected = pl.id == s.playlist_id;
            let id = pl.id.clone();
            let detail = match (pl.active, pl.count) {
                (true, 1) => "Active · 1 Entry".to_string(),
                (true, n) => format!("Active · {n} Entries"),
                (false, 1) => "1 Entry".to_string(),
                (false, n) => format!("{n} Entries"),
            };
            list = list.child(
                div()
                    .id(("queue-pick", i))
                    .debug_selector(move || format!("queue-pick-{i}"))
                    .role(Role::RadioButton)
                    .aria_label(pl.name.clone())
                    .aria_toggled(if selected {
                        Toggled::True
                    } else {
                        Toggled::False
                    })
                    .tab_index(0)
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1p5()
                    .rounded_md()
                    .when(selected, |d| d.bg(rgb(p.tint)))
                    .hover(move |d| d.bg(rgb(p.rule)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        post("target", &id, "", 0.);
                        this.queue.picker = false;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(14.))
                            .flex_none()
                            .text_color(rgb(p.accent))
                            .child(if selected { "✓" } else { "" }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(14. * p.zoom))
                                    .text_color(rgb(p.ink))
                                    .child(pl.name.clone()),
                            )
                            .child(p.sub(detail)),
                    ),
            );
        }
        if s.chosen {
            list = list.child(
                p.button_with("queue-follow", "Use the Active Playlist")
                    .mt_2()
                    .on_click(cx.listener(|this, _, _, cx| {
                        post("target", "", "", 0.);
                        this.queue.picker = false;
                        cx.notify();
                    })),
            );
        }
        div().flex_1().min_h_0().child(list)
    }

    /// The current Entry and the virtualized upcoming Entries of one role.
    fn lane_body(&self, role: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let p = self.colors;
        let lane = self.queue.lane(role);
        let s = &lane.snapshot;
        if s.playlist_id.is_empty() {
            return div().flex_1().into_any_element();
        }
        if s.current.is_none() && s.upcoming == 0 {
            return div()
                .flex_1()
                .px_4()
                .pt_3()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .p_4()
                        .rounded_lg()
                        .border_1()
                        .border_dashed()
                        .border_color(rgb(p.rule))
                        .child(
                            div()
                                .text_size(px(14. * p.zoom))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(p.ink))
                                .child("Nothing up next"),
                        )
                        .child(
                            div()
                                .text_size(px(12. * p.zoom))
                                .text_color(rgb(p.secondary))
                                .child("Use Next or Last on an Episode to add it here."),
                        ),
                )
                .into_any_element();
        }
        let mut column = div()
            .id(SharedString::from(format!("queue-{role}-list")))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .px_2()
            .pt_3()
            .role(Role::List)
            .aria_label(format!("Up next in {}", s.name));
        if let Some(current) = &s.current {
            column = column.child(self.queue_row(p, role, None, current, cx));
        }
        if s.upcoming > 0 {
            let scroll = lane.scroll.clone();
            column = column.child(
                uniform_list(
                    SharedString::from(format!("queue-{role}")),
                    s.upcoming,
                    cx.processor(move |this, range: Range<usize>, _, cx| {
                        if range.len() > 1 {
                            let lane = this.queue.lane_mut(role);
                            let generation = lane.snapshot.generation.to_string();
                            for offset in lane.missing(range.clone()) {
                                post("queueRange", &generation, role, offset as f64);
                            }
                        }
                        range
                            .map(|i| match this.queue.lane(role).get(i) {
                                Some(entry) => this
                                    .queue_row(p, role, Some(i), entry, cx)
                                    .into_any_element(),
                                None => Self::queue_placeholder(p, i).into_any_element(),
                            })
                            .collect()
                    }),
                )
                .track_scroll(&scroll)
                .w_full()
                .min_w_0()
                .flex_1()
                .min_h_0(),
            );
        }
        column.into_any_element()
    }

    fn queue_placeholder(p: Palette, i: usize) -> Stateful<Div> {
        div()
            .id(("queue-wait", i))
            .w_full()
            .min_w_0()
            .h(px(ROW_HEIGHT * p.zoom))
            .flex()
            .items_center()
            .px_3()
            .child(p.sub("…"))
    }

    /// A round row control. A disabled one keeps its place but takes no focus or clicks;
    /// callers attach handlers only when `enabled`.
    fn small_button(
        p: Palette,
        id: &'static str,
        glyph: &'static str,
        label: String,
        enabled: bool,
    ) -> Stateful<Div> {
        let tip: SharedString = label.clone().into();
        let button = div()
            .id(id)
            .role(Role::Button)
            .aria_label(label)
            .tooltip(move |_, cx| cx.new(|_| QueueTip(tip.clone())).into());
        let button = if enabled {
            button
                .tab_index(0)
                .focus_visible(move |s| s.border_2().border_color(rgb(p.accent)))
                .cursor_pointer()
                .hover(move |s| s.bg(rgb(p.rule)).text_color(rgb(p.ink)))
        } else {
            button.aria_description("Unavailable").opacity(0.4)
        };
        button
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(30.))
            .rounded_full()
            .text_size(px(13. * p.zoom))
            .text_color(rgb(p.secondary))
            .child(glyph)
    }

    /// One Up next row; `index` is `None` for the Entry at the Cursor.
    // Virtual rows render after the drawer has restored the window palette.
    // Capture the same palette used for the lane heading and current Entry.
    fn queue_row(
        &self,
        p: Palette,
        role: &'static str,
        index: Option<usize>,
        entry: &QueueEntry,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let lane = self.queue.lane(role);
        let s = &lane.snapshot;
        let playlist = s.playlist_id.clone();
        let is_player = self.player.id == entry.id && self.player.key == playlist;
        let live = is_player && self.plays();
        let position = if is_player {
            self.player.position
        } else {
            entry.position
        };
        let time = time_label(
            entry.duration,
            position,
            is_player && self.player.position_approximate,
        );
        let title = entry.title.clone();
        let tag = index.map_or_else(|| "now".to_string(), |i| i.to_string());
        let row_id: ElementId = match index {
            Some(i) => (SharedString::from(format!("queue-{role}-row")), i).into(),
            None => SharedString::from(format!("queue-{role}-now")).into(),
        };
        let editable = self.can_edit();
        let play = {
            let (episode, playlist) = (entry.id.clone(), playlist.clone());
            Self::small_button(
                p,
                "play",
                if live { "❚❚" } else { "▶" },
                if live {
                    format!("Pause {title}")
                } else {
                    format!("Play {title} from here")
                },
                true,
            )
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                if live {
                    post("toggle", "", "", 0.);
                } else {
                    post("play", &episode, &playlist, 0.);
                }
            })
        };
        let text = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .when(index.is_none(), |d| {
                d.child(
                    div()
                        .text_size(px(11. * p.zoom))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.accent))
                        .child(if s.active { "NOW" } else { "RESUME" }),
                )
            })
            .child(
                div()
                    .truncate()
                    .text_size(px(14. * p.zoom))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(if entry.available { p.ink } else { p.secondary }))
                    .child(title.clone()),
            )
            .when(!time.is_empty(), |d| d.child(p.sub(time)));
        // Beside a browsed list, a plain click opens the Episode there (web Target panel).
        let text = if role == TARGET {
            let (open, from) = (entry.clone(), playlist.clone());
            let tag = tag.clone();
            text.id("open")
                .debug_selector(move || format!("queue-{role}-open-{tag}"))
                .role(Role::Link)
                .aria_label(format!("Open {title}"))
                .tab_index(0)
                .focus_visible(move |s| s.border_2().border_color(rgb(p.accent)))
                .cursor_pointer()
                .rounded_md()
                .hover(|s| s.underline())
                .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                    let m = e.modifiers();
                    if m.platform || m.control || m.shift || m.alt {
                        return;
                    }
                    cx.stop_propagation();
                    this.open_entry(&open, &from);
                    cx.notify();
                }))
                .into_any_element()
        } else {
            text.into_any_element()
        };
        let mut row = div()
            .id(row_id)
            .debug_selector(move || format!("queue-{role}-row-{tag}"))
            .role(Role::ListItem)
            .aria_label(if index.is_none() {
                format!("Now: {title}")
            } else {
                title.clone()
            })
            .w_full()
            .min_w_0()
            .h(px(ROW_HEIGHT * p.zoom))
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .px_1()
            .rounded_lg()
            .when(index.is_none(), |d| d.bg(rgb(p.tint)))
            .when(index.is_some(), |d| d.hover(move |d| d.bg(rgb(p.rail))));
        if let Some(i) = index {
            let drag = QueueDrag {
                playlist: playlist.clone(),
                episode: entry.id.clone(),
                title: title.clone(),
                index: i,
            };
            let (episode, pl) = (entry.id.clone(), playlist.clone());
            let handle = Self::small_button(p, "move", "⋮⋮", format!("Move {title}"), editable)
                .debug_selector(move || format!("queue-{role}-move-{i}"))
                .when(editable, |d| {
                    d.aria_description("Up and down arrows move it one place")
                        .cursor_grab()
                        .on_key_down(move |e: &KeyDownEvent, _, cx| {
                            let delta = match e.keystroke.key.as_str() {
                                "up" => -1.,
                                "down" => 1.,
                                _ => return,
                            };
                            cx.stop_propagation();
                            post("queueStep", &episode, &pl, delta);
                        })
                });
            if editable {
                row = row
                    .on_drag(drag, |drag, _, _, cx| cx.new(|_| drag.clone()))
                    .drag_over::<QueueDrag>(move |st, _, _, _| {
                        st.border_t_2().border_color(rgb(p.accent))
                    })
                    .on_drop(cx.listener(move |this, drag: &QueueDrag, _, _| {
                        let lane = this.queue.lane(role);
                        if !this.can_edit() || drag.playlist != lane.snapshot.playlist_id {
                            return;
                        }
                        let after =
                            drop_after(drag.index, i, |k| lane.get(k).map(|e| e.id.clone()));
                        if let Some(after) = after {
                            post(
                                "queueMove",
                                &drag.episode,
                                &move_payload(&drag.playlist, &after),
                                0.,
                            );
                        }
                    }));
            }
            row = row.child(handle);
        } else if editable {
            let current = playlist.clone();
            row = row
                .drag_over::<QueueDrag>(move |st, _, _, _| {
                    st.border_b_2().border_color(rgb(p.accent))
                })
                .on_drop(move |drag: &QueueDrag, _, _| {
                    if drag.index > 0 && drag.playlist == current {
                        post(
                            "queueMove",
                            &drag.episode,
                            &move_payload(&drag.playlist, ""),
                            0.,
                        );
                    }
                });
        }
        row = row
            .child(self.cover(&entry.podcast, &entry.art, 36.))
            .child(text)
            .child(play);
        if let Some(i) = index {
            let (can_up, can_down) = step_allowed(editable, i, s.upcoming);
            let up = {
                let (episode, pl) = (entry.id.clone(), playlist.clone());
                Self::small_button(p, "up", "↑", format!("Move {title} up"), can_up)
                    .debug_selector(move || format!("queue-{role}-up-{i}"))
                    .when(can_up, |d| {
                        d.on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            post("queueStep", &episode, &pl, -1.);
                        })
                    })
            };
            let down = {
                let (episode, pl) = (entry.id.clone(), playlist.clone());
                Self::small_button(p, "down", "↓", format!("Move {title} down"), can_down)
                    .debug_selector(move || format!("queue-{role}-down-{i}"))
                    .when(can_down, |d| {
                        d.on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            post("queueStep", &episode, &pl, 1.);
                        })
                    })
            };
            let remove = {
                let (episode, pl) = (entry.id.clone(), playlist.clone());
                Self::small_button(
                    p,
                    "remove",
                    "×",
                    format!("Remove {title} from {}", s.name),
                    editable,
                )
                .debug_selector(move || format!("queue-{role}-remove-{i}"))
                .when(editable, |d| {
                    d.on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        post("remove", &episode, &pl, 0.);
                    })
                })
            };
            row = row.child(up).child(down).child(remove);
        }
        row
    }

    /// The Listening Timeline of the open Playlist.
    pub(super) fn timeline(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.colors;
        let key = self.library.key.clone();
        let t = &self.queue.timeline;
        if t.playlist_id != key && !key.is_empty() {
            let mut asked = self.queue.requested.borrow_mut();
            if *asked != key {
                post("timeline", &key, "", 0.);
                *asked = key.clone();
            }
        }
        let column = div().flex().flex_col().flex_1().size_full().min_h_0();
        if t.playlist_id != key {
            return column.into_any_element();
        }
        let intro = div()
            .px_5()
            .pt_3()
            .pb_4()
            .max_w(px(640.))
            .text_size(px(12. * p.zoom))
            .text_color(rgb(p.secondary))
            .child(format!(
                "What {} played, and your own changes to it, kept for 30 days. Rewind takes \
                 playback back to a moment; Entries you added or moved since, and Episodes \
                 you marked Played yourself, stay as they are.",
                t.name
            ));
        if t.rows.is_empty() {
            return column
                .child(
                    div().px_5().pt_4().child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .p_4()
                            .rounded_lg()
                            .border_1()
                            .border_dashed()
                            .border_color(rgb(p.rule))
                            .child(
                                div()
                                    .text_size(px(14. * p.zoom))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(p.ink))
                                    .child("Nothing played yet"),
                            )
                            .child(div().text_size(px(12. * p.zoom)).text_color(rgb(p.secondary)).child(
                                "What this Playlist plays is kept here for 30 days, so you can go \
                                 back to any moment.",
                            )),
                    ),
                )
                .into_any_element();
        }
        column
            .child(intro)
            .child(
                div()
                    .id("queue-timeline-list")
                    .role(Role::List)
                    .aria_label(format!("Listening Timeline of {}", t.name))
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .px_3()
                    .child(
                        uniform_list(
                            "queue-timeline",
                            t.rows.len(),
                            cx.processor(|this, range: Range<usize>, _, _| {
                                range
                                    .filter_map(|i| {
                                        this.queue
                                            .timeline
                                            .rows
                                            .get(i)
                                            .map(|row| this.timeline_row(i, row))
                                    })
                                    .collect()
                            }),
                        )
                        .track_scroll(&self.queue.timeline_scroll)
                        .flex_1()
                        .min_h_0(),
                    ),
            )
            .into_any_element()
    }

    fn timeline_row(&self, i: usize, row: &TimelineRow) -> AnyElement {
        let p = self.colors;
        if row.kind == "day" {
            return div()
                .id(("queue-day", i))
                .role(Role::Heading)
                .h(px(TIMELINE_ROW_HEIGHT * p.zoom))
                .flex()
                .items_end()
                .px_2()
                .pb_1()
                .text_size(px(11. * p.zoom))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(p.secondary))
                .child(row.label.to_uppercase())
                .into_any_element();
        }
        let (main, sub) = timeline_words(row);
        let editable = self.can_edit();
        let playlist = self.queue.timeline.playlist_id.clone();
        let at = row.at;
        let glyph_color = if row.kind == "finished" {
            p.accent
        } else {
            p.secondary
        };
        div()
            .id(("queue-moment", i))
            .role(Role::ListItem)
            .aria_label(format!("{}, {main}", row.label))
            .h(px(TIMELINE_ROW_HEIGHT * p.zoom))
            .flex()
            .items_center()
            .gap_3()
            .px_2()
            .border_b_1()
            .border_color(rgb(p.rule))
            .child(
                div()
                    .w(px(44. * p.zoom))
                    .flex_none()
                    .text_size(px(12. * p.zoom))
                    .text_color(rgb(p.secondary))
                    .child(row.label.clone()),
            )
            .child(
                div()
                    .w(px(16.))
                    .flex_none()
                    .text_color(rgb(glyph_color))
                    .child(timeline_glyph(&row.kind)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(14. * p.zoom))
                            .text_color(rgb(p.ink))
                            .child(main),
                    )
                    .when(!sub.is_empty(), |d| d.child(p.sub(sub))),
            )
            .child(
                p.button_with("rewind", "↺ Rewind to here")
                    .debug_selector(move || format!("queue-rewind-{i}"))
                    .aria_label(format!("Rewind to here: {}, {}", row.label, row.title))
                    .when(!editable, |d| {
                        d.opacity(0.4).aria_description("Unavailable")
                    })
                    .when(editable, |d| {
                        d.on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            post("previewRewind", &playlist, "", at as f64);
                        })
                    }),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    fn entry(id: &str) -> QueueEntry {
        QueueEntry {
            id: id.into(),
            title: id.into(),
            available: true,
            ..Default::default()
        }
    }

    fn snapshot(generation: u64, upcoming: usize, rows: usize) -> QueueSnapshot {
        QueueSnapshot {
            role: TARGET.into(),
            generation,
            playlist_id: "p".into(),
            upcoming,
            block: 4,
            rows: (0..rows).map(|i| entry(&format!("e{i}"))).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn lane_pages_blocks_and_ignores_stale_rows() {
        let mut lane = Lane::default();
        lane.accept(snapshot(1, 10, 4));
        assert_eq!(lane.get(3).map(|e| e.id.as_str()), Some("e3"));
        assert!(lane.get(4).is_none());
        assert_eq!(lane.missing(2..9), vec![4, 8]);
        // Asked once: a second pass while pending asks for nothing.
        assert!(lane.missing(2..9).is_empty());
        assert!(!lane.accept_rows(0, 4, vec![entry("x")]));
        assert!(lane.accept_rows(1, 4, (4..8).map(|i| entry(&format!("e{i}"))).collect()));
        assert_eq!(lane.get(5).map(|e| e.id.as_str()), Some("e5"));
        // A new snapshot drops what was fetched for the old one.
        lane.accept(snapshot(2, 10, 4));
        assert!(lane.get(5).is_none());
        assert!(!lane.accept_rows(1, 8, vec![entry("old")]));
    }

    #[test]
    fn lane_cache_stays_bounded_far_from_the_viewport() {
        let mut lane = Lane::default();
        lane.accept(snapshot(1, 1000, 4));
        for offset in lane.missing(400..404) {
            lane.accept_rows(1, offset, vec![entry("far")]);
        }
        assert!(lane.get(400).is_some());
        let _ = lane.missing(0..4);
        assert!(lane.get(400).is_none());
        assert!(lane.get(0).is_some());
    }

    #[test]
    fn drop_takes_the_place_of_the_target_row() {
        let ids = ["a", "b", "c", "d"];
        let id_at = |k: usize| ids.get(k).map(|s| s.to_string());
        assert_eq!(drop_after(0, 2, id_at), Some("c".into()));
        assert_eq!(drop_after(3, 1, id_at), Some("a".into()));
        assert_eq!(drop_after(2, 0, id_at), Some(String::new()));
        assert_eq!(drop_after(1, 1, id_at), None);
    }

    #[test]
    fn steps_stop_at_the_ends_and_when_edits_are_refused() {
        assert_eq!(step_allowed(true, 0, 3), (false, true));
        assert_eq!(step_allowed(true, 1, 3), (true, true));
        assert_eq!(step_allowed(true, 2, 3), (true, false));
        assert_eq!(step_allowed(true, 0, 1), (false, false));
        assert_eq!(step_allowed(false, 1, 3), (false, false));
    }

    #[test]
    fn the_offer_prefers_the_playlist_on_screen_and_skips_deleted_ones() {
        let r = |id: &str| RestoredEntries {
            playlist_id: id.into(),
            name: id.into(),
            episode_ids: vec!["e".into()],
        };
        let offer = vec![r("a"), r("b"), r("gone")];
        let exists = |id: &str| id != "gone";
        let pick = |here| offered(&offer, here, exists).map(|o| o.playlist_id.clone());
        assert_eq!(pick(Some("b")), Some("b".into()));
        assert_eq!(pick(None), Some("a".into()));
        assert_eq!(pick(Some("gone")), Some("a".into()));
        let only_gone = vec![r("gone")];
        assert!(offered(&only_gone, None, exists).is_none());
        assert!(offered(&[], None, exists).is_none());
    }

    #[test]
    fn labels_read_like_the_web() {
        assert_eq!(time_label(3600., 0., false), "1 h");
        assert_eq!(time_label(3900., 0., false), "1 h 5 min");
        assert_eq!(time_label(600., 60., false), "9:00 left");
        assert_eq!(time_label(600., 60., true), "~9:00 left");
        assert_eq!(time_label(0., 10., false), "");
        let mut row = TimelineRow {
            kind: "listened".into(),
            title: "Ep".into(),
            from: 60.,
            to: 60.4,
            ..Default::default()
        };
        assert_eq!(timeline_words(&row).1, "At 1:00 in the Episode");
        row.to = 300.;
        row.end_label = "14:05".into();
        assert_eq!(
            timeline_words(&row),
            (
                "Listened to Ep".into(),
                "1:00 to 5:00 in the Episode · until 14:05".into()
            )
        );
        row.kind = "markedPlayed".into();
        assert_eq!(timeline_words(&row).0, "You marked Ep Played");
        let preview = RewindPreview {
            cursor_title: "A".into(),
            position: 90.,
            unplayed: vec!["A".into()],
            changes: true,
            ..Default::default()
        };
        let detail = rewind_detail(&preview);
        assert!(detail.starts_with("Back to A at 1:30."));
        assert!(detail.contains("Unplayed again: A."));
        assert!(!detail.contains("Back in the Playlist") && !detail.contains("another Device"));
        let unverified = RewindPreview {
            unverified: true,
            ..preview
        };
        assert!(rewind_detail(&unverified).contains("another Device"));
        assert_eq!(
            move_payload("p", ""),
            serde_json::json!({"playlist": "p", "after": null}).to_string()
        );
    }
}

/// Headless checks of the Up next, Timeline and Show Restored Entries interactions with
/// real mouse and keyboard input on GPUI's test platform. Commands are read back from
/// `post`; core's side of them is covered by `packages/core/tests/session_queue.rs`.
// GPUI only records debug_selector bounds when debug assertions are enabled.
#[cfg(all(test, feature = "capture", debug_assertions))]
mod interaction {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
    use super::*;
    use core::prelude::v1::test;

    pub(super) fn entry(i: usize) -> QueueEntry {
        QueueEntry {
            id: format!("e{i}"),
            title: format!("Entry {i}"),
            podcast: "Fixture Podcast".into(),
            duration: 1800.,
            available: true,
            ..Default::default()
        }
    }

    pub(super) fn row(i: usize) -> session::Episode {
        session::Episode {
            id: format!("r{i}"),
            title: format!("Row {i}"),
            podcast: "Fixture Podcast".into(),
            ..Default::default()
        }
    }

    pub(super) fn library(scope: &str, key: &str, selection: usize, editable: bool) -> Library {
        Library {
            revision: 1,
            generation: 1,
            block: 64,
            selection,
            items: vec![podlist_core::session::Item {
                scope: "playlist".into(),
                key: "p".into(),
                name: "Commute".into(),
                count: 4,
                active: true,
            }],
            rows: (0..3).map(row).collect(),
            scope: scope.into(),
            key: key.into(),
            title: "Fixture".into(),
            source: "Fixture Library".into(),
            total: 3,
            editable,
            ..Default::default()
        }
    }

    pub(super) fn target() -> QueueSnapshot {
        QueueSnapshot {
            role: TARGET.into(),
            generation: 1,
            playlist_id: "p".into(),
            name: "Commute".into(),
            active: true,
            playlists: vec![
                podlist_core::session::QueuePlaylist {
                    id: "p".into(),
                    name: "Commute".into(),
                    count: 4,
                    active: true,
                },
                podlist_core::session::QueuePlaylist {
                    id: "q".into(),
                    name: "Later".into(),
                    count: 0,
                    active: false,
                },
            ],
            current: Some(entry(0)),
            upcoming: 3,
            block: 64,
            rows: (1..4).map(entry).collect(),
            ..Default::default()
        }
    }

    pub(super) fn sent() -> Vec<(String, String, String, f64)> {
        SENT.with(|s| std::mem::take(&mut *s.borrow_mut()))
    }

    pub(super) struct Ui {
        pub(super) cx: VisualTestContext,
        pub(super) events: async_channel::Sender<Event>,
        pub(super) window: WindowHandle<Client>,
    }

    impl Ui {
        pub(super) fn new(cx: &mut TestAppContext) -> Self {
            let (events, rx) = async_channel::unbounded();
            let window = cx.add_window(|window, cx| Client::new(rx, window, cx));
            let cx = VisualTestContext::from_window(window.into(), cx);
            let mut ui = Self { cx, events, window };
            ui.event(Event::Library(library("all", "", 0, true)));
            ui.event(Event::Queue(target()));
            sent();
            ui
        }

        pub(super) fn event(&mut self, event: Event) {
            self.events.try_send(event).unwrap();
            self.frame();
        }

        pub(super) fn frame(&mut self) {
            self.cx.run_until_parked();
            self.cx.update(|window, cx| window.draw(cx).clear(cx));
            self.cx.run_until_parked();
        }

        pub(super) fn read<R>(&mut self, f: impl FnOnce(&Client) -> R) -> R {
            self.window
                .read_with(&self.cx, |c, _| f(c))
                .expect("window is open")
        }

        pub(super) fn update(&mut self, f: impl FnOnce(&mut Client)) {
            self.window
                .update(&mut self.cx, |c, _, cx| {
                    f(c);
                    cx.notify();
                })
                .expect("window is open");
            self.frame();
        }

        pub(super) fn centre(&mut self, selector: &'static str) -> Point<Pixels> {
            self.cx
                .debug_bounds(selector)
                .unwrap_or_else(|| panic!("{selector} is laid out"))
                .center()
        }

        pub(super) fn click(&mut self, selector: &'static str) {
            let at = self.centre(selector);
            self.cx.simulate_click(at, Modifiers::default());
            self.frame();
        }
    }

    #[gpui::test]
    fn opening_an_entry_keeps_the_browsed_list(cx: &mut TestAppContext) {
        let mut ui = Ui::new(cx);
        assert!(ui.cx.debug_bounds("queue-target-row-now").is_some());
        let selected = ui.read(|c| c.selected);

        // A modified click is left alone; a plain one opens the Entry beside the list.
        let at = ui.centre("queue-target-open-1");
        ui.cx.simulate_click(at, Modifiers::command());
        ui.frame();
        assert!(sent().is_empty());
        ui.click("queue-target-open-1");
        assert_eq!(
            sent(),
            vec![("inspect".into(), "e2".into(), "p".into(), 0.)]
        );
        ui.read(|c| {
            assert!(c.opened);
            assert_eq!(c.selected, selected, "the list keeps its selection");
            assert_eq!(c.shown().map(|e| e.title.as_str()), Some("Entry 2"));
        });
        // The target panel gave way to the Episode panel.
        assert!(ui.cx.debug_bounds("queue-target-open-1").is_none());

        // Core's full Episode and its notes replace the placeholder; the list's notes don't.
        ui.event(Event::Inspected(session::Episode {
            id: "e2".into(),
            title: "Entry 2".into(),
            date: "21 Dec 2026".into(),
            starred: true,
            ..Default::default()
        }));
        ui.event(Event::Notes {
            id: "e2".into(),
            notes: "Entry notes".into(),
        });
        ui.event(Event::Notes {
            id: "r0".into(),
            notes: "Row notes".into(),
        });
        ui.read(|c| {
            assert!(
                c.shown()
                    .is_some_and(|e| e.starred && e.date == "21 Dec 2026")
            );
            assert_eq!(c.shown_notes(), "Entry notes");
        });

        // Choosing a row of the list takes the panel back and closes the Entry in core.
        let window = ui.window;
        window
            .update(&mut ui.cx, |c, _, cx| c.select(1, cx))
            .unwrap();
        ui.frame();
        assert_eq!(sent(), vec![("inspect".into(), "".into(), "".into(), 0.)]);
        ui.read(|c| {
            assert!(c.inspected().is_none());
            assert_eq!(c.shown().map(|e| e.id.as_str()), Some("r1"));
        });
    }

    #[gpui::test]
    fn reorder_remove_and_switch_from_the_target_panel(cx: &mut TestAppContext) {
        let mut ui = Ui::new(cx);

        // Arrow keys on the focused handle move it one place.
        ui.click("queue-target-move-1");
        ui.cx.simulate_keystrokes("down");
        ui.frame();
        ui.cx.simulate_keystrokes("up");
        ui.frame();
        assert_eq!(
            sent(),
            vec![
                ("queueStep".into(), "e2".into(), "p".into(), 1.),
                ("queueStep".into(), "e2".into(), "p".into(), -1.),
            ]
        );

        // The first row cannot go up and the last cannot go down.
        ui.click("queue-target-up-0");
        ui.click("queue-target-down-2");
        assert!(sent().is_empty());
        ui.click("queue-target-down-0");
        ui.click("queue-target-remove-2");
        assert_eq!(
            sent(),
            vec![
                ("queueStep".into(), "e1".into(), "p".into(), 1.),
                ("remove".into(), "e3".into(), "p".into(), 0.),
            ]
        );

        // Dragging the last row onto the first takes its place: first in Up next.
        let from = ui.centre("queue-target-move-2");
        let to = ui.centre("queue-target-row-0");
        ui.cx
            .simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        ui.cx
            .simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::default());
        ui.frame();
        ui.cx
            .simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        ui.frame();
        assert_eq!(
            sent(),
            vec![("queueMove".into(), "e3".into(), move_payload("p", ""), 0.)]
        );

        // Switch lists the Playlists as radio buttons; choosing one closes the picker.
        ui.click("queue-switch");
        assert!(ui.read(|c| c.queue.picker));
        ui.click("queue-pick-1");
        assert_eq!(sent(), vec![("target".into(), "q".into(), "".into(), 0.)]);
        assert!(!ui.read(|c| c.queue.picker));
    }

    #[gpui::test]
    fn refused_edits_disable_reordering_removal_and_rewind(cx: &mut TestAppContext) {
        let mut ui = Ui::new(cx);
        ui.event(Event::Library(library("all", "", 0, false)));
        ui.click("queue-target-move-1");
        ui.cx.simulate_keystrokes("down");
        ui.frame();
        ui.click("queue-target-up-1");
        ui.click("queue-target-remove-1");
        let from = ui.centre("queue-target-row-2");
        let to = ui.centre("queue-target-row-0");
        ui.cx
            .simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        ui.cx
            .simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::default());
        ui.frame();
        ui.cx
            .simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        ui.frame();
        assert!(sent().is_empty(), "nothing is sent while edits are refused");
        // Playing and opening still work.
        ui.click("queue-target-open-1");
        assert_eq!(sent()[0].0, "inspect");

        // The Timeline's Rewind to here follows the same rule.
        let timeline = TimelineSnapshot {
            playlist_id: "p".into(),
            name: "Commute".into(),
            rows: vec![
                TimelineRow {
                    kind: "day".into(),
                    label: "Today".into(),
                    ..Default::default()
                },
                TimelineRow {
                    kind: "listened".into(),
                    episode_id: "e1".into(),
                    title: "Entry 1".into(),
                    at: 1_000,
                    label: "09:00".into(),
                    ..Default::default()
                },
            ],
        };
        ui.event(Event::Library(library("playlist", "p", 0, false)));
        ui.event(Event::Timeline(timeline));
        ui.update(|c| c.timeline_tab = true);
        sent();
        ui.click("queue-rewind-1");
        assert!(sent().is_empty());
        ui.event(Event::Library(library("playlist", "p", 0, true)));
        ui.update(|c| c.timeline_tab = true);
        ui.click("queue-rewind-1");
        assert_eq!(
            sent(),
            vec![("previewRewind".into(), "p".into(), "".into(), 1_000.)]
        );
    }

    #[gpui::test]
    fn composition_replaces_utf16_ranges_in_the_active_field(cx: &mut TestAppContext) {
        use gpui::EntityInputHandler;
        let mut ui = Ui::new(cx);
        ui.cx.simulate_accessibility_activation();
        ui.update(|c| c.begin_edit("search", "🎧"));
        ui.window
            .update(&mut ui.cx, |c, w, cx| {
                c.replace_and_mark_text_in_range(Some(2..2), "とうきょう", Some(5..5), w, cx);
                assert_eq!(c.marked_text_range(w, cx), Some(2..7));
                c.replace_text_in_range(None, "東京", w, cx);
                assert_eq!(c.marked_text_range(w, cx), None);
                c.replace_and_mark_text_in_range(None, "pin", Some(3..3), w, cx);
                c.replace_text_in_range(None, "拼", w, cx);
                c.replace_and_mark_text_in_range(None, "´", Some(1..1), w, cx);
                c.replace_text_in_range(None, "é", w, cx);
                assert_eq!(c.field_value("search"), "🎧東京拼é");
                assert_eq!(c.selected_text_range(false, w, cx).unwrap().range, 6..6);
            })
            .unwrap();
    }

    #[gpui::test]
    fn edit_menu_routes_to_the_active_text_field(cx: &mut TestAppContext) {
        let mut ui = Ui::new(cx);
        ui.update(|c| c.begin_edit("search", "Café 東京"));
        ui.cx.dispatch_action(crate::menus::SelectText);
        ui.cx.dispatch_action(crate::menus::CutText);
        ui.frame();
        assert_eq!(ui.read(|c| c.field_value("search")), "");
        ui.cx.dispatch_action(crate::menus::UndoText);
        ui.frame();
        assert_eq!(ui.read(|c| c.field_value("search")), "Café 東京");
        ui.cx.dispatch_action(crate::menus::RedoText);
        ui.cx.dispatch_action(crate::menus::PasteText);
        ui.frame();
        assert_eq!(ui.read(|c| c.field_value("search")), "Café 東京");
    }

    #[gpui::test]
    fn show_restored_entries(cx: &mut TestAppContext) {
        let mut ui = Ui::new(cx);
        let restored = |ids: &[&str]| Event::Restored {
            entries: vec![RestoredEntries {
                playlist_id: "p".into(),
                name: "Commute".into(),
                episode_ids: ids.iter().map(|s| s.to_string()).collect(),
            }],
        };

        ui.cx.simulate_accessibility_activation();
        ui.event(restored(&["e2"]));
        assert!(ui.read(|c| c.can_show_restored(&c.library)));
        ui.cx.dispatch_action(crate::menus::ShowRestored);
        ui.frame();
        assert_eq!(sent(), vec![("reveal".into(), "p".into(), "e2".into(), 0.)]);
        assert!(!ui.read(|c| c.can_show_restored(&c.library)));
        // Away from the Playlist: offered under the header until chosen.
        ui.event(restored(&["e5", "e6"]));
        assert!(sent().is_empty());
        ui.click("show-restored");
        assert_eq!(
            sent(),
            vec![("reveal".into(), "p".into(), "e5\ne6".into(), 0.)]
        );
        assert!(ui.cx.debug_bounds("show-restored").is_none());
        // The Playlist arrives with the Entry selected, on its Entries tab.
        ui.update(|c| c.timeline_tab = true);
        ui.event(Event::Library(library("playlist", "p", 2, true)));
        ui.read(|c| {
            assert!(c.queue.revealing.is_none());
            assert!(!c.timeline_tab);
            assert_eq!(c.selected, Some(2));
        });

        // On the Playlist's Timeline tab it is offered; on its Entries it is shown at once.
        ui.update(|c| c.timeline_tab = true);
        assert_eq!(
            sent(),
            vec![("timeline".into(), "p".into(), String::new(), 0.)]
        );
        ui.event(restored(&["e7"]));
        assert!(sent().is_empty());
        assert!(ui.cx.debug_bounds("show-restored").is_some());
        ui.update(|c| c.timeline_tab = false);
        ui.event(restored(&["e8"]));
        assert_eq!(sent(), vec![("reveal".into(), "p".into(), "e8".into(), 0.)]);
        assert!(ui.cx.debug_bounds("show-restored").is_none());

        // An offer for a Playlist that has gone is not shown.
        ui.event(Event::Library(library("all", "", 0, true)));
        ui.event(Event::Restored {
            entries: vec![RestoredEntries {
                playlist_id: "gone".into(),
                name: "Gone".into(),
                episode_ids: vec!["e1".into()],
            }],
        });
        assert!(ui.cx.debug_bounds("show-restored").is_none());
    }
}

/// The AccessKit tree for the same interactions.
#[cfg(all(test, feature = "capture", debug_assertions))]
#[path = "a11y_checks.rs"]
mod a11y_checks;
