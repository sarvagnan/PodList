//! Command/event session protocol shared between `podlist-core` and desktop UI
//! shells (GPUI), plus the complete in-process portable [`RustSession`] actor.

mod runtime;

use crate::domain::types::{
    AudioSettings, PlaybackSettings, ResolvedAudioSettings, ViewFilter, ViewSort,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Platform-appropriate display label for the local standalone library.
pub fn local_source_label() -> &'static str {
    if cfg!(target_os = "macos") {
        "On this Mac"
    } else if cfg!(target_os = "windows") {
        "On this PC"
    } else {
        "On this computer"
    }
}

/// Platform-appropriate button label for starting in standalone mode.
pub fn local_action_label() -> &'static str {
    if cfg!(target_os = "macos") {
        "Use this Mac"
    } else if cfg!(target_os = "windows") {
        "Use this PC"
    } else {
        "Use this computer"
    }
}

/// Command sent from a UI shell to the active session backend.
///
/// The wire fields match `apps/apple/Sources/PodListGPUI/Session.swift` so the
/// Swift and Rust backends speak the exact same contract.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Command {
    pub action: String,
    pub id: String,
    pub value: String,
    pub number: f64,
}

impl Command {
    pub fn new(
        action: impl Into<String>,
        id: impl Into<String>,
        value: impl Into<String>,
        number: f64,
    ) -> Self {
        Self {
            action: action.into(),
            id: id.into(),
            value: value.into(),
            number,
        }
    }
}

/// Sidebar entry representing a saved View, Playlist, or Podcast.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub scope: String,
    pub key: String,
    pub name: String,
    pub count: usize,
    pub active: bool,
}

/// Summary row rendered in the GPUI episode list and inspector.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Episode {
    pub id: String,
    pub title: String,
    pub podcast: String,
    pub date: String,
    pub duration: f64,
    pub position: f64,
    pub played: bool,
    pub starred: bool,
    pub cursor: bool,
    pub art: String,
    pub download: String,
    pub url: String,
}

/// Snapshot of the active library scope, sidebar items, and initial row block.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub revision: i64,
    pub generation: u64,
    pub block: usize,
    pub selection: usize,
    pub items: Vec<Item>,
    pub rows: Vec<Episode>,
    pub scope: String,
    pub key: String,
    pub title: String,
    pub source: String,
    pub query: String,
    pub error: String,
    pub busy: bool,
    pub offset: usize,
    pub total: usize,
}

/// Single playback chapter marker.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chapter {
    pub title: String,
    pub start: f64,
}

/// Snapshot of current playback transport state.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Player {
    pub chapter_list: Vec<Chapter>,
    pub id: String,
    pub key: String,
    pub title: String,
    pub podcast: String,
    pub speed: f64,
    pub playing: bool,
    pub buffering: bool,
    pub duration: f64,
    pub position: f64,
    pub art: String,
    pub sleep: bool,
    pub chapters: usize,
    pub error: String,
}

/// Snapshot for the native GPUI Settings panel.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SettingsSnapshot {
    pub mode: String,
    pub server_origin: String,
    pub paired: bool,
    pub playback: PlaybackSettings,
    pub audio: ResolvedAudioSettings,
    pub raw_audio: AudioSettings,
    pub feed_refresh_minutes: i64,
    pub trash_days: i64,
    pub mcp_enabled: bool,
    pub mcp_command: String,
}

/// Directory search result row for the Add Podcasts panel.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DirectoryEntry {
    pub title: String,
    pub author: String,
    pub feed_url: String,
    pub artwork_url: String,
    pub subscribed: bool,
}

/// Single podcast bar inside the Listening Stats panel.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PodcastStatRow {
    pub title: String,
    pub seconds: f64,
}

/// Single day entry inside the Listening Stats panel.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DayStatRow {
    pub date: String,
    pub seconds: f64,
}

/// Snapshot for the native GPUI Listening Stats panel.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StatsSnapshot {
    pub week_seconds: f64,
    pub week_episodes: usize,
    pub month_seconds: f64,
    pub month_episodes: usize,
    pub all_time_seconds: f64,
    pub all_time_episodes: usize,
    pub current_streak_days: usize,
    pub longest_streak_days: usize,
    pub top_podcasts: Vec<PodcastStatRow>,
    pub recent_days: Vec<DayStatRow>,
}

/// Saved view summary inside Library Tools.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolViewRow {
    pub id: String,
    pub name: String,
    pub filter: ViewFilter,
    pub sort: ViewSort,
    pub limit: Option<i64>,
    pub count: usize,
}

/// Playlist summary inside Library Tools.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolPlaylistRow {
    pub id: String,
    pub name: String,
    pub count: usize,
    pub active: bool,
    pub clear_on_played: bool,
}

/// Subscription summary inside Library Tools.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolPodcastRow {
    pub id: String,
    pub title: String,
    pub author: String,
    pub feed_url: String,
    pub download_mode: String,
    pub download_count: usize,
}

/// Trashed playlist summary inside Library Tools.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolTrashRow {
    pub id: String,
    pub name: String,
    pub count: usize,
    pub deleted_at: i64,
}

/// Snapshot for the native GPUI Library Tools panel.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolsSnapshot {
    pub tab: String,
    pub focus_key: String,
    pub views: Vec<ToolViewRow>,
    pub playlists: Vec<ToolPlaylistRow>,
    pub podcasts: Vec<ToolPodcastRow>,
    pub trash: Vec<ToolTrashRow>,
}

/// Native GPUI secondary screen state driven by `podlist-core`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "panel", rename_all = "lowercase")]
pub enum PanelState {
    #[default]
    None,
    Settings(SettingsSnapshot),
    Guide,
    Subscribe {
        query: String,
        busy: bool,
        error: String,
        results: Vec<DirectoryEntry>,
    },
    Stats(StatsSnapshot),
    Tools(ToolsSnapshot),
}

/// Events pushed from the session backend to the UI shell.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Event {
    Closed,
    SelectAll,
    Sidebar,
    Inspector,
    Artwork {
        url: String,
        png: String,
    },
    Library(Library),
    Rows {
        generation: u64,
        offset: usize,
        rows: Vec<Episode>,
        #[serde(default)]
        error: String,
    },
    Player(Player),
    Notes {
        id: String,
        notes: String,
    },
    Error {
        message: String,
    },
    Notice {
        message: String,
    },
    Prompt {
        prompt: String,
        title: String,
        value: String,
        #[serde(default)]
        target_id: String,
    },
    Panel(PanelState),
    Clipboard {
        text: String,
    },
    OpenUrl {
        url: String,
    },
}

/// Abstraction implemented by both the legacy Swift bridge (`swift-session`)
/// and the portable in-process Rust core (`rust-session`).
pub trait SessionBackend: Send + Sync {
    fn send(&self, command: Command);
}

/// Configuration options for opening a [`RustSession`].
#[derive(Debug, Clone, Default)]
pub struct SessionConfig {
    /// Override the data directory (defaults to `default_data_dir()`).
    pub data_dir: Option<PathBuf>,
    /// Mute physical audio hardware and use the virtual clock (for headless tests).
    pub muted: bool,
    /// Force-enable the local MCP IPC server on startup.
    pub mcp_enabled: Option<bool>,
    /// Use an in-memory secrets store instead of the OS keyring.
    pub use_memory_secrets: bool,
}

/// In-process portable Rust session backend.
pub struct RustSession {
    commands: async_channel::Sender<Command>,
}

/// Handles returned when opening a [`RustSession`].
pub struct OpenedRustSession {
    pub backend: RustSession,
    pub events: async_channel::Receiver<Event>,
    pub closed: async_channel::Receiver<()>,
}

impl RustSession {
    /// Open with default environment-aware configuration.
    pub fn open() -> OpenedRustSession {
        let muted = std::env::var_os("GPUI_CHECK").is_some()
            || std::env::var_os("PODLIST_MUTE_AUDIO").is_some();
        let use_memory_secrets = std::env::var_os("PODLIST_UI_DATA_DIRECTORY").is_some();
        let mcp_enabled = detect_mcp_flag();
        Self::open_with_config(SessionConfig {
            data_dir: None,
            muted,
            mcp_enabled,
            use_memory_secrets,
        })
    }

    /// Open with explicit configuration (used by tests and custom harnesses).
    pub fn open_with_config(config: SessionConfig) -> OpenedRustSession {
        runtime::spawn_session(config)
    }
}

impl SessionBackend for RustSession {
    fn send(&self, command: Command) {
        let _ = self.commands.try_send(command);
    }
}

fn detect_mcp_flag() -> Option<bool> {
    if let Ok(v) = std::env::var("PODLIST_MCP_ENABLED") {
        let lower = v.to_ascii_lowercase();
        if matches!(lower.as_str(), "1" | "true" | "yes") {
            return Some(true);
        }
        if matches!(lower.as_str(), "0" | "false" | "no") {
            return Some(false);
        }
    }
    let args: Vec<String> = std::env::args().collect();
    for pair in args.windows(2) {
        if pair[0] == "-PodList.mcpEnabled" || pair[0] == "--mcp-enabled" {
            let lower = pair[1].to_ascii_lowercase();
            if matches!(lower.as_str(), "1" | "true" | "yes") {
                return Some(true);
            }
            if matches!(lower.as_str(), "0" | "false" | "no") {
                return Some(false);
            }
        }
    }
    None
}
