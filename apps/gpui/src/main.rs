mod audio;
#[cfg(feature = "capture")]
mod bench;
mod library;
mod state;
mod transport;
use gpui::{prelude::*, *};
use library::{List, Row};
use state::Track;
use transport::Transport;

const BLUE: u32 = 0x2548bf;
const MUTED: u32 = 0x525968;
const RULE: u32 = 0xdde0e7;

struct Player {
    lists: Vec<List>,
    audio: Transport,
    scroll: Vec<UniformListScrollHandle>,
    current: usize,
    focus: FocusHandle,
    searching: bool,
    details: bool,
    #[cfg(feature = "capture")]
    measured: std::rc::Rc<std::cell::Cell<Option<usize>>>,
}

fn artwork(row: &Row, width: f32) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .size(px(width))
        .rounded_md()
        .bg(rgb(row.color))
        .text_color(rgb(0xffffff))
        .font_weight(FontWeight::BOLD)
        .text_size(px(width * 0.38))
        .child(row.initials.clone())
}

fn length(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

#[derive(Clone, Copy)]
enum Action {
    Search,
    Reset,
    Undo,
    First,
    Last,
    Details,
    PlaySelected,
    Toggle,
    Next,
    Previous,
    Skip(i64),
}

impl Player {
    fn action(&mut self, action: Action, cx: &mut Context<Self>) {
        let list = &mut self.lists[self.current];
        match action {
            Action::Search => self.searching = true,
            Action::Reset => {
                self.searching = false;
                list.filter(String::new());
            }
            Action::Undo => list.undo(),
            Action::First => list.move_to(0),
            Action::Last => list.move_to(list.rows.len().saturating_sub(1)),
            Action::Details => self.details = !self.details,
            other => {
                self.transport(other);
                cx.notify();
                return;
            }
        }
        if matches!(action, Action::Undo | Action::First | Action::Last) {
            self.save();
        }
        self.reveal(cx);
    }

    fn reveal(&self, cx: &mut Context<Self>) {
        let list = &self.lists[self.current];
        if !list.visible.is_empty() {
            self.scroll[self.current].scroll_to_item(list.selected, ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        let list = &mut self.lists[self.current];
        let last = list.visible.len().saturating_sub(1);
        if matches!(
            key.key.as_str(),
            "home" | "end" | "up" | "down" | "pageup" | "pagedown"
        ) {
            self.details = true;
        }
        let cmd = key.modifiers.platform || key.modifiers.control;
        match key.key.as_str() {
            "q" | "w" if cmd => window.remove_window(),
            "f" if cmd => self.action(Action::Search, cx),
            "z" if cmd => self.action(Action::Undo, cx),
            "escape" if self.searching || !list.query.is_empty() => self.action(Action::Reset, cx),
            "escape" => {
                self.details = false;
                cx.notify();
            }
            "enter" if self.searching => {
                self.searching = false;
                cx.notify();
            }
            "enter" => self.action(Action::Details, cx),
            "space" if !self.searching => self.action(Action::PlaySelected, cx),
            "home" => list.selected = 0,
            "end" => list.selected = last,
            "up" if key.modifiers.alt => list.move_to(list.selected.saturating_sub(1)),
            "down" if key.modifiers.alt => list.move_to((list.selected + 1).min(last)),
            "up" => list.selected = list.selected.saturating_sub(1),
            "down" => list.selected = (list.selected + 1).min(last),
            "pageup" => list.selected = list.selected.saturating_sub(8),
            "pagedown" => list.selected = (list.selected + 8).min(last),
            _ if self.searching && !cmd => {
                let mut value = list.query.clone();
                match key.key.as_str() {
                    "backspace" => {
                        value.pop();
                    }
                    "space" => value.push(' '),
                    _ => {
                        if let Some(c) = &key.key_char {
                            value.push_str(c)
                        } else {
                            return;
                        }
                    }
                }
                list.filter(value);
            }
            _ => return,
        }
        if key.modifiers.alt && matches!(key.key.as_str(), "down" | "up") {
            self.save();
        }
        self.reveal(cx)
    }

    fn button(&self, label: &'static str, action: Action, cx: &Context<Self>) -> impl IntoElement {
        div()
            .id(label)
            .px_3()
            .py_1()
            .rounded_md()
            .bg(rgb(0xe8edfc))
            .text_color(rgb(BLUE))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(0xdce4fc)))
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| this.action(action, cx)))
    }

    fn row(&self, i: usize, cx: &Context<Self>) -> impl IntoElement + use<> {
        let list = &self.lists[self.current];
        let row = &list.rows[list.visible[i]];
        let selected = i == list.selected;
        let meta = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .text_size(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .truncate()
                    .child(row.title.clone()),
            )
            .child(div().text_color(rgb(MUTED)).child(row.podcast.clone()));
        #[cfg(feature = "capture")]
        let meta = if selected && !self.details {
            let measured = self.measured.clone();
            meta.on_children_prepainted(move |bounds, window, _| {
                let title = bounds[0];
                if title.size.width > px(0.)
                    && title.bottom() > px(0.)
                    && title.top() < window.viewport_size().height
                {
                    measured.set(Some(i));
                }
            })
        } else {
            meta
        };
        div()
            .id(("entry", i))
            .w_full()
            .flex()
            .items_center()
            .gap_4()
            .h(px(76.))
            .px_4()
            .border_b_1()
            .border_color(rgb(RULE))
            .cursor_pointer()
            .when(selected, |s| s.bg(rgb(0xe8edff)).text_color(rgb(BLUE)))
            .when(!selected, |s| s.hover(|s| s.bg(rgb(0xf5f6fa))))
            .child(
                div()
                    .w(px(30.))
                    .text_color(rgb(MUTED))
                    .child((i + 1).to_string()),
            )
            .child(artwork(row, 46.))
            .child(meta)
            .child(div().text_color(rgb(MUTED)).child(if row.position_ms > 0 {
                format!(
                    "{} left",
                    length(row.duration.saturating_sub((row.position_ms / 1000) as u32))
                )
            } else {
                length(row.duration)
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.lists[this.current].selected = i;
                this.details = true;
                this.searching = false;
                this.reveal(cx)
            }))
    }
}

impl Render for Player {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = &self.lists[self.current];
        let mut sidebar = div()
            .w(px(220.))
            .h_full()
            .flex_none()
            .bg(rgb(0xf4f5f8))
            .px_3()
            .pt_6()
            .border_r_1()
            .border_color(rgb(RULE))
            .child(
                div()
                    .pl_3()
                    .text_2xl()
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(BLUE))
                    .child("PodList"),
            )
            .child(
                div()
                    .pl_3()
                    .mt_8()
                    .mb_2()
                    .text_color(rgb(MUTED))
                    .child("Playlists"),
            );
        for (i, l) in self.lists.iter().enumerate() {
            sidebar = sidebar.child(
                div()
                    .id(("playlist", i))
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .when(i == self.current, |s| {
                        s.bg(rgb(BLUE)).text_color(rgb(0xffffff))
                    })
                    .when(i != self.current, |s| s.hover(|s| s.bg(rgb(0xe6e9f0))))
                    .cursor_pointer()
                    .child(l.name.clone())
                    .child(l.rows.len().to_string())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.current = i;
                        this.searching = false;
                        this.details = false;
                        cx.notify()
                    })),
            );
        }
        let count = list.visible.len();
        let search = if self.searching {
            format!("{}│", list.query)
        } else if !list.query.is_empty() {
            list.query.clone()
        } else {
            "Search this list     ⌘F".into()
        };
        let mut controls = div()
            .flex()
            .items_center()
            .gap_2()
            .h(px(54.))
            .px_4()
            .border_t_1()
            .border_color(rgb(RULE));
        if list.query.is_empty() && count > 1 {
            if list.selected > 0 {
                controls = controls.child(self.button("Move to top", Action::First, cx))
            }
            if list.selected + 1 < count {
                controls = controls.child(self.button("Move to bottom", Action::Last, cx))
            }
            if list.can_undo() {
                controls = controls.child(self.button("Undo", Action::Undo, cx))
            }
        }
        if count > 0 {
            controls = controls
                .child(div().flex_1())
                .child(
                    div()
                        .text_color(rgb(MUTED))
                        .child(format!("{} of {count}", list.selected + 1)),
                )
                .child(self.button(
                    if self.details {
                        "Hide details"
                    } else {
                        "Details"
                    },
                    Action::Details,
                    cx,
                ))
        }
        let header = div()
            .flex()
            .items_center()
            .gap_3()
            .px_5()
            .h(px(86.))
            .border_b_1()
            .border_color(rgb(RULE))
            .child(
                div()
                    .flex_1()
                    .text_2xl()
                    .font_weight(FontWeight::BOLD)
                    .child(list.name.clone()),
            )
            .child(
                div()
                    .id("find")
                    .min_w(px(200.))
                    .max_w(px(280.))
                    .truncate()
                    .px_3()
                    .py_2()
                    .rounded_lg()
                    .bg(rgb(0xf4f5f8))
                    .text_color(rgb(if self.searching { BLUE } else { MUTED }))
                    .cursor_text()
                    .on_click(cx.listener(|this, _, _, cx| this.action(Action::Search, cx)))
                    .child(search),
            )
            .when(self.searching || !list.query.is_empty(), |s| {
                s.child(self.button("Clear", Action::Reset, cx))
            });
        let body = div()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .when(count > 0, |s| {
                s.child(
                    uniform_list(
                        "entries",
                        count,
                        cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                            range.map(|i| this.row(i, cx)).collect()
                        }),
                    )
                    .track_scroll(&self.scroll[self.current])
                    .size_full(),
                )
            })
            .when(count == 0, |s| {
                s.child(div().p_5().child("No matching episodes"))
            });
        let mut root = div()
            .flex()
            .flex_1()
            .min_h_0()
            .bg(rgb(0xffffff))
            .text_color(rgb(0x1c2435))
            .text_size(px(14.))
            .child(sidebar)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(header)
                    .child(body)
                    .child(controls),
            );
        if self.details
            && let Some(&idx) = list.visible.get(list.selected)
        {
            let row = &list.rows[idx];
            let title = div()
                .text_xl()
                .font_weight(FontWeight::BOLD)
                .child(row.title.clone());
            #[cfg(feature = "capture")]
            let title = {
                let heading = self.measured.clone();
                title.on_children_prepainted(move |bounds, window, _| {
                    let rect = bounds[0];
                    assert!(
                        rect.size.width > px(0.)
                            && rect.bottom() > px(0.)
                            && rect.top() < window.viewport_size().height
                    );
                    heading.set(Some(idx));
                })
            };
            root = root.child(
                div()
                    .w(px(268.))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_5()
                    .border_l_1()
                    .border_color(rgb(RULE))
                    .child(artwork(row, 92.))
                    .child(title)
                    .child(div().text_color(rgb(BLUE)).child(row.podcast.clone()))
                    .child(row.author.clone())
                    .child(div().text_color(rgb(MUTED)).child(format!(
                        "{} of {}",
                        length((row.position_ms / 1000) as u32),
                        length(row.duration)
                    )))
                    .child(row.description.clone()),
            )
        }
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .flex()
            .flex_col()
            .size_full()
            .text_size(px(14.))
            .child(root)
            .child(self.bar(cx))
    }
}

fn main() {
    let port = std::env::args()
        .nth(1)
        .expect("Use node run.mjs")
        .parse()
        .expect("Expected demo port");
    let mut lists = library::load(port).expect("Cannot load demo");
    let hidden = std::env::args().any(|arg| arg == "--bench" || arg.starts_with("--verify-"));
    let state_file =
        std::path::PathBuf::from(std::env::var_os("PODLIST_GPUI_STATE").expect("Use node run.mjs"));
    let now = state::restore(&state_file, &mut lists).expect("Cannot restore local playlist file");
    let current = if let Some((li, index)) = now.as_ref().and_then(|track| track.find(&lists)) {
        lists[li].selected = index;
        li
    } else {
        0
    };
    assert!(
        !hidden || cfg!(feature = "capture"),
        "Build with --features capture"
    );
    gpui_platform::application().run(move |cx| {
        let bounds = Bounds::centered(None, size(px(1280.), px(780.)), cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let window = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(960.), px(500.))),
                show: !hidden,
                focus: !hidden,
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title("PodList — Playlist preview");
                if !hidden {
                    cx.activate(false)
                }
                cx.new(|cx| {
                    let focus = cx.focus_handle();
                    focus.focus(window, cx);
                    let scroll: Vec<_> = (0..lists.len())
                        .map(|_| UniformListScrollHandle::new())
                        .collect();
                    scroll[current]
                        .scroll_to_item(lists[current].selected, ScrollStrategy::Nearest);
                    Player {
                        audio: Transport::new(now, state_file, hidden, cx),
                        focus,
                        scroll,
                        lists,
                        current,
                        searching: false,
                        details: false,
                        #[cfg(feature = "capture")]
                        measured: Default::default(),
                    }
                })
            },
        );
        #[cfg(feature = "capture")]
        if hidden {
            bench::run(window, cx);
            return;
        }
        window.detach_and_log_err(cx);
    });
}
