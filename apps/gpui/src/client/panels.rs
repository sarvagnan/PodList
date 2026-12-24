//! Native GPUI secondary panels and modal text prompts, replacing the macOS
//! SwiftUI hosted windows and NSAlert dialogs with portable GPUI views.

use super::Client;
use super::editors::{Confirm, days_ago};
use super::menus::prompt_export_opml;
use super::podcast;
use super::prefs::Appearance;
use super::session::{
    PanelState, SettingsSnapshot, StatsSnapshot, ToolPodcastRow, ToolsSnapshot, local_action_label,
    send,
};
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

/// A command that puts `podlist` on PATH for the CLI at `path`. Installed
/// Linux builds already have `/usr/bin/podlist`. Copying never runs it.
fn cli_setup_command(path: &str) -> String {
    let file = std::path::Path::new(path);
    if cfg!(windows) {
        let dir = file
            .parent()
            .map(|d| d.display().to_string())
            .unwrap_or_default();
        return format!(
            "[Environment]::SetEnvironmentVariable('Path', [Environment]::GetEnvironmentVariable('Path', 'User') + ';{}', 'User')",
            dir.replace('\'', "''")
        );
    }
    if file.file_name().is_some_and(|n| n == "podlist") {
        return "podlist --help".into();
    }
    format!(
        "mkdir -p ~/.local/bin && ln -s '{}' ~/.local/bin/podlist",
        path.replace('\'', "'\\''")
    )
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
        let key = event.keystroke.key.as_str();
        if self.confirm.is_some() {
            match key {
                "enter" => self.run_confirm(window, cx),
                "escape" => {
                    self.confirm = None;
                    self.focus.focus(window, cx);
                    cx.notify();
                }
                "tab" => return false,
                _ => {}
            }
            return true;
        }
        if self.connection_key(event, window, cx) {
            return true;
        }
        if self.prompt.is_some() && self.editing != Some("prompt") {
            self.editing = Some("prompt");
        }
        if matches!(self.panel, PanelState::Subscribe { .. })
            && self.editing.is_none()
            && key != "tab"
        {
            if key == "escape" {
                self.panel = PanelState::None;
                send("closePanel", "", "", 0.);
                self.focus.focus(window, cx);
                cx.notify();
                return true;
            }
            self.editing = Some("subscribe");
        }
        if self.field_key(event, window, cx) {
            return true;
        }
        if self.shortcuts {
            if key == "escape" {
                self.shortcuts = false;
                self.focus.focus(window, cx);
                cx.notify();
                return true;
            }
            return false;
        }
        if !matches!(self.panel, PanelState::None) && self.docked().is_none() && key == "escape" {
            self.panel = PanelState::None;
            send("closePanel", "", "", 0.);
            self.focus.focus(window, cx);
            cx.notify();
            return true;
        }
        false
    }

    pub(super) fn overlay(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        if let Some(confirm) = self.confirm.as_ref() {
            return Some(self.render_confirm(confirm, cx));
        }
        if let Some(prompt) = self.prompt.as_ref() {
            return Some(self.render_prompt(prompt, cx));
        }
        if self.shortcuts {
            return Some(self.render_shortcuts(cx));
        }
        if let Some(dialog) = self.connection_overlay(cx) {
            return Some(dialog);
        }
        if self.docked().is_some() {
            return None;
        }
        match &self.panel {
            PanelState::None => None,
            PanelState::Settings(s) => Some(self.render_settings(s, cx)),
            PanelState::Guide => Some(self.render_guide(cx)),
            PanelState::Subscribe {
                query,
                busy,
                error,
                results,
                preview,
            } => Some(match preview {
                Some(preview) => {
                    self.modal_shell("Add Podcasts", 580., self.podcast_preview(preview), cx)
                }
                None => self.render_subscribe(query, *busy, error, results, cx),
            }),
            PanelState::Stats(st) => Some(self.render_stats(st, cx)),
            // Tools render as a page in the main area or a docked editor.
            PanelState::Tools(_) => None,
        }
    }

    pub(super) fn modal_shell(
        &self,
        title: impl Into<SharedString>,
        width: f32,
        body: Div,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = self.colors;
        let title: SharedString = title.into();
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
                    .id("modal")
                    .role(Role::Dialog)
                    .aria_label(title.clone())
                    .flex()
                    .flex_col()
                    .w(px(width.min(self.width() - 24.)))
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
                                    .id("modal-title")
                                    .text_size(px(16. * p.zoom))
                                    .role(Role::Heading)
                                    .aria_label(title.clone())
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title.clone()),
                            )
                            .child(p.button("Close").on_click(cx.listener(
                                |this, _, window, cx| {
                                    this.prompt = None;
                                    this.shortcuts = false;
                                    this.editing = None;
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
        let body = div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.field("prompt", &prompt.title, prompt.placeholder(), cx))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(p.button("Cancel").on_click(
                        cx.listener(|this, _, window, cx| this.cancel_field("prompt", window, cx)),
                    ))
                    .child(
                        p.button(prompt.submit_label())
                            .bg(rgb(p.accent))
                            .text_color(rgb(p.bg))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.commit_field("prompt", window, cx)
                            })),
                    ),
            )
            .child(p.sub("Return submits · Escape cancels"));
        self.modal_shell(prompt.title.clone(), 460., body, cx)
    }

    /// Where Play puts an Episode. This computer's own choice.
    fn play_placement_choice(&self, cx: &mut Context<Self>) -> Div {
        let p = self.colors;
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(p.sub("Play puts an Episode"))
            .child(
                div()
                    .id("play-placement")
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .role(Role::RadioGroup)
                    .aria_label("Play puts an Episode")
                    .children(
                        [
                            ("Before the current Episode", false),
                            ("At the top of the Playlist", true),
                        ]
                        .into_iter()
                        .map(|(label, top)| {
                            let active = self.prefs.play_at_top == top;
                            p.button(label)
                                .role(Role::RadioButton)
                                .aria_toggled(if active {
                                    Toggled::True
                                } else {
                                    Toggled::False
                                })
                                .when(active, |b| b.border_2().border_color(rgb(p.accent)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.prefs.play_at_top = top;
                                    this.save_prefs();
                                    super::session::set_play_at_top(top);
                                    cx.notify();
                                }))
                        }),
                    ),
            )
            .child(p.sub("Playing from the Playlist itself keeps its order. On this computer."))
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
        let cli_cmd = s.cli_command.clone();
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
                                d.child(p.button("Disconnect…").on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.ask(Confirm {
                                            title: "Disconnect from this server?".into(),
                                            detail: "PodList keeps this server's Library on this computer and returns to the welcome screen. Unsynced changes upload when you connect again.".into(),
                                            button: "Disconnect",
                                            action: "disconnect",
                                            id: String::new(),
                                            value: String::new(),
                                            number: 0.,
                                            done: String::new(),
                                            undoable: false,
                                        });
                                        cx.notify();
                                    },
                                )))
                            }),
                    )
                    .child(self.connection_settings(&s.mode, cx)),
            )
            // Appearance (this computer only)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Appearance"))
                    .child(
                        div().id("appearance")
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .role(Role::RadioGroup)
                            .aria_label("Appearance")
                            .children(
                                [
                                    ("System", Appearance::System),
                                    ("Light", Appearance::Light),
                                    ("Dark", Appearance::Dark),
                                ]
                                .into_iter()
                                .map(|(label, a)| {
                                    let active = self.prefs.appearance == a;
                                    p.button(label)
                                        .id(SharedString::from(format!("appearance-{label}")))
                                        .role(Role::RadioButton)
                                        .aria_toggled(if active { Toggled::True } else { Toggled::False })
                                        .when(active, |b| b.border_2().border_color(rgb(p.accent)))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.prefs.appearance = a;
                                            this.save_prefs();
                                            cx.notify();
                                        }))
                                }),
                            ),
                    )
                    .children([
                        ("Increase contrast", self.prefs.high_contrast, self.display.high_contrast),
                        ("Reduce motion", self.prefs.reduce_motion, self.display.reduce_motion),
                    ].into_iter().enumerate().map(|(index, (label, local, system))| {
                        let state = if system { "On (system)" } else if local { "On" } else { "Off" };
                        p.button(format!("{label}: {state}")).id(("display-preference", index))
                            .role(Role::Switch)
                            .aria_toggled(if system || local { Toggled::True } else { Toggled::False })
                            .when(!system, |s| s.on_click(cx.listener(move |this, _, _, cx| {
                                if index == 0 { this.prefs.high_contrast = !local; }
                                else { this.prefs.reduce_motion = !local; }
                                this.save_prefs();
                                cx.notify();
                            })))
                    }))
                    .child(p.sub(format!("Text size {}%", (self.zoom * 100.).round())))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(p.button("Smaller").id("zoom-out").on_click(cx.listener(
                                |this, _, _, cx| this.set_zoom(this.zoom - 0.1, cx),
                            )))
                            .child(p.button("Default").id("zoom-reset").on_click(cx.listener(
                                |this, _, _, cx| this.set_zoom(1., cx),
                            )))
                            .child(p.button("Larger").id("zoom-in").on_click(cx.listener(
                                |this, _, _, cx| this.set_zoom(this.zoom + 0.1, cx),
                            ))),
                    ),
            )
            // Playback section
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.play_placement_choice(cx))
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
                    )
                    .child({
                        let mut next = playback_base.clone();
                        next.volume_boost = !next.volume_boost;
                        let payload = serde_json::to_string(&next).unwrap_or_default();
                        p.action(
                            if playback_base.volume_boost {
                                "Volume Boost: On"
                            } else {
                                "Volume Boost: Off"
                            },
                            "setPlaybackSettings",
                            "",
                            &payload,
                            0.,
                        )
                        .id("volume-boost")
                        .role(Role::Switch)
                        .aria_toggled(if playback_base.volume_boost { Toggled::True } else { Toggled::False })
                    })
                    .child({
                        let on = self.prefs.lookahead;
                        p.button(if on { "Load Next Episode Early: On" } else { "Load Next Episode Early: Off" })
                            .id("lookahead")
                            .role(Role::Switch)
                            .aria_toggled(if on { Toggled::True } else { Toggled::False })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.prefs.lookahead = !on;
                                this.save_prefs();
                                super::session::set_lookahead(!on);
                                cx.notify();
                            }))
                    })
                    .child(p.sub("On this computer, loads the start of the next Episode shortly before this one ends. Paused on metered connections and when the system can't tell."))
                    .child({
                        let on = self.prefs.resume_with_context;
                        p.button(if on { "Resume with Context: On" } else { "Resume with Context: Off" })
                            .id("resume-with-context")
                            .role(Role::Switch)
                            .aria_toggled(if on { Toggled::True } else { Toggled::False })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.prefs.resume_with_context = !on;
                                this.save_prefs();
                                super::session::set_resume_with_context(!on);
                                cx.notify();
                            }))
                    })
                    .child(p.sub("On this computer, replays a few seconds after a pause of 10 seconds or more.")),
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
                    .child(div().flex().child(self.refresh_now_button()))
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
                    .child(self.opml_flow(cx))
                    .child(div().flex().child(p.button("Export OPML…").on_click(
                        cx.listener(|_, _, _, cx| {
                            prompt_export_opml(cx);
                        }),
                    ))),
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
                        "Expose 16 stateless MCP 2026-07-28 tools to local AI agents via podlist-mcp. Any app running as this user on this computer can then read the Library and control playback.",
                    ).whitespace_normal())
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
                            .when(s.mcp_enabled, |d| {
                                let config = serde_json::json!({
                                    "mcpServers": {"podlist": {"command": mcp_cmd.clone(), "args": []}}
                                })
                                .to_string();
                                d.child(p.button("Copy client config").on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            config.clone(),
                                        ));
                                        this.show_toast("Copied MCP client config".into(), false);
                                        cx.notify();
                                    },
                                )))
                            }),
                    )
                    .when(s.mcp_enabled, |d| {
                        d.child(p.sub(format!("Bridge: {}", s.mcp_command)).whitespace_normal())
                    }),
            )
            // The podlist command's own listener, independent of MCP.
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Command-Line Tool"))
                    .child(p.sub(
                        "Let the podlist command play, seek, change speed, edit and Undo in this Library. It works without MCP. Any app running as this user on this computer can then run it.",
                    ).whitespace_normal())
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(p.action(
                                if s.cli_enabled {
                                    "Disable Command-Line Tool"
                                } else {
                                    "Enable Command-Line Tool"
                                },
                                "cliToggle",
                                "",
                                "",
                                if s.cli_enabled { 0. } else { 1. },
                            ))
                            .when(s.cli_enabled, |d| {
                                let setup = cli_setup_command(&cli_cmd);
                                d.child(p.button("Copy setup command").on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            setup.clone(),
                                        ));
                                        this.show_toast("Copied setup command".into(), false);
                                        cx.notify();
                                    },
                                )))
                            }),
                    )
                    .when(s.cli_enabled, |d| {
                        d.child(p.sub(format!("Command: {}", s.cli_command)).whitespace_normal())
                            .child(p.sub(
                                "Run podlist --help. Pass --launch to start PodList first. For completions run podlist completions with zsh, bash, fish or powershell.",
                            ).whitespace_normal())
                    }),
            )
            // Help
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Help"))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(p.button("Show Getting Started").on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.prefs.guide_dismissed = false;
                                    this.save_prefs();
                                    send("closePanel", "", "", 0.);
                                    this.panel = PanelState::None;
                                    send("browse", "all", "", 0.);
                                    cx.notify();
                                },
                            )))
                            .child(p.button("Keyboard Shortcuts").on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.shortcuts = true;
                                    cx.notify();
                                },
                            ))),
                    ),
            );
        self.modal_shell("Settings", 580., body, cx)
    }

    fn render_guide(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let body = div().child(self.guide_points(cx));
        self.modal_shell("Getting Started", 520., body, cx)
    }

    /// The three numbered Getting Started points shared by the card and Help.
    pub(super) fn guide_points(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        let point = |n: &'static str, title: &'static str, text: &'static str| {
            div()
                .flex()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(26.))
                        .rounded_full()
                        .bg(rgb(p.tint))
                        .text_color(rgb(p.accent))
                        .font_weight(FontWeight::BOLD)
                        .child(n),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .gap_1()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                        .child(
                            div()
                                .min_w_0()
                                .w_full()
                                .text_size(p.small())
                                .text_color(rgb(p.secondary))
                                .child(text),
                        ),
                )
        };
        div().id("guide-points")
            .flex()
            .flex_col()
            .gap_4()
            .role(Role::List)
            .aria_label("Getting Started")
            .child(point(
                "1",
                "Add podcasts",
                "Search the directory, paste a feed address or import an OPML file.",
            ))
            .child(point(
                "2",
                "Views find Episodes",
                "A View is a saved filter across your podcasts, such as unplayed Episodes from the past week.",
            ))
            .child(point(
                "3",
                "Playlists hold what you'll hear",
                "Play next and Play last add Episodes to the Active Playlist. Each Entry keeps its own Position.",
            ))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        p.simple_pub("Add Podcasts…", "subscribe")
                            .bg(rgb(p.accent))
                            .text_color(rgb(p.bg)),
                    )
                    .child(p.button("Keyboard Shortcuts").id("guide-shortcuts").on_click(
                        cx.listener(|this, _, _, cx| {
                            this.shortcuts = true;
                            cx.notify();
                        }),
                    )),
            )
    }

    fn render_subscribe(
        &self,
        searched: &str,
        busy: bool,
        error: &str,
        results: &[podlist_core::session::DirectoryEntry],
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = self.colors;
        let query = self.subscribe_input.clone();
        let mut body = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(p.sub(
                "Search the podcast directory, or paste a feed address. Return searches or adds.",
            ))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(div().flex_1().min_w_0().child(self.field(
                        "subscribe",
                        "Search podcasts or feed address",
                        "Search podcasts or paste an RSS feed URL…",
                        cx,
                    )))
                    .child(p.action("Search", "directorySearch", "", &query, 0.))
                    .child(p.action("Add URL", "subscribeFeed", "", &query, 0.)),
            );
        if busy {
            body = body.child(
                p.sub("Searching…")
                    .id("subscribe-status")
                    .role(Role::Status),
            );
        }
        if !error.is_empty() {
            body = body.child(
                div()
                    .id("subscribe-error")
                    .role(Role::Alert)
                    .text_color(rgb(p.warning))
                    .child(error.to_owned()),
            );
        } else if !busy && !searched.is_empty() && results.is_empty() {
            body = body.child(p.sub("No podcasts found. Try other words."));
        }
        for (i, item) in results.iter().enumerate() {
            let feed = item.feed_url.clone();
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(p.rule))
                    .child(self.cover(&item.title, &item.artwork_url, 40.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                // Opening a result reads its Podcast page before subscribing.
                                div()
                                    .id(("sub-open", i))
                                    .role(Role::Link)
                                    .tab_index(0)
                                    .cursor_pointer()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .hover(|s| s.underline())
                                    .child(item.title.clone())
                                    .on_click(move |_, _, _| send("previewPodcast", "", &feed, 0.)),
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
            .child(p.sub(format!(
                "Current streak: {} day{} · Longest: {} day{}",
                st.current_streak_days,
                if st.current_streak_days == 1 { "" } else { "s" },
                st.longest_streak_days,
                if st.longest_streak_days == 1 { "" } else { "s" },
            )));
        if !st.recent_days.is_empty() {
            let peak = st
                .recent_days
                .iter()
                .map(|d| d.seconds)
                .fold(0., f64::max)
                .max(1.);
            body = body
                .child(
                    div()
                        .id("recent-days-heading")
                        .role(Role::Heading)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Recent days"),
                )
                .child(
                    div()
                        .id("stats-chart")
                        .role(Role::Table)
                        .aria_label("Listening time by day")
                        .flex()
                        .items_end()
                        .gap_1()
                        .h(px(120.))
                        .children(st.recent_days.iter().map(|d| {
                            let fraction = (d.seconds / peak).clamp(0., 1.) as f32;
                            div()
                                .id(SharedString::from(format!("day-{}", d.date)))
                                .role(Role::Cell)
                                .aria_label(format!("{}: {}", d.date, format_hours(d.seconds)))
                                .flex()
                                .flex_col()
                                .flex_1()
                                .h_full()
                                .justify_end()
                                .child(
                                    div()
                                        .w_full()
                                        .h(relative(fraction.max(0.02)))
                                        .rounded_sm()
                                        .bg(rgb(if d.seconds > 0. { p.accent } else { p.rule })),
                                )
                        })),
                )
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .child(
                            p.sub(
                                st.recent_days
                                    .first()
                                    .map(|d| d.date.clone())
                                    .unwrap_or_default(),
                            ),
                        )
                        .child(
                            p.sub(
                                st.recent_days
                                    .last()
                                    .map(|d| d.date.clone())
                                    .unwrap_or_default(),
                            ),
                        ),
                );
        }

        if !st.top_podcasts.is_empty() {
            let top = st
                .top_podcasts
                .iter()
                .map(|r| r.seconds)
                .fold(0., f64::max)
                .max(1.);
            body = body.child(
                div()
                    .id("top-podcasts-heading")
                    .role(Role::Heading)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Top Podcasts"),
            );
            for row in &st.top_podcasts {
                body = body.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .py_1()
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .child(div().truncate().child(row.title.clone()))
                                .child(p.sub(format_hours(row.seconds))),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(4.))
                                .rounded_full()
                                .bg(rgb(p.rule))
                                .child(
                                    div()
                                        .h_full()
                                        .rounded_full()
                                        .bg(rgb(p.accent))
                                        .w(relative((row.seconds / top).clamp(0., 1.) as f32)),
                                ),
                        ),
                );
            }
        } else if st.all_time_seconds <= 0. {
            body = body.child(p.sub("Listen to an Episode and your time appears here."));
        }
        self.modal_shell("Listening Stats", 560., body, cx)
    }

    /// The rows of one Tools tab, for a page in the main area.
    fn tools_body(&self, t: &ToolsSnapshot, cx: &mut Context<Self>) -> Div {
        let p = self.colors;
        let tab_btn = |label: &'static str, key: &'static str| {
            p.action(label, "tools", key, "", 0.)
                .id(format!("tools-tab-{key}"))
                .when(t.tab == key, |b| b.border_2().border_color(rgb(p.accent)))
        };

        let _ = tab_btn;
        let mut body = div().flex().flex_col().gap_3();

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
                            .child(self.edit_button("view", "views", &v.id, cx))
                            .child(self.confirm_button(
                                format!("del-view-{}", v.id),
                                Confirm {
                                    title: format!("Delete the View “{}”?", v.name),
                                    detail: "Its Episodes stay in the Library. Undo brings the View back.".into(),
                                    button: "Delete View",
                                    action: "deleteView",
                                    id: v.id.clone(),
                                    value: String::new(),
                                    number: 0.,
                                    done: "Deleted View".into(),
                                    undoable: true,
                                },
                                cx,
                            )),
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
                            .child(self.edit_button("playlist", "playlists", &pl.id, cx))
                            .when(pl.id != podlist_core::domain::types::DEFAULT_PLAYLIST_ID, |d| {
                                d.child(self.confirm_button(
                                    format!("del-pl-{}", pl.id),
                                    Confirm {
                                        title: format!("Delete the Playlist “{}”?", pl.name),
                                        detail: "It moves to Trash with its Entries and History. Restore it from Trash, or Undo now.".into(),
                                        button: "Delete Playlist",
                                        action: "deletePlaylist",
                                        id: pl.id.clone(),
                                        value: String::new(),
                                        number: 0.,
                                        done: "Moved Playlist to Trash".into(),
                                        undoable: true,
                                    },
                                    cx,
                                ))
                            }),
                    );
                }
            }
            "podcasts" => {
                if t.podcasts.is_empty() {
                    body = body.child(p.sub(
                        "No Subscriptions yet. Add podcasts by name or feed address, or import an OPML file in Settings.",
                    ));
                } else {
                    body = body.child(self.library_bulk_bar(t, cx));
                }
                // Build an index, not a view or artwork request per subscription.
                // The labels share a row height with the covers so only the visible
                // slice needs to be laid out when scrolling a large Library.
                if !t.podcasts.is_empty() {
                    enum Item {
                        Group(String),
                        Podcast(usize),
                    }
                    let mut items = Vec::new();
                    for (mode, rows) in podcast::groups(&t.podcasts) {
                        items.push(Item::Group(format!(
                            "{} · {}",
                            podcast::rule_name(mode).to_uppercase(),
                            rows.len()
                        )));
                        items.extend(rows.into_iter().map(Item::Podcast));
                    }
                    let height = px(68. * p.zoom.max(1.));
                    body = body.flex_1().min_h_0().child(
                        uniform_list(
                            "library-podcasts",
                            items.len(),
                            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                                range
                                    .map(|i| {
                                        let row = div()
                                            .h(height)
                                            .w_full()
                                            .flex()
                                            .flex_col()
                                            .justify_center();
                                        match &items[i] {
                                            Item::Group(title) => row.child(
                                                div()
                                                    .id(("group", i))
                                                    .role(Role::Heading)
                                                    .text_size(px(12. * p.zoom))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(rgb(p.secondary))
                                                    .child(title.clone()),
                                            ),
                                            Item::Podcast(index) => {
                                                if let PanelState::Tools(t) = &this.panel
                                                    && let Some(pod) = t.podcasts.get(*index)
                                                {
                                                    row.child(this.library_row(pod, cx))
                                                } else {
                                                    row
                                                }
                                            }
                                        }
                                    })
                                    .collect()
                            }),
                        )
                        .flex_1()
                        .w_full()
                        .min_h_0(),
                    );
                }
            }
            _ => {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis() as i64)
                    .unwrap_or_default();
                if t.trash.is_empty() {
                    body = body.child(p.sub("Trash is empty."));
                } else {
                    body = body.child(p.sub(
                        "Deleted Playlists stay here for the retention period set in Settings.",
                    ));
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
                                    .child(p.sub(format!(
                                        "{} entries · {}",
                                        item.count,
                                        days_ago(item.deleted_at, now)
                                    ))),
                            )
                            .child(
                                p.action("Restore", "restorePlaylist", &item.id, "", 0.)
                                    .id(format!("res-tr-{}", item.id)),
                            )
                            .child(self.confirm_button(
                                format!("prg-tr-{}", item.id),
                                Confirm {
                                    title: format!("Delete “{}” permanently?", item.name),
                                    detail: "This Playlist, its Entries and History are removed for good. This can't be undone.".into(),
                                    button: "Delete Permanently",
                                    action: "purgePlaylist",
                                    id: item.id.clone(),
                                    value: String::new(),
                                    number: 0.,
                                    done: "Deleted permanently".into(),
                                    undoable: false,
                                },
                                cx,
                            )),
                    );
                }
            }
        }

        body
    }

    /// Leaves a section page and tells core, so later changes do not
    /// resend its snapshot and reopen it.
    pub(super) fn leave_page(&mut self) {
        if self.page.take().is_some() {
            if matches!(&self.panel, PanelState::Tools(t) if t.focus_key.is_empty()) {
                self.panel = PanelState::None;
            }
            send("closePanel", "", "", 0.);
        }
    }

    /// Opens a sidebar section page; core answers with its Tools snapshot.
    pub(super) fn open_page(&mut self, page: &'static str) {
        self.page = Some(page);
        self.library_ticks.clear();
        self.opened = false;
        self.sidebar_sheet = self.sidebar_sheet && self.sidebar_fits();
        self.close_dock();
        send("tools", page_tab(page), "", 0.);
    }

    /// Library, Trash, Views or Playlists, filling the main area like the
    /// web's section pages.
    pub(super) fn render_page(&self, page: &'static str, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        let (title, detail) = match page {
            "library" => (
                "Library",
                "Your Podcasts, their downloads and what is kept.",
            ),
            "trash" => (
                "Trash",
                "Deleted Playlists stay here until they are purged.",
            ),
            "views" => ("Views", "Saved filters over the Library."),
            _ => ("Playlists", "Ordered lists of Episodes to play."),
        };
        let add = match page {
            "library" => Some(("Add Podcasts", "subscribe")),
            "views" => Some(("New View", "")),
            "playlists" => Some(("New Playlist", "create")),
            _ => None,
        };
        let body = match &self.panel {
            PanelState::Tools(t) if t.tab == page_tab(page) && t.focus_key.is_empty() => {
                self.tools_body(t, cx)
            }
            _ => div().child(p.sub("Loading…")),
        };
        div()
            .id(SharedString::from(format!("page-{page}")))
            .role(Role::Main)
            .aria_label(title)
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .when(page != "library", |s| s.overflow_y_scroll())
            .px_6()
            .pt_5()
            .pb_8()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .id("page-title")
                            .role(Role::Heading)
                            .flex_1()
                            .text_size(px(28. * p.zoom))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .when_some(add, |s, (label, action)| {
                        s.child(
                            p.primary(label)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    match action {
                                        "subscribe" => send("subscribe", "", "", 0.),
                                        "create" => send("prompt", "create", "", 0.),
                                        _ => this.new_view(),
                                    }
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .child(p.sub(detail))
            .when(page == "library", |s| {
                s.children(self.feed_refresh_line())
                    .children(self.opml_status())
            })
            .child(body.max_w(px(760.)))
    }

    /// Ticked Podcasts and the rule to give them, or a hint and Select all.
    fn library_bulk_bar(&self, t: &ToolsSnapshot, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        let chosen = self.library_ticks.chosen(&t.podcasts);
        let bar = div()
            .id("lib-bulk")
            .role(Role::Toolbar)
            .aria_label("Change Downloads for several Podcasts")
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2();
        if chosen.is_empty() {
            let all = t.podcasts.clone();
            return bar
                .child(
                    div()
                        .flex_1()
                        .text_size(p.small())
                        .text_color(rgb(p.secondary))
                        .child("Tick Podcasts to change what this computer downloads for them at once."),
                )
                .child(p.button("Select All").id("lib-select-all").on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.library_ticks.set_all(&all);
                        cx.notify();
                    },
                )));
        }
        let mode = self.library_ticks.mode(&t.podcasts);
        let rules = podcast::RULES.iter().map(|(m, name, _)| {
            let m = *m;
            let picked = m == mode;
            p.button_plain(SharedString::from(format!("lib-rule-{m}")), *name)
                .role(Role::RadioButton)
                .aria_toggled(if picked {
                    Toggled::True
                } else {
                    Toggled::False
                })
                .when(picked, |b| b.bg(rgb(p.accent)).text_color(rgb(p.on_accent)))
                .when(!picked, |b| {
                    b.bg(rgb(p.rail))
                        .text_color(rgb(p.ink))
                        .hover(move |s| s.bg(rgb(p.input)))
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.library_ticks.mode = Some(m);
                    cx.notify();
                }))
        });
        let count = chosen.len();
        bar.child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(format!("{count} selected")),
        )
        .child(
            div()
                .id("lib-rules")
                .role(Role::RadioGroup)
                .aria_label("Downloads on this computer")
                .flex()
                .flex_wrap()
                .gap_1()
                .children(rules),
        )
        .child(
            p.primary("Apply")
                .id("lib-apply")
                .on_click(cx.listener(move |this, _, _, cx| {
                    let ids = serde_json::to_string(&chosen).unwrap_or_default();
                    send("setDownloadRules", mode, &ids, 0.);
                    // Core records several Podcasts as one step, as the web does.
                    this.show_toast(podcast::bulk_message(mode, count), count > 1);
                    this.library_ticks.clear();
                    cx.notify();
                })),
        )
        .child(
            p.button("Clear")
                .id("lib-clear")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.library_ticks.clear();
                    cx.notify();
                })),
        )
    }

    /// One Podcast on the Library page: tick box, name and unplayed count, then
    /// Settings and Unsubscribe.
    fn library_row(&self, pod: &ToolPodcastRow, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        let ticked = self.library_ticks.has(&pod.id);
        let rule_id = pod.id.clone();
        let compact = self.width() < 780. * p.zoom;
        let rule = p
            .button_with(
                SharedString::from(format!("lib-download-{}", pod.id)),
                "Rule…",
            )
            .aria_label(format!("Change Download Rule for {}", pod.title))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.library_ticks.clear();
                this.library_ticks.toggle(&rule_id);
                cx.notify();
            }));
        let (tick_id, open_id) = (pod.id.clone(), pod.id.clone());
        let facts = [pod.author.clone(), format!("{} unplayed", pod.unplayed)]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        div()
            .id(SharedString::from(format!("lib-{}", pod.id)))
            .flex()
            .items_center()
            .gap_3()
            .py_2()
            .border_b_1()
            .border_color(rgb(p.rule))
            .child(
                div()
                    .id(SharedString::from(format!("tick-{}", pod.id)))
                    .role(Role::CheckBox)
                    .tab_index(0).focus_visible(move|s|s.border_color(rgb(p.accent)))
                    .aria_label(format!("Select {}", pod.title))
                    .aria_toggled(if ticked { Toggled::True } else { Toggled::False })
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(20. * p.zoom))
                    .rounded(px(5.))
                    .border_2()
                    .border_color(rgb(if ticked { p.accent } else { p.input }))
                    .when(ticked, |s| s.bg(rgb(p.accent)))
                    .text_color(rgb(p.on_accent))
                    .text_size(px(12. * p.zoom))
                    .cursor_pointer()
                    .when(ticked, |s| s.child("✓"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.library_ticks.toggle(&tick_id);
                        cx.notify();
                    })),
            )
            .child(self.cover(&pod.title, &pod.artwork_url, 48.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .id(SharedString::from(format!("lib-open-{}", pod.id)))
                            .role(Role::Link).tab_index(0).focus_visible(move |s| s.underline())
                            .font_weight(FontWeight::MEDIUM)
                            .text_size(p.row_text())
                            .truncate()
                            .cursor_pointer()
                            .hover(|s| s.underline())
                            .child(pod.title.clone())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.leave_page();
                                send("browse", "podcast", &open_id, 0.);
                                this.open_dock("podcasts", &open_id);
                                cx.notify();
                            })),
                    )
                    .child(p.sub(facts)),
            )
            .child(rule)
            .child(self.edit_button("podcast", "podcasts", &pod.id, cx))
            .when(!compact, |row| row.child(self.confirm_button(
                format!("unsub-{}", pod.id),
                Confirm {
                    title: format!("Unsubscribe from “{}”?", pod.title),
                    detail: "Played and Starred states, Entries and settings are kept if you subscribe again. Downloads stay on this computer.".into(),
                    button: "Unsubscribe",
                    action: "unsubscribe",
                    id: pod.id.clone(),
                    value: String::new(),
                    number: 0.,
                    done: format!("Unsubscribed from “{}”", pod.title),
                    undoable: true,
                },
                cx,
            )))
    }

    fn confirm_button(
        &self,
        id: String,
        confirm: Confirm,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = self.colors;
        p.button_with(SharedString::from(id), format!("{}…", confirm.button))
            .text_color(rgb(p.warning))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.ask(confirm.clone());
                cx.notify();
            }))
    }

    /// Open the item and its docked editor, leaving the Manage panel.
    fn edit_button(
        &self,
        scope: &'static str,
        tab: &'static str,
        key: &str,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let key = key.to_owned();
        self.colors
            .button_with(
                SharedString::from(format!("edit-{scope}-{key}")),
                if scope == "view" { "Edit" } else { "Settings" },
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.leave_page();
                send("browse", scope, &key, 0.);
                this.open_dock(tab, &key);
                cx.notify();
            }))
    }
}

/// The Tools tab behind each page.
pub(super) fn page_tab(page: &str) -> &'static str {
    match page {
        "library" => "podcasts",
        "trash" => "trash",
        "views" => "views",
        _ => "playlists",
    }
}

/// The page that shows a Tools tab.
pub(super) fn tab_page(tab: &str) -> &'static str {
    match tab {
        "podcasts" => "library",
        "trash" => "trash",
        "views" => "views",
        _ => "playlists",
    }
}
