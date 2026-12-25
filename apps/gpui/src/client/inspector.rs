//! The right panel's Episode detail and the bulk-action panel, laid out like
//! the web's Episode panel: Artwork, podcast, title and facts, then one action
//! row (Played · Download · Play · Add · Star), Playlist actions and show notes.
//! Play Next and Play Last send an empty Playlist, which core resolves to the
//! chosen target Playlist.

use super::assets::icon;
use super::ui::{column, length, line, not_synced};
use super::*;
use podlist_core::domain::links::PodListLink;

/// One captioned round control in the action row.
fn captioned(p: Palette, control: Stateful<Div>, caption: &'static str) -> Div {
    column()
        .items_center()
        .gap_1()
        .w(px(64. * p.zoom.max(1.)))
        .flex_none()
        .child(control)
        .child(
            div()
                .text_size(px(12. * p.zoom))
                .text_color(rgb(p.secondary))
                .child(caption),
        )
}

impl Client {
    pub(super) fn inspector(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        let body = div()
            .id(("inspector", self.selected.unwrap_or(0)))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .role(Role::Complementary)
            .aria_label("Episode")
            .overflow_y_scroll()
            .pt_2()
            .pb_6();
        if let Some(t) = self.docked().cloned() {
            return body.child(self.docked_editor(&t, cx));
        }
        if self.multi.is_batch() || self.menu {
            return body.child(self.batch_panel(cx));
        }
        let Some(r) = self.shown() else {
            return body.child(
                column()
                    .px_5()
                    .py_8()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(20. * p.zoom))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Select an Episode"),
                    )
                    .child(
                        div()
                            .text_size(p.small())
                            .text_color(rgb(p.secondary))
                            .child("Its details, actions and show notes appear here."),
                    ),
            );
        };
        let id = r.id.clone();
        let list = self.playlist().to_owned();
        let playing = self.player.id == id
            && self.player.playing
            && (list.is_empty() || self.player.key == list);
        let (download_icon, download_label, download_caption, operation) = match r.download.as_str()
        {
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
        };
        let send_on = |op: &'static str, value: &str, n: f64| {
            let (id, value) = (id.clone(), value.to_owned());
            move |_: &ClickEvent, _: &mut Window, _: &mut App| send(op, &id, &value, n)
        };
        let played = p
            .round(
                "insp-played",
                "check",
                if r.played {
                    "Mark unplayed"
                } else {
                    "Mark played"
                },
                44.,
                if r.played { p.positive } else { p.ink },
            )
            .bg(rgb(p.rail))
            .aria_toggled(if r.played_unknown {
                Toggled::Mixed
            } else if r.played {
                Toggled::True
            } else {
                Toggled::False
            })
            .on_click(send_on("played", "", (!r.played) as u8 as f64));
        let download = p
            .round("insp-download", download_icon, download_label, 44., p.ink)
            .bg(rgb(p.rail))
            .on_click(send_on(operation, "", 0.));
        let play = div()
            .id("insp-play")
            .role(Role::Button)
            .aria_label(if playing { "Pause" } else { "Play" })
            .tab_index(0)
            .focus_visible(move |s| s.border_2().border_color(rgb(p.ink)))
            .flex()
            .items_center()
            .justify_center()
            .size(px(52.))
            .rounded_full()
            .cursor_pointer()
            .bg(rgb(p.accent))
            .on_click({
                let (id, list) = (id.clone(), list.clone());
                move |_, _, _| {
                    if playing {
                        send("toggle", "", "", 0.)
                    } else {
                        send("play", &id, &list, 0.)
                    }
                }
            })
            .child(icon(
                if playing { "pause-fill" } else { "play-fill" },
                22.,
                p.on_accent,
            ));
        let add = p
            .round("insp-add", "plus", "Add to Playlist", 44., p.ink)
            .bg(rgb(if self.chooser { p.tint } else { p.rail }))
            .aria_expanded(self.chooser)
            .on_click(cx.listener(|this, _, _, cx| {
                this.chooser = !this.chooser;
                cx.notify()
            }));
        let star = p
            .round(
                "insp-star",
                if r.starred { "star-fill" } else { "star" },
                if r.starred { "Unstar" } else { "Star" },
                44.,
                if r.starred { p.star } else { p.ink },
            )
            .bg(rgb(p.rail))
            .aria_toggled(if r.starred_unknown {
                Toggled::Mixed
            } else if r.starred {
                Toggled::True
            } else {
                Toggled::False
            })
            .on_click(send_on("star", "", (!r.starred) as u8 as f64));
        let mut facts = vec![r.date.clone()];
        if r.duration > 0. {
            facts.push(length(r.duration));
        }
        if r.played {
            facts.push("Played".into());
        }
        facts.extend(not_synced(r));
        if r.download == "stored" {
            facts.push("Downloaded".into());
        }
        let mut panel = column()
            .gap_4()
            .px_5()
            .pt_3()
            .child(self.cover(&r.podcast, &r.art, 112.))
            .child(
                column()
                    .gap_1()
                    .child(
                        div()
                            .text_size(p.small())
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(p.accent))
                            .child(r.podcast.clone()),
                    )
                    .child(
                        div()
                            .id("insp-title")
                            .role(Role::Heading)
                            .aria_label(r.title.clone())
                            .text_size(px(20. * p.zoom))
                            .line_height(px(26. * p.zoom))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(r.title.clone()),
                    )
                    .child(p.sub(facts.join(" · "))),
            )
            .child(
                div()
                    .id("insp-actions")
                    .role(Role::Toolbar)
                    .aria_label("Episode actions")
                    .flex()
                    .flex_wrap()
                    .gap_y_2()
                    .justify_between()
                    .items_start()
                    .child(captioned(
                        p,
                        played,
                        if r.played { "Unplayed" } else { "Played" },
                    ))
                    .child(captioned(p, download, download_caption))
                    .child(captioned(p, play, if playing { "Pause" } else { "Play" }))
                    .child(captioned(p, add, "Add"))
                    .child(captioned(
                        p,
                        star,
                        if r.starred { "Unstar" } else { "Star" },
                    )),
            )
            .child(
                line()
                    .flex_wrap()
                    .child(
                        p.icon_button("insp-next", "list-start", "Play Next")
                            .on_click(send_on("add", "", 1.)),
                    )
                    .child(
                        p.icon_button("insp-last", "list-end", "Play Last")
                            .on_click(send_on("add", "", 0.)),
                    ),
            );
        if self.chooser {
            panel = panel.child(
                div()
                    .id("insp-chooser")
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_2()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(p.rule))
                    .bg(rgb(p.card))
                    .role(Role::Menu)
                    .aria_label("Add to Playlist")
                    .children(
                        self.library
                            .items
                            .iter()
                            .filter(|v| v.scope == "playlist")
                            .enumerate()
                            .map(|(n, item)| {
                                let target = item.key.clone();
                                let episode = id.clone();
                                div()
                                    .id(("add-to", n))
                                    .role(Role::MenuItem)
                                    .aria_label(item.name.clone())
                                    .tab_index(0)
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .px_2()
                                    .h(px(34.))
                                    .rounded_md()
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(rgb(p.rail)))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        send("add", &episode, &target, 0.);
                                        this.chooser = false;
                                        cx.notify();
                                    }))
                                    .child(icon("list-music", 16., p.secondary))
                                    .child(div().flex_1().truncate().child(item.name.clone()))
                                    .when(item.active, |s| s.child(p.sub("Active")))
                            }),
                    ),
            );
        }
        if !list.is_empty() {
            panel = panel.child(
                line()
                    .flex_wrap()
                    .when(self.library.query.is_empty(), |s| {
                        s.child(p.action("Move up", "move", &id, &list, -1.))
                            .child(p.action("Move down", "move", &id, &list, 1.))
                    })
                    .child(
                        p.button("Remove from Playlist")
                            .text_color(rgb(p.warning))
                            .on_click(cx.listener(|this, _, _, cx| this.remove_selected(cx))),
                    ),
            );
        }
        panel = panel
            .child(
                line()
                    .flex_wrap()
                    .child(self.copy_link(PodListLink::Episode(id.clone()), "insp-copy", cx))
                    .when(!r.url.is_empty(), |s| {
                        let url = r.url.clone();
                        s.child(
                            p.icon_button("insp-web", "external-link", "Website")
                                .on_click(move |_, _, _| send("link", "", &url, 0.)),
                        )
                    }),
            )
            .child(
                div()
                    .id("insp-notes-heading")
                    .role(Role::Heading)
                    .aria_label("Show notes")
                    .mt_2()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Show notes"),
            )
            .child(self.notes_body(self.shown_notes()));
        // Browsing: the Episode replaced the target Playlist; Close returns it.
        body.when(
            (list.is_empty() || !self.three_pane()) && self.opened,
            |s| {
                s.child(
                    line().justify_end().px_3().child(
                        p.round("insp-close", "x", "Close Episode", 36., p.secondary)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.opened = false;
                                this.focus.focus(window, cx);
                                cx.notify();
                            })),
                    ),
                )
            },
        )
        .child(panel)
    }

    pub(super) fn batch_panel(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        let batch = self.batch();
        let action =
            |key: String, label: String, name: &'static str, op: &'static str, target: &str| {
                let selected = batch.clone();
                let target = target.to_owned();
                p.icon_button(SharedString::from(format!("bulk-{key}")), name, label)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        selected.apply(op, &target, None);
                        if op == "remove" {
                            let n = selected.rows_count();
                            this.show_toast(
                                if n == 1 {
                                    "Removed 1 Entry".into()
                                } else {
                                    format!("Removed {n} Entries")
                                },
                                true,
                            );
                        }
                        this.multi = Selection::default();
                        this.menu = false;
                        this.focus.focus(window, cx);
                        cx.notify();
                    }))
            };
        let pair = |a: Stateful<Div>, b: Stateful<Div>| line().flex_wrap().child(a).child(b);
        let count = batch.rows_count();
        let mut panel = div()
            .id("episode-actions")
            .flex()
            .flex_col()
            .px_5()
            .pt_3()
            .gap_3()
            .role(Role::Group)
            .aria_label("Episode actions")
            .child(
                line()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(20. * p.zoom))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(if batch.rows.all_matches {
                                "All matches selected".to_string()
                            } else {
                                format!("{count} selected")
                            }),
                    )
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
        if batch.rows.all_matches {
            panel = panel.child(p.sub("Actions apply to all matches when search finishes."));
        } else if count == 1
            && let Some(row) = self.current()
        {
            let (id, list) = (row.id.clone(), self.playlist().to_owned());
            panel = panel
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .child(row.title.clone()),
                )
                .child(
                    p.icon_button("bulk-play", "play", "Play now")
                        .on_click(move |_, _, _| send("playRow", &id, &list, 0.)),
                );
        }
        let a = |key: &str, label: &str, name, op| action(key.into(), label.into(), name, op, "");
        panel = panel
            .child(pair(
                a("next", "Play Next", "list-start", "next"),
                a("last", "Play Last", "list-end", "add"),
            ))
            .child(pair(
                a("star", "Star", "star-fill", "star"),
                a("unstar", "Unstar", "star", "unstar"),
            ))
            .child(pair(
                a("played", "Mark played", "check", "played"),
                a("unplayed", "Mark unplayed", "rotate-ccw", "unplayed"),
            ));
        if !self.playlist().is_empty() {
            if self.library.query.is_empty() {
                panel = panel.child(pair(
                    a("up", "Move up", "list-start", "up"),
                    a("down", "Move down", "list-end", "down"),
                ));
            }
            panel = panel.child(a("remove", "Remove from Playlist", "trash", "remove"));
        }
        panel.child(p.sub("Add to Playlist")).children(
            self.library
                .items
                .iter()
                .filter(|i| i.scope == "playlist")
                .map(|i| {
                    action(
                        format!("add-{}", i.key),
                        i.name.clone(),
                        "list-music",
                        "add",
                        &i.key,
                    )
                }),
        )
    }
}
