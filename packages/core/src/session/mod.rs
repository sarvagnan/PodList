//! Command/event session protocol shared between `podlist-core` and desktop UI
//! shells (GPUI), plus the complete in-process portable [`RustSession`] actor.

mod feeds;
mod queue;
mod runtime;

pub use feeds::{
    FeedCheck, FeedRefreshStatus, OpmlImportRow, OpmlImportStatus, PodcastPreview, PreviewEpisode,
    RefreshTally, SERVER_NEEDED, checked_ago, feed_refresh_message, looks_like_feed,
    parse_directory_results, parse_refresh_result, parse_server_preview, podcast_refresh_message,
};
pub use queue::{TimelineEvent, TimelineKind, timeline_events};

use crate::domain::play_choices::PlayChoices;
use crate::domain::types::{
    AudioChoices, AudioSettings, PlaybackSettings, PlaybackSettingsOverride, ResolvedAudioSettings,
    ViewFilter, ViewSort,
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
    /// Not known here yet: the server's State hasn't arrived, no edit made here says, and
    /// `played` is only a default.
    pub played_unknown: bool,
    /// As `played_unknown`, for `starred`.
    pub starred_unknown: bool,
    pub cursor: bool,
    pub art: String,
    pub download: String,
    pub url: String,
}

/// Snapshot of the active library scope, sidebar items, and initial row block.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    /// The current Playlist's rule, including on a History or filtered page.
    pub playlist_clear_on_played: bool,
    pub undo_title: Option<String>,
    pub redo_title: Option<String>,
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
    /// The list depends on what is Played or Starred, and was made here before all of that
    /// was known. Episodes can be missing, or listed that don't belong.
    pub unverified: bool,
    /// Only the latest matching Episodes are visible while older ones are checked.
    pub search_preview: bool,
    /// Title hits can have earlier matches in notes. When that happens, the
    /// completed Library maps each preview row to its new position by ID.
    pub title_preview: bool,
    pub title_positions: Vec<usize>,
    /// Rows of the previous generation that turned out not to belong here, in order. All
    /// others are still listed in the same order, so a selection by position and the place
    /// scrolled to can follow. Empty if the lists don't compare like that.
    pub taken_out: Vec<usize>,
    pub total: usize,
    /// Edits are accepted: a Library is open. Edits are recorded locally and synced
    /// later, so, like the web's `useCanEdit` for local clients (Electron), this stays
    /// true offline and while sync is blocked. Shells disable Up next reordering,
    /// removal and Rewind while it is false.
    pub editable: bool,
}

/// Single playback chapter marker.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chapter {
    pub title: String,
    pub start: f64,
    /// The Chapter's own artwork URL, or empty to show the Episode's.
    pub art: String,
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
    /// `position` is a guess, for audio that doesn't say where a seek went.
    pub position_approximate: bool,
    pub duration_approximate: bool,
    /// `duration` less `position` isn't exactly what is left.
    pub remaining_approximate: bool,
    pub art: String,
    pub sleep: bool,
    /// What the sleep timer waits for: `timer`, `chapter`, `episode`, or empty.
    pub sleep_mode: String,
    /// Seconds left on a `timer` sleep.
    pub sleep_left: f64,
    pub chapters: usize,
    pub error: String,
    /// The playing Episode's show notes as the feed gave them (HTML).
    pub notes: String,
    /// Its Podcast, or empty while the Library doesn't have it.
    pub podcast_id: String,
    /// The speed this Podcast has of its own, which is the one it plays at.
    pub podcast_speed: Option<f64>,
    /// The speed of all other Podcasts.
    pub all_speed: f64,
    pub elsewhere: Elsewhere,
}

/// What another Device plays (docs/design/playing-across-devices.md). While [`Self::is_shown`],
/// the rest of [`Player`] is about its Episode.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Elsewhere {
    /// `playing`, `paused` (only while it is controlled), `lost`, `recent`, or empty.
    pub status: String,
    pub name: String,
    pub phone: bool,
    pub tablet: bool,
    /// The buttons here work that Device.
    pub controlling: bool,
    pub can_control: bool,
    /// It hasn't done yet what was asked.
    pub waiting: bool,
    /// When a `lost` Device was last heard, or a `recent` one played, in epoch milliseconds.
    pub at: i64,
    /// Playback is on its way here.
    pub moving: bool,
    pub question: Option<PlayQuestion>,
    pub offer: Option<PlaceOffer>,
}

impl Elsewhere {
    pub fn is_shown(&self) -> bool {
        matches!(self.status.as_str(), "playing" | "paused" | "lost")
    }

    /// The player's buttons do something.
    pub fn is_worked(&self) -> bool {
        !self.is_shown() || self.controlling
    }
}

/// Play was pressed here while another Device plays. Answered with `choose`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayQuestion {
    pub name: String,
    /// `moveHere` or `control`. Otherwise `playHere` or `playThere`.
    pub same_episode: bool,
    /// The Episode that was picked here.
    pub title: String,
}

/// Another Device was further along. `jump` goes there, `dismissJump` doesn't.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaceOffer {
    pub name: String,
    pub position: f64,
}

/// Snapshot for the native GPUI Settings panel.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SettingsSnapshot {
    pub mode: String,
    pub server_origin: String,
    pub paired: bool,
    pub playback: PlaybackSettings,
    /// How Play behaves, with every choice present.
    pub play: PlayChoices,
    /// All Devices share `play`. With an older server it is this one's own.
    pub play_shared: bool,
    pub audio: ResolvedAudioSettings,
    pub raw_audio: AudioSettings,
    pub feed_refresh_minutes: i64,
    pub trash_days: i64,
    pub mcp_enabled: bool,
    pub mcp_command: String,
    pub cli_enabled: bool,
    pub cli_command: String,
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
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolPodcastRow {
    pub id: String,
    pub title: String,
    pub author: String,
    pub feed_url: String,
    /// This Device's Download Rule: `never`, `onEntry` or `allNew`.
    pub download_mode: String,
    /// Keep at most this many new Episodes under `allNew`; 0 keeps all of them.
    pub download_count: usize,
    pub artwork_url: String,
    pub episodes: usize,
    pub unplayed: usize,
    /// Seconds before the end that count as finished; `None` uses the default.
    pub played_threshold: Option<f64>,
    /// Playback Settings this Podcast overrides; unset fields follow the defaults.
    pub playback: PlaybackSettingsOverride,
    /// Audio choices this Podcast overrides; unset fields follow the defaults.
    pub audio: AudioChoices,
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
    /// The Playback Settings a Podcast without overrides uses.
    pub playback_defaults: PlaybackSettings,
    /// The audio choices a Podcast without overrides uses.
    pub audio_defaults: AudioChoices,
}

/// One Entry in a Playlist's Up next.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct QueueEntry {
    pub id: String,
    pub title: String,
    pub podcast: String,
    pub art: String,
    pub duration: f64,
    /// Saved Position of the Entry. For the playing Entry, read `Player.position` instead:
    /// snapshots are not resent for every playback tick.
    pub position: f64,
    pub played: bool,
    /// As [`Episode::played_unknown`].
    pub played_unknown: bool,
    /// False while the Episode is missing from this Library's catalogue.
    pub available: bool,
}

/// A Playlist the Up next picker can switch to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct QueuePlaylist {
    pub id: String,
    pub name: String,
    pub count: usize,
    pub active: bool,
}

/// Up next for one Playlist: the Entry at its Cursor and the upcoming Entries after it,
/// sent in `block`-sized pages like [`Library`] rows.
///
/// `role` is `"target"` for the Playlist that Play Next and Play Last add to (shown beside
/// a browsed list) or `"playing"` for the Playlist that is playing (shown in Now Playing).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct QueueSnapshot {
    pub role: String,
    pub generation: u64,
    pub playlist_id: String,
    pub name: String,
    /// The Playlist is the Active Playlist.
    pub active: bool,
    /// The target was chosen with `target`, rather than following the Active Playlist.
    pub chosen: bool,
    pub playlists: Vec<QueuePlaylist>,
    pub current: Option<QueueEntry>,
    /// Number of upcoming Entries after `current`.
    pub upcoming: usize,
    pub block: usize,
    pub offset: usize,
    pub rows: Vec<QueueEntry>,
}

/// One row of a Playlist's Listening Timeline, newest first, with a day heading row
/// (`kind == "day"`) before each day's events.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TimelineRow {
    /// `day`, `listened`, `finished`, `added`, `moved`, `removed` or `markedPlayed`.
    pub kind: String,
    pub episode_id: String,
    pub title: String,
    /// The moment a Rewind to this row returns to, in epoch milliseconds.
    pub at: i64,
    /// For `listened`: when the stretch ended, and the Positions at each end.
    pub end: i64,
    pub from: f64,
    pub to: f64,
    /// Local time of day of `at` ("14:05"), or the day heading ("Today").
    pub label: String,
    /// Local time of day of `end` for `listened`.
    pub end_label: String,
}

/// A Playlist's Listening Timeline.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TimelineSnapshot {
    pub playlist_id: String,
    pub name: String,
    pub rows: Vec<TimelineRow>,
}

/// What a Rewind to `to` would do, without doing it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RewindPreview {
    pub playlist_id: String,
    pub name: String,
    pub to: i64,
    /// Local time of day of `to`.
    pub label: String,
    /// The server's Listening Timeline isn't here yet. What other Devices played from this
    /// Playlist since `to` is taken back as well once it is, and by the same Undo restored.
    pub unverified: bool,
    /// False when the Rewind would change nothing.
    pub changes: bool,
    pub cursor_title: String,
    pub position: f64,
    /// Titles of Episodes that become Unplayed again.
    pub unplayed: Vec<String>,
    /// Titles of Episodes whose Entries come back.
    pub restored: Vec<String>,
}

/// Entries that an Undo, Redo or Rewind brought back into one Playlist, so a shell can
/// offer **Show Restored Entries** (web `restoredEntriesAtom`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RestoredEntries {
    pub playlist_id: String,
    pub name: String,
    /// In Playlist order. `reveal` shows the first one still in the Playlist.
    pub episode_ids: Vec<String>,
}

/// One Device paired with the connected server.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeviceRow {
    pub id: String,
    pub name: String,
    pub admin: bool,
    /// Last seen, in epoch milliseconds.
    pub seen: i64,
    /// The Device is this computer.
    pub current: bool,
}

/// An unused pairing link on the connected server.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeviceInvitation {
    pub id: String,
    pub admin: bool,
    /// Expiry in epoch milliseconds.
    pub expires: i64,
}

/// A pairing link created in this window. It is shown once and never saved.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeviceInvite {
    pub id: String,
    pub code: String,
    pub link: String,
    pub admin: bool,
    pub expires: i64,
    /// QR code for `link` as base64 PNG, or empty.
    pub qr_png: String,
}

/// The Devices window for the connected server (web `/devices`, Electron **Devices…**).
/// Requests use this computer's stored credential; no ticket or token reaches the shell.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DevicesSnapshot {
    pub open: bool,
    pub origin: String,
    pub server_name: String,
    pub server_id: String,
    /// This computer as the server knows it; `None` when it is no longer paired.
    pub device: Option<DeviceRow>,
    /// Every paired Device, most recently seen first. Filled for administrators only.
    pub devices: Vec<DeviceRow>,
    pub invitations: Vec<DeviceInvitation>,
    pub invite: Option<DeviceInvite>,
    /// A recovery code generated in this window, shown once.
    pub recovery_code: String,
    /// Tailscale sharing state as the server reports it ("Off", "Tailnet only", ...).
    pub sharing: String,
    pub sharing_can_change: bool,
    pub busy: bool,
    pub error: String,
}

/// Counts shown before bringing a local Library over (web `previewBringOver`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BringOverPreview {
    pub added_subscriptions: usize,
    pub merged_subscriptions: usize,
    pub added_episodes: usize,
    pub merged_episodes: usize,
    pub playlists: usize,
    pub entries: usize,
    pub positions: usize,
    pub played: usize,
    pub starred: usize,
    pub listening_seconds: f64,
    pub views: usize,
    pub downloads: usize,
}

/// Bringing this computer's Standalone Library into the connected server.
///
/// `status` is `unavailable` (nothing to bring), `offer` (preview ready), `pending`
/// (transferring; progress is saved and resumes after an interruption), `complete`
/// or `error` (with `error` and a Retry).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BringOverSnapshot {
    pub status: String,
    /// The preview dialog is open: on its own after connecting from the Standalone
    /// Library, or from Settings.
    pub open: bool,
    /// The connected server's address.
    pub address: String,
    pub preview: BringOverPreview,
    /// Podcasts whose catalogue reached the server, of `feed_total`.
    pub feeds: usize,
    pub feed_total: usize,
    /// Downloads copied, of `download_total`.
    pub downloads: usize,
    pub download_total: usize,
    pub busy: bool,
    pub error: String,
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
        /// A Podcast opened from the results (or a feed address), read before subscribing.
        #[serde(default)]
        preview: Option<PodcastPreview>,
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
    TitleMatch {
        generation: u64,
        request: u64,
        index: Option<usize>,
        scanned: usize,
    },
    Rows {
        generation: u64,
        offset: usize,
        rows: Vec<Episode>,
        #[serde(default)]
        error: String,
    },
    Player(Player),
    /// The Play choices to keep on this Device and hand back with `ownPlayChoices` at the
    /// next start: those that aren't shared with the other Devices yet.
    OwnPlayChoices(PlayChoices),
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
    /// Refresh Now or a Podcast's Refresh: progress, then what it found.
    FeedRefresh(FeedRefreshStatus),
    /// The OPML import under review or running, with a result per podcast.
    OpmlImport(OpmlImportStatus),
    Clipboard {
        text: String,
    },
    OpenUrl {
        url: String,
    },
    Queue(QueueSnapshot),
    QueueRows {
        role: String,
        generation: u64,
        offset: usize,
        rows: Vec<QueueEntry>,
    },
    Timeline(TimelineSnapshot),
    RewindPreview(RewindPreview),
    /// The Devices window (`devices` commands).
    Devices(DevicesSnapshot),
    /// Bring Over of the Standalone Library (`bringOver` commands).
    BringOver(BringOverSnapshot),
    /// Entries an Undo, Redo or Rewind brought back.
    Restored {
        entries: Vec<RestoredEntries>,
    },
    /// The Episode opened with `inspect`, resent while it changes.
    Inspected(Episode),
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
    /// Force the `podlist` command's own listener on or off on startup.
    pub cli_enabled: Option<bool>,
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
        Self::open_with_media_window(None)
    }

    /// Open on the window thread so Windows can register media keys against
    /// the live HWND. Without a window, audio still plays without Windows SMTC.
    pub fn open_with_media_window(hwnd: Option<std::num::NonZeroIsize>) -> OpenedRustSession {
        let muted = std::env::var_os("GPUI_CHECK").is_some()
            || std::env::var_os("PODLIST_MUTE_AUDIO").is_some();
        let use_memory_secrets = std::env::var_os("PODLIST_UI_DATA_DIRECTORY").is_some();
        let mcp_enabled = detect_flag(
            "PODLIST_MCP_ENABLED",
            &["-PodList.mcpEnabled", "--mcp-enabled"],
        );
        let cli_enabled = detect_flag(
            "PODLIST_CLI_ENABLED",
            &["-PodList.cliEnabled", "--cli-enabled"],
        );
        runtime::spawn_session(
            SessionConfig {
                data_dir: None,
                muted,
                mcp_enabled,
                cli_enabled,
                use_memory_secrets,
            },
            hwnd,
        )
    }

    /// Open with explicit configuration (used by tests and custom harnesses).
    pub fn open_with_config(config: SessionConfig) -> OpenedRustSession {
        runtime::spawn_session(config, None)
    }
}

impl SessionBackend for RustSession {
    fn send(&self, command: Command) {
        let _ = self.commands.try_send(command);
    }
}

fn parse_flag(value: &str) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" => Some(true),
        "0" | "false" | "no" => Some(false),
        _ => None,
    }
}

/// A launch override from `variable`, or else from an argument pair such as
/// `-PodList.mcpEnabled YES`.
fn detect_flag(variable: &str, names: &[&str]) -> Option<bool> {
    if let Some(forced) = std::env::var(variable).ok().as_deref().and_then(parse_flag) {
        return Some(forced);
    }
    let args: Vec<String> = std::env::args().collect();
    args.windows(2)
        .filter(|pair| names.contains(&pair[0].as_str()))
        .find_map(|pair| parse_flag(&pair[1]))
}
