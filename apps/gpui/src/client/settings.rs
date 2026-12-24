//! Settings, in the groups every PodList client shares: one tab each.

use super::Client;
use super::editors::Confirm;
use super::feeds::note;
use super::menus::prompt_export_opml;
use super::prefs::Appearance;
use super::session::{self, PanelState, SettingsSnapshot, local_action_label, send};
use gpui::{prelude::*, *};
use podlist_core::domain::edit_history::PlaylistPlay;
use podlist_core::domain::types::{AudioChoices, EnhanceSpeech, PlaybackSettings, TrimSilence};
use serde::{Deserialize, Serialize};

/// The groups and their order are in docs/design/product-behaviour.md.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SettingsGroup {
    #[default]
    Playback,
    Playlists,
    Appearance,
    Server,
    Automation,
    Help,
}

impl SettingsGroup {
    pub const ALL: [Self; 6] = [
        Self::Playback,
        Self::Playlists,
        Self::Appearance,
        Self::Server,
        Self::Automation,
        Self::Help,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Playback => "Playback",
            Self::Playlists => "Playlists and Podcasts",
            Self::Appearance => "Appearance",
            Self::Server => "Server",
            Self::Automation => "Automation",
            Self::Help => "Help",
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

/// One choice of a setting: its label, whether it is the current one, and the command that
/// picks it.
struct Choice {
    label: SharedString,
    active: bool,
    action: &'static str,
    value: String,
    number: f64,
}

fn toggled(on: bool) -> Toggled {
    if on { Toggled::True } else { Toggled::False }
}

fn json(value: &impl Serialize) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

fn pane() -> Div {
    div().flex().flex_col().gap_5()
}

fn stack() -> Div {
    div().flex().flex_col().gap_2()
}

fn row() -> Div {
    div().flex().flex_wrap().gap_2()
}

impl Client {
    pub(super) fn render_settings(
        &self,
        s: &SettingsSnapshot,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let group = self.prefs.settings_group;
        let body = match group {
            SettingsGroup::Playback => self.playback_settings(s, cx),
            SettingsGroup::Playlists => self.playlists_and_podcasts(s, cx),
            SettingsGroup::Appearance => self.appearance_settings(cx),
            SettingsGroup::Server => self.server_settings(s, cx),
            SettingsGroup::Automation => self.automation_settings(s, cx),
            SettingsGroup::Help => self.help_settings(cx),
        };
        let tabs = self.settings_tabs(group, cx);
        self.modal_with_tabs("Settings", 640., Some(tabs), body, cx)
    }

    fn settings_tabs(&self, group: SettingsGroup, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.colors;
        div()
            .id("settings-tabs")
            .role(Role::TabList)
            .aria_label("Settings")
            .flex()
            .flex_none()
            .flex_wrap()
            .px_3()
            .border_b_1()
            .border_color(rgb(p.rule))
            .children(SettingsGroup::ALL.into_iter().map(|tab| {
                let active = tab == group;
                div()
                    .id(SharedString::from(format!("settings-{tab:?}")))
                    .role(Role::Tab)
                    .aria_label(tab.label())
                    .aria_selected(active)
                    .tab_index(0)
                    .focus_visible(move |s| s.border_2().border_color(rgb(p.accent)))
                    .flex_none()
                    .px_2()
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
                    .child(tab.label())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.prefs.settings_group = tab;
                        this.save_prefs();
                        cx.notify();
                    }))
            }))
    }

    fn settings_heading(&self, title: &'static str) -> Stateful<Div> {
        div()
            .id(title)
            .role(Role::Heading)
            .aria_label(title)
            .font_weight(FontWeight::SEMIBOLD)
            .child(title)
    }

    fn help_text(&self, text: impl Into<SharedString>) -> Div {
        note(self.colors, text)
    }

    /// A setting with a few values, as a named radio group.
    fn choices(&self, id: &'static str, title: &'static str, choices: Vec<Choice>) -> Div {
        let p = self.colors;
        stack().child(p.sub(title)).child(
            row()
                .id(id)
                .role(Role::RadioGroup)
                .aria_label(title)
                .children(choices.into_iter().enumerate().map(|(index, c)| {
                    p.action(c.label, c.action, "", &c.value, c.number)
                        .id((id, index))
                        .role(Role::RadioButton)
                        .aria_toggled(toggled(c.active))
                        .when(c.active, |b| b.border_2().border_color(rgb(p.accent)))
                })),
        )
    }

    fn setting_switch(&self, id: &'static str, title: &str, on: bool) -> Stateful<Div> {
        self.colors
            .button_with(id, format!("{title}: {}", if on { "On" } else { "Off" }))
            .role(Role::Switch)
            .aria_toggled(toggled(on))
    }

    fn playback_settings(&self, s: &SettingsSnapshot, cx: &mut Context<Self>) -> Div {
        let base = &s.playback;
        let set = |label: String, active: bool, next: PlaybackSettings| Choice {
            label: label.into(),
            active,
            action: "setPlaybackSettings",
            value: json(&next),
            number: 0.,
        };
        let speeds = [0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 2.5]
            .into_iter()
            .map(|speed: f64| {
                let next = PlaybackSettings {
                    speed,
                    ..base.clone()
                };
                set(format!("{speed}×"), (base.speed - speed).abs() < 0.01, next)
            })
            .collect();
        let skips = |now: f64, change: fn(&mut PlaybackSettings, f64)| {
            [0.0, 15.0, 30.0, 60.0]
                .into_iter()
                .map(|secs: f64| {
                    let mut next = base.clone();
                    change(&mut next, secs);
                    set(format!("{secs} s"), (now - secs).abs() < 0.5, next)
                })
                .collect::<Vec<_>>()
        };
        let context = self.prefs.resume_with_context;
        let lookahead = self.prefs.lookahead;
        pane()
            .child(self.play_placement_choice(cx))
            .child(self.playlist_play_choice(cx))
            .child(self.choices("speed", "Speed", speeds))
            .child(self.choices(
                "skip-intro",
                "Skip intro",
                skips(base.skip_intro, |next, secs| next.skip_intro = secs),
            ))
            .child(self.choices(
                "skip-outro",
                "Skip outro",
                skips(base.skip_outro, |next, secs| next.skip_outro = secs),
            ))
            .child(
                stack()
                    .child(row().child(
                        self.setting_switch("resume-with-context", "Resume with context", context)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.prefs.resume_with_context = !context;
                                this.save_prefs();
                                session::set_resume_with_context(!context);
                                cx.notify();
                            })),
                    ))
                    .child(self.help_text(
                        "Replays a few seconds after a pause of 10 seconds or more. On this computer.",
                    )),
            )
            .child(
                stack()
                    .child(row().child(
                        self.setting_switch("lookahead", "Load next Episode early", lookahead)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.prefs.lookahead = !lookahead;
                                this.save_prefs();
                                session::set_lookahead(!lookahead);
                                cx.notify();
                            })),
                    ))
                    .child(self.help_text(
                        "Loads the start of the next Episode shortly before this one ends. Paused on metered connections and when the system can't tell. On this computer.",
                    )),
            )
            .child(self.sound_settings(s))
    }

    /// Where Play puts an Episode. This computer's own choice.
    fn play_placement_choice(&self, cx: &mut Context<Self>) -> Div {
        self.own_choices(
            "play-placement",
            "Play puts an Episode",
            [
                ("Before the current Episode", false),
                ("At the top of the Playlist", true),
            ],
            self.prefs.play_at_top,
            |this, top| {
                this.prefs.play_at_top = top;
                session::set_play_at_top(top);
            },
            "When you play outside a Playlist. On this computer.",
            cx,
        )
    }

    /// What playing from a Playlist row does to the order. This computer's own choice.
    fn playlist_play_choice(&self, cx: &mut Context<Self>) -> Div {
        self.own_choices(
            "playlist-play",
            "Playing from a Playlist",
            [
                ("Keeps the order", PlaylistPlay::Keep),
                (
                    "Moves it before the current Episode",
                    PlaylistPlay::BeforeCurrent,
                ),
                ("Moves it to the top", PlaylistPlay::Top),
            ],
            self.prefs.playlist_play,
            |this, play| {
                this.prefs.playlist_play = play;
                session::set_playlist_play(play);
            },
            "Play from here in Up Next always keeps the order. On this computer.",
            cx,
        )
    }

    /// A choice this computer keeps for itself, as a named radio group with a line of help.
    #[allow(clippy::too_many_arguments)]
    fn own_choices<T: Copy + PartialEq + 'static, const N: usize>(
        &self,
        id: &'static str,
        title: &'static str,
        choices: [(&'static str, T); N],
        chosen: T,
        set: fn(&mut Self, T),
        help: &'static str,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.colors;
        stack()
            .child(p.sub(title))
            .child(
                row()
                    .id(id)
                    .role(Role::RadioGroup)
                    .aria_label(title)
                    .children(choices.map(|(label, value)| {
                        let active = chosen == value;
                        p.button(label)
                            .role(Role::RadioButton)
                            .aria_toggled(toggled(active))
                            .when(active, |b| b.border_2().border_color(rgb(p.accent)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                set(this, value);
                                this.save_prefs();
                                cx.notify();
                            }))
                    })),
            )
            .child(self.help_text(help))
    }

    /// The `podlist-audio` processing.
    fn sound_settings(&self, s: &SettingsSnapshot) -> Div {
        let boost = PlaybackSettings {
            volume_boost: !s.playback.volume_boost,
            ..s.playback.clone()
        };
        let audio = |label: &'static str, active: bool, choices: AudioChoices| Choice {
            label: label.into(),
            active,
            action: "setAudioSettings",
            value: json(&choices),
            number: 0.,
        };
        let speech = [
            ("Off", EnhanceSpeech::Off),
            ("Light", EnhanceSpeech::Light),
            ("Strong", EnhanceSpeech::Strong),
        ]
        .into_iter()
        .map(|(label, value)| {
            let choice = AudioChoices {
                enhance_speech: Some(value),
                ..Default::default()
            };
            audio(label, s.audio.enhance_speech == value, choice)
        })
        .collect();
        let trim = [
            ("Off", TrimSilence::Off),
            ("Gentle", TrimSilence::Gentle),
            ("Balanced", TrimSilence::Balanced),
            ("Aggressive", TrimSilence::Aggressive),
        ]
        .into_iter()
        .map(|(label, value)| {
            let choice = AudioChoices {
                trim_silence: Some(value),
                ..Default::default()
            };
            audio(label, s.audio.trim_silence == value, choice)
        })
        .collect();
        let normalize = json(&AudioChoices {
            normalize_volume: Some(!s.audio.normalize_volume),
            ..Default::default()
        });
        let mono = json(&AudioChoices {
            mono_audio: Some(!s.audio.mono_audio),
            ..Default::default()
        });
        let boost = json(&boost);
        stack()
            .gap_4()
            .child(self.settings_heading("Sound"))
            .child(
                row()
                    .child(
                        self.setting_switch(
                            "volume-boost",
                            "Volume boost",
                            s.playback.volume_boost,
                        )
                        .on_click(move |_, _, _| send("setPlaybackSettings", "", &boost, 0.)),
                    )
                    .child(
                        self.setting_switch(
                            "normalize-volume",
                            "Normalize volume",
                            s.audio.normalize_volume,
                        )
                        .on_click(move |_, _, _| send("setAudioSettings", "", &normalize, 0.)),
                    ),
            )
            .child(self.choices("enhance-speech", "Enhance speech", speech))
            .child(self.choices("trim-silence", "Trim silence", trim))
            .child(
                row().child(
                    self.setting_switch("mono-audio", "Mono audio", s.audio.mono_audio)
                        .on_click(move |_, _, _| send("setAudioSettings", "", &mono, 0.)),
                ),
            )
    }

    fn playlists_and_podcasts(&self, s: &SettingsSnapshot, cx: &mut Context<Self>) -> Div {
        let p = self.colors;
        let trash = [7, 30, 90]
            .into_iter()
            .map(|days| Choice {
                label: format!("{days} days").into(),
                active: s.trash_days == days,
                action: "setTrashDays",
                value: String::new(),
                number: days as f64,
            })
            .collect();
        let feeds = [
            (15, "Every 15 minutes"),
            (30, "Every 30 minutes"),
            (60, "Every hour"),
            (180, "Every 3 hours"),
        ]
        .into_iter()
        .map(|(minutes, label)| Choice {
            label: label.into(),
            active: s.feed_refresh_minutes == minutes,
            action: "setFeedRefreshInterval",
            value: String::new(),
            number: minutes as f64,
        })
        .collect();
        pane()
            .child(self.choices("keep-deleted-playlists", "Keep deleted Playlists", trash))
            .child(
                self.choices("check-feeds", "Check feeds", feeds)
                    .child(row().child(self.refresh_now_button())),
            )
            .child(
                stack()
                    .child(self.settings_heading("Import and export (OPML)"))
                    .child(self.opml_flow(cx))
                    .child(
                        row().child(
                            p.button("Export OPML…")
                                .on_click(cx.listener(|_, _, _, cx| prompt_export_opml(cx))),
                        ),
                    ),
            )
    }

    /// This computer only.
    fn appearance_settings(&self, cx: &mut Context<Self>) -> Div {
        let p = self.colors;
        pane()
            .child(
                stack().child(p.sub("Theme")).child(
                    row()
                        .id("appearance")
                        .role(Role::RadioGroup)
                        .aria_label("Theme")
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
                                    .aria_toggled(toggled(active))
                                    .when(active, |b| b.border_2().border_color(rgb(p.accent)))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.prefs.appearance = a;
                                        this.save_prefs();
                                        cx.notify();
                                    }))
                            }),
                        ),
                ),
            )
            .child(
                row().children(
                    [
                        (
                            "Increase contrast",
                            self.prefs.high_contrast,
                            self.display.high_contrast,
                        ),
                        (
                            "Reduce motion",
                            self.prefs.reduce_motion,
                            self.display.reduce_motion,
                        ),
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(index, (label, local, system))| {
                        let state = if system {
                            "On (system)"
                        } else if local {
                            "On"
                        } else {
                            "Off"
                        };
                        p.button(format!("{label}: {state}"))
                            .id(("display-preference", index))
                            .role(Role::Switch)
                            .aria_toggled(toggled(system || local))
                            .when(!system, |s| {
                                s.on_click(cx.listener(move |this, _, _, cx| {
                                    if index == 0 {
                                        this.prefs.high_contrast = !local;
                                    } else {
                                        this.prefs.reduce_motion = !local;
                                    }
                                    this.save_prefs();
                                    cx.notify();
                                }))
                            })
                    }),
                ),
            )
            .child(
                stack()
                    .child(p.sub(format!("Text size {}%", (self.zoom * 100.).round())))
                    .child(
                        row()
                            .child(p.button("Smaller").id("zoom-out").on_click(
                                cx.listener(|this, _, _, cx| this.set_zoom(this.zoom - 0.1, cx)),
                            ))
                            .child(
                                p.button("Default")
                                    .id("zoom-reset")
                                    .on_click(cx.listener(|this, _, _, cx| this.set_zoom(1., cx))),
                            )
                            .child(p.button("Larger").id("zoom-in").on_click(
                                cx.listener(|this, _, _, cx| this.set_zoom(this.zoom + 0.1, cx)),
                            )),
                    ),
            )
    }

    fn server_settings(&self, s: &SettingsSnapshot, cx: &mut Context<Self>) -> Div {
        let p = self.colors;
        let status = match s.mode.as_str() {
            "connected" => format!(
                "Connected to {} ({})",
                s.server_origin,
                if s.paired { "Paired" } else { "Direct" }
            ),
            "standalone" => format!(
                "Standalone ({})",
                podlist_core::session::local_source_label()
            ),
            _ => "Not configured".into(),
        };
        stack()
            .child(self.help_text(status))
            .child(
                row()
                    .child(p.action("Connect to server…", "prompt", "connect", &s.server_origin, 0.))
                    .when(s.mode != "standalone", |d| {
                        d.child(p.action(local_action_label(), "standalone", "", "", 0.))
                    })
                    .when(s.mode == "connected", |d| {
                        d.child(p.button("Disconnect…").on_click(cx.listener(|this, _, _, cx| {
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
                        })))
                    }),
            )
            .child(self.connection_settings(&s.mode, cx))
    }

    /// The MCP server and the `podlist` command. Each has a listener and a switch of its own.
    fn automation_settings(&self, s: &SettingsSnapshot, cx: &mut Context<Self>) -> Div {
        let p = self.colors;
        let mcp = serde_json::json!({
            "mcpServers": {"podlist": {"command": s.mcp_command, "args": []}}
        })
        .to_string();
        let setup = cli_setup_command(&s.cli_command);
        let copy =
            |label: &'static str, done: &'static str, text: String, cx: &mut Context<Self>| {
                p.button(label).on_click(cx.listener(move |this, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                    this.show_toast(done.into(), false);
                    cx.notify();
                }))
            };
        pane()
            .child(
                stack()
                    .child(self.settings_heading("MCP server"))
                    .child(self.help_text(
                        "Lets AI agents on this computer read the Library, edit Playlists and control playback. Any app running as this user can then do the same.",
                    ))
                    .child(
                        row()
                            .child(p.action(
                                if s.mcp_enabled { "Disable MCP Server" } else { "Enable MCP Server" },
                                "mcpToggle",
                                "",
                                "",
                                if s.mcp_enabled { 0. } else { 1. },
                            ))
                            .when(s.mcp_enabled, |d| {
                                d.child(copy("Copy client config", "Copied MCP client config", mcp, cx))
                            }),
                    )
                    .when(s.mcp_enabled, |d| {
                        d.child(self.help_text(format!("Bridge: {}", s.mcp_command)))
                    }),
            )
            .child(
                stack()
                    .child(self.settings_heading("Command-line tool"))
                    .child(self.help_text(
                        "Let the podlist command play, seek, change speed, edit and Undo in this Library. It works without MCP. Any app running as this user on this computer can then run it.",
                    ))
                    .child(
                        row()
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
                                d.child(copy("Copy setup command", "Copied setup command", setup, cx))
                            }),
                    )
                    .when(s.cli_enabled, |d| {
                        d.child(self.help_text(format!("Command: {}", s.cli_command)))
                            .child(self.help_text(
                                "Run podlist --help. Pass --launch to start PodList first. For completions run podlist completions with zsh, bash, fish or powershell.",
                            ))
                    }),
            )
    }

    fn help_settings(&self, cx: &mut Context<Self>) -> Div {
        let p = self.colors;
        row()
            .child(
                p.button("Getting started")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.prefs.guide_dismissed = false;
                        this.save_prefs();
                        send("closePanel", "", "", 0.);
                        this.panel = PanelState::None;
                        send("browse", "all", "", 0.);
                        cx.notify();
                    })),
            )
            .child(p.action("Listening stats", "stats", "", "", 0.))
            .child(
                p.button("Keyboard shortcuts")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.shortcuts = true;
                        cx.notify();
                    })),
            )
    }
}
