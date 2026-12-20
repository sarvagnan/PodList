use super::*;

#[derive(Clone, Copy)]
pub struct Palette {
    pub(super) bg: u32,
    pub(super) rail: u32,
    pub(super) accent: u32,
    pub(super) ink: u32,
    pub(super) secondary: u32,
    pub(super) rule: u32,
    pub(super) tint: u32,
    pub(super) warning: u32,
    pub(super) zoom: f32,
}
impl Palette {
    pub fn new(w: &Window) -> Self {
        match w.appearance() {
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Self {
                zoom: 1.,
                bg: 0x191a1e,
                rail: 0x212329,
                accent: 0xa7baff,
                ink: 0xf2f4fa,
                secondary: 0xb0b5c2,
                rule: 0x393d48,
                tint: 0x2c3654,
                warning: 0xffad91,
            },
            _ => Self {
                zoom: 1.,
                bg: 0xffffff,
                rail: 0xf6f7fa,
                accent: 0x234ab8,
                ink: 0x191d29,
                secondary: 0x586175,
                rule: 0xe0e4ed,
                tint: 0xe7edff,
                warning: 0x9f3419,
            },
        }
    }
    pub(super) fn sub(self, text: impl Into<SharedString>) -> Div {
        div()
            .text_size(px(12. * self.zoom))
            .text_color(rgb(self.secondary))
            .truncate()
            .child(text.into())
    }
    pub(super) fn button(self, label: impl Into<SharedString>) -> Stateful<Div> {
        let label = label.into();
        div()
            .id(label.clone())
            .role(Role::Button)
            .aria_label(label.clone())
            .tab_index(0)
            .focus_visible(move |s| s.border_2().border_color(rgb(self.accent)))
            .cursor_pointer()
            .flex()
            .flex_none()
            .justify_center()
            .items_center()
            .rounded_md()
            .h(px(30.))
            .px_2()
            .bg(rgb(self.tint))
            .text_color(rgb(self.accent))
            .text_size(px(13. * self.zoom))
            .font_weight(FontWeight::MEDIUM)
            .hover(move |s| s.bg(rgb(self.rule)))
            .child(label)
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
    fn simple(self, label: &'static str, action: &'static str) -> Stateful<Div> {
        self.action(label, action, "", "", 0.)
    }
}
fn line() -> Div {
    div().flex().items_center().gap_2().min_w_0()
}
fn column() -> Div {
    div().flex().flex_col().min_h_0().min_w_0()
}
fn time(seconds: f64) -> String {
    let s = seconds as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}
impl Client {
    fn cover(&self, name: &str, art: &str, side: f32) -> Div {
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
                    .child(img(image.clone()).size_full().rounded_md());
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
            .rounded_md()
            .bg(rgb(colors[hash % colors.len()]))
            .text_color(rgb(0xffffff))
            .text_size(px(side * 0.34))
            .font_weight(FontWeight::BOLD)
            .child(initials)
    }

    fn navigation_row(&self, index: usize) -> Div {
        let p = self.colors;
        let lib = &self.library;
        let row = column().w_full().h(px(36.)).justify_center().px_3();
        if index < 2 {
            let (name, scope) = if index == 0 {
                ("All Episodes", "all")
            } else {
                ("Downloads", "downloads")
            };
            return row.child(
                p.action(name, "browse", scope, "", 0.)
                    .when(lib.scope != scope || !lib.query.is_empty(), |s| {
                        s.bg(rgb(p.rail)).text_color(rgb(p.ink))
                    }),
            );
        }
        let section = self.sections.partition_point(|&header| header <= index) - 1;
        let scope = ["view", "playlist", "podcast"][section];
        if self.sections[section] == index {
            let (name, add) = match section {
                0 => ("Views", p.action("Manage", "tools", "views", "", 0.)),
                1 => ("Playlists", p.action("+ New", "prompt", "create", "", 0.)),
                _ => ("Podcasts", p.simple("+ Add", "subscribe")),
            };
            return row.child(
                line()
                    .justify_between()
                    .child(p.sub(name).font_weight(FontWeight::SEMIBOLD))
                    .child(add.bg(rgb(p.rail))),
            );
        }
        let i = index - 3 - section;
        let item = &lib.items[i];
        let key = item.key.clone();
        let target = key.clone();
        let selected = lib.key == key
            && (lib.scope == scope || (lib.scope == "history" && scope == "playlist"));
        row.child(
            line()
                .id(("side", i))
                .role(Role::Button)
                .aria_label(item.name.clone())
                .accessibility_id(format!("{scope}-{}", item.key))
                .aria_selected(selected)
                .tab_index(0)
                .focus_visible(move |s| s.border_2().border_color(rgb(p.accent)))
                .when(scope == "playlist", |s| {
                    s.drag_over::<Batch>(move |s, _, _, _| s.bg(rgb(p.rule)))
                        .on_drop(move |batch: &Batch, _, _| batch.apply("add", &target, None))
                })
                .px_2()
                .h(px(32.))
                .cursor_pointer()
                .rounded_md()
                .when(selected, |s| {
                    s.bg(rgb(p.tint))
                        .text_color(rgb(p.accent))
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .hover(move |s| s.bg(rgb(p.rule)))
                .on_click(move |_, _, _| send("browse", scope, &key, 0.))
                .when(item.active, |s| {
                    s.child(div().text_color(rgb(p.accent)).child("●"))
                })
                .child(div().flex_1().truncate().child(item.name.clone()))
                .when(scope == "playlist", |s| {
                    s.child(p.sub(item.count.to_string()))
                }),
        )
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> Div {
        let p = self.colors;
        let lib = &self.library;
        let nav = uniform_list(
            "nav",
            lib.items.len() + 5,
            cx.processor(|this, range: std::ops::Range<usize>, _, _| {
                range.map(|i| this.navigation_row(i)).collect()
            }),
        )
        .w_full()
        .flex_1()
        .min_h_0();
        column()
            .flex_none()
            .w(px(224.))
            .bg(rgb(p.rail))
            .border_r_1()
            .border_color(rgb(p.rule))
            .child(
                line()
                    .px_4()
                    .h(px(66.))
                    .flex_none()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(21. * p.zoom))
                            .font_weight(FontWeight::BOLD)
                            .child("PodList"),
                    )
                    .child(p.action("Search", "prompt", "search", &lib.query, 0.)),
            )
            .child(nav)
            .child(
                column()
                    .p_3()
                    .gap_2()
                    .border_t_1()
                    .border_color(rgb(p.rule))
                    .child(
                        line()
                            .child(p.simple("Listening", "stats"))
                            .child(p.action("Trash", "tools", "trash", "", 0.)),
                    )
                    .child(
                        line().child(p.simple("Settings", "settings")).child(
                            p.simple(if lib.busy { "Updating…" } else { "Refresh" }, "sync"),
                        ),
                    )
                    .child(p.sub(lib.source.clone())),
            )
    }

    fn row(&self, i: usize, focused: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        let Some(r) = self.ranges.get(i) else {
            let row = line()
                .id(("loading", i))
                .w_full()
                .h(px(70. * p.zoom.max(1.)))
                .px_4();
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
                row.child(p.sub("Loading…"))
            };
        };
        let selected = if self.multi.spans.is_empty() {
            self.selected == Some(i)
        } else {
            self.multi.has(i)
        };
        let mut drag = self.batch();
        if !selected {
            drag.rows = Selection::single(i);
        }
        let label = format!(
            "{}, {}, {}{}{}{}",
            r.title,
            r.podcast,
            if r.played { "played" } else { "unplayed" },
            if r.starred { ", starred" } else { "" },
            if r.download == "stored" {
                ", downloaded"
            } else {
                ""
            },
            if r.id == self.player.id && self.player.playing {
                ", playing"
            } else {
                ""
            }
        );
        let episode = r.id.clone();
        let playlist = self.playlist().to_owned();
        let starred = r.starred;
        let playing = r.id == self.player.id && self.player.playing;
        let title = if r.starred {
            format!("★  {}", r.title)
        } else {
            r.title.clone()
        };
        let mut meta = vec![r.podcast.clone(), r.date.clone()];
        if r.download == "stored" {
            meta.push("Downloaded".into())
        }
        if r.played {
            meta.push("Played".into())
        }
        let position = if r.id == self.player.id {
            self.player.position
        } else {
            r.position
        };
        let duration = if position > 0. && r.duration > position {
            format!("{} left", time(r.duration - position))
        } else if r.duration > 0. {
            time(r.duration)
        } else {
            String::new()
        };
        line()
            .id(("row", i))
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
                cx.listener(move |this, e, window, cx| {
                    if !selected {
                        this.select(i, cx);
                    }
                    this.focus.focus(window, cx);
                    this.inspector_hidden = false;
                    this.menu = true;
                    this.expanded = false;
                    this.chooser = false;
                    let _ = e;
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
                        send("play", &episode, &playlist, 0.);
                    }
                    this.swipe = None;
                }
            }))
            .w_full()
            .h(px(70. * p.zoom.max(1.)))
            .px_4()
            .gap_3()
            .cursor_pointer()
            .border_b_1()
            .border_color(rgb(p.rule))
            .when(selected, |s| s.bg(rgb(p.tint)))
            .when(!selected, |s| s.hover(move |s| s.bg(rgb(p.rail))))
            .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                this.focus.focus(window, cx);
                let m = e.modifiers();
                this.choose(i, m.platform || m.control, m.shift, cx);
                if e.click_count() == 2
                    && let Some(row) = this.current()
                {
                    send("play", &row.id, this.playlist(), 0.)
                }
            }))
            .child(self.cover(&r.podcast, &r.art, 42.))
            .child(
                column()
                    .flex_1()
                    .gap_1()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(title),
                    )
                    .child(p.sub(meta.join("  ·  "))),
            )
            .child(
                column()
                    .items_end()
                    .child(p.sub(duration))
                    .when(playing || r.cursor, |s| {
                        s.child(
                            p.sub(if playing { "Playing" } else { "Current" })
                                .text_color(rgb(p.accent)),
                        )
                    }),
            )
    }

    fn entries(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        let lib = &self.library;
        let count = lib.total;
        let title = if lib.scope == "history" {
            format!("{} · History", lib.title)
        } else {
            lib.title.clone()
        };
        let header = line()
            .px_4()
            .h(px(60.))
            .flex_none()
            .child(
                div()
                    .flex_1()
                    .text_size(px(21. * p.zoom))
                    .font_weight(FontWeight::SEMIBOLD)
                    .truncate()
                    .child(title),
            )
            .when(lib.scope == "playlist", |s| {
                s.when(
                    !lib.items
                        .iter()
                        .any(|i| i.scope == "playlist" && i.key == lib.key && i.active),
                    |s| s.child(p.action("Set active", "activate", &lib.key, "", 0.)),
                )
                .child(p.action("History", "browse", "history", &lib.key, 0.))
            })
            .when(lib.scope == "history", |s| {
                s.child(p.action("Entries", "browse", "playlist", &lib.key, 0.))
            })
            .when(lib.scope != "all" && lib.scope != "downloads", |s| {
                s.child(p.action(
                    "Manage…",
                    "tools",
                    if lib.scope == "history" {
                        "playlist"
                    } else {
                        &lib.scope
                    },
                    &lib.key,
                    0.,
                ))
            })
            .when(!lib.query.is_empty(), |s| {
                s.child(p.action("Clear", "filter", "", "", 0.))
            });
        let tools = line()
            .px_4()
            .pb_3()
            .flex_none()
            .border_b_1()
            .border_color(rgb(p.rule))
            .child(
                p.sub(if count == 1 {
                    "1 episode".to_string()
                } else {
                    format!("{count} episodes")
                })
                .flex_1(),
            )
            .when(
                matches!(lib.scope.as_str(), "playlist" | "podcast" | "view"),
                |s| s.child(p.action("Find here", "prompt", "filter", &lib.query, 0.)),
            )
            .child(p.simple("Undo", "undo"))
            .child(p.simple("Redo", "redo"));
        column()
            .id("episodes-panel")
            .role(Role::ListBox)
            .aria_label(lib.title.clone())
            .aria_size_of_set(count)
            .flex_1()
            .child(header)
            .child(tools)
            .when(!lib.query.is_empty() && lib.scope != "all", |s| {
                s.child(p.sub(format!("Filter · {}", lib.query)).px_4().py_2())
            })
            .when(count > 0, |s| {
                s.child(
                    uniform_list(
                        "episodes",
                        count,
                        cx.processor(|this, range: std::ops::Range<usize>, window, cx| {
                            // GPUI also asks for a single item solely to measure its height.
                            // That probe must never evict the user's actual viewport.
                            if range.len() > 1 {
                                this.ranges.ensure(range.clone(), this.selected);
                            }
                            let focused = this.focus.is_focused(window);
                            range.map(|i| this.row(i, focused, cx)).collect()
                        }),
                    )
                    .track_scroll(&self.scroll)
                    .w_full()
                    .flex_1()
                    .min_h_0(),
                )
            })
            .when(count == 0, |s| {
                s.child(
                    column()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .gap_4()
                        .child(if lib.busy {
                            "Updating Library…"
                        } else if !lib.query.is_empty() {
                            "No matching episodes"
                        } else if lib.scope == "playlist" {
                            "Add episodes with Play next or Add to Playlist."
                        } else {
                            "No episodes here yet"
                        })
                        .child(if lib.scope == "all" && lib.query.is_empty() {
                            p.simple("Add Podcasts", "subscribe")
                        } else {
                            p.action("All Episodes", "browse", "all", "", 0.)
                        }),
                )
            })
    }

    fn inspector(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.colors;
        let body = column()
            .w(px(314.))
            .flex_none()
            .border_l_1()
            .border_color(rgb(p.rule))
            .id(("inspector", self.selected.unwrap_or(0)))
            .overflow_y_scroll();
        if self.expanded && !self.player.id.is_empty() {
            return body.child(self.now_panel(cx));
        }
        if self.multi.count() > 1 || self.menu {
            return body.child(self.batch_panel(cx));
        }
        let Some(r) = self.current() else {
            return body.child(p.sub("Select an episode").p_5());
        };
        let id = &r.id;
        let playing = self.player.id == *id
            && self.player.playing
            && (self.playlist().is_empty() || self.player.key == self.playlist());
        let (download, operation) = match r.download.as_str() {
            "stored" => ("Remove download", "removeDownload"),
            "queued" | "transferring" => ("Cancel download", "removeDownload"),
            "failed" => ("Retry download", "download"),
            _ => ("Download", "download"),
        };
        let mut actions = column()
            .gap_2()
            .child(
                line()
                    .flex_wrap()
                    .child(
                        p.action(
                            if playing { "Pause" } else { "Play now" },
                            "play",
                            id,
                            self.playlist(),
                            0.,
                        )
                        .bg(rgb(0x264dc4))
                        .text_color(rgb(0xffffff))
                        .hover(|s| s.bg(rgb(0x16378f)))
                        .flex_1(),
                    )
                    .child(p.action("Play next", "add", id, "", 1.))
                    .child(p.action("Play last", "add", id, "", 0.)),
            )
            .child(
                line()
                    .flex_wrap()
                    .child(p.action(
                        if r.starred { "Unstar" } else { "Star" },
                        "star",
                        id,
                        "",
                        (!r.starred) as u8 as f64,
                    ))
                    .child(p.action(
                        if r.played {
                            "Mark unplayed"
                        } else {
                            "Mark played"
                        },
                        "played",
                        id,
                        "",
                        (!r.played) as u8 as f64,
                    )),
            )
            .child(
                line()
                    .flex_wrap()
                    .child(p.action(download, operation, id, "", 0.))
                    .when(!r.url.is_empty(), |s| {
                        s.child(p.action("Website ↗", "link", "", &r.url, 0.))
                    }),
            )
            .child(p.action("Copy episode link", "copy", id, "", 0.))
            .child(
                p.button(if self.chooser {
                    "Cancel"
                } else {
                    "Add to Playlist…"
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    this.chooser = !this.chooser;
                    cx.notify()
                })),
            );
        if self.chooser {
            for item in self.library.items.iter().filter(|v| v.scope == "playlist") {
                let target = item.key.clone();
                let episode = id.clone();
                actions = actions.child(p.button(format!("+ {}", item.name)).truncate().on_click(
                    cx.listener(move |this, _, _, cx| {
                        send("add", &episode, &target, 0.);
                        this.chooser = false;
                        cx.notify();
                    }),
                ));
            }
        }
        if !self.playlist().is_empty() {
            actions = actions.child(
                line()
                    .flex_wrap()
                    .when(self.library.query.is_empty(), |s| {
                        s.child(p.action("↑ Up", "move", id, self.playlist(), -1.))
                            .child(p.action("↓ Down", "move", id, self.playlist(), 1.))
                    })
                    .child(p.action("Remove", "remove", id, self.playlist(), 0.)),
            );
        }
        body.child(
            column()
                .flex_none()
                .gap_3()
                .p_5()
                .child(self.cover(&r.podcast, &r.art, 76.))
                .child(p.sub(r.podcast.clone()).text_color(rgb(p.accent)))
                .child(
                    div()
                        .text_size(px(19. * p.zoom))
                        .line_height(px(24. * p.zoom))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(r.title.clone()),
                )
                .child(p.sub(format!("{}   ·   {}", r.date, time(r.duration))))
                .child(actions)
                .child(
                    div()
                        .mt_2()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Episode notes"),
                )
                .child(
                    div()
                        .text_color(rgb(p.secondary))
                        .line_height(px(21. * p.zoom))
                        .child(if self.notes.is_empty() {
                            "No notes available.".into()
                        } else {
                            self.notes.clone()
                        }),
                ),
        )
    }

    fn transport(&self, cx: &mut Context<Self>) -> Div {
        let p = self.colors;
        let player = &self.player;
        let base = column()
            .flex_none()
            .border_t_1()
            .border_color(rgb(p.rule))
            .bg(rgb(p.rail));
        if player.id.is_empty() {
            return base.child(line().h(px(70. * p.zoom.max(1.))).px_5().child(
                p.sub("Double-click an episode to play it, or select one and press Return."),
            ));
        }
        let duration = player.duration;
        let progress = (player.position / duration.max(1.)).clamp(0., 1.) as f32;
        let bounds = std::rc::Rc::new(std::cell::Cell::new(Bounds::<Pixels>::default()));
        let measured = bounds.clone();
        let track = div()
            .flex_1()
            .on_children_prepainted(move |items, _, _| {
                if let Some(b) = items.first() {
                    measured.set(*b)
                }
            })
            .child(
                line()
                    .id("seek")
                    .role(Role::Slider)
                    .tab_index(0)
                    .aria_label("Playback position")
                    .aria_min_numeric_value(0.)
                    .aria_max_numeric_value(duration)
                    .aria_numeric_value(player.position)
                    .aria_numeric_value_step(15.)
                    .on_key_down(move |event, _, cx| {
                        match event.keystroke.key.as_str() {
                            "left" | "down" => send("skip", "", "", -15.),
                            "right" | "up" => send("skip", "", "", 15.),
                            "home" => send("seek", "", "", 0.),
                            "end" if duration > 0. => send("seek", "", "", duration),
                            _ => return,
                        }
                        cx.stop_propagation();
                    })
                    .aria_value(format!("{} of {}", time(player.position), time(duration)))
                    .focus_visible(move |s| s.border_2().border_color(rgb(p.accent)))
                    .on_a11y_action(AccessibleAction::Increment, |_, _, _| {
                        send("skip", "", "", 15.)
                    })
                    .on_a11y_action(AccessibleAction::Decrement, |_, _, _| {
                        send("skip", "", "", -15.)
                    })
                    .cursor_pointer()
                    .h(px(22.))
                    .w_full()
                    .on_click(move |e, _, _| {
                        if matches!(e, ClickEvent::Keyboard(_)) {
                            return;
                        }
                        let b = bounds.get();
                        if b.size.width > px(0.) && duration > 0. {
                            let fraction =
                                ((e.position().x - b.origin.x) / b.size.width).clamp(0., 1.);
                            send("seek", "", "", fraction as f64 * duration);
                        }
                    })
                    .child(
                        div()
                            .w_full()
                            .h(px(5.))
                            .rounded_full()
                            .bg(rgb(0x838ba0))
                            .child(
                                div()
                                    .w(relative(progress))
                                    .h_full()
                                    .rounded_full()
                                    .bg(rgb(p.accent)),
                            ),
                    ),
            );
        let speeds = [0.75, 1., 1.1, 1.25, 1.5, 1.75, 2., 2.5, 3.];
        let next = speeds
            .into_iter()
            .find(|s| *s > player.speed + 0.01)
            .unwrap_or(0.75);
        let mut bar = line()
            .px_5()
            .gap_3()
            .h(px(86.))
            .child(
                div()
                    .id("now-playing")
                    .role(Role::Button)
                    .aria_label(format!("Now Playing, {}, {}", player.title, player.podcast))
                    .tab_index(0)
                    .aria_expanded(self.expanded)
                    .cursor_pointer()
                    .focus_visible(move |s| s.border_2().border_color(rgb(p.accent)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.expanded = this.inspector_hidden || !this.expanded;
                        this.inspector_hidden = false;
                        this.menu = false;
                        cx.notify();
                    }))
                    .child(self.cover(&player.podcast, &player.art, 48.)),
            )
            .child(
                column()
                    .w(px(193. / p.zoom.max(1.)))
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(player.title.clone()),
                    )
                    .child(p.sub(player.podcast.clone())),
            )
            .child(
                p.action("−15", "skip", "", "", -15.)
                    .aria_label("Skip back 15 seconds"),
            )
            .child(
                p.simple(
                    if player.buffering {
                        "Loading"
                    } else if player.playing {
                        "Pause"
                    } else {
                        "Play"
                    },
                    "toggle",
                )
                .w(px(70.)),
            )
            .child(
                p.action("+30", "skip", "", "", 30.)
                    .aria_label("Skip forward 30 seconds"),
            )
            .child(
                column().flex_1().child(track).child(
                    line()
                        .justify_between()
                        .child(p.sub(time(player.position)))
                        .child(p.sub(time(duration))),
                ),
            )
            .child(p.action(format!("{}×", player.speed), "speed", "", "", next))
            .child(
                p.button(if player.sleep { "Sleep •" } else { "Sleep" })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.timer = !this.timer;
                        cx.notify()
                    })),
            )
            .child(p.action("Queue", "browse", "playlist", &player.key, 0.));
        if player.chapters > 0 {
            bar = bar
                .child(
                    p.action("|‹", "chapter", "", "", -1.)
                        .aria_label("Previous chapter"),
                )
                .child(
                    p.action("›|", "chapter", "", "", 1.)
                        .aria_label("Next chapter"),
                );
        }
        base.when(self.timer, |s| {
            s.child(
                line()
                    .justify_end()
                    .pt_2()
                    .pr_4()
                    .child(p.sub("Stop playback"))
                    .children(
                        [
                            ("15 min", 15.),
                            ("30 min", 30.),
                            ("60 min", 60.),
                            ("End of episode", -1.),
                            ("Off", 0.),
                        ]
                        .into_iter()
                        .map(|(label, n)| {
                            p.button(label).on_click(cx.listener(move |this, _, _, cx| {
                                send("sleep", "", "", n);
                                this.timer = false;
                                cx.notify()
                            }))
                        }),
                    ),
            )
        })
        .child(bar)
    }
}

impl Render for Client {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.colors = Palette::new(window);
        self.colors.zoom = self.zoom;
        let p = self.colors;
        let message = [&self.message, &self.player.error, &self.library.error]
            .into_iter()
            .find(|s| !s.is_empty())
            .cloned();
        let root = column()
            .id("podlist-root")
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
                s.child(
                    div()
                        .id("notice")
                        .role(Role::Alert)
                        .aria_label(text.clone())
                        .px_4()
                        .py_2()
                        .text_color(rgb(p.warning))
                        .child(text),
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
                        .font_weight(FontWeight::BOLD)
                        .text_size(px(32. * p.zoom))
                        .child("PodList"),
                )
                .child(if self.library.busy {
                    "Opening Library…"
                } else {
                    "Listen locally or sync with a PodList server."
                })
                .when(!self.library.busy, |s| {
                    s.child(
                        welcome_buttons()
                            .child(p.simple(session::local_action_label(), "standalone"))
                            .child(p.action("Connect to server…", "prompt", "connect", "", 0.)),
                    )
                })
                .when_some(self.overlay(cx), |s, modal| s.child(modal));
        }
        root.relative()
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .when(!self.sidebar_hidden, |s| s.child(self.sidebar(cx)))
                    .child(self.entries(cx))
                    .when(!self.inspector_hidden, |s| s.child(self.inspector(cx))),
            )
            .child(self.transport(cx))
            .when_some(self.overlay(cx), |s, modal| s.child(modal))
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
    rows: Selection,
}
impl Batch {
    pub(super) fn apply(&self, action: &str, target: &str, boundary: Option<usize>) {
        if self.rows.spans.is_empty() {
            return;
        }
        let payload = serde_json::json!({"generation": self.generation,"ranges":self.rows.spans,"target":target,"boundary":boundary});
        send("batch", action, &payload.to_string(), 0.);
    }
}
impl Render for Batch {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::new(window);
        div()
            .rounded_md()
            .bg(rgb(p.accent))
            .text_color(rgb(p.bg))
            .px_3()
            .py_2()
            .child(format!("{} selected", self.rows.count()))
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
    fn batch_panel(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        let batch = self.batch();
        let action = |label: &str, operation: &'static str, target: &str| {
            let selected = batch.clone();
            let target = target.to_owned();
            p.button(label.to_string())
                .on_click(cx.listener(move |this, _, window, cx| {
                    selected.apply(operation, &target, None);
                    this.multi = Selection::default();
                    this.menu = false;
                    this.focus.focus(window, cx);
                    cx.notify();
                }))
        };
        let count = batch.rows.count();
        let mut panel = column()
            .p_4()
            .gap_2()
            .id("episode-actions")
            .role(Role::Group)
            .aria_label("Episode actions")
            .child(
                line()
                    .justify_between()
                    .child(format!("{count} selected"))
                    .child(
                        p.button("Done")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.multi = Selection::default();
                                this.menu = false;
                                this.focus.focus(window, cx);
                                cx.notify();
                            })),
                    ),
            );
        if count == 1
            && let Some(row) = self.current()
        {
            panel = panel
                .child(row.title.clone())
                .child(p.action("Play now", "play", &row.id, self.playlist(), 0.))
                .child(p.action("Copy episode link", "copy", &row.id, "", 0.));
        }
        panel = panel
            .child(
                line()
                    .flex_wrap()
                    .child(action("Star", "star", ""))
                    .child(action("Unstar", "unstar", "")),
            )
            .child(
                line()
                    .flex_wrap()
                    .child(action("Mark played", "played", ""))
                    .child(action("Mark unplayed", "unplayed", "")),
            )
            .child(
                line()
                    .flex_wrap()
                    .child(action("Play next", "next", ""))
                    .child(action("Play last", "add", "")),
            );
        if !self.playlist().is_empty() {
            if self.library.query.is_empty() {
                panel = panel.child(
                    line()
                        .flex_wrap()
                        .child(action("Move up", "up", ""))
                        .child(action("Move down", "down", "")),
                );
            }
            panel = panel.child(action("Remove from Playlist", "remove", ""));
        }
        panel.child(p.sub("Add to Playlist")).children(
            self.library
                .items
                .iter()
                .filter(|i| i.scope == "playlist")
                .map(|i| {
                    action(&i.name, "add", &i.key)
                        .id(format!("add-{}", i.key))
                        .truncate()
                }),
        )
    }
    fn now_panel(&self, cx: &mut Context<Self>) -> Div {
        let p = self.colors;
        let player = &self.player;
        column()
            .p_4()
            .gap_3()
            .child(
                line()
                    .flex_wrap()
                    .justify_between()
                    .child("Now Playing")
                    .child(
                        p.button("Done")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.expanded = false;
                                this.focus.focus(window, cx);
                                cx.notify();
                            })),
                    ),
            )
            .child(self.cover(&player.podcast, &player.art, 190.))
            .child(player.title.clone())
            .child(p.sub(player.podcast.clone()))
            .child(
                line()
                    .flex_wrap()
                    .child(p.simple(if player.playing { "Pause" } else { "Resume" }, "toggle"))
                    .child(p.simple("Stop", "stop"))
                    .child(p.action("Entries", "browse", "playlist", &player.key, 0.)),
            )
            .child(p.sub(if player.chapter_list.is_empty() {
                "No chapters"
            } else {
                "Chapters"
            }))
            .children(player.chapter_list.iter().enumerate().map(|(i, c)| {
                let active = c.start <= player.position
                    && player
                        .chapter_list
                        .get(i + 1)
                        .is_none_or(|n| n.start > player.position);
                p.action(
                    format!("{}  {}", time(c.start), c.title),
                    "seek",
                    "",
                    "",
                    c.start,
                )
                .aria_selected(active)
                .truncate()
                .when(active, |s| s.border_2().border_color(rgb(p.accent)))
            }))
    }
}
