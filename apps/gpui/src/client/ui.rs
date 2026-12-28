//! Main window layout following the wide web layout (`packages/web`): a 225 px
//! sidebar with uppercase sections, the list column with its pane toggles, a
//! right panel for the target Playlist or the open Episode, and the floating
//! dark player bar. Colours are the web tokens from `packages/web/src/index.css`.

use super::assets::icon;
use super::*;

pub const SIDEBAR_WIDTH: f32 = 225.;
pub const PANEL_WIDTH: f32 = 400.;
/// Below this window width the right panel becomes a sheet (web `threePaneWidth`).
pub const THREE_PANE_WIDTH: f32 = 950.;
/// Below this the sidebar shows as a sheet when toggled (web `md`, 44rem).
pub const NARROW_WIDTH: f32 = 704.;

#[derive(Clone, Copy)]
pub struct Palette {
    /// Page background (`--background`).
    pub(super) bg: u32,
    /// Raised surfaces: inputs, dialogs, cards (`--card`).
    pub(super) card: u32,
    /// Quiet fills: secondary buttons and hover (`--secondary`).
    pub(super) rail: u32,
    /// Pressed fills and field borders (`--input`).
    pub(super) input: u32,
    /// Primary blue (`--primary`).
    pub(super) accent: u32,
    /// Text on primary (`--primary-foreground`).
    pub(super) on_accent: u32,
    pub(super) ink: u32,
    /// Muted text (`--muted-foreground`).
    pub(super) secondary: u32,
    pub(super) rule: u32,
    /// Selection tint (`--accent`).
    pub(super) tint: u32,
    /// Selected text on the tint (`--accent-foreground`).
    pub(super) tint_ink: u32,
    pub(super) warning: u32,
    pub(super) positive: u32,
    pub(super) star: u32,
    pub(super) progress: u32,
    pub(super) player: u32,
    pub(super) player_fg: u32,
    pub(super) player_muted: u32,
    pub(super) player_track: u32,
    pub(super) zoom: f32,
}

impl Palette {
    pub fn new(w: &Window) -> Self {
        Self::pick(w, super::prefs::Appearance::System)
    }

    pub fn pick(w: &Window, appearance: super::prefs::Appearance) -> Self {
        use super::prefs::Appearance;
        let dark = match appearance {
            Appearance::Dark => true,
            Appearance::Light => false,
            Appearance::System => matches!(
                w.appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
        };
        Self::tokens(dark)
    }

    pub fn tokens(dark: bool) -> Self {
        if dark {
            Self {
                bg: 0x202124,
                card: 0x2a2b30,
                rail: 0x32343c,
                input: 0x535663,
                accent: 0x9db1ff,
                on_accent: 0x111b36,
                ink: 0xf3f3f4,
                secondary: 0xbcbec9,
                rule: 0x494b54,
                tint: 0x333b55,
                tint_ink: 0xd5deff,
                warning: 0xff9fa1,
                positive: 0x85d5b1,
                star: 0xf0bd68,
                ..Self::LIGHT
            }
        } else {
            Self::LIGHT
        }
    }

    fn with_contrast(mut self, enabled: bool) -> Self {
        if enabled {
            let dark = self.bg != Self::LIGHT.bg;
            self.ink = if dark { 0xffffff } else { 0 };
            self.secondary = if dark { 0xe6e6ea } else { 0x333339 };
            self.rule = if dark { 0x9c9ca5 } else { 0x72727b };
            self.input = self.rule;
            self.star = if dark { 0xffdf83 } else { 0x784b00 };
            self.player_muted = 0xeeeeff;
            self.player_track = 0x536571;
        }
        self
    }

    const LIGHT: Self = Self {
        bg: 0xf6f5f2,
        card: 0xffffff,
        rail: 0xecebe6,
        input: 0xd6d3cc,
        accent: 0x2b50c8,
        on_accent: 0xffffff,
        ink: 0x17181c,
        secondary: 0x5c6070,
        rule: 0xe4e2dc,
        tint: 0xe8edfb,
        tint_ink: 0x2b50c8,
        warning: 0xb42318,
        positive: 0x1d6b45,
        star: 0xb5791a,
        progress: 0x7f9cf5,
        player: 0x1b2a33,
        player_fg: 0xffffff,
        player_muted: 0xa9b6be,
        player_track: 0x2c3d47,
        zoom: 1.,
    };

    /// Body sizes from the web scale: row 15 px, small 13 px.
    pub(super) fn row_text(self) -> Pixels {
        px(15. * self.zoom)
    }
    pub(super) fn small(self) -> Pixels {
        px(13. * self.zoom)
    }

    pub(super) fn sub(self, text: impl Into<SharedString>) -> Div {
        div()
            .text_size(self.small())
            .text_color(rgb(self.secondary))
            .truncate()
            .child(text.into())
    }

    pub(super) fn button(self, label: impl Into<SharedString>) -> Stateful<Div> {
        let label = label.into();
        self.button_with(label.clone(), label)
    }

    /// The web's secondary button: a quiet rounded-lg fill, 36 px high.
    pub(super) fn button_with(
        self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
    ) -> Stateful<Div> {
        let label = label.into();
        let input = self.input;
        self.button_base(id, label.clone())
            .hover(move |s| s.bg(rgb(input)))
            .child(label)
    }

    /// `button_with` without a hover style, for callers that set their own:
    /// GPUI panics when an element's hover is set twice.
    pub(super) fn button_plain(
        self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
    ) -> Stateful<Div> {
        let label = label.into();
        self.button_base(id, label.clone()).child(label)
    }

    fn button_base(self, id: impl Into<ElementId>, label: SharedString) -> Stateful<Div> {
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(label)
            .tab_index(0)
            .focus_visible(move |s| s.border_2().border_color(rgb(self.accent)))
            .cursor_pointer()
            .flex()
            .flex_none()
            .gap_1p5()
            .justify_center()
            .items_center()
            .rounded_lg()
            .h(px(36. * self.zoom.max(1.)))
            .px_3()
            .bg(rgb(self.rail))
            .text_color(rgb(self.ink))
            .text_size(px(14. * self.zoom))
            .font_weight(FontWeight::MEDIUM)
    }

    /// A button with a leading icon.
    pub(super) fn icon_button(
        self,
        id: impl Into<ElementId>,
        name: &'static str,
        label: impl Into<SharedString>,
    ) -> Stateful<Div> {
        let label = label.into();
        let input = self.input;
        self.button_base(id, label.clone())
            .hover(move |s| s.bg(rgb(input)))
            .child(icon(name, 16., self.ink))
            .child(label)
    }

    /// A round icon-only control with a tooltip, like the web's `size-10` buttons.
    pub(super) fn round(
        self,
        id: impl Into<ElementId>,
        name: &'static str,
        label: impl Into<SharedString>,
        side: f32,
        color: u32,
    ) -> Stateful<Div> {
        let rail = self.rail;
        self.round_base(id, name, label, side, color)
            .hover(move |s| s.bg(rgb(rail)))
    }

    /// `round` without a hover style, for surfaces with their own hover fill.
    pub(super) fn round_base(
        self,
        id: impl Into<ElementId>,
        name: &'static str,
        label: impl Into<SharedString>,
        side: f32,
        color: u32,
    ) -> Stateful<Div> {
        let label: SharedString = label.into();
        let tip = label.clone();
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(label)
            .tab_index(0)
            .focus_visible(move |s| s.border_2().border_color(rgb(self.accent)))
            .tooltip(move |_, cx| cx.new(|_| Tip(tip.clone())).into())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(side))
            .rounded_full()
            .cursor_pointer()
            .child(icon(name, (side * 0.45).round(), color))
    }

    pub(super) fn primary(self, label: impl Into<SharedString>) -> Stateful<Div> {
        let p = self;
        let label = label.into();
        self.button_plain(label.clone(), label)
            .bg(rgb(p.accent))
            .text_color(rgb(p.on_accent))
            .hover(move |s| s.bg(rgb(p.accent)).opacity(0.9))
    }

    pub(super) fn action(
        self,
        label: impl Into<SharedString>,
        action: &'static str,
        id: &str,
        value: &str,
        n: f64,
    ) -> Stateful<Div> {
        let (id, value) = (id.to_owned(), value.to_owned());
        self.button(label)
            .on_click(move |_, _, _| send(action, &id, &value, n))
    }

    /// The sidebar's uppercase section heading.
    fn heading(self, text: &'static str) -> Div {
        div()
            .flex_1()
            .text_size(px(12. * self.zoom))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(self.secondary))
            .child(text.to_uppercase())
    }
}

type DownloadAction = (&'static str, &'static str, &'static str, &'static str);

/// Icon, accessible label, caption and command.
pub(super) fn download_action(state: &str) -> DownloadAction {
    match state {
        "stored" => (
            "circle-check",
            "Remove download",
            "Remove",
            "removeDownload",
        ),
        "queued" | "transferring" => (
            "loader-circle",
            "Cancel download",
            "Cancel",
            "removeDownload",
        ),
        "failed" => ("refresh-cw", "Retry download", "Retry", "download"),
        _ => ("download", "Download", "Download", "download"),
    }
}

/// Plain tooltip view for compact controls.
pub(super) struct Tip(pub SharedString);
impl Render for Tip {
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

pub(super) fn line() -> Div {
    div().flex().items_center().gap_2().min_w_0()
}
pub(super) fn column() -> Div {
    div().flex().flex_col().min_h_0().min_w_0()
}
pub(super) fn time(seconds: f64) -> String {
    let s = seconds.max(0.) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}
/// A time that may be a guess, marked as one.
pub(super) fn marked(approximate: bool, time: String) -> String {
    if approximate {
        format!("~{time}")
    } else {
        time
    }
}
/// The web's length format: "48 min", "1 h 5 min".
pub(super) fn length(seconds: f64) -> String {
    let m = (seconds / 60.).round() as u64;
    if m >= 60 {
        if m.is_multiple_of(60) {
            format!("{} h", m / 60)
        } else {
            format!("{} h {} min", m / 60, m % 60)
        }
    } else {
        format!("{} min", m.max(1))
    }
}

/// The selection marker: a 3 px primary bar inset 3 px from the leading edge.
pub(super) fn marker(p: Palette, full_height: bool) -> Div {
    div()
        .absolute()
        .left(px(3.))
        .w(px(3.))
        .rounded_full()
        .bg(rgb(p.accent))
        .when(full_height, |s| s.top(px(8.)).bottom(px(8.)))
        .when(!full_height, |s| s.top(px(9.)).h(px(18.)))
}

impl Client {
    pub(super) fn cover(&self, name: &str, art: &str, side: f32) -> Div {
        if !art.is_empty() {
            let mut cache = self.covers.borrow_mut();
            if cache.len() >= 256 && !cache.contains_key(art) {
                cache.clear();
            }
            if let Some(image) = cache.entry(art.to_owned()).or_insert_with(|| {
                send("cover", art, "", 0.);
                None
            }) {
                return div()
                    .size(px(side))
                    .flex_none()
                    .rounded_lg()
                    .overflow_hidden()
                    .child(img(image.clone()).size_full());
            }
        }
        let colors = [0x3854aa, 0x216456, 0x7f435f, 0x7b4a31, 0x624795, 0x286389];
        let hash = name
            .bytes()
            .fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize));
        let initials = name
            .split_whitespace()
            .take(2)
            .filter_map(|s| s.chars().next())
            .collect::<String>()
            .to_uppercase();
        line()
            .justify_center()
            .size(px(side))
            .flex_none()
            .rounded_lg()
            .bg(rgb(colors[hash % colors.len()]))
            .text_color(rgb(0xffffff))
            .text_size(px(side * 0.34))
            .font_weight(FontWeight::BOLD)
            .child(initials)
    }

    pub(super) fn width(&self) -> f32 {
        self.viewport.get()
    }

    /// Whether the right panel fits beside the list (web three-pane width).
    pub(super) fn three_pane(&self) -> bool {
        self.width() >= THREE_PANE_WIDTH
    }

    pub(super) fn sidebar_fits(&self) -> bool {
        self.width() >= NARROW_WIDTH
    }

    /// Narrow windows hide the sidebar until it is shown, as the web does below `md`.
    pub(super) fn sidebar_visible(&self) -> bool {
        if self.sidebar_fits() {
            !self.sidebar_hidden
        } else {
            self.sidebar_sheet
        }
    }

    pub(super) fn toggle_sidebar(&mut self) {
        if self.sidebar_fits() {
            self.sidebar_hidden = !self.sidebar_hidden;
            self.save_prefs();
        } else {
            self.sidebar_sheet = !self.sidebar_sheet;
        }
    }

    fn nav_link(
        &self,
        id: impl Into<ElementId>,
        label: SharedString,
        selected: bool,
        trailing: Option<AnyElement>,
    ) -> Stateful<Div> {
        let p = self.colors;
        div()
            .id(id)
            .flex()
            .items_center()
            .gap_2()
            .min_w_0()
            .relative()
            .role(Role::Link)
            .aria_label(label.clone())
            .aria_selected(selected)
            .tab_index(0)
            .focus_visible(move |s| s.border_2().border_color(rgb(p.accent)))
            .justify_between()
            .min_h(px(36. * p.zoom.max(1.)))
            .px(px(10.))
            .rounded_lg()
            .cursor_pointer()
            .text_size(p.row_text())
            .hover(move |s| s.bg(rgb(p.rail)))
            .when(selected, |s| {
                s.bg(rgb(p.tint))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(marker(p, false))
            })
            .child(div().flex_1().truncate().child(label))
            .children(trailing)
    }

    fn navigation_row(&self, index: usize, cx: &mut Context<Self>) -> Div {
        let p = self.colors;
        let lib = &self.library;
        let row = column().w_full().justify_center();
        if index == 0 {
            let selected = lib.scope == "all" && lib.query.is_empty() && self.page.is_none();
            return row.child(
                self.nav_link("nav-all", "All Episodes".into(), selected, None)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.leave_page();
                        send("browse", "all", "", 0.);
                        cx.notify();
                    })),
            );
        }
        if index == 1 {
            let selected = lib.scope == "downloads" && self.page.is_none();
            return row.child(
                self.nav_link("nav-downloads", "Downloads".into(), selected, None)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.leave_page();
                        send("browse", "downloads", "", 0.);
                        cx.notify();
                    })),
            );
        }
        let section = self.sections.partition_point(|&header| header <= index) - 1;
        let scope = ["view", "playlist", "podcast"][section];
        if self.sections[section] == index {
            let (name, page, add_label) = match section {
                0 => ("Views", "views", "New View"),
                1 => ("Playlists", "playlists", "New Playlist"),
                _ => ("Podcasts", "library", "Add Podcasts"),
            };
            let add = p
                .round(
                    SharedString::from(format!("add-{page}")),
                    "plus",
                    add_label,
                    32.,
                    p.secondary,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    match section {
                        0 => this.new_view(),
                        1 => send("prompt", "create", "", 0.),
                        _ => send("subscribe", "", "", 0.),
                    }
                    cx.notify();
                }));
            return row.pt_4().child(
                div()
                    .id(SharedString::from(format!("heading-{page}")))
                    .role(Role::Heading)
                    .aria_label(name)
                    .flex()
                    .items_center()
                    .px(px(10.))
                    .min_h(px(32.))
                    .rounded_lg()
                    .cursor_pointer()
                    .when(self.page == Some(page), |s| s.bg(rgb(p.tint)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_page(page);
                        cx.notify();
                    }))
                    .child(p.heading(name))
                    .child(add),
            );
        }
        let i = index - 3 - section;
        let Some(item) = lib.items.get(i) else {
            return row;
        };
        let key = item.key.clone();
        let target = key.clone();
        let selected = self.page.is_none()
            && lib.key == key
            && (lib.scope == scope || (lib.scope == "history" && scope == "playlist"));
        // Playlists show their Entries; Podcasts their unplayed Episodes, when any.
        let trailing = (scope == "playlist" || (scope == "podcast" && item.count > 0)).then(|| {
            line()
                .gap_2()
                .flex_none()
                .when(item.active, |s| {
                    s.child(
                        div()
                            .id(SharedString::from(format!("active-{}", item.key)))
                            .role(Role::Image)
                            .aria_label("Active Playlist")
                            .size(px(8.))
                            .rounded_full()
                            .bg(rgb(p.accent)),
                    )
                })
                .child(
                    div()
                        .text_size(p.small())
                        .text_color(rgb(p.secondary))
                        .child(item.count.to_string()),
                )
                .into_any_element()
        });
        row.child(
            self.nav_link(("side", i), item.name.clone().into(), selected, trailing)
                .accessibility_id(format!("{scope}-{}", item.key))
                .when(scope == "playlist", |s| {
                    s.drag_over::<Batch>(move |s, _, _, _| {
                        s.bg(rgb(p.tint)).border_2().border_color(rgb(p.accent))
                    })
                    .on_drop(move |batch: &Batch, _, _| batch.apply("add", &target, None))
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.leave_page();
                    this.timeline_tab = false;
                    send("browse", scope, &key, 0.);
                    cx.notify();
                })),
        )
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        let lib = &self.library;
        let nav = uniform_list(
            "nav",
            lib.items.len() + 5,
            cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                range.map(|i| this.navigation_row(i, cx)).collect()
            }),
        )
        .w_full()
        .flex_1()
        .min_h_0();
        let cmd = if cfg!(target_os = "macos") {
            "⌘"
        } else {
            "Ctrl+"
        };
        let kbd = |text: String| {
            div()
                .px_1p5()
                .rounded_sm()
                .border_1()
                .border_color(rgb(p.input))
                .text_size(px(12.))
                .text_color(rgb(p.secondary))
                .child(text)
        };
        div()
            .id("sidebar")
            .flex()
            .flex_col()
            .min_h_0()
            .role(Role::Navigation)
            .aria_label("Library and lists")
            .flex_none()
            .w(px(SIDEBAR_WIDTH))
            .h_full()
            .bg(rgb(p.bg))
            .border_r_1()
            .border_color(rgb(p.rule))
            .px_3()
            .pt_5()
            .pb_2()
            .child(
                div()
                    .px(px(10.))
                    .pb_2()
                    .text_size(px(18. * p.zoom))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("PodList"),
            )
            .child(
                div()
                    .id("sidebar-search")
                    .flex()
                    .items_center()
                    .gap_2()
                    .role(Role::Button)
                    .aria_label("Search")
                    .tab_index(0)
                    .focus_visible(move |s| s.border_2().border_color(rgb(p.accent)))
                    .mb_1()
                    .min_h(px(40.))
                    .px(px(10.))
                    .rounded_lg()
                    .bg(rgb(p.rail))
                    .text_color(rgb(p.secondary))
                    .text_size(p.row_text())
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(p.input)))
                    .when(lib.scope == "all" && !lib.query.is_empty(), |s| {
                        s.bg(rgb(p.tint)).text_color(rgb(p.ink))
                    })
                    .on_click(|_, _, _| send("prompt", "search", "", 0.))
                    .child(icon("search", 16., p.secondary))
                    .child(div().flex_1().child("Search"))
                    .child(kbd(format!("{cmd}K"))),
            )
            .child(nav)
            .child(
                column()
                    .gap_0p5()
                    .pt_2()
                    .child(
                        self.nav_link(
                            "nav-trash",
                            "Trash".into(),
                            self.page == Some("trash"),
                            None,
                        )
                        .text_color(rgb(p.secondary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_page("trash");
                            cx.notify();
                        })),
                    )
                    .child(
                        div()
                            .id("sync-status")
                            .role(Role::Status)
                            .aria_label(sync_status(lib))
                            .px(px(10.))
                            .h(px(22. * p.zoom.max(1.)))
                            .flex()
                            .items_center()
                            .child(
                                p.sub(sync_status(lib))
                                    .when(!lib.error.is_empty(), |s| s.text_color(rgb(p.warning))),
                            ),
                    )
                    .child(
                        self.nav_link(
                            "nav-library",
                            "Library".into(),
                            self.page == Some("library"),
                            None,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_page("library");
                            cx.notify();
                        })),
                    )
                    .child(
                        self.nav_link("nav-stats", "Listening stats".into(), false, None)
                            .on_click(|_, _, _| send("stats", "", "", 0.)),
                    )
                    .child(
                        self.nav_link("nav-settings", "Settings".into(), false, None)
                            .on_click(|_, _, _| send("settings", "", "", 0.)),
                    )
                    .child(
                        self.nav_link(
                            "nav-shortcuts",
                            "Keyboard shortcuts".into(),
                            false,
                            Some(kbd(format!("{cmd}/")).into_any_element()),
                        )
                        .text_color(rgb(p.secondary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.shortcuts = true;
                            cx.notify();
                        })),
                    ),
            )
    }

    pub(super) fn inspector_visible(&self) -> bool {
        !self.inspector_hidden
            && self.page.is_none()
            && (self.three_pane()
                || self.opened
                || self.docked().is_some()
                || self.menu
                || self.multi.is_batch())
    }

    pub(super) fn toggle_inspector(&mut self) {
        if self.three_pane() {
            self.inspector_hidden = !self.inspector_hidden;
            self.save_prefs();
        } else if self.inspector_visible() {
            self.opened = false;
            self.menu = false;
            self.multi = Selection::default();
            self.close_dock();
        } else {
            self.inspector_hidden = false;
            self.opened = true;
        }
    }

    /// The row above the list with the sidebar and inspector toggles.
    fn pane_toggles(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        let sidebar_label = if self.sidebar_visible() {
            "Hide Sidebar"
        } else {
            "Show Sidebar"
        };
        let panel_label = if !self.inspector_visible() {
            "Show Inspector"
        } else {
            "Hide Inspector"
        };
        div()
            .id("panes")
            .flex()
            .items_center()
            .role(Role::Group)
            .aria_label("Library panes")
            .justify_between()
            .flex_none()
            .px_3()
            .py_1()
            .border_b_1()
            .border_color(rgb(p.rule))
            .child(
                p.round(
                    "toggle-sidebar",
                    "panel-left",
                    sidebar_label,
                    36.,
                    p.secondary,
                )
                .rounded_lg()
                .aria_expanded(self.sidebar_visible())
                .on_click(cx.listener(|this, _, _, cx| {
                    this.toggle_sidebar();
                    cx.notify();
                })),
            )
            .child(
                p.round(
                    "toggle-inspector",
                    "panel-right",
                    panel_label,
                    36.,
                    p.secondary,
                )
                .rounded_lg()
                .aria_expanded(self.inspector_visible())
                .on_click(cx.listener(|this, _, _, cx| {
                    this.toggle_inspector();
                    cx.notify();
                })),
            )
    }

    pub(super) fn wide_actions(&self) -> bool {
        let list_width = self.width()
            - if self.sidebar_visible() && self.sidebar_fits() {
                SIDEBAR_WIDTH
            } else {
                0.
            }
            - if !self.inspector_hidden && self.three_pane() {
                self.prefs.panel_width
            } else {
                0.
            };
        list_width
            >= (if self.playlist().is_empty() {
                620.
            } else {
                700.
            }) * self.colors.zoom.max(1.)
    }

    pub(super) fn matches_player(&self, id: &str) -> bool {
        let playlist = self.playlist();
        self.player.id == id && (playlist.is_empty() || self.player.key == playlist)
    }

    fn row(&self, i: usize, focused: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        let height = px(76. * p.zoom.max(1.));
        let Some(r) = self.ranges.get(i) else {
            let row = div()
                .id(("loading", i))
                .flex()
                .items_center()
                .w_full()
                .h(height)
                .px_6();
            return if self.ranges.failed(i) {
                row.child(
                    p.button("Retry")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.ranges.retry(i);
                            this.message.clear();
                            cx.notify();
                        })),
                )
            } else {
                row.child(
                    div()
                        .id(("skeleton", i))
                        .role(Role::Status)
                        .aria_label("Loading Episode")
                        .h(px(12.))
                        .w(px(220.))
                        .rounded_sm()
                        .bg(rgb(p.rail)),
                )
            };
        };
        let selected = if self.multi.spans.is_empty() {
            self.selected == Some(i)
                && ((self.opened && self.inspected().is_none()) || !self.playlist().is_empty())
        } else {
            self.multi.has(i)
        };
        let mut drag = self.batch();
        if !self.multi.has(i) && self.selected != Some(i) {
            drag.rows = Selection::single(i);
        }
        let is_player = self.matches_player(&r.id);
        let playing = is_player && self.plays();
        let label = format!(
            "{}, {}, {}{}{}{}",
            r.title,
            r.podcast,
            match (r.played_unknown, r.played) {
                (true, _) => "Played not synced yet",
                (_, true) => "played",
                (_, false) => "unplayed",
            },
            match (r.starred_unknown, r.starred) {
                (true, _) => ", Star not synced yet",
                (_, true) => ", starred",
                (_, false) => "",
            },
            if r.download == "stored" {
                ", downloaded"
            } else {
                ""
            },
            if playing { ", playing" } else { "" }
        );
        let episode = r.id.clone();
        let playlist = self.playlist().to_owned();
        let starred = r.starred;
        let position = if is_player {
            self.player.position
        } else {
            r.position
        };
        let duration = if is_player && self.player.duration > 0. {
            self.player.duration
        } else {
            r.duration
        };
        let show_podcast = self.library.scope != "podcast";
        let mut meta = div()
            .flex()
            .items_center()
            .gap_1()
            .min_w_0()
            .text_size(p.small())
            .text_color(rgb(p.secondary));
        if r.played {
            meta = meta.child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_0p5()
                    .text_color(rgb(p.positive))
                    .font_weight(FontWeight::MEDIUM)
                    .child(icon("check", 13., p.positive))
                    .child("Played ·"),
            );
        }
        if r.starred {
            meta = meta.child(icon("star-fill", 13., p.star));
        }
        if r.download == "stored" {
            meta = meta.child(icon("arrow-down-to-line", 13., p.ink));
        }
        let mut facts = Vec::new();
        facts.extend(not_synced(r));
        if show_podcast {
            facts.push(r.podcast.clone());
        }
        facts.push(r.date.clone());
        if position > 0. && duration > position {
            let left = format!("{} left", length(duration - position));
            let guess = is_player && self.player.position_approximate;
            facts.push(marked(guess, left));
        } else if duration > 0. {
            facts.push(length(duration));
        }
        meta = meta.child(div().truncate().child(facts.join(" · ")));
        if playing || r.cursor {
            meta = meta.child(
                div()
                    .flex_none()
                    .text_color(rgb(p.accent))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(if playing {
                        "· Now playing"
                    } else if !self.playlist().is_empty() && position > 0. {
                        "· Resume"
                    } else {
                        "· Current"
                    }),
            );
        }
        let target = if self.playlist().is_empty() {
            self.target_playlist()
        } else {
            String::new()
        };
        let (download_icon, download_name, _, download_op) = download_action(&r.download);
        let act = |n: &str,
                   icon_name: &'static str,
                   name: &'static str,
                   op: &'static str,
                   value: String,
                   num: f64,
                   color: u32| {
            let id = r.id.clone();
            p.round(
                SharedString::from(format!("{n}-{i}")),
                icon_name,
                name,
                40.,
                color,
            )
            .tab_index(-1)
            .when(self.selected == Some(i), |s| {
                let cell = match n {
                    "next" => 0,
                    "last" => 1,
                    "star" => 2,
                    "played" => 3,
                    _ => 4,
                };
                s.track_focus(&self.keys.actions[cell])
            })
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                send(op, &id, &value, num);
            })
        };
        // Too narrow for every action: keep Star and Played, as the web keeps a menu.
        let wide_actions = self.wide_actions();
        let reorder = !self.playlist().is_empty() && self.library.query.is_empty();
        let group = format!("row-{i}");
        let actions = div()
            .flex()
            .items_center()
            .gap_0p5()
            .flex_none()
            .when(!selected, |s| {
                s.opacity(0.6).group_hover(group.clone(), |s| s.opacity(1.))
            })
            .when(wide_actions, |s| {
                s.child(act(
                    "next",
                    "list-start",
                    "Play Next",
                    "add",
                    target.clone(),
                    1.,
                    p.secondary,
                ))
                .child(act(
                    "last",
                    "list-end",
                    "Play Last",
                    "add",
                    target.clone(),
                    0.,
                    p.secondary,
                ))
            })
            .child(act(
                "star",
                if r.starred { "star-fill" } else { "star" },
                if r.starred { "Unstar" } else { "Star" },
                "star",
                String::new(),
                (!r.starred) as u8 as f64,
                if r.starred { p.star } else { p.secondary },
            ))
            .child(act(
                "played",
                "check",
                if r.played {
                    "Mark Unplayed"
                } else {
                    "Mark Played"
                },
                "played",
                String::new(),
                (!r.played) as u8 as f64,
                if r.played { p.positive } else { p.secondary },
            ))
            .when(wide_actions, |s| {
                s.child(act(
                    "dl",
                    download_icon,
                    download_name,
                    download_op,
                    String::new(),
                    0.,
                    p.secondary,
                ))
            });
        let play = {
            let id = r.id.clone();
            let list = self.playlist().to_owned();
            div()
                .id(("play", i))
                .debug_selector(move || format!("episode-play-{i}"))
                .when(self.selected == Some(i), |s| {
                    s.track_focus(&self.keys.actions[5])
                })
                .focus_visible(move |s| s.border_2().border_color(rgb(p.accent)))
                .role(Role::Button)
                .aria_label(if playing { "Pause" } else { "Play" })
                .tooltip(move |_, cx| {
                    cx.new(|_| {
                        Tip(if playing {
                            "Pause".into()
                        } else {
                            "Play".into()
                        })
                    })
                    .into()
                })
                .ml_2()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(44.))
                .rounded_full()
                .cursor_pointer()
                .bg(rgb(if playing { p.accent } else { p.rail }))
                .hover(move |s| s.bg(rgb(p.input)))
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    if playing {
                        send("toggle", "", "", 0.)
                    } else {
                        send("playRow", &id, &list, 0.)
                    }
                })
                .child(icon(
                    if playing { "pause-fill" } else { "play-fill" },
                    18.,
                    if playing { p.on_accent } else { p.ink },
                ))
        };
        div()
            .id(("row", i))
            .group(group.clone())
            .flex()
            .items_center()
            .relative()
            .role(Role::ListBoxOption)
            .accessibility_id(format!("episode-{i}"))
            .aria_label(label)
            .aria_selected(selected)
            .aria_position_in_set(i + 1)
            .aria_size_of_set(self.library.total)
            .when(focused && self.selected == Some(i), |s| {
                s.aria_active_descendant()
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _, window, cx| {
                    if !this.multi.has(i) {
                        this.select(i, cx);
                    }
                    this.opened = true;
                    this.focus.focus(window, cx);
                    this.close_dock();
                    this.inspector_hidden = false;
                    this.menu = true;
                    this.expanded = false;
                    this.chooser = false;
                    cx.notify();
                }),
            )
            .on_drag(drag, |drag, _, _, cx| cx.new(|_| drag.clone()))
            .when(
                !self.playlist().is_empty() && self.library.query.is_empty(),
                |s| {
                    s.drag_over::<Batch>(move |s, _, _, _| {
                        s.border_t_2().border_color(rgb(p.accent))
                    })
                    .on_drop(move |batch: &Batch, _, _| batch.apply("move", "", Some(i)))
                },
            )
            .on_scroll(cx.listener(move |this, e: &ScrollEvent, _, cx| {
                let ScrollDelta::Pixels(d) = e.delta else {
                    return;
                };
                match e.touch_phase {
                    TouchPhase::Started => this.swipe = Some((i, 0., 0.)),
                    TouchPhase::Cancelled => {
                        this.swipe = None;
                        return;
                    }
                    _ => {}
                }
                let Some((row, x, y)) = &mut this.swipe else {
                    return;
                };
                if *row != i {
                    this.swipe = None;
                    return;
                }
                *x += f32::from(d.x);
                *y += f32::from(d.y).abs();
                if *y > 24. {
                    this.swipe = None;
                    return;
                }
                if x.abs() > 10. {
                    cx.stop_propagation();
                }
                if e.touch_phase == TouchPhase::Ended {
                    if *x > 90. {
                        send("star", &episode, "", if starred { 0. } else { 1. });
                    }
                    if *x < -90. {
                        send("playRow", &episode, &playlist, 0.);
                    }
                    this.swipe = None;
                }
            }))
            .w_full()
            .h(height)
            .px_2()
            .child(
                // The tint has rounded corners and a small inset from the list edges.
                div()
                    .flex()
                    .items_center()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .h(px(70. * p.zoom.max(1.)))
                    .gap_3()
                    .pl_4()
                    .pr_2()
                    .rounded_lg()
                    .cursor_pointer()
                    .when(selected, |s| s.bg(rgb(p.tint)).child(marker(p, true)))
                    .when(!selected, |s| s.hover(move |s| s.bg(rgb(p.rail))))
                    .when(reorder, |s| {
                        s.child(
                            div()
                                .id(("reorder-grip", i))
                                .cursor_grab()
                                .aria_label("Drag to reorder, or use Alt and the up or down arrow")
                                .text_color(rgb(p.secondary))
                                .child("⠿"),
                        )
                    })
                    .when(reorder && self.width() >= NARROW_WIDTH, |s| {
                        s.child(
                            p.sub(if r.cursor {
                                "NOW".into()
                            } else {
                                (i + 1).to_string()
                            })
                            .w(px(38. * p.zoom))
                            .flex_none()
                            .text_center()
                            .when(r.cursor, |d| {
                                d.text_color(rgb(p.accent))
                                    .font_weight(FontWeight::SEMIBOLD)
                            }),
                        )
                    })
                    .child(self.cover(&r.podcast, &r.art, 48.).relative().when(
                        !r.played && position > 0. && duration > position,
                        |s| {
                            s.child(
                                div()
                                    .absolute()
                                    .bottom_0()
                                    .left_0()
                                    .right_0()
                                    .h(px(4.))
                                    .bg(rgb(p.input))
                                    .child(
                                        div()
                                            .h_full()
                                            .bg(rgb(p.accent))
                                            .w(relative((position / duration) as f32))
                                            .debug_selector(move || {
                                                format!("episode-progress-{i}")
                                            }),
                                    ),
                            )
                        },
                    ))
                    .child(
                        column()
                            .flex_1()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_size(p.row_text())
                                    .font_weight(FontWeight::MEDIUM)
                                    .line_clamp(2)
                                    .when(r.played && !selected, |s| s.text_color(rgb(p.secondary)))
                                    .when(selected, |s| s.text_color(rgb(p.tint_ink)))
                                    .child(r.title.clone()),
                            )
                            .child(meta),
                    )
                    .child(actions)
                    .child(play),
            )
            .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                this.focus.focus(window, cx);
                let m = e.modifiers();
                this.choose(i, m.platform || m.control, m.shift, cx);
                this.opened = true;
                this.inspector_hidden = false;
                this.close_dock();
                if e.click_count() == 2
                    && let Some(row) = this.current()
                {
                    send("playRow", &row.id, this.playlist(), 0.)
                }
            }))
    }

    fn header(&self, cx: &mut Context<Self>) -> Div {
        let p = self.colors;
        let lib = &self.library;
        let count = lib.total;
        let title = if lib.scope == "all" && !lib.query.is_empty() {
            format!("Search: {}", lib.query)
        } else {
            lib.title.clone()
        };
        let mut tools = div().flex().flex_wrap().items_center().gap_2();
        let playlist = lib.items.iter().find(|i| {
            matches!(lib.scope.as_str(), "playlist" | "history")
                && i.scope == "playlist"
                && i.key == lib.key
        });
        match lib.scope.as_str() {
            "playlist" | "history" => {
                if let Some(list) = playlist {
                    if list.count > 0 {
                        let playing = self.player.key == list.key && self.plays();
                        let label = if playing {
                            "Pause"
                        } else if list.active {
                            "Play"
                        } else {
                            "Play this"
                        };
                        let key = list.key.clone();
                        tools = tools.child(
                            p.primary(label)
                                .id("playlist-play")
                                .rounded_full()
                                .on_click(move |_, _, _| send("playPlaylist", &key, "", 0.)),
                        );
                    } else if !list.active {
                        tools = tools.child(p.action("Make Active", "activate", &lib.key, "", 0.));
                    }
                }
            }
            "podcast" => {
                let key = lib.key.clone();
                tools = tools.child(
                    p.icon_button("podcast-refresh", "refresh-cw", "Refresh")
                        .when(self.feeds.refreshing(), |b| b.opacity(0.6))
                        .on_click(cx.listener(move |this, _, _, _| this.refresh_feeds(&key))),
                )
            }
            "all" if !lib.query.is_empty() => {
                tools = tools.child(
                    p.icon_button("save-search", "plus", "Save as View")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.save_search();
                            cx.notify();
                        })),
                );
                // Podcasts not in the Library: the same words in Add Podcasts' directory.
                let words = lib.query.clone();
                tools = tools.child(
                    p.icon_button("search-directory", "library", "Find Podcasts")
                        .on_click(move |_, _, _| send("directorySearch", "", &words, 0.)),
                )
            }
            _ => {}
        }
        if let Some((label, tab, icon_name)) = match lib.scope.as_str() {
            "view" => Some(("Edit View", "views", "pencil")),
            "playlist" | "history" => Some(("Playlist settings", "playlists", "settings")),
            "podcast" => Some(("Podcast settings", "podcasts", "settings")),
            _ => None,
        } {
            let key = lib.key.clone();
            let open = self.docked().is_some();
            tools = tools.child(
                p.icon_button("dock-toggle", icon_name, label)
                    .aria_expanded(open)
                    .when(open, |b| b.bg(rgb(p.tint)).text_color(rgb(p.tint_ink)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.docked().is_some() {
                            this.close_dock();
                        } else {
                            this.open_dock(tab, &key);
                        }
                        cx.notify();
                    })),
            );
        }
        if matches!(
            lib.scope.as_str(),
            "playlist" | "podcast" | "view" | "history"
        ) {
            tools = tools.child(
                p.icon_button("find-here", "search", "Find")
                    .on_click(|_, _, _| send("prompt", "filter", "", 0.)),
            );
        }
        if !lib.query.is_empty() {
            tools = tools.child(
                p.icon_button("clear-filter", "x", "Clear")
                    .on_click(|_, _, _| send("filter", "", "", 0.)),
            );
        }
        let tabs = matches!(lib.scope.as_str(), "playlist" | "history").then(|| {
            let tab = |id: &'static str, label: &'static str, active: bool| {
                div()
                    .id(id)
                    .role(Role::Tab)
                    .aria_label(label)
                    .aria_selected(active)
                    .tab_index(0)
                    .focus_visible(move |s| s.border_2().border_color(rgb(p.accent)))
                    .px_3()
                    .py_2()
                    .cursor_pointer()
                    .text_size(p.row_text())
                    .font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(rgb(if active { p.ink } else { p.secondary }))
                    .border_b_2()
                    .border_color(rgb(if active { p.accent } else { p.bg }))
                    .child(label)
            };
            let key = lib.key.clone();
            let key2 = key.clone();
            let key3 = key.clone();
            let entries = lib.scope == "playlist" && !self.timeline_tab;
            div()
                .id("playlist-tabs")
                .flex()
                .items_center()
                .role(Role::TabList)
                .aria_label("Playlist")
                .gap_1()
                .px_4()
                .border_b_1()
                .border_color(rgb(p.rule))
                .child(tab("tab-entries", "Entries", entries).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.timeline_tab = false;
                        send("browse", "playlist", &key, 0.);
                        cx.notify();
                    },
                )))
                .child(
                    tab(
                        "tab-history",
                        "History",
                        lib.scope == "history" && !self.timeline_tab,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.timeline_tab = false;
                        send("browse", "history", &key2, 0.);
                        cx.notify();
                    })),
                )
                .child(
                    tab("tab-timeline", "Listening Timeline", self.timeline_tab).on_click(
                        cx.listener(move |this, _, _, cx| {
                            if this.library.scope != "playlist" {
                                send("browse", "playlist", &key3, 0.);
                            }
                            this.timeline_tab = true;
                            cx.notify();
                        }),
                    ),
                )
        });
        column()
            .flex_none()
            .child(
                div()
                    .id("list-title")
                    .role(Role::Heading)
                    .aria_level(1)
                    // Plain text children are not in the accessibility tree.
                    .aria_label(title.clone())
                    .px_5()
                    .pt_5()
                    .pb_1()
                    .min_w_0()
                    .text_size(px(28. * p.zoom))
                    .line_height(px(34. * p.zoom))
                    .font_weight(FontWeight::SEMIBOLD)
                    .truncate()
                    .child(title),
            )
            .child(
                line()
                    .px_5()
                    .pb_3()
                    .gap_3()
                    .flex_wrap()
                    .child(
                        p.sub(if let Some(list) = playlist {
                            let unit = if list.count == 1 { "Entry" } else { "Entries" };
                            let rule = if lib.playlist_clear_on_played {
                                "Clear on Played"
                            } else {
                                "Keeps Entries"
                            };
                            format!("{} {unit} · {rule}", list.count)
                        } else if lib.title_preview {
                            format!("{count} found in titles · Searching notes…")
                        } else if lib.search_preview {
                            format!("{count} found · Searching older Episodes…")
                        } else if count == 1 {
                            "1 Episode".to_string()
                        } else {
                            format!("{count} Episodes")
                        })
                        .flex_none(),
                    )
                    .when(!lib.query.is_empty() && lib.scope != "all", |s| {
                        s.child(p.sub(format!("matching “{}”", lib.query)))
                    })
                    .when(lib.unverified, |s| {
                        s.child(
                            p.sub(UNVERIFIED)
                                .id("list-unverified")
                                .role(Role::Status)
                                .aria_label(UNVERIFIED),
                        )
                    })
                    .child(div().flex_1())
                    .child(tools),
            )
            .when(lib.scope == "all" && !lib.query.is_empty(), |s| {
                let shows: Vec<_> = lib.items.iter().filter(|i| i.scope == "podcast").collect();
                let names: Vec<_> = shows.iter().map(|i| i.name.clone()).collect();
                let matches = podlist_core::domain::mentions::matching_podcasts(&lib.query, &names);
                s.when(!matches.is_empty(), |s| {
                    s.child(
                        line()
                            .id("matching-podcasts")
                            .overflow_x_scroll()
                            .px_5()
                            .pb_2()
                            .gap_2()
                            .children(matches.into_iter().map(|index| {
                                let show = shows[index as usize];
                                let key = show.key.clone();
                                p.button_with(("search-podcast", index as usize), show.name.clone())
                                    .flex_none()
                                    .on_click(move |_, _, _| send("browse", "podcast", &key, 0.))
                            })),
                    )
                })
            })
            .children(self.feed_refresh_line())
            .children(tabs)
    }

    fn entries(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        let lib = &self.library;
        let count = lib.total;
        let library_empty = !lib.items.iter().any(|i| i.scope == "podcast");
        let body = if self.timeline_tab && lib.scope == "playlist" {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(self.timeline(cx))
                .into_any_element()
        } else if count > 0 {
            // The list box holds only its options: the pane toggles, title and
            // guide above it are separate nodes, as screen readers expect.
            div()
                .id("episodes-list")
                .role(Role::ListBox)
                .aria_label(self.library.title.clone())
                .aria_size_of_set(count)
                .flex()
                .flex_col()
                .w_full()
                .flex_1()
                .min_h_0()
                .child(
                    uniform_list(
                        "episodes",
                        count,
                        cx.processor(|this, range: std::ops::Range<usize>, window, cx| {
                            // GPUI also asks for a single item solely to measure its height.
                            // That probe must never evict the user's actual viewport.
                            if range.len() > 1 {
                                this.ranges.ensure(range.clone(), this.selected);
                            }
                            // A field being edited is the focused node instead.
                            let focused = this.focus.is_focused(window) && this.editing.is_none();
                            range.map(|i| this.row(i, focused, cx)).collect()
                        }),
                    )
                    .track_scroll(&self.scroll)
                    .w_full()
                    .flex_1()
                    .min_h_0(),
                )
                .into_any_element()
        } else {
            column()
                .flex_1()
                .items_center()
                .justify_center()
                .gap_3()
                .px_6()
                .child(
                    div()
                        .text_size(px(18. * p.zoom))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(if lib.busy {
                            "Updating Library…"
                        } else if !lib.query.is_empty() {
                            "No matching Episodes"
                        } else if lib.scope == "playlist" {
                            "No Entries yet"
                        } else {
                            "No Episodes here yet"
                        }),
                )
                .child(p.sub(if lib.scope == "playlist" {
                    "Add Episodes with Play Next or Play Last, or drag them here."
                } else if library_empty {
                    "Add podcasts to fill your Views."
                } else {
                    "Episodes that match appear here."
                }))
                .child(if library_empty {
                    p.primary("Add podcasts")
                        .on_click(|_, _, _| send("subscribe", "", "", 0.))
                } else {
                    p.action("All Episodes", "browse", "all", "", 0.)
                })
                .into_any_element()
        };
        div()
            .id("episodes-panel")
            .flex()
            .flex_col()
            .min_h_0()
            .min_w_0()
            .role(Role::Group)
            .aria_label(lib.title.clone())
            .flex_1()
            .h_full()
            .child(self.pane_toggles(cx))
            .child(self.header(cx))
            .children(self.restored_offer(cx))
            .when(
                lib.scope == "all" && lib.query.is_empty() && self.show_guide(),
                |s| s.child(self.getting_started(cx)),
            )
            .child(body)
    }

    fn getting_started(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        div()
            .id("getting-started")
            .role(Role::Region)
            .aria_label("Getting Started")
            .mx_5()
            .mb_3()
            .p_4()
            .gap_3()
            .flex()
            .flex_col()
            .flex_none()
            .rounded_xl()
            .border_1()
            .border_color(rgb(p.rule))
            .bg(rgb(p.card))
            .child(
                line()
                    .justify_between()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(17. * p.zoom))
                            .child("Getting started"),
                    )
                    .child(p.button("Skip").id("guide-skip").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.prefs.guide_dismissed = true;
                            this.save_prefs();
                            cx.notify();
                        },
                    ))),
            )
            .child(self.guide_points(cx))
    }

    pub(super) fn set_panel_width(&mut self, width: f32, cx: &mut Context<Self>) {
        self.prefs.panel_width = width.clamp(260., 440.);
        self.resizing_panel = false;
        self.save_prefs();
        cx.notify();
    }

    /// The right column: an editor, the open Episode, or the target Playlist.
    fn right_panel(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.inspector_visible() {
            return None;
        }
        let lib = &self.library;
        let browsing = matches!(lib.scope.as_str(), "all" | "downloads" | "view" | "podcast");
        let editing = self.docked().is_some() || self.menu || self.multi.is_batch();
        let p = self.colors;
        let content = if browsing && !self.opened && !editing {
            self.target_panel(cx)
        } else {
            self.inspector(cx).into_any_element()
        };
        let panel = div()
            .id("right-panel")
            .flex()
            .flex_col()
            .min_h_0()
            .w(px(if self.three_pane() {
                self.prefs.panel_width
            } else {
                PANEL_WIDTH
            }))
            .flex_none()
            .h_full()
            .bg(rgb(p.bg))
            .border_l_1()
            .border_color(rgb(p.rule))
            .child(content);
        Some(if self.three_pane() {
            panel
                .relative()
                .child(
                    div()
                        .id("inspector-resize")
                        .absolute()
                        .left(px(-4.))
                        .top_0()
                        .bottom_0()
                        .w(px(8.))
                        .cursor_col_resize()
                        .role(Role::Slider)
                        .tab_index(0)
                        .aria_label("Inspector width")
                        .aria_min_numeric_value(260.)
                        .aria_max_numeric_value(440.)
                        .aria_numeric_value(self.prefs.panel_width as f64)
                        .aria_numeric_value_step(10.)
                        .hover(move |s| s.bg(rgb(p.input)))
                        .focus_visible(move |s| s.bg(rgb(p.accent)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, event: &MouseDownEvent, _, cx| {
                                if event.click_count == 2 {
                                    this.set_panel_width(PANEL_WIDTH, cx);
                                } else {
                                    this.resizing_panel = true;
                                    cx.notify();
                                }
                                cx.stop_propagation();
                            }),
                        )
                        .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                            let width = match event.keystroke.key.as_str() {
                                "left" => this.prefs.panel_width + 10.,
                                "right" => this.prefs.panel_width - 10.,
                                "home" => 260.,
                                "end" => 440.,
                                "enter" => PANEL_WIDTH,
                                _ => return,
                            };
                            this.set_panel_width(width, cx);
                            cx.stop_propagation();
                        }))
                        .on_a11y_action(AccessibleAction::Increment, {
                            let resize = cx.listener(|this, _, _, cx| {
                                this.set_panel_width(this.prefs.panel_width + 10., cx)
                            });
                            move |_, w, cx| resize(&(), w, cx)
                        })
                        .on_a11y_action(AccessibleAction::Decrement, {
                            let resize = cx.listener(|this, _, _, cx| {
                                this.set_panel_width(this.prefs.panel_width - 10., cx)
                            });
                            move |_, w, cx| resize(&(), w, cx)
                        }),
                )
                .into_any_element()
        } else {
            // Narrow: the panel becomes a sheet over the list.
            div()
                .id("panel-sheet")
                .absolute()
                .top_0()
                .right_0()
                .bottom_0()
                .flex()
                .shadow_lg()
                .child(panel)
                .into_any_element()
        })
    }
}

impl Render for Client {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.settle_focus(window, cx);
        if self.menu_editing != self.editing.is_some() {
            self.menu_editing = self.editing.is_some();
            self.refresh_edit_menu(cx);
        }
        let contrast = self.display.high_contrast || self.prefs.high_contrast;
        cx.set_reduce_motion(self.display.reduce_motion || self.prefs.reduce_motion);
        self.colors = Palette::pick(window, self.prefs.appearance).with_contrast(contrast);
        self.colors.zoom = self.zoom;
        let width = f32::from(window.viewport_size().width);
        #[cfg(feature = "verify")]
        let width = super::verify::WIDTH.with(|w| w.get()).unwrap_or(width);
        self.viewport.set(width);
        let p = self.colors;
        let message = [&self.message, &self.player.error, &self.library.error]
            .into_iter()
            .find(|s| !s.is_empty())
            .cloned();
        let root =
            self.actions(div().id("podlist-root"), cx)
                .flex()
                .flex_col()
                .role(Role::Application)
                .aria_label("PodList")
                .on_drop(|paths: &ExternalPaths, _, _| {
                    for path in paths.paths() {
                        if let Some(path) = path.to_str() {
                            send("file", "", path, 0.);
                        }
                    }
                })
                .tab_group()
                .track_focus(&self.focus)
                .on_key_down(cx.listener(Self::key))
                .size_full()
                .bg(rgb(p.bg))
                .text_color(rgb(p.ink))
                .text_size(px(14. * p.zoom))
                .when_some(message, |s, text| {
                    let local = !self.message.is_empty();
                    s.child(
                        div()
                            .id("notice")
                            .flex()
                            .items_center()
                            .gap_2()
                            .role(Role::Alert)
                            .aria_label(text.clone())
                            .flex_none()
                            .px_4()
                            .py_2()
                            .bg(rgb(p.card))
                            .border_b_1()
                            .border_color(rgb(p.rule))
                            .text_color(rgb(p.warning))
                            .child(div().flex_1().child(text))
                            .when(local, |s| {
                                s.child(p.button("Dismiss").id("notice-dismiss").on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.message.clear();
                                        cx.notify();
                                    }),
                                ))
                            }),
                    )
                });
        if self.library.source.is_empty() {
            return root
                .relative()
                .items_center()
                .justify_center()
                .gap_4()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(32. * p.zoom))
                        .child("PodList"),
                )
                .child(p.sub(if self.library.busy {
                    "Opening Library…"
                } else {
                    "Listen locally or sync with a PodList server."
                }))
                .when(!self.library.busy, |s| {
                    s.child(
                        welcome_buttons()
                            .child(
                                p.primary(session::local_action_label())
                                    .on_click(|_, _, _| send("standalone", "", "", 0.)),
                            )
                            .child(p.action("Connect to server…", "prompt", "connect", "", 0.)),
                    )
                })
                .when_some(self.overlay(cx), |s, modal| s.child(modal));
        }
        let main = if let Some(page) = self.page {
            self.render_page(page, cx).into_any_element()
        } else {
            self.entries(cx).into_any_element()
        };
        // The drawer is a dark surface, like the web's `surface-dark`, so
        // everything in it, the queue's Up next included, takes dark tokens.
        let drawer = (self.expanded && !self.player.id.is_empty()).then(|| {
            let light = self.colors;
            self.colors = Palette {
                zoom: light.zoom,
                ..Palette::tokens(true).with_contrast(contrast)
            };
            let c = &mut self.colors;
            (c.bg, c.card, c.rail) = (light.player, light.player, light.player_track);
            (c.rule, c.input) = (light.player_track, light.player_track);
            (c.tint, c.tint_ink) = (light.player_track, light.player_fg);
            (c.ink, c.secondary) = (light.player_fg, light.player_muted);
            let drawer = self.drawer(cx);
            self.colors = light;
            drawer
        });
        let sidebar_sheet = !self.sidebar_fits() && self.sidebar_visible();
        root.relative()
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .when(self.sidebar_visible() && !sidebar_sheet, |s| {
                        s.child(self.sidebar(cx))
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(main),
                    )
                    .children(self.right_panel(cx))
                    .when(sidebar_sheet, |s| {
                        s.child(
                            div()
                                .id("sidebar-sheet")
                                .absolute()
                                .top_0()
                                .left_0()
                                .bottom_0()
                                .flex()
                                .shadow_lg()
                                .child(self.sidebar(cx)),
                        )
                    }),
            )
            .child(self.toast_region(cx))
            .children(self.transport(cx))
            .children(drawer)
            .children(self.transport_popup(cx))
            .when_some(self.overlay(cx), |s, modal| s.child(modal))
            .children(self.question(cx))
            .when(self.resizing_panel, |s| {
                s.child(
                    div()
                        .absolute()
                        .inset_0()
                        .occlude()
                        .cursor_col_resize()
                        .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                            if e.pressed_button != Some(MouseButton::Left) {
                                this.set_panel_width(this.prefs.panel_width, cx);
                                return;
                            }
                            this.prefs.panel_width =
                                (this.width() - f32::from(e.position.x)).clamp(260., 440.);
                            cx.notify();
                        }))
                        .on_mouse_up(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.set_panel_width(this.prefs.panel_width, cx)
                            }),
                        )
                        .on_mouse_up_out(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.set_panel_width(this.prefs.panel_width, cx)
                            }),
                        ),
                )
            })
    }
}

/// Said beside a list that was filtered by what isn't all known yet.
pub(super) const UNVERIFIED: &str =
    "Not synced yet, so some Episodes may be missing or not belong here";

/// Which facts of an Episode only the server knows, until the first sync finishes. A row
/// that says nothing would look Unplayed and not Starred.
pub(super) fn not_synced(row: &session::Episode) -> Option<String> {
    let facts = match (row.played_unknown, row.starred_unknown) {
        (true, true) => "Played and Star",
        (true, false) => "Played",
        (false, true) => "Star",
        (false, false) => return None,
    };
    Some(format!("{facts} not synced yet"))
}

/// One fixed-height status line for the sidebar: source, then sync state.
pub(super) fn sync_status(lib: &session::Library) -> String {
    if lib.busy {
        format!("{} · Syncing…", lib.source)
    } else if !lib.error.is_empty() {
        format!("{} · Offline, changes kept here", lib.source)
    } else {
        lib.source.clone()
    }
}

fn welcome_buttons() -> Div {
    #[cfg(feature = "verify")]
    return line().on_children_prepainted(|bounds, _, _| {
        verify::LOCAL_BUTTON.set(bounds.first().map(|b| b.center()));
    });
    #[cfg(not(feature = "verify"))]
    line()
}

#[derive(Clone)]
pub(super) struct Batch {
    generation: u64,
    pub(super) rows: Selection,
}
impl Batch {
    pub(super) fn apply(&self, action: &str, target: &str, boundary: Option<usize>) {
        if self.rows.spans.is_empty() {
            return;
        }
        let payload = serde_json::json!({"generation": self.generation,"ranges":self.rows.spans,"allMatches":self.rows.all_matches,"target":target,"boundary":boundary});
        send("batch", action, &payload.to_string(), 0.);
    }
}
impl Render for Batch {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::new(window);
        let n = self.rows.count();
        div()
            .rounded_lg()
            .bg(rgb(p.accent))
            .text_color(rgb(p.on_accent))
            .px_3()
            .py_2()
            .child(if self.rows.all_matches {
                "All matches".to_string()
            } else {
                format!("{n} Episode{}", if n == 1 { "" } else { "s" })
            })
    }
}
impl Client {
    pub(super) fn batch(&self) -> Batch {
        Batch {
            generation: self.library.generation,
            rows: if self.multi.spans.is_empty() {
                self.selected.map(Selection::single).unwrap_or_default()
            } else {
                self.multi.clone()
            },
        }
    }

    /// One fixed slot above the player for notices and Undo.
    fn toast_region(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        let slot = div()
            .id("toast")
            .flex()
            .items_center()
            .role(Role::Status)
            .flex_none()
            .justify_center()
            .h(px(40. * p.zoom.max(1.)));
        let Some(toast) = self.toast.as_ref() else {
            return slot.aria_label("");
        };
        slot.aria_label(toast.text.clone()).child(
            line()
                .px_4()
                .py_1p5()
                .gap_3()
                .rounded_full()
                .bg(rgb(p.ink))
                .text_color(rgb(p.bg))
                .text_size(p.small())
                .child(div().truncate().child(toast.text.clone()))
                .when(toast.undo, |s| {
                    s.child(
                        div()
                            .id("toast-undo")
                            .role(Role::Button)
                            .aria_label("Undo")
                            .cursor_pointer()
                            .font_weight(FontWeight::SEMIBOLD)
                            // The pill is inverted, so take the accent of the other theme.
                            .text_color(rgb(Palette::tokens(p.bg == Palette::LIGHT.bg).accent))
                            .on_click(cx.listener(|this, _, _, cx| {
                                send("undo", "", "", 0.);
                                this.toast = None;
                                cx.notify();
                            }))
                            .child("Undo"),
                    )
                })
                .child(
                    div()
                        .id("toast-close")
                        .role(Role::Button)
                        .aria_label("Dismiss")
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toast = None;
                            cx.notify();
                        }))
                        .child(icon("x", 14., p.bg)),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // `gpui::*` brings its own `test` attribute; these are plain unit tests.
    use core::prelude::v1::test;

    #[test]
    fn lengths_and_times_follow_the_web_formats() {
        assert_eq!(length(30.), "1 min");
        assert_eq!(length(48. * 60.), "48 min");
        assert_eq!(length(65. * 60.), "1 h 5 min");
        assert_eq!(length(120. * 60.), "2 h");
        assert_eq!(time(3725.), "1:02:05");
        assert_eq!(time(-4.), "0:00");
    }

    #[test]
    fn tokens_match_the_web_theme() {
        let light = Palette::tokens(false);
        assert_eq!(light.accent, 0x2b50c8);
        assert_eq!(light.bg, 0xf6f5f2);
        assert_eq!(light.player, 0x1b2a33);
        let dark = Palette::tokens(true);
        assert_eq!(dark.accent, 0x9db1ff);
        assert_eq!(dark.player, 0x1b2a33);
    }
}
