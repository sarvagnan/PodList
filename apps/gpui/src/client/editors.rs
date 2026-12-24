//! Docked editors in the inspector column (View editor, Playlist settings and
//! Podcast settings), confirmation dialogs and the keyboard shortcuts sheet.
//! The View editor itself is in `view_editor.rs` and text fields in
//! `fields.rs`. Editors apply each change through the session's undoable
//! commands, so the list beside them is a live preview.

use super::Client;
use super::feeds::note;
use super::podcast::{self, overrides_json};
use super::session::{ToolPlaylistRow, ToolPodcastRow, ToolViewRow, ToolsSnapshot, send};
use gpui::{prelude::*, *};
use podlist_core::domain::links::PodListLink;
use podlist_core::domain::types::{
    DEFAULT_PLAYLIST_ID, PlaybackSettingsOverride, PlayedFilter, PodcastFilter, PodcastFilterMode,
    PublishedFilter, View, ViewFilter, ViewSort,
};
use std::time::{Duration, Instant};

// ---------------------------------------------------------------------------
// Pure View form rules (unit tested)
// ---------------------------------------------------------------------------

pub const PUBLISHED: [(&str, Option<i64>); 5] = [
    ("Any time", None),
    ("Past day", Some(1)),
    ("Past week", Some(7)),
    ("Past month", Some(30)),
    ("Past 3 months", Some(90)),
];
pub const PLAYED: [(&str, Option<PlayedFilter>); 4] = [
    ("Any", None),
    ("Unplayed", Some(PlayedFilter::Unplayed)),
    ("In progress", Some(PlayedFilter::InProgress)),
    ("Played", Some(PlayedFilter::Played)),
];
pub const STARRED: [(&str, Option<bool>); 3] = [
    ("Any", None),
    ("Starred", Some(true)),
    ("Not starred", Some(false)),
];
/// (label, min seconds, max seconds)
pub const LENGTH: [(&str, Option<f64>, Option<f64>); 4] = [
    ("Any length", None, None),
    ("Under 20 min", None, Some(1200.)),
    ("20–60 min", Some(1200.), Some(3600.)),
    ("Over 1 hour", Some(3600.), None),
];
pub const SORT: [(&str, ViewSort); 4] = [
    ("Newest first", ViewSort::PublishedDesc),
    ("Oldest first", ViewSort::PublishedAsc),
    ("Shortest first", ViewSort::DurationAsc),
    ("Longest first", ViewSort::DurationDesc),
];
pub const SHOW: [(&str, Option<i64>); 5] = [
    ("All", None),
    ("10", Some(10)),
    ("25", Some(25)),
    ("50", Some(50)),
    ("100", Some(100)),
];

pub fn view_of(row: &ToolViewRow) -> View {
    View {
        id: row.id.clone(),
        name: row.name.clone(),
        filter: row.filter.clone(),
        sort: row.sort,
        limit: row.limit,
    }
}

pub fn published_days(f: &ViewFilter) -> Option<i64> {
    match f.published {
        Some(PublishedFilter::LastDays { days }) => Some(days),
        _ => None,
    }
}

/// Toggle a Podcast in an include/exclude list; an empty list means Any.
pub fn toggle_podcast(filter: &mut ViewFilter, id: &str) {
    let mut podcasts = filter.podcasts.take().unwrap_or(PodcastFilter {
        mode: PodcastFilterMode::Include,
        subscription_ids: Vec::new(),
    });
    if let Some(i) = podcasts.subscription_ids.iter().position(|s| s == id) {
        podcasts.subscription_ids.remove(i);
    } else {
        podcasts.subscription_ids.push(id.to_owned());
    }
    if !podcasts.subscription_ids.is_empty() {
        filter.podcasts = Some(podcasts);
    }
}

/// Switch between include and exclude, keeping the chosen Podcasts.
pub fn set_podcast_mode(filter: &mut ViewFilter, mode: Option<PodcastFilterMode>) {
    match mode {
        None => filter.podcasts = None,
        Some(mode) => {
            if let Some(p) = filter.podcasts.as_mut() {
                p.mode = mode;
            }
        }
    }
}

fn key(name: &str) -> String {
    name.trim().to_lowercase()
}

/// Case and surrounding spaces do not distinguish names. Returns the clash.
pub fn name_clash<'a>(
    names: impl IntoIterator<Item = (&'a str, &'a str)>,
    candidate: &str,
    own_id: &str,
) -> Option<&'a str> {
    let wanted = key(candidate);
    names
        .into_iter()
        .find(|(id, name)| *id != own_id && key(name) == wanted)
        .map(|(_, name)| name)
}

pub fn unique_name<'a>(names: impl IntoIterator<Item = &'a str> + Clone, base: &str) -> String {
    (1..)
        .map(|n| {
            if n == 1 {
                base.to_owned()
            } else {
                format!("{base} {n}")
            }
        })
        .find(|candidate| !names.clone().into_iter().any(|n| key(n) == key(candidate)))
        .unwrap_or_else(|| base.to_owned())
}

/// A random version 4 UUID without another dependency.
pub fn new_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut bytes = [0u8; 16];
    for half in bytes.chunks_mut(8) {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or_default(),
        );
        half.copy_from_slice(&h.finish().to_le_bytes());
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

pub fn view_json(view: &View) -> String {
    serde_json::to_string(view).unwrap_or_default()
}

pub fn days_ago(deleted_at_ms: i64, now_ms: i64) -> String {
    match (now_ms - deleted_at_ms).max(0) / 86_400_000 {
        0 => "Deleted today".into(),
        1 => "Deleted yesterday".into(),
        n => format!("Deleted {n} days ago"),
    }
}

// ---------------------------------------------------------------------------
// Dialog state
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Confirm {
    pub title: String,
    pub detail: String,
    pub button: &'static str,
    pub action: &'static str,
    pub id: String,
    pub value: String,
    pub number: f64,
    /// Toast after confirming. Undo is offered when the action is undoable.
    pub done: String,
    pub undoable: bool,
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub text: String,
    pub undo: bool,
    pub at: Instant,
}

pub const TOAST_SECONDS: u64 = 6;
pub const ARM_SECONDS: u64 = 5;

impl Client {
    // -----------------------------------------------------------------------
    // Docked editors
    // -----------------------------------------------------------------------

    pub(super) fn docked(&self) -> Option<&ToolsSnapshot> {
        match &self.panel {
            super::session::PanelState::Tools(t)
                if !t.focus_key.is_empty()
                    && self.dock.as_deref() == Some(t.focus_key.as_str()) =>
            {
                Some(t)
            }
            _ => None,
        }
    }

    pub(super) fn open_dock(&mut self, tab: &str, key: &str) {
        self.reset_dock_fields();
        self.dock = Some(key.to_owned());
        self.inspector_hidden = false;
        self.expanded = false;
        self.menu = false;
        self.editing = None;
        send("tools", tab, key, 0.);
    }

    pub(super) fn close_dock(&mut self) {
        if self.docked().is_some() {
            send("closePanel", "", "", 0.);
            self.panel = super::session::PanelState::None;
        }
        self.reset_dock_fields();
        self.dock = None;
    }

    pub(super) fn new_view(&mut self) {
        let names: Vec<String> = self
            .library
            .items
            .iter()
            .filter(|i| i.scope == "view")
            .map(|i| i.name.clone())
            .collect();
        let view = View {
            id: new_id(),
            name: unique_name(names.iter().map(String::as_str), "New View"),
            filter: ViewFilter::default(),
            sort: ViewSort::PublishedDesc,
            limit: None,
        };
        self.created_view = Some(view.id.clone());
        send("saveView", "", &view_json(&view), 0.);
        send("browse", "view", &view.id, 0.);
        self.open_dock("views", &view.id);
    }

    /// Save the current Library search as a View with a Mentions condition.
    pub(super) fn save_search(&mut self) {
        let query = self.library.query.trim().to_owned();
        if query.is_empty() {
            return;
        }
        let names: Vec<String> = self
            .library
            .items
            .iter()
            .filter(|i| i.scope == "view")
            .map(|i| i.name.clone())
            .collect();
        let view = View {
            id: new_id(),
            name: unique_name(names.iter().map(String::as_str), &query),
            filter: ViewFilter {
                text: Some(query),
                ..Default::default()
            },
            sort: ViewSort::PublishedDesc,
            limit: None,
        };
        self.created_view = Some(view.id.clone());
        send("saveView", "", &view_json(&view), 0.);
        send("browse", "view", &view.id, 0.);
        self.show_toast(format!("Created View “{}”", view.name), true);
    }

    pub(super) fn show_toast(&mut self, text: String, undo: bool) {
        self.toast = Some(Toast {
            text,
            undo,
            at: Instant::now(),
        });
    }

    pub(super) fn ask(&mut self, confirm: Confirm) {
        self.confirm = Some(confirm);
        self.editing = None;
    }

    pub(super) fn docked_editor(&self, t: &ToolsSnapshot, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        let body = match t.tab.as_str() {
            "views" => t
                .views
                .iter()
                .find(|v| v.id == t.focus_key)
                .map(|v| self.view_editor(v, t, cx)),
            "playlists" => t
                .playlists
                .iter()
                .find(|v| v.id == t.focus_key)
                .map(|v| self.playlist_settings(v, cx)),
            "podcasts" => t
                .podcasts
                .iter()
                .find(|v| v.id == t.focus_key)
                .map(|v| self.podcast_settings(v, cx)),
            _ => None,
        };
        let title = match t.tab.as_str() {
            "views" => "Edit View",
            "playlists" => "Playlist settings",
            _ => "Podcast settings",
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .p_4()
            .id("docked-editor")
            .role(Role::Group)
            .aria_label(title)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .id("dock-title")
                            .role(Role::Heading)
                            .aria_label(title)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(16. * p.zoom))
                            .child(title),
                    )
                    .child(p.button("Done").id("dock-done").on_click(cx.listener(
                        |this, _, window, cx| {
                            this.close_dock();
                            this.focus.focus(window, cx);
                            cx.notify();
                        },
                    ))),
            )
            .child(body.unwrap_or_else(|| p.sub("This item is no longer in the Library.")))
    }

    pub(super) fn chip(
        &self,
        id: String,
        label: &str,
        active: bool,
        on: impl Fn(&mut Self) + 'static,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = self.colors;
        p.button_plain(SharedString::from(id), label.to_owned())
            .role(Role::RadioButton)
            .aria_toggled(if active {
                Toggled::True
            } else {
                Toggled::False
            })
            .when(active, |b| {
                b.bg(rgb(p.accent))
                    .text_color(rgb(p.bg))
                    .hover(move |s| s.bg(rgb(p.accent)))
            })
            .when(!active, |b| {
                b.bg(rgb(p.rail))
                    .text_color(rgb(p.ink))
                    .hover(move |s| s.bg(rgb(p.input)))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                on(this);
                cx.notify();
            }))
    }

    pub(super) fn condition(&self, label: &str, chips: Vec<Stateful<Div>>) -> Div {
        let p = self.colors;
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(p.sub(label.to_owned()).font_weight(FontWeight::MEDIUM))
            .child(
                div()
                    .id(SharedString::from(format!("chips-{label}")))
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .role(Role::RadioGroup)
                    .aria_label(label.to_owned())
                    .children(chips),
            )
    }

    pub(super) fn copy_link(
        &self,
        link: PodListLink,
        id: &'static str,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let text = link.to_url_string();
        self.colors
            .button_with(id, "Copy link")
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                this.show_toast("Copied link".into(), false);
                cx.notify();
            }))
    }

    pub(super) fn save_cancel(&self, name: &'static str, cx: &mut Context<Self>) -> Div {
        let p = self.colors;
        div()
            .flex()
            .justify_end()
            .gap_2()
            .child(
                p.button("Cancel")
                    .id(SharedString::from(format!("{name}-cancel")))
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.cancel_field(name, window, cx)),
                    ),
            )
            .child(
                p.button("Save")
                    .id(SharedString::from(format!("{name}-save")))
                    .bg(rgb(p.accent))
                    .text_color(rgb(p.bg))
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.commit_field(name, window, cx)),
                    ),
            )
    }

    fn playlist_settings(&self, row: &ToolPlaylistRow, cx: &mut Context<Self>) -> Div {
        let p = self.colors;
        let id = row.id.clone();
        let default = row.id == DEFAULT_PLAYLIST_ID;
        let renaming = self.editing == Some("playlist-name") || self.dock_open("playlist-name");
        let name = row.name.clone();
        let clear = row.clear_on_played;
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
                        let name = name.clone();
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
                                .when(!default, |s| {
                                    s.child(p.button("Rename").id("playlist-rename").on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            this.begin_edit("playlist-name", &name);
                                            cx.notify();
                                        }),
                                    ))
                                }),
                        )
                    })
                    .when(renaming, |s| {
                        s.child(self.field_showing(
                            "playlist-name",
                            "Playlist name",
                            "Playlist name",
                            self.dock_text("playlist-name"),
                            cx,
                        ))
                        .children(self.field_error(&["playlist-name"]))
                            .child(self.save_cancel("playlist-name", cx))
                    }),
            )
            .child(p.sub(format!(
                "{} Entr{}{}",
                row.count,
                if row.count == 1 { "y" } else { "ies" },
                if row.active {
                    " · Active Playlist: Play next and Play last add here"
                } else {
                    ""
                }
            )))
            .when(!row.active, |s| {
                s.child(p.action("Make Active", "activate", &id, "", 0.).id("pl-activate"))
            })
            .child(
                self.condition(
                    "When an Entry is played",
                    vec![
                        self.chip(
                            "cop-1".into(),
                            "Remove it",
                            clear,
                            {
                                let id = id.clone();
                                move |_: &mut Self| send("setClearOnPlayed", &id, "", 1.)
                            },
                            cx,
                        ),
                        self.chip(
                            "cop-0".into(),
                            "Keep it",
                            !clear,
                            {
                                let id = id.clone();
                                move |_: &mut Self| send("setClearOnPlayed", &id, "", 0.)
                            },
                            cx,
                        ),
                    ],
                ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(p.action("History", "browse", "history", &id, 0.).id("pl-history"))
                    .child(self.copy_link(PodListLink::Playlist(id.clone()), "pl-copy", cx)),
            )
            .when(!default, |s| {
                s.child(
                    div().pt_2().border_t_1().border_color(rgb(p.rule)).child(
                        p.button("Delete Playlist…")
                            .id("pl-delete")
                            .text_color(rgb(p.warning))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.ask(Confirm {
                                    title: format!("Delete the Playlist “{name}”?"),
                                    detail: "It moves to Trash with its Entries and History. Restore it from Trash, or Undo now.".into(),
                                    button: "Delete Playlist",
                                    action: "deletePlaylist",
                                    id: id.clone(),
                                    value: String::new(),
                                    number: 0.,
                                    done: "Moved Playlist to Trash".into(),
                                    undoable: true,
                                });
                                cx.notify();
                            })),
                    ),
                )
            })
    }

    /// One Podcast's settings, as on the web Podcast page: its Download Rule on this
    /// computer, Played threshold, Playback overrides and audio effects (each "Default"
    /// until changed), then Unsubscribe with Undo.
    fn podcast_settings(&self, row: &ToolPodcastRow, cx: &mut Context<Self>) -> Div {
        let p = self.colors;
        let id = row.id.clone();
        let (defaults, audio_defaults) = match &self.panel {
            super::session::PanelState::Tools(t) => {
                (t.playback_defaults.clone(), t.audio_defaults.clone())
            }
            _ => Default::default(),
        };
        let same = |a: Option<f64>, b: Option<f64>| match (a, b) {
            (Some(a), Some(b)) => (a - b).abs() < 1e-6,
            (a, b) => a.is_none() && b.is_none(),
        };
        let overrides = |edit: &dyn Fn(&mut PlaybackSettingsOverride)| {
            let mut o = row.playback.clone();
            edit(&mut o);
            overrides_json(&o, row.played_threshold)
        };
        const SET: &str = "setSubscriptionOverrides";

        let mut rules = Vec::new();
        for (mode, name, _) in podcast::RULES {
            let keep = if mode == "allNew" {
                row.download_count
            } else {
                0
            };
            rules.push((
                name.to_owned(),
                row.download_mode == mode,
                "setDownloadRule",
                mode.to_owned(),
                keep as f64,
            ));
        }
        let keeps = podcast::KEEP
            .iter()
            .map(|(label, n)| {
                let mode = "allNew".to_owned();
                (
                    label.to_string(),
                    row.download_count == *n,
                    "setDownloadRule",
                    mode,
                    *n as f64,
                )
            })
            .collect();

        let mut played = vec![(
            format!("Default ({} seconds)", podcast::DEFAULT_THRESHOLD),
            row.played_threshold.is_none(),
            SET,
            overrides_json(&row.playback, None),
            0.,
        )];
        for t in podcast::THRESHOLDS {
            played.push((
                podcast::threshold_label(t),
                same(row.played_threshold, Some(t)),
                SET,
                overrides_json(&row.playback, Some(t)),
                0.,
            ));
        }

        let mut speeds = vec![(
            format!("Default ({})", podcast::speed_label(defaults.speed)),
            row.playback.speed.is_none(),
            SET,
            overrides(&|o| o.speed = None),
            0.,
        )];
        for s in podcast::SPEEDS {
            speeds.push((
                podcast::speed_label(s),
                same(row.playback.speed, Some(s)),
                SET,
                overrides(&move |o| o.speed = Some(s)),
                0.,
            ));
        }

        let skips = |current: Option<f64>,
                     default: f64,
                     set: fn(&mut PlaybackSettingsOverride, Option<f64>)| {
            let mut out = vec![(
                format!("Default ({})", podcast::skip_label(default)),
                current.is_none(),
                SET,
                overrides(&move |o| set(o, None)),
                0.,
            )];
            for s in podcast::SKIPS {
                out.push((
                    podcast::skip_label(s),
                    same(current, Some(s)),
                    SET,
                    overrides(&move |o| set(o, Some(s))),
                    0.,
                ));
            }
            out
        };
        let intro = skips(row.playback.skip_intro, defaults.skip_intro, |o, v| {
            o.skip_intro = v
        });
        let outro = skips(row.playback.skip_outro, defaults.skip_outro, |o, v| {
            o.skip_outro = v
        });

        let boost = row.playback.volume_boost;
        let boosts = vec![
            (
                format!("Default ({})", podcast::on_off(defaults.volume_boost)),
                boost.is_none(),
                SET,
                overrides(&|o| o.volume_boost = None),
                0.,
            ),
            (
                "On".into(),
                boost == Some(true),
                SET,
                overrides(&|o| o.volume_boost = Some(true)),
                0.,
            ),
            (
                "Off".into(),
                boost == Some(false),
                SET,
                overrides(&|o| o.volume_boost = Some(false)),
                0.,
            ),
        ];

        let audio = podcast::AUDIO
            .iter()
            .map(|field| {
                let (key, label, help, options) = *field;
                let current = podcast::audio_value(&row.audio, key);
                let inherited = podcast::audio_value(&audio_defaults, key)
                    .unwrap_or_else(|| options[0].0.to_owned());
                let send_audio = |value: Option<&str>| {
                    serde_json::to_string(&podcast::with_audio(&row.audio, key, value))
                        .unwrap_or_default()
                };
                let mut chips = vec![(
                    format!("Default ({})", podcast::audio_name(field, &inherited)),
                    current.is_none(),
                    "setAudioSettings",
                    send_audio(None),
                    0.,
                )];
                for (value, name) in options {
                    chips.push((
                        name.to_string(),
                        current.as_deref() == Some(*value),
                        "setAudioSettings",
                        send_audio(Some(*value)),
                        0.,
                    ));
                }
                self.podcast_choice(key, label, Some(help), chips, &id, cx)
            })
            .collect::<Vec<_>>();

        let armed = self.armed.as_ref().is_some_and(|(armed, at)| {
            *armed == id && at.elapsed() < Duration::from_secs(ARM_SECONDS)
        });
        let feed = row.feed_url.clone();
        let title = row.title.clone();
        let facts = format!(
            "{} Episode{} · {} unplayed",
            row.episodes,
            if row.episodes == 1 { "" } else { "s" },
            row.unplayed
        );
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(self.cover(&row.title, &row.artwork_url, 72.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .min_w_0()
                            .child(
                                div()
                                    .id("pod-title")
                                    .role(Role::Heading)
                                    .aria_label(row.title.clone())
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(row.title.clone()),
                            )
                            .when(!row.author.is_empty(), |s| {
                                s.child(p.sub(row.author.clone()))
                            })
                            .child(p.sub(facts)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(p.action("Refresh", "sync", "", "", 0.).id("pod-refresh"))
                    .child(
                        p.button("Copy feed address")
                            .id("pod-copy-feed")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(feed.clone()));
                                this.show_toast("Copied feed address".into(), false);
                                cx.notify();
                            })),
                    )
                    .child(self.copy_link(PodListLink::Podcast(id.clone()), "pod-copy-link", cx)),
            )
            .child(
                div()
                    .id("pod-settings-heading")
                    .role(Role::Heading)
                    .aria_label("Settings for this Podcast")
                    .pt_2()
                    .border_t_1()
                    .border_color(rgb(p.rule))
                    .text_size(px(12. * p.zoom))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(p.secondary))
                    .child("SETTINGS FOR THIS PODCAST"),
            )
            .child(self.podcast_choice(
                "rule",
                "Downloads on this computer",
                Some(podcast::rule_help(&row.download_mode)),
                rules,
                &id,
                cx,
            ))
            .when(row.download_mode == "allNew", |s| {
                s.child(self.podcast_choice("keep", "Keep", None, keeps, &id, cx))
            })
            .child(self.podcast_choice(
                "played",
                "Played",
                Some("How close to the end counts as finished"),
                played,
                &id,
                cx,
            ))
            .child(self.podcast_choice("speed", "Speed", None, speeds, &id, cx))
            .child(self.podcast_choice("intro", "Skip intro", None, intro, &id, cx))
            .child(self.podcast_choice("outro", "Skip outro", None, outro, &id, cx))
            .child(self.podcast_choice("boost", "Volume boost", None, boosts, &id, cx))
            .children(audio)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .pt_2()
                    .border_t_1()
                    .border_color(rgb(p.rule))
                    .when(row.unplayed > 0 && self.can_edit(), |s| {
                        let sub = id.clone();
                        let message = format!("Marked “{title}” Played");
                        s.child(p.button("Mark all Played").id("pod-mark-all").on_click(
                            cx.listener(move |this, _, _, cx| {
                                send("markPodcastPlayed", &sub, "", 0.);
                                this.show_toast(message.clone(), true);
                                cx.notify();
                            }),
                        ))
                    })
                    .child(
                        p.button(if armed {
                            "Unsubscribe"
                        } else {
                            "Subscribed ✓"
                        })
                        .id("pod-unsubscribe")
                        .aria_description("Activate twice within five seconds to unsubscribe.")
                        .when(armed, |b| b.bg(rgb(p.warning)).text_color(rgb(p.bg)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if armed {
                                send("unsubscribe", &id, "", 0.);
                                this.armed = None;
                                // Core keeps it as one step: Undo subscribes again.
                                this.show_toast(format!("Unsubscribed from “{title}”"), true);
                            } else {
                                this.armed = Some((id.clone(), Instant::now()));
                                let id = id.clone();
                                cx.spawn(async move |this, cx| {
                                    cx.background_executor()
                                        .timer(Duration::from_secs(ARM_SECONDS))
                                        .await;
                                    let _ = this.update(cx, |c, cx| {
                                        if c.armed.as_ref().is_some_and(|(a, _)| *a == id) {
                                            c.armed = None;
                                            cx.notify();
                                        }
                                    });
                                })
                                .detach();
                            }
                            cx.notify();
                        })),
                    )
                    .when(armed, |s| {
                        s.child(p.sub("Select Unsubscribe again to confirm."))
                    }),
            )
    }

    /// A labelled row of choices for Podcast settings. Each choice is (name, chosen,
    /// action, value, number) and sends that command for this Podcast when picked.
    fn podcast_choice(
        &self,
        key: &str,
        label: &str,
        help: Option<&'static str>,
        choices: Vec<(String, bool, &'static str, String, f64)>,
        id: &str,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.colors;
        let chips = choices
            .into_iter()
            .enumerate()
            .map(|(i, (name, chosen, action, value, number))| {
                let id = id.to_owned();
                self.chip(
                    format!("pod-{key}-{i}"),
                    &name,
                    chosen,
                    move |_: &mut Self| send(action, &id, &value, number),
                    cx,
                )
            })
            .collect();
        self.condition(label, chips).when_some(help, |s, help| {
            s.child(
                div()
                    .text_size(p.small())
                    .text_color(rgb(p.secondary))
                    .child(help),
            )
        })
    }

    // -----------------------------------------------------------------------
    // Dialogs
    // -----------------------------------------------------------------------

    pub(super) fn run_confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(c) = self.confirm.take() {
            send(c.action, &c.id, &c.value, c.number);
            if c.action == "deleteView" || c.action == "deletePlaylist" {
                self.forget_drafts_for(&c.id);
                self.close_dock();
            }
            if !c.done.is_empty() {
                self.show_toast(c.done, c.undoable);
            }
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn render_confirm(&self, c: &Confirm, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        div()
            .id("confirm-backdrop")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x00000078))
            .child(
                div()
                    .id("confirm")
                    .role(Role::AlertDialog)
                    .aria_label(c.title.clone())
                    .aria_description(c.detail.clone())
                    .w(px(420.))
                    .p_5()
                    .gap_3()
                    .flex()
                    .flex_col()
                    .rounded_xl()
                    .bg(rgb(p.bg))
                    .border_1()
                    .border_color(rgb(p.rule))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(16. * p.zoom))
                            .child(c.title.clone()),
                    )
                    .child(note(p, c.detail.clone()))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap_2()
                            .pt_2()
                            .child(
                                p.button("Cancel")
                                    .id("confirm-cancel")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.confirm = None;
                                        this.focus.focus(window, cx);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                p.button(c.button)
                                    .id("confirm-ok")
                                    .bg(rgb(p.warning))
                                    .text_color(rgb(p.bg))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.run_confirm(window, cx)
                                    })),
                            ),
                    )
                    .child(p.sub("Return confirms · Escape cancels")),
            )
    }

    pub(super) fn render_shortcuts(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        let cmd = if cfg!(target_os = "macos") {
            "⌘"
        } else {
            "Ctrl+"
        };
        let alt = if cfg!(target_os = "macos") {
            "⌥"
        } else {
            "Alt+"
        };
        let shift = if cfg!(target_os = "macos") {
            "⇧"
        } else {
            "Shift+"
        };
        let groups: Vec<(&str, Vec<(String, &str)>)> = vec![
            (
                "Anywhere",
                vec![
                    ("Space".into(), "Play or pause"),
                    (
                        format!("{cmd}F"),
                        "Find in the current View, Playlist or Podcast",
                    ),
                    (format!("{shift}{cmd}F · {cmd}K"), "Search the Library"),
                    (format!("{cmd}Z · {shift}{cmd}Z"), "Undo · Redo"),
                    (format!("{cmd}[ · {cmd}]"), "Back · Forward"),
                    (
                        format!("{cmd}1 {cmd}2 {cmd}3"),
                        "All Episodes · Downloads · Active Playlist",
                    ),
                    (format!("{cmd}N · {shift}{cmd}N"), "New Playlist · New View"),
                    (format!("{shift}{cmd}A"), "Add Podcasts"),
                    (format!("{cmd}, · {cmd}/"), "Settings · these shortcuts"),
                    (format!("{cmd}+ {cmd}− {cmd}0"), "Text size"),
                    (
                        "Esc".into(),
                        "Close a panel or menu; clear the selection or filter",
                    ),
                ],
            ),
            (
                "In a list",
                vec![
                    ("↑ ↓ · PgUp PgDn · Home End".into(), "Move the selection"),
                    ("Letters".into(), "Jump to a title"),
                    ("← →".into(), "Move between row actions"),
                    (
                        format!("{shift}↑ {shift}↓ · {shift}Click · {cmd}Click"),
                        "Select several Episodes",
                    ),
                    (format!("{cmd}A"), "Select every Episode"),
                    ("Return · Double-click".into(), "Play the Episode"),
                    (format!("{shift}F10 · Right-click"), "Episode actions"),
                    (format!("{alt}↑ {alt}↓"), "Move an Entry in a Playlist"),
                    (
                        "Delete".into(),
                        "Remove the selected Entries from a Playlist",
                    ),
                    (format!("{cmd}C"), "Copy the selected Episode's link"),
                ],
            ),
            (
                "Playback",
                vec![
                    (format!("{cmd}← {cmd}→"), "Back 15 · forward 30 seconds"),
                    (
                        format!("{alt}{cmd}← {alt}{cmd}→"),
                        "Previous · next Chapter",
                    ),
                    (format!("{cmd}."), "Stop"),
                ],
            ),
        ];
        let mut body = div().flex().flex_col().gap_4();
        for (title, keys) in groups {
            body = body.child(
                div()
                    .id(SharedString::from(format!("keys-list-{title}")))
                    .role(Role::List)
                    .aria_label(title)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .id(SharedString::from(format!("keys-{title}")))
                            .role(Role::Heading)
                            .aria_label(title)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    // Plain text is not in the accessibility tree: each
                    // shortcut is a named list item.
                    .children(keys.into_iter().enumerate().map(|(i, (k, what))| {
                        div()
                            .id(SharedString::from(format!("keys-{title}-{i}")))
                            .role(Role::ListItem)
                            .aria_label(format!("{what}: {k}"))
                            .flex()
                            .gap_3()
                            .child(
                                div()
                                    .w(relative(0.43))
                                    .flex_none()
                                    .text_color(rgb(p.accent))
                                    .child(k),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(p.small())
                                    .text_color(rgb(p.secondary))
                                    .child(what),
                            )
                    })),
            );
        }
        self.modal_shell("Keyboard Shortcuts", 600., body, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // `gpui::*` brings its own `test` attribute; these are plain unit tests.
    use core::prelude::v1::test;

    #[test]
    fn view_json_matches_the_shared_wire_shape() {
        let mut view = View {
            id: "v".into(),
            name: "Recent".into(),
            filter: ViewFilter::default(),
            sort: ViewSort::DurationAsc,
            limit: Some(25),
        };
        view.filter.published = Some(PublishedFilter::LastDays { days: 7 });
        view.filter.played = Some(PlayedFilter::InProgress);
        let json: serde_json::Value = serde_json::from_str(&view_json(&view)).unwrap_or_default();
        assert_eq!(json["filter"]["published"]["_tag"], "LastDays");
        assert_eq!(json["filter"]["published"]["days"], 7);
        assert_eq!(json["filter"]["played"], "inProgress");
        assert_eq!(json["sort"], "durationAsc");
        assert_eq!(json["limit"], 25);
        assert!(json["filter"].get("starred").is_none());
    }

    #[test]
    fn podcast_choices_collapse_to_any_when_empty() {
        let mut f = ViewFilter::default();
        toggle_podcast(&mut f, "a");
        toggle_podcast(&mut f, "b");
        assert_eq!(
            f.podcasts.as_ref().map(|p| p.subscription_ids.clone()),
            Some(vec!["a".to_owned(), "b".to_owned()])
        );
        set_podcast_mode(&mut f, Some(PodcastFilterMode::Exclude));
        assert_eq!(
            f.podcasts.as_ref().map(|p| p.mode),
            Some(PodcastFilterMode::Exclude)
        );
        toggle_podcast(&mut f, "a");
        toggle_podcast(&mut f, "b");
        assert!(f.podcasts.is_none());
        toggle_podcast(&mut f, "c");
        set_podcast_mode(&mut f, None);
        assert!(f.podcasts.is_none());
    }

    #[test]
    fn names_ignore_case_and_spaces() {
        let names = [("1", "Morning"), ("2", "New View")];
        assert_eq!(name_clash(names, "  morning ", "2"), Some("Morning"));
        assert_eq!(name_clash(names, "Morning", "1"), None);
        assert_eq!(
            unique_name(["New View", "new view 2"], "New View"),
            "New View 3"
        );
        assert_eq!(unique_name(["Other"], "New View"), "New View");
    }

    #[test]
    fn ids_are_version_four_uuids() {
        let a = new_id();
        let b = new_id();
        assert_ne!(a, b);
        assert_eq!(a.len(), 36);
        assert_eq!(&a[14..15], "4");
        assert!(matches!(&a[19..20], "8" | "9" | "a" | "b"));
    }

    #[test]
    fn trash_ages() {
        let day = 86_400_000;
        assert_eq!(days_ago(10 * day, 10 * day + 5), "Deleted today");
        assert_eq!(days_ago(10 * day, 11 * day), "Deleted yesterday");
        assert_eq!(days_ago(10 * day, 13 * day + 1), "Deleted 3 days ago");
    }
}
