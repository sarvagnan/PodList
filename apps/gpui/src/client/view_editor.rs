//! The docked View editor: every condition as a row, applied live through
//! `saveView` so the list beside it previews the result and Undo takes each
//! change back. Exact Length and Published between two dates use text
//! fields; their unsaved text is kept as a draft until applied or cancelled.

use super::Client;
use super::editors::{
    Confirm, LENGTH, PLAYED, PUBLISHED, SHOW, SORT, STARRED, published_days, set_podcast_mode,
    toggle_podcast, view_json, view_of,
};
use super::filters::{self, DATE_ORDER, LENGTH_HINT};
use super::session::{ToolViewRow, ToolsSnapshot, send};
use gpui::{prelude::*, *};
use jiff::tz::TimeZone;
use podlist_core::domain::types::{PodcastFilter, PodcastFilterMode, PublishedFilter, View};
use std::time::{Duration, Instant};

/// How long a sent View stands in for a snapshot that has not caught up.
const PENDING: Duration = Duration::from_secs(3);

impl Client {
    /// The View as last edited here: the snapshot, or a newer edit still on
    /// its way to the session.
    pub(super) fn view_base(&self, row: &ToolViewRow) -> View {
        let saved = view_of(row);
        let latest = self
            .input
            .pending
            .iter()
            .rev()
            .find(|(v, at)| v.id == saved.id && at.elapsed() < PENDING)
            .map(|(v, _)| v);
        match latest {
            Some(v) if *v != saved => v.clone(),
            _ => saved,
        }
    }

    /// Change the docked View, building on edits not yet in the snapshot.
    pub(super) fn edit_view(&mut self, id: &str, edit: impl FnOnce(&mut View)) {
        let Some(row) = self
            .docked()
            .and_then(|t| t.views.iter().find(|v| v.id == id))
            .cloned()
        else {
            return;
        };
        let mut view = self.view_base(&row);
        let before = view.clone();
        edit(&mut view);
        if view == before {
            return;
        }
        send("saveView", "", &view_json(&view), 0.);
        let saved = view_of(&row);
        self.input
            .pending
            .retain(|(v, at)| at.elapsed() < PENDING && *v != saved);
        self.input.pending.push((view, Instant::now()));
    }

    fn docked_view(&self) -> Option<ToolViewRow> {
        let t = self.docked()?;
        t.views.iter().find(|v| v.id == t.focus_key).cloned()
    }

    /// The saved value a docked field edits.
    pub(super) fn field_base(&self, name: &str) -> Option<String> {
        let t = self.docked()?;
        if name == "playlist-name" {
            return t
                .playlists
                .iter()
                .find(|p| p.id == t.focus_key)
                .map(|p| p.name.clone());
        }
        let row = t.views.iter().find(|v| v.id == t.focus_key)?;
        let v = self.view_base(row);
        let tz = TimeZone::system();
        let day = |end: bool| {
            filters::between(&v.filter)
                .and_then(|(from, to)| if end { to } else { from })
                .map(|ms| filters::ms_date(ms, &tz))
                .unwrap_or_default()
        };
        Some(match name {
            "view-name" => v.name.clone(),
            "view-text" => v.filter.text.clone().unwrap_or_default(),
            "view-from" => day(false),
            "view-to" => day(true),
            "view-min" => filters::minutes_text(v.filter.min_duration),
            "view-max" => filters::minutes_text(v.filter.max_duration),
            _ => return None,
        })
    }

    /// Apply a condition field. On a mistake the text stays, with a message.
    pub(super) fn apply_filter_field(&mut self, name: &'static str) -> bool {
        let Some(row) = self.docked_view() else {
            return false;
        };
        let text = self.dock_text(name);
        let base = self.view_base(&row).filter;
        let tz = TimeZone::system();
        let next = match name {
            "view-text" => {
                let mut f = base.clone();
                let words = text.trim();
                f.text = (!words.is_empty()).then(|| words.to_owned());
                Ok(f)
            }
            "view-from" | "view-to" => {
                filters::with_date(&base, name == "view-to", &text, &tz).map_err(str::to_owned)
            }
            "view-min" | "view-max" => filters::with_length(&base, name == "view-max", &text),
            _ => return false,
        };
        match next {
            Ok(filter) => {
                self.edit_view(&row.id, move |v| v.filter = filter);
                self.fields.remove(name);
                self.input.errors.remove(name);
                // Fixing one end of a reversed pair clears the other's message.
                let other = match name {
                    "view-from" => "view-to",
                    "view-to" => "view-from",
                    "view-min" => "view-max",
                    _ => "view-min",
                };
                if self
                    .input
                    .errors
                    .get(other)
                    .is_some_and(|e| e == DATE_ORDER || e.starts_with("At most must be"))
                {
                    self.input.errors.remove(other);
                }
                self.forget_draft(name);
                true
            }
            Err(e) => {
                self.input.errors.insert(name, e);
                false
            }
        }
    }

    /// A small label over a field.
    fn labelled(&self, label: &str, field: Stateful<Div>) -> Div {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1()
            .child(self.colors.sub(label.to_owned()))
            .child(field)
    }

    pub(super) fn view_editor(
        &self,
        row: &ToolViewRow,
        t: &ToolsSnapshot,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.colors;
        let view = self.view_base(row);
        let f = &view.filter;
        let vid = row.id.clone();
        let set = |edit: fn(&mut View, usize), i: usize| {
            let id = vid.clone();
            move |this: &mut Self| this.edit_view(&id, move |v| edit(v, i))
        };

        // Published: presets, an unlisted "past N days", or between two dates.
        let between = filters::between(f);
        let mut published: Vec<Stateful<Div>> = PUBLISHED
            .iter()
            .enumerate()
            .map(|(i, (label, days))| {
                self.chip(
                    format!("pub-{i}"),
                    label,
                    published_days(f) == *days && between.is_none(),
                    set(
                        |v, i| {
                            v.filter.published = PUBLISHED[i]
                                .1
                                .map(|days| PublishedFilter::LastDays { days })
                        },
                        i,
                    ),
                    cx,
                )
            })
            .collect();
        if let Some(days) =
            published_days(f).filter(|d| !PUBLISHED.iter().any(|(_, p)| *p == Some(*d)))
        {
            published.push(self.chip(
                "pub-days".into(),
                &format!("Past {days} days"),
                true,
                |_: &mut Self| {},
                cx,
            ));
        }
        let tz = TimeZone::system();
        let between_label =
            filters::between_label(f, &tz).unwrap_or_else(|| "Between dates…".to_owned());
        published.push(self.chip(
            "pub-between".into(),
            &between_label,
            between.is_some(),
            set(
                |v, _| {
                    if filters::between(&v.filter).is_none() {
                        v.filter.published = Some(PublishedFilter::Between {
                            from: None,
                            to: None,
                        });
                    }
                },
                0,
            ),
            cx,
        ));

        let played = PLAYED
            .iter()
            .enumerate()
            .map(|(i, (label, value))| {
                self.chip(
                    format!("played-{i}"),
                    label,
                    f.played == *value,
                    set(|v, i| v.filter.played = PLAYED[i].1, i),
                    cx,
                )
            })
            .collect();
        let starred = STARRED
            .iter()
            .enumerate()
            .map(|(i, (label, value))| {
                self.chip(
                    format!("star-{i}"),
                    label,
                    f.starred == *value,
                    set(|v, i| v.filter.starred = STARRED[i].1, i),
                    cx,
                )
            })
            .collect();
        let in_playlist = [("Any", false), ("Not in a Playlist", true)]
            .iter()
            .enumerate()
            .map(|(i, (label, value))| {
                self.chip(
                    format!("inpl-{i}"),
                    label,
                    f.not_in_any_playlist.unwrap_or(false) == *value,
                    set(
                        |v, i| v.filter.not_in_any_playlist = (i == 1).then_some(true),
                        i,
                    ),
                    cx,
                )
            })
            .collect();

        // Length: presets, or exact minutes for either end.
        let preset = LENGTH
            .iter()
            .position(|(_, min, max)| f.min_duration == *min && f.max_duration == *max);
        let custom = self.input.custom_length.as_deref() == Some(row.id.as_str())
            || preset.is_none()
            || self.dock_open("view-min")
            || self.dock_open("view-max");
        let mut length: Vec<Stateful<Div>> = LENGTH
            .iter()
            .enumerate()
            .map(|(i, (label, _, _))| {
                let id = vid.clone();
                self.chip(
                    format!("len-{i}"),
                    label,
                    preset == Some(i) && !custom,
                    move |this: &mut Self| {
                        this.input.custom_length = None;
                        for name in ["view-min", "view-max"] {
                            this.fields.remove(name);
                            this.input.errors.remove(name);
                            this.forget_draft(name);
                        }
                        this.edit_view(&id, |v| {
                            v.filter.min_duration = LENGTH[i].1;
                            v.filter.max_duration = LENGTH[i].2;
                        });
                    },
                    cx,
                )
            })
            .collect();
        length.push({
            let id = vid.clone();
            self.chip(
                "len-custom".into(),
                "Exact…",
                custom,
                move |this: &mut Self| this.input.custom_length = Some(id.clone()),
                cx,
            )
        });

        let sort = SORT
            .iter()
            .enumerate()
            .map(|(i, (label, value))| {
                self.chip(
                    format!("sort-{i}"),
                    label,
                    view.sort == *value,
                    set(|v, i| v.sort = SORT[i].1, i),
                    cx,
                )
            })
            .collect();
        let show = SHOW
            .iter()
            .enumerate()
            .map(|(i, (label, value))| {
                self.chip(
                    format!("show-{i}"),
                    label,
                    view.limit == *value,
                    set(|v, i| v.limit = SHOW[i].1, i),
                    cx,
                )
            })
            .collect();

        let mode = f.podcasts.as_ref().map(|p| p.mode);
        let chosen: Vec<&str> = f
            .podcasts
            .as_ref()
            .map(|p| p.subscription_ids.iter().map(String::as_str).collect())
            .unwrap_or_default();
        let effective = mode.or(self.pod_mode);
        let modes = [
            ("Any", None),
            ("Only these", Some(PodcastFilterMode::Include)),
            ("All except these", Some(PodcastFilterMode::Exclude)),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (label, m))| {
            let id = vid.clone();
            // A mode with no Podcasts chosen yet waits for the first choice.
            self.chip(
                format!("podmode-{i}"),
                label,
                effective == m,
                move |this: &mut Self| {
                    this.pod_mode = m;
                    this.edit_view(&id, |v| set_podcast_mode(&mut v.filter, m));
                },
                cx,
            )
        })
        .collect();
        let pick_mode = effective;
        let podcasts = t
            .podcasts
            .iter()
            .enumerate()
            .map(|(i, pod)| {
                let id = vid.clone();
                let pod_id = pod.id.clone();
                let picked = chosen.contains(&pod.id.as_str());
                let pick_mode = pick_mode.unwrap_or(PodcastFilterMode::Include);
                self.chip(
                    format!("pod-{i}"),
                    &pod.title,
                    picked,
                    move |this: &mut Self| {
                        let pod_id = pod_id.clone();
                        this.edit_view(&id, move |v| {
                            if v.filter.podcasts.is_none() {
                                v.filter.podcasts = Some(PodcastFilter {
                                    mode: pick_mode,
                                    subscription_ids: Vec::new(),
                                });
                            }
                            toggle_podcast(&mut v.filter, &pod_id);
                        });
                    },
                    cx,
                )
                .role(Role::CheckBox)
                .max_w(px(300.))
                .truncate()
            })
            .collect::<Vec<_>>();

        let id = row.id.clone();
        let name = view.name.clone();
        let renaming = self.editing == Some("view-name") || self.dock_open("view-name");
        let unapplied = |names: &[&str]| names.iter().any(|n| self.dock_unsaved(n));
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(p.sub("Name"))
                    .when(!renaming, |s| {
                        s.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(name.clone()),
                                )
                                .child(p.button("Rename").id("view-rename").on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.begin_edit("view-name", &name);
                                        cx.notify();
                                    },
                                ))),
                        )
                    })
                    .when(renaming, |s| {
                        s.child(self.field_showing(
                            "view-name",
                            "View name",
                            "View name",
                            self.dock_text("view-name"),
                            cx,
                        ))
                        .children(self.field_error(&["view-name"]))
                        .child(self.save_cancel("view-name", cx))
                    }),
            )
            .child(p.sub(format!(
                "Matches {} Episode{} · changes apply as you make them; Undo takes one back.",
                row.count,
                if row.count == 1 { "" } else { "s" }
            )))
            .child(
                self.condition("Published", published)
                    .when(between.is_some(), |s| {
                        s.child(
                            div()
                                .flex()
                                .gap_2()
                                .child(self.labelled(
                                    "From",
                                    self.field_showing(
                                        "view-from",
                                        "Published from",
                                        "YYYY-MM-DD",
                                        self.dock_text("view-from"),
                                        cx,
                                    ),
                                ))
                                .child(self.labelled(
                                    "To",
                                    self.field_showing(
                                        "view-to",
                                        "Published to",
                                        "YYYY-MM-DD",
                                        self.dock_text("view-to"),
                                        cx,
                                    ),
                                )),
                        )
                        .children(self.field_error(&["view-from", "view-to"]))
                        .child(p.sub(
                            if unapplied(&["view-from", "view-to"]) {
                                "Not applied yet · Return or Tab applies, Escape reverts"
                            } else {
                                "Days on this computer's calendar · leave one empty for no limit"
                            },
                        ))
                    }),
            )
            .child(self.condition("Podcasts", modes).when(
                pick_mode.is_some() || !chosen.is_empty(),
                |s| {
                    s.child(
                        div()
                            .id("choose-podcasts")
                            .flex()
                            .flex_wrap()
                            .gap_1()
                            .role(Role::Group)
                            .aria_label("Choose Podcasts")
                            .children(podcasts),
                    )
                },
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(p.sub("Mentions").font_weight(FontWeight::MEDIUM))
                    .child(self.field_showing(
                        "view-text",
                        "Mentions",
                        "Any words",
                        self.dock_text("view-text"),
                        cx,
                    ))
                    .when(unapplied(&["view-text"]), |s| {
                        s.child(p.sub("Not applied yet · Return applies, Escape reverts"))
                    }),
            )
            .child(self.condition("Played", played))
            .child(self.condition("Starred", starred))
            .child(self.condition("In a Playlist", in_playlist))
            .child(self.condition("Length", length).when(custom, |s| {
                s.child(
                    div()
                        .flex()
                        .gap_2()
                        .child(self.labelled(
                            "At least (minutes)",
                            self.field_showing(
                                "view-min",
                                "Length at least, in minutes",
                                "Any",
                                self.dock_text("view-min"),
                                cx,
                            ),
                        ))
                        .child(self.labelled(
                            "At most (minutes)",
                            self.field_showing(
                                "view-max",
                                "Length at most, in minutes",
                                "Any",
                                self.dock_text("view-max"),
                                cx,
                            ),
                        )),
                )
                .children(self.field_error(&["view-min", "view-max"]))
                .child(p.sub(if unapplied(&["view-min", "view-max"]) {
                    "Not applied yet · Return or Tab applies, Escape reverts"
                } else {
                    LENGTH_HINT
                }))
            }))
            .child(self.condition("Sort", sort))
            .child(self.condition("Show", show))
            .child(
                div().pt_2().border_t_1().border_color(rgb(p.rule)).child(
                    p.button("Delete View…")
                        .id("view-delete")
                        .text_color(rgb(p.warning))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.ask(Confirm {
                                title: format!("Delete the View “{}”?", row_name(this, &id)),
                                detail:
                                    "Its Episodes stay in the Library. Undo brings the View back."
                                        .into(),
                                button: "Delete View",
                                action: "deleteView",
                                id: id.clone(),
                                value: String::new(),
                                number: 0.,
                                done: "Deleted View".into(),
                                undoable: true,
                            });
                            cx.notify();
                        })),
                ),
            )
    }
}

fn row_name(this: &Client, id: &str) -> String {
    this.docked()
        .and_then(|t| t.views.iter().find(|v| v.id == id))
        .map(|v| v.name.clone())
        .unwrap_or_default()
}
