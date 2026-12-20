//! Native GPUI secondary panels and modal text prompts, replacing the macOS
//! SwiftUI hosted windows and NSAlert dialogs with portable GPUI views.

use super::menus::{prompt_export_opml, prompt_import_opml};
use super::session::{
    PanelState, SettingsSnapshot, StatsSnapshot, ToolsSnapshot, local_action_label, send,
};
use super::{Client, ui};
use gpui::{prelude::*, *};
use podlist_core::domain::types::{AudioChoices, EnhanceSpeech, TrimSilence};

#[derive(Debug, Clone)]
pub struct PromptState {
    pub kind: String,
    pub title: String,
    pub value: String,
    pub target_id: String,
}

impl PromptState {
    pub fn placeholder(&self) -> &'static str {
        match self.kind.as_str() {
            "connect" => "https://podlist.example.ts.net or pairing link",
            "filter" => "Filter episodes in this list…",
            "search" => "Search titles, podcasts, and show notes…",
            "create" => "Playlist name…",
            "rename" => "New Playlist name…",
            _ => "Type a value…",
        }
    }

    pub fn submit_label(&self) -> &'static str {
        match self.kind.as_str() {
            "connect" => "Connect",
            "filter" => "Filter",
            "search" => "Search",
            "create" => "Create",
            "rename" => "Rename",
            _ => "OK",
        }
    }

    pub fn submit(&self) {
        let value = self.value.trim();
        match self.kind.as_str() {
            "connect" => send("connect", "", value, 0.),
            "filter" => send("filter", "", value, 0.),
            "search" => send("search", "", value, 0.),
            "create" => send("create", "", value, 0.),
            "rename" => send("rename", &self.target_id, value, 0.),
            _ => {}
        }
    }
}

fn format_hours(seconds: f64) -> String {
    let mins = (seconds / 60.0).round() as u64;
    if mins >= 60 {
        format!("{}h {}m", mins / 60, mins % 60)
    } else {
        format!("{mins}m")
    }
}

impl Client {
    pub(super) fn handle_overlay_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let k = &event.keystroke;
        let cmd = k.modifiers.platform || k.modifiers.control;

        if let Some(prompt) = self.prompt.as_mut() {
            match k.key.as_str() {
                "escape" => {
                    self.prompt = None;
                    self.focus.focus(window, cx);
                    cx.notify();
                }
                "enter" => {
                    let submitted = prompt.clone();
                    self.prompt = None;
                    submitted.submit();
                    self.focus.focus(window, cx);
                    cx.notify();
                }
                "backspace" => {
                    prompt.value.pop();
                    cx.notify();
                }
                "v" if cmd => {
                    if let Some(clip) = cx.read_from_clipboard()
                        && let Some(text) = clip.text()
                    {
                        prompt.value.push_str(text.trim());
                        cx.notify();
                    }
                }
                "a" if cmd => {
                    prompt.value.clear();
                    cx.notify();
                }
                _ => {
                    if !cmd
                        && let Some(ch) = k.key_char.as_deref()
                        && !ch.is_empty()
                        && !ch.chars().any(char::is_control)
                    {
                        prompt.value.push_str(ch);
                        cx.notify();
                    }
                }
            }
            return true;
        }

        if matches!(self.panel, PanelState::Subscribe { .. }) {
            match k.key.as_str() {
                "escape" => {
                    self.panel = PanelState::None;
                    send("closePanel", "", "", 0.);
                    self.focus.focus(window, cx);
                    cx.notify();
                }
                "enter" => {
                    let q = self.subscribe_input.trim().to_owned();
                    if q.starts_with("http://") || q.starts_with("https://") {
                        send("subscribeFeed", "", &q, 0.);
                    } else if !q.is_empty() {
                        send("directorySearch", "", &q, 0.);
                    }
                    cx.notify();
                }
                "backspace" => {
                    self.subscribe_input.pop();
                    cx.notify();
                }
                "v" if cmd => {
                    if let Some(clip) = cx.read_from_clipboard()
                        && let Some(text) = clip.text()
                    {
                        self.subscribe_input.push_str(text.trim());
                        cx.notify();
                    }
                }
                "a" if cmd => {
                    self.subscribe_input.clear();
                    cx.notify();
                }
                _ => {
                    if !cmd
                        && let Some(ch) = k.key_char.as_deref()
                        && !ch.is_empty()
                        && !ch.chars().any(char::is_control)
                    {
                        self.subscribe_input.push_str(ch);
                        cx.notify();
                    }
                }
            }
            return true;
        }

        if !matches!(self.panel, PanelState::None) {
            if k.key.as_str() == "escape" {
                self.panel = PanelState::None;
                send("closePanel", "", "", 0.);
                self.focus.focus(window, cx);
                cx.notify();
                return true;
            }
            return false;
        }

        false
    }

    pub(super) fn overlay(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        if let Some(prompt) = self.prompt.as_ref() {
            return Some(self.render_prompt(prompt, cx));
        }
        match &self.panel {
            PanelState::None => None,
            PanelState::Settings(s) => Some(self.render_settings(s, cx)),
            PanelState::Guide => Some(self.render_guide(cx)),
            PanelState::Subscribe {
                busy,
                error,
                results,
                ..
            } => Some(self.render_subscribe(*busy, error, results, cx)),
            PanelState::Stats(st) => Some(self.render_stats(st, cx)),
            PanelState::Tools(t) => Some(self.render_tools(t, cx)),
        }
    }

    fn modal_shell(
        &self,
        title: impl Into<SharedString>,
        width: f32,
        body: Div,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = self.colors;
        div()
            .id("modal-backdrop")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x00000078))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w(px(width))
                    .max_h(px(620.))
                    .rounded_xl()
                    .bg(rgb(p.bg))
                    .border_1()
                    .border_color(rgb(p.rule))
                    .overflow_hidden()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px_5()
                            .h(px(52.))
                            .border_b_1()
                            .border_color(rgb(p.rule))
                            .bg(rgb(p.rail))
                            .child(
                                div()
                                    .text_size(px(16. * p.zoom))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title.into()),
                            )
                            .child(p.button("Close").on_click(cx.listener(
                                |this, _, window, cx| {
                                    this.prompt = None;
                                    this.panel = PanelState::None;
                                    send("closePanel", "", "", 0.);
                                    this.focus.focus(window, cx);
                                    cx.notify();
                                },
                            ))),
                    )
                    .child(
                        div()
                            .id("modal-scroll")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .p_5()
                            .child(body),
                    ),
            )
    }

    fn render_prompt(&self, prompt: &PromptState, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        let display = if prompt.value.is_empty() {
            prompt.placeholder().to_owned()
        } else {
            format!("{}|", prompt.value)
        };
        let is_placeholder = prompt.value.is_empty();
        let body = div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .w_full()
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(p.accent))
                    .bg(rgb(p.rail))
                    .text_color(rgb(if is_placeholder { p.secondary } else { p.ink }))
                    .child(display),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        p.button("Cancel")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.prompt = None;
                                this.focus.focus(window, cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        p.button(prompt.submit_label())
                            .bg(rgb(0x264dc4))
                            .text_color(rgb(0xffffff))
                            .on_click(cx.listener(|this, _, window, cx| {
                                if let Some(pr) = this.prompt.take() {
                                    pr.submit();
                                }
                                this.focus.focus(window, cx);
                                cx.notify();
                            })),
                    ),
            );
        self.modal_shell(prompt.title.clone(), 460., body, cx)
    }

    fn render_settings(&self, s: &SettingsSnapshot, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;

        let playback_base = s.playback.clone();
        let make_speed_btn = |rate: f64| {
            let active = (playback_base.speed - rate).abs() < 0.01;
            let mut next = playback_base.clone();
            next.speed = rate;
            let payload = serde_json::to_string(&next).unwrap_or_default();
            p.action(format!("{rate}×"), "setPlaybackSettings", "", &payload, 0.)
                .when(active, |b| b.border_2().border_color(rgb(p.accent)))
        };

        let make_skip_btn = |intro: bool, secs: f64| {
            let current = if intro {
                playback_base.skip_intro
            } else {
                playback_base.skip_outro
            };
            let active = (current - secs).abs() < 0.5;
            let mut next = playback_base.clone();
            if intro {
                next.skip_intro = secs;
            } else {
                next.skip_outro = secs;
            }
            let payload = serde_json::to_string(&next).unwrap_or_default();
            p.action(
                format!("{}s", secs as i64),
                "setPlaybackSettings",
                "",
                &payload,
                0.,
            )
            .id(format!(
                "skip-{}-{}",
                if intro { "in" } else { "out" },
                secs as i64
            ))
            .when(active, |b| b.border_2().border_color(rgb(p.accent)))
        };

        let make_audio_choice =
            |label: &'static str, id: &'static str, active: bool, choices: AudioChoices| {
                let payload = serde_json::to_string(&choices).unwrap_or_default();
                p.action(label, "setAudioSettings", "", &payload, 0.)
                    .id(id)
                    .when(active, |b| b.border_2().border_color(rgb(p.accent)))
            };

        let mcp_cmd = s.mcp_command.clone();
        let body = div()
            .flex()
            .flex_col()
            .gap_5()
            // Library & Server section
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Library & Sync"))
                    .child(p.sub(if s.mode == "connected" {
                        format!(
                            "Connected to {} ({})",
                            s.server_origin,
                            if s.paired { "Paired" } else { "Direct" }
                        )
                    } else if s.mode == "standalone" {
                        format!("Standalone ({})", podlist_core::session::local_source_label())
                    } else {
                        "Not configured".into()
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(p.action("Connect to server…", "prompt", "connect", &s.server_origin, 0.))
                            .when(s.mode != "standalone", |d| {
                                d.child(p.action(local_action_label(), "standalone", "", "", 0.))
                            })
                            .when(s.mode == "connected", |d| {
                                d.child(p.action("Disconnect", "disconnect", "", "", 0.))
                            }),
                    ),
            )
            // Playback section
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Playback Speed"))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .children([0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 2.5].into_iter().map(make_speed_btn)),
                    )
                    .child(p.sub("Skip Intro"))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .children([0.0, 15.0, 30.0, 60.0].into_iter().map(|v| make_skip_btn(true, v))),
                    )
                    .child(p.sub("Skip Outro"))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .children([0.0, 15.0, 30.0, 60.0].into_iter().map(|v| make_skip_btn(false, v))),
                    ),
            )
            // Audio Processing section (`podlist-audio` DSP)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Audio Processing"))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(make_audio_choice(
                                if s.audio.normalize_volume {
                                    "Normalize Volume: On"
                                } else {
                                    "Normalize Volume: Off"
                                },
                                "dsp-norm",
                                s.audio.normalize_volume,
                                AudioChoices {
                                    normalize_volume: Some(!s.audio.normalize_volume),
                                    ..Default::default()
                                },
                            ))
                            .child(make_audio_choice(
                                if s.audio.mono_audio {
                                    "Mono Audio: On"
                                } else {
                                    "Mono Audio: Off"
                                },
                                "dsp-mono",
                                s.audio.mono_audio,
                                AudioChoices {
                                    mono_audio: Some(!s.audio.mono_audio),
                                    ..Default::default()
                                },
                            )),
                    )
                    .child(p.sub("Enhance Speech"))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(make_audio_choice(
                                "Off",
                                "enh-off",
                                s.audio.enhance_speech == EnhanceSpeech::Off,
                                AudioChoices {
                                    enhance_speech: Some(EnhanceSpeech::Off),
                                    ..Default::default()
                                },
                            ))
                            .child(make_audio_choice(
                                "Light",
                                "enh-light",
                                s.audio.enhance_speech == EnhanceSpeech::Light,
                                AudioChoices {
                                    enhance_speech: Some(EnhanceSpeech::Light),
                                    ..Default::default()
                                },
                            ))
                            .child(make_audio_choice(
                                "Strong",
                                "enh-strong",
                                s.audio.enhance_speech == EnhanceSpeech::Strong,
                                AudioChoices {
                                    enhance_speech: Some(EnhanceSpeech::Strong),
                                    ..Default::default()
                                },
                            )),
                    )
                    .child(p.sub("Trim Silence"))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(make_audio_choice(
                                "Off",
                                "trim-off",
                                s.audio.trim_silence == TrimSilence::Off,
                                AudioChoices {
                                    trim_silence: Some(TrimSilence::Off),
                                    ..Default::default()
                                },
                            ))
                            .child(make_audio_choice(
                                "Gentle",
                                "trim-gentle",
                                s.audio.trim_silence == TrimSilence::Gentle,
                                AudioChoices {
                                    trim_silence: Some(TrimSilence::Gentle),
                                    ..Default::default()
                                },
                            ))
                            .child(make_audio_choice(
                                "Balanced",
                                "trim-balanced",
                                s.audio.trim_silence == TrimSilence::Balanced,
                                AudioChoices {
                                    trim_silence: Some(TrimSilence::Balanced),
                                    ..Default::default()
                                },
                            ))
                            .child(make_audio_choice(
                                "Aggressive",
                                "trim-aggressive",
                                s.audio.trim_silence == TrimSilence::Aggressive,
                                AudioChoices {
                                    trim_silence: Some(TrimSilence::Aggressive),
                                    ..Default::default()
                                },
                            )),
                    ),
            )
            // Feed Refresh & Trash Retention
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Feeds & Trash"))
                    .child(p.sub(format!(
                        "Refresh every {} min · Keep Trash {} days",
                        s.feed_refresh_minutes, s.trash_days
                    )))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .children([15, 30, 60, 180].into_iter().map(|m| {
                                p.action(
                                    format!("{m}m"),
                                    "setFeedRefreshInterval",
                                    "",
                                    "",
                                    m as f64,
                                )
                                .id(format!("refresh-{m}"))
                                .when(s.feed_refresh_minutes == m, |b| {
                                    b.border_2().border_color(rgb(p.accent))
                                })
                            }))
                            .children([7, 30, 90].into_iter().map(|d| {
                                p.action(format!("{d}d trash"), "setTrashDays", "", "", d as f64)
                                    .id(format!("trash-{d}"))
                                    .when(s.trash_days == d, |b| {
                                        b.border_2().border_color(rgb(p.accent))
                                    })
                            })),
                    ),
            )
            // OPML Import/Export
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("OPML Subscriptions"))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(p.button("Import OPML…").on_click(cx.listener(|_, _, _, cx| {
                                prompt_import_opml(cx);
                            })))
                            .child(p.button("Export OPML…").on_click(cx.listener(|_, _, _, cx| {
                                prompt_export_opml(cx);
                            }))),
                    ),
            )
            // Local MCP Automation
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Local MCP Automation"),
                    )
                    .child(p.sub(
                        "Expose 16 stateless MCP 2026-07-28 tools to local AI agents via podlist-mcp.",
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(p.action(
                                if s.mcp_enabled {
                                    "Disable MCP Server"
                                } else {
                                    "Enable MCP Server"
                                },
                                "mcpToggle",
                                "",
                                "",
                                if s.mcp_enabled { 0. } else { 1. },
                            ))
                            .child(p.button("Copy bridge path").on_click(cx.listener(
                                move |this, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        mcp_cmd.clone(),
                                    ));
                                    this.message = "Copied podlist-mcp path".into();
                                    cx.notify();
                                },
                            ))),
                    ),
            );
        self.modal_shell("Settings", 580., body, cx)
    }

    fn render_guide(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        let body = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Welcome to PodList"))
            .child(p.sub(
                "PodList Desktop runs on a portable Rust core across macOS, Windows, and Linux.",
            ))
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Keyboard Shortcuts"))
            .child(p.sub("Space / Enter — Play or pause selected episode"))
            .child(p.sub("Left / Right — Skip back 15s / forward 30s"))
            .child(p.sub("Cmd/Ctrl+F — Filter current list · Shift+Cmd/Ctrl+F — Search Library"))
            .child(p.sub("Cmd/Ctrl+N — New Playlist · Cmd/Ctrl+Z — Undo · Cmd/Ctrl+R — Refresh"))
            .child(p.sub("Option/Alt+Up/Down — Reorder entries inside a Playlist"))
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Automation"))
            .child(p.sub(
                "Enable Local MCP Automation in Settings to connect external agents via the bundled podlist-mcp CLI bridge.",
            ));
        self.modal_shell("Getting Started", 520., body, cx)
    }

    fn render_subscribe(
        &self,
        busy: bool,
        error: &str,
        results: &[podlist_core::session::DirectoryEntry],
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = self.colors;
        let query = self.subscribe_input.clone();
        let display = if query.is_empty() {
            "Search podcasts or paste an RSS feed URL…".to_owned()
        } else {
            format!("{query}|")
        };
        let mut body = div().flex().flex_col().gap_3().child(
            div()
                .flex()
                .gap_2()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .border_1()
                        .border_color(rgb(p.accent))
                        .bg(rgb(p.rail))
                        .text_color(rgb(if query.is_empty() { p.secondary } else { p.ink }))
                        .child(display),
                )
                .child(p.action("Search", "directorySearch", "", &query, 0.))
                .child(p.action("Add URL", "subscribeFeed", "", &query, 0.)),
        );
        if busy {
            body = body.child(p.sub("Searching directory…"));
        }
        if !error.is_empty() {
            body = body.child(div().text_color(rgb(p.warning)).child(error.to_owned()));
        }
        for (i, item) in results.iter().enumerate() {
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(p.rule))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(item.title.clone()),
                            )
                            .child(p.sub(item.author.clone())),
                    )
                    .child(if item.subscribed {
                        p.sub("Subscribed").into_any_element()
                    } else {
                        p.action("Subscribe", "subscribeFeed", "", &item.feed_url, 0.)
                            .id(format!("sub-res-{i}"))
                            .into_any_element()
                    }),
            );
        }
        self.modal_shell("Add Podcasts", 580., body, cx)
    }

    fn render_stats(&self, st: &StatsSnapshot, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        let card = |label: &'static str, secs: f64, eps: usize| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .p_3()
                .rounded_lg()
                .bg(rgb(p.rail))
                .border_1()
                .border_color(rgb(p.rule))
                .child(p.sub(label))
                .child(
                    div()
                        .text_size(px(20. * p.zoom))
                        .font_weight(FontWeight::BOLD)
                        .child(format_hours(secs)),
                )
                .child(p.sub(format!("{eps} finished")))
        };

        let mut body = div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(card("This Week", st.week_seconds, st.week_episodes))
                    .child(card("This Month", st.month_seconds, st.month_episodes))
                    .child(card("All Time", st.all_time_seconds, st.all_time_episodes)),
            )
            .child(p.sub(format!("Current streak: {} days", st.current_streak_days)));

        if !st.top_podcasts.is_empty() {
            body = body.child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Top Podcasts"),
            );
            for row in &st.top_podcasts {
                body = body.child(
                    div()
                        .flex()
                        .justify_between()
                        .py_1()
                        .border_b_1()
                        .border_color(rgb(p.rule))
                        .child(div().truncate().child(row.title.clone()))
                        .child(p.sub(format_hours(row.seconds))),
                );
            }
        }
        self.modal_shell("Listening Stats", 560., body, cx)
    }

    fn render_tools(&self, t: &ToolsSnapshot, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        let tab_btn = |label: &'static str, key: &'static str| {
            p.action(label, "tools", key, "", 0.)
                .id(format!("tools-tab-{key}"))
                .when(t.tab == key, |b| b.border_2().border_color(rgb(p.accent)))
        };

        let mut body = div().flex().flex_col().gap_3().child(
            div()
                .flex()
                .gap_2()
                .pb_2()
                .border_b_1()
                .border_color(rgb(p.rule))
                .child(tab_btn("Views", "views"))
                .child(tab_btn("Playlists", "playlists"))
                .child(tab_btn("Podcasts", "podcasts"))
                .child(tab_btn("Trash", "trash")),
        );

        match t.tab.as_str() {
            "views" => {
                if t.views.is_empty() {
                    body = body.child(p.sub("No saved views yet."));
                }
                for v in &t.views {
                    body = body.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .py_2()
                            .border_b_1()
                            .border_color(rgb(p.rule))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(v.name.clone()),
                                    )
                                    .child(p.sub(format!("{} episodes", v.count))),
                            )
                            .child(
                                p.action("Open", "browse", "view", &v.id, 0.)
                                    .id(format!("open-view-{}", v.id)),
                            )
                            .child(
                                p.action("Delete", "deleteView", &v.id, "", 0.)
                                    .id(format!("del-view-{}", v.id)),
                            ),
                    );
                }
            }
            "playlists" => {
                for pl in &t.playlists {
                    body = body.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .py_2()
                            .border_b_1()
                            .border_color(rgb(p.rule))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .child(div().font_weight(FontWeight::SEMIBOLD).child(
                                        if pl.active {
                                            format!("● {}", pl.name)
                                        } else {
                                            pl.name.clone()
                                        },
                                    ))
                                    .child(p.sub(format!("{} entries", pl.count))),
                            )
                            .when(!pl.active, |d| {
                                d.child(
                                    p.action("Set active", "activate", &pl.id, "", 0.)
                                        .id(format!("act-pl-{}", pl.id)),
                                )
                            })
                            .child(
                                p.action(
                                    if pl.clear_on_played {
                                        "Clear on played: On"
                                    } else {
                                        "Clear on played: Off"
                                    },
                                    "setClearOnPlayed",
                                    &pl.id,
                                    "",
                                    if pl.clear_on_played { 0. } else { 1. },
                                )
                                .id(format!("cop-pl-{}", pl.id)),
                            )
                            .child(
                                p.action("Delete", "deletePlaylist", &pl.id, "", 0.)
                                    .id(format!("del-pl-{}", pl.id)),
                            ),
                    );
                }
            }
            "podcasts" => {
                if t.podcasts.is_empty() {
                    body = body.child(p.sub("No subscribed podcasts yet."));
                }
                for pod in &t.podcasts {
                    let next_mode = match pod.download_mode.as_str() {
                        "never" => ("onEntry", "Auto: Queue"),
                        "onEntry" => ("allNew", "Auto: All New"),
                        _ => ("never", "Auto: Off"),
                    };
                    body = body.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .py_2()
                            .border_b_1()
                            .border_color(rgb(p.rule))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .truncate()
                                            .child(pod.title.clone()),
                                    )
                                    .child(p.sub(pod.author.clone())),
                            )
                            .child(
                                p.action(
                                    next_mode.1,
                                    "setDownloadRule",
                                    &pod.id,
                                    next_mode.0,
                                    pod.download_count as f64,
                                )
                                .id(format!("dl-rule-{}", pod.id)),
                            )
                            .child(
                                p.action("Unsubscribe", "unsubscribe", &pod.id, "", 0.)
                                    .id(format!("unsub-{}", pod.id)),
                            ),
                    );
                }
            }
            _ => {
                if t.trash.is_empty() {
                    body = body.child(p.sub("Trash is empty."));
                }
                for item in &t.trash {
                    body = body.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .py_2()
                            .border_b_1()
                            .border_color(rgb(p.rule))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(item.name.clone()),
                                    )
                                    .child(p.sub(format!("{} entries", item.count))),
                            )
                            .child(
                                p.action("Restore", "restorePlaylist", &item.id, "", 0.)
                                    .id(format!("res-tr-{}", item.id)),
                            )
                            .child(
                                p.action("Purge", "purgePlaylist", &item.id, "", 0.)
                                    .id(format!("prg-tr-{}", item.id)),
                            ),
                    );
                }
            }
        }

        let _ = ui::Palette::new;
        self.modal_shell("Manage Library", 620., body, cx)
    }
}
