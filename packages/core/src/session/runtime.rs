//! In-process portable session actor driving `domain`, `storage`, `sync`,
//! `playback`, and `automation` for GPUI and future desktop/mobile shells.

use super::{
    Chapter as UiChapter, Command, DayStatRow, DirectoryEntry, Episode as UiEpisode, Event, Item,
    Library, OpenedRustSession, PanelState, Player, PodcastStatRow, RustSession, SessionConfig,
    SettingsSnapshot, StatsSnapshot, ToolPlaylistRow, ToolTrashRow, ToolViewRow, ToolsSnapshot,
    local_source_label,
};
use crate::automation::{AutomationCall, CLI_TOOLS, Endpoint, McpListenerHandle, start_listener};
use crate::domain::edit_history::{
    EditHistory, PlayPlacement, Restoring, add_many_changes, can_move_selection, has_finishes,
    inverse_changes, move_selection_to_boundary, next_free_playlist_name, play_changes,
    restore_playlist_changes, row_play_changes, undo_add_changes, undo_played_changes,
};
use crate::domain::id3_chapters::picture_in_audio;
use crate::domain::links::{self, PodListLink};
use crate::domain::listening;
use crate::domain::play_choices::PlayChoices;
use crate::domain::playback_session::{
    AudioEnd, AudioEndAction, PlaybackObservation, PlaybackSession, SessionReport, at_audio_end,
    should_report,
};
use crate::domain::playing::wire::{PlayingButton, PlayingItem};
use crate::domain::reducer::{self, available_trash, resolve_audio_settings};
use crate::domain::types::{
    AudioChoices, Change, DownloadMode, DownloadRule, HistoryItem, ListeningAmount, Placement,
    PlaybackSettings, PlayedSource, State, View,
};
use crate::domain::view_query::ViewQueryInput;
use crate::platform::{MemorySecretsStore, OsKeyringStore, SecretsStore};
use crate::playback::{
    AudioInput, AudioTrack, DownloadGains, MediaControlAction, OsMediaControls, PlaybackCommand,
    PlaybackEngine, PlaybackEvent, SleepMode,
};
use crate::storage::{
    ArtworkCache, BLOCK_SIZE, BatchSelection, DownloadFiles, DownloadRecord, EditState,
    EpisodeListQuery, EpisodeOrder, EpisodeSummary, LocalDatabase, default_data_dir,
};
use crate::sync::client::{ImportHooks, ImportStep};
use crate::sync::first_merge::{self, Recorded, Undo};
use crate::sync::{
    HttpTransport, PairingLink, ServerAccess, ServerAddress, SyncClient, SyncError, SyncTransport,
    export_opml, fetch_artwork_base64, fetch_episode_audio, look_up_chapters, refresh_due_feeds,
    subscribe_feed,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

mod across;
mod bring_over;
mod bring_over_plan;
mod browse;
mod devices;
mod feed_jobs;
#[cfg(test)]
mod playback_tests;
mod podcasts;
mod queue_view;
mod resume_context;
mod server_reads;
mod stream;
mod stream_cache;
use browse::{Browse, LastEdit, ListSource, Unknown};
use stream::PlaybackDetail;

// ============================================================================
// Profile & Resume Persistence
// ============================================================================

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "lowercase")]
enum ProfileMode {
    #[default]
    Unconfigured,
    Standalone,
    Connected {
        origin: String,
    },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct ProfileConfig {
    mode: ProfileMode,
    mcp_enabled: bool,
    /// The `podlist` command's own listener. Independent of MCP and off by default.
    cli_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LastPlayback {
    episode_id: String,
    playlist_id: String,
    position: f64,
    speed: f64,
}

const REWIND_STAYS: &str = "This Rewind can't be undone. Its Playlist has changed since, so its History can't be put back.";
const REWIND_FINAL: &str =
    "PodList can't Rewind here, because it couldn't put the Playlist back as it is now.";

#[derive(Debug, Clone, Default)]
struct UndoStep {
    unsubscribe: Option<String>,
    title: String,
    changes: Vec<Restoring>,
    /// The History items that `changes` puts back after a Rewind.
    finishes: Vec<HistoryItem>,
    /// Edits made before the server's State was first merged. Until it is, they are taken
    /// back rather than undone, and `changes` is empty: what they replaced isn't known.
    waiting: Vec<String>,
    /// A Rewind, which is redone as itself. Taking back its Undo edit by edit would leave
    /// the History items that Undo put back.
    rewind: Option<Change>,
}

impl UndoStep {
    fn undo_with(&mut self, undo: Undo) {
        (self.changes, self.finishes) = (undo.changes, undo.finishes);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct NavLocation {
    scope: String,
    key: String,
    query: String,
}

/// What starting an Episode does to the order of its Playlist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlayOrder {
    /// Nothing: Play from Here, Up Next, next and previous.
    Keep,
    /// Goes where "Play puts an Episode" says.
    PlayNow,
    /// From a row in the Playlist's own list: what "Playing from a Playlist" says.
    Row,
}

enum InternalMsg {
    Ui(Command),
    Playback(PlaybackEvent),
    MediaControl(MediaControlAction),
    Automation(AutomationCall),
    SyncDone {
        profile_epoch: u64,
        result: Result<(), String>,
    },
    FeedsRefreshed {
        profile_epoch: u64,
        result: Result<usize, String>,
    },
    ArtworkLoaded {
        profile_epoch: u64,
        url: String,
        png: String,
    },
    DownloadDone {
        profile_epoch: u64,
        episode_id: String,
        result: Result<(), String>,
    },
    DirectoryResults {
        query: String,
        result: Result<Vec<DirectoryEntry>, String>,
    },
    SubscribeDone {
        profile_epoch: u64,
        result: Result<String, String>,
    },
    Feeds(feed_jobs::FeedMsg),
    /// Work finished off the actor thread, applied on it (Devices, Bring Over).
    Task {
        profile_epoch: u64,
        run: Box<dyn FnOnce(&mut SessionActor) + Send>,
    },
    LiveWakeup {
        profile_epoch: u64,
    },
}

// ============================================================================
// Public Spawn Entry Point
// ============================================================================

pub(super) fn spawn_session(
    config: SessionConfig,
    hwnd: Option<std::num::NonZeroIsize>,
) -> OpenedRustSession {
    let (ui_tx, ui_rx) = async_channel::unbounded::<Command>();
    let (event_tx, event_rx) = async_channel::unbounded::<Event>();
    let (closed_tx, closed_rx) = async_channel::bounded::<()>(1);
    let (msg_tx, msg_rx) = async_channel::unbounded::<InternalMsg>();

    let ctrl_tx = msg_tx.clone();
    let register_controls = move || {
        (!config.muted).then(|| {
            OsMediaControls::try_new_with_hwnd(hwnd, move |action| {
                let _ = ctrl_tx.try_send(InternalMsg::MediaControl(action));
            })
        })
    };
    // GPUI initializes COM on the window thread. Resolve the HWND here,
    // while the window is alive. Keep D-Bus and other setup off the UI thread.
    #[cfg(windows)]
    let controls = register_controls();

    let fwd_tx = msg_tx.clone();
    let _ = thread::Builder::new()
        .name("podlist-ui-fwd".into())
        .spawn(move || {
            while let Ok(cmd) = ui_rx.recv_blocking() {
                if fwd_tx.try_send(InternalMsg::Ui(cmd)).is_err() {
                    break;
                }
            }
        });

    let _ = thread::Builder::new()
        .name("podlist-core-session".into())
        .spawn(move || {
            #[cfg(not(windows))]
            let controls = register_controls();
            let mut actor = SessionActor::new(config, msg_tx, event_tx, closed_tx, controls);
            actor.run(msg_rx);
        });

    OpenedRustSession {
        backend: RustSession { commands: ui_tx },
        events: event_rx,
        closed: closed_rx,
    }
}

// ============================================================================
// Session Actor
// ============================================================================

/// The server, for a sync that ends when its profile is closed.
struct Stoppable(HttpTransport, Arc<AtomicBool>);

impl SyncTransport for Stoppable {
    fn request(&self, method: &str, path: &str, body: Option<&str>) -> Result<String, SyncError> {
        self.0.request(method, path, body)
    }

    fn stopped(&self) -> bool {
        self.1.load(Ordering::Acquire)
    }
}

struct SessionActor {
    config: SessionConfig,
    data_dir: PathBuf,
    profile: ProfileConfig,
    profile_epoch: u64,

    // Channels
    msg_tx: async_channel::Sender<InternalMsg>,
    events: async_channel::Sender<Event>,
    closed: async_channel::Sender<()>,

    // Active profile state
    db: Option<LocalDatabase>,
    db_path: Option<PathBuf>,
    artwork: Option<ArtworkCache>,
    downloads: Option<DownloadFiles>,
    /// Plans the volume of the open Library's downloads. Closing the Library drops it.
    gains: Option<DownloadGains>,
    download_status: HashMap<String, String>,
    access: ServerAccess,
    server: Option<ServerAddress>,
    ws_stop: Option<Arc<AtomicBool>>,
    mcp_listener: Option<McpListenerHandle>,
    cli_listener: Option<McpListenerHandle>,

    // Library view / navigation / edit state
    state: State,
    scope: String,
    key: String,
    query: String,
    generation: u64,
    order: Option<EpisodeOrder>,
    /// The list while its complete order isn't in memory.
    browse: Browse,
    selected_id: String,
    selected_index: usize,
    prior: Vec<NavLocation>,
    later: Vec<NavLocation>,
    history: EditHistory<UndoStep>,
    busy: bool,
    sync_in_flight: bool,
    sync_pending: bool,
    play_request: u64,
    live_retry: Arc<AtomicBool>,
    index_stop: Option<Arc<AtomicBool>>,
    library_error: String,
    in_flight_artwork: HashSet<String>,
    /// The Episode whose chapters this load asked for.
    chapters_asked: String,

    // Playback state
    playback: PlaybackEngine,
    player: Player,
    active_track_loaded: bool,
    session: Option<PlaybackSession>,
    last_playback: Option<LastPlayback>,
    /// Sync finished the loaded Entry. Report only listening until local audio pauses.
    played_elsewhere: bool,
    last_reported_position: f64,
    streams: stream_cache::Streams,
    context: resume_context::ResumeContext,
    across: across::Across,

    // Active secondary panel
    active_panel: PanelState,

    // Up next, Playlist target and Listening Timeline snapshots
    queue: queue_view::QueueViews,

    // Feed refresh and OPML import progress
    feeds: feed_jobs::FeedJobs,

    // Podcast counts and Unsubscribe steps for the Library and Podcast settings
    podcasts: podcasts::PodcastViews,

    // Devices window and Bring Over of the Standalone Library
    devices: devices::DevicesView,
    bring_over: bring_over::BringOverView,
}

impl SessionActor {
    fn new(
        config: SessionConfig,
        msg_tx: async_channel::Sender<InternalMsg>,
        events: async_channel::Sender<Event>,
        closed: async_channel::Sender<()>,
        controls: Option<OsMediaControls>,
    ) -> Self {
        let data_dir = config.data_dir.clone().unwrap_or_else(default_data_dir);
        let secrets: Arc<dyn SecretsStore> = if config.use_memory_secrets {
            Arc::new(MemorySecretsStore::default())
        } else {
            Arc::new(OsKeyringStore::new("app.podlist.gpui"))
        };
        let access = ServerAccess::new(secrets);

        let controls = controls.map(|c| Arc::new(across::Controls::new(Box::new(c))));
        let (playback, pb_rx) = match controls.clone() {
            Some(controls) => PlaybackEngine::spawn(false, controls),
            None => PlaybackEngine::spawn_headless(true),
        };

        let pb_tx = msg_tx.clone();
        let _ = thread::Builder::new()
            .name("podlist-playback-fwd".into())
            .spawn(move || {
                while let Ok(evt) = pb_rx.recv_blocking() {
                    if pb_tx.try_send(InternalMsg::Playback(evt)).is_err() {
                        break;
                    }
                }
            });

        Self {
            config,
            data_dir,
            profile: ProfileConfig::default(),
            profile_epoch: 0,
            msg_tx,
            events,
            closed,
            db: None,
            db_path: None,
            artwork: None,
            downloads: None,
            gains: None,
            download_status: HashMap::new(),
            access,
            server: None,
            ws_stop: None,
            mcp_listener: None,
            cli_listener: None,
            state: State::default(),
            scope: "all".into(),
            key: String::new(),
            query: String::new(),
            generation: 0,
            order: None,
            browse: Browse::default(),
            selected_id: String::new(),
            selected_index: 0,
            prior: Vec::new(),
            later: Vec::new(),
            history: EditHistory::default(),
            busy: false,
            sync_in_flight: false,
            sync_pending: false,
            play_request: 0,
            live_retry: Arc::new(AtomicBool::new(false)),
            index_stop: None,
            library_error: String::new(),
            in_flight_artwork: HashSet::new(),
            chapters_asked: String::new(),
            playback,
            player: Player {
                speed: 1.0,
                ..Default::default()
            },
            active_track_loaded: false,
            session: None,
            last_playback: None,
            played_elsewhere: false,
            last_reported_position: 0.0,
            streams: stream_cache::Streams::default(),
            context: resume_context::ResumeContext::default(),
            across: across::Across::new(controls),
            active_panel: PanelState::None,
            queue: queue_view::QueueViews::default(),
            podcasts: podcasts::PodcastViews::default(),
            feeds: feed_jobs::FeedJobs::default(),
            devices: devices::DevicesView::default(),
            bring_over: bring_over::BringOverView::default(),
        }
    }

    fn run(&mut self, rx: async_channel::Receiver<InternalMsg>) {
        while let Ok(msg) = rx.recv_blocking() {
            self.look_at_the_clock();
            match msg {
                InternalMsg::Ui(cmd) => {
                    if cmd.action == "quit" {
                        self.handle_quit();
                        return;
                    }
                    self.handle_command(cmd);
                }
                InternalMsg::Playback(evt) => self.handle_playback_event(evt),
                InternalMsg::MediaControl(action) => self.handle_media_control(action),
                InternalMsg::Automation(call) => {
                    let waiting = self.podcasts.resubscribing();
                    let result = if CLI_TOOLS.contains(&call.tool.as_str())
                        && call.endpoint != Endpoint::Cli
                    {
                        Err("Unknown action.".into())
                    } else {
                        self.handle_automation(&call.tool, &call.arguments)
                    };
                    if !waiting && self.podcasts.resubscribing() {
                        // Whether this Undo worked is known when the server answers.
                        self.podcasts.answer_later(call.reply);
                    } else {
                        self.answer(&call.tool, result, call.reply);
                    }
                }
                InternalMsg::SyncDone {
                    profile_epoch,
                    result,
                } => {
                    if profile_epoch != self.profile_epoch {
                        continue;
                    }
                    self.sync_in_flight = false;
                    self.live_retry.store(result.is_err(), Ordering::Release);
                    match result {
                        Ok(()) => {
                            self.library_error.clear();
                            self.server_heard();
                            self.state_pulled(!self.sync_pending);
                            // The server may have found its cover meanwhile.
                            self.show_chapters(&self.player.id.clone());
                        }
                        Err(err) => {
                            self.library_error = err;
                            // It can fail after the State was merged.
                            if self.catch_up_with_merge() {
                                self.state_pulled(false);
                            }
                            if !self.sync_pending {
                                self.busy = false;
                                self.emit_library_keeping_rows();
                            }
                        }
                    }
                    if self.sync_pending {
                        self.sync_pending = false;
                        self.trigger_sync();
                    } else {
                        self.sync_ended();
                        self.refresh_active_panel();
                    }
                }
                InternalMsg::FeedsRefreshed {
                    profile_epoch,
                    result,
                } => {
                    if profile_epoch != self.profile_epoch {
                        continue;
                    }
                    self.busy = false;
                    match result {
                        Ok(_) => {
                            self.library_error.clear();
                            self.reload_state_from_db();
                        }
                        Err(err) => {
                            self.library_error = err;
                        }
                    }
                    self.emit_library();
                    self.refresh_active_panel();
                }
                InternalMsg::ArtworkLoaded {
                    profile_epoch,
                    url,
                    png,
                } => {
                    self.in_flight_artwork.remove(&url);
                    if profile_epoch == self.profile_epoch && !png.is_empty() {
                        let _ = self.events.try_send(Event::Artwork { url, png });
                    }
                }
                InternalMsg::DownloadDone {
                    profile_epoch,
                    episode_id,
                    result,
                } => {
                    if profile_epoch != self.profile_epoch {
                        continue;
                    }
                    match result {
                        Ok(()) => {
                            self.download_stored(episode_id.clone());
                            self.play_download(&episode_id);
                        }
                        Err(err) => {
                            self.download_status
                                .insert(episode_id.clone(), "failed".into());
                            self.emit_error(format!("Download failed: {err}"));
                        }
                    }
                    self.show_chapters(&episode_id);
                    self.emit_library();
                }
                InternalMsg::DirectoryResults { query, result } => {
                    // A later search replaces this one; its answer is stale.
                    let current = matches!(
                        &self.active_panel,
                        PanelState::Subscribe { query: shown, busy: true, .. } if *shown == query
                    );
                    if current {
                        let subscribed_urls = self.subscribed_feed_urls();
                        let panel = match result {
                            Ok(mut results) => {
                                for r in &mut results {
                                    r.subscribed = subscribed_urls.contains(&r.feed_url);
                                }
                                PanelState::Subscribe {
                                    query,
                                    busy: false,
                                    error: String::new(),
                                    results,
                                    preview: None,
                                }
                            }
                            Err(err) => PanelState::Subscribe {
                                query,
                                busy: false,
                                error: err,
                                results: Vec::new(),
                                preview: None,
                            },
                        };
                        self.active_panel = panel.clone();
                        let _ = self.events.try_send(Event::Panel(panel));
                    }
                }
                InternalMsg::SubscribeDone {
                    profile_epoch,
                    result,
                } => {
                    if profile_epoch != self.profile_epoch {
                        continue;
                    }
                    match result {
                        Ok(title) if self.server.is_some() => {
                            // Only the server has it so far. Its live notice may already have
                            // started a sync, and two at once could save an older page last.
                            self.trigger_sync();
                            self.emit_notice(format!("Subscribed to “{title}”"));
                        }
                        Ok(title) => {
                            self.busy = false;
                            self.reload_state_from_db();
                            self.emit_library();
                            self.emit_notice(format!("Subscribed to “{title}”"));
                            self.refresh_active_panel();
                        }
                        Err(err) => {
                            self.busy = false;
                            self.emit_error(err);
                            self.emit_library();
                        }
                    }
                }
                InternalMsg::Feeds(msg) => self.handle_feed_msg(msg),
                InternalMsg::Task { profile_epoch, run } => {
                    if profile_epoch == self.profile_epoch {
                        run(self);
                    }
                }
                InternalMsg::LiveWakeup { profile_epoch } => {
                    if profile_epoch == self.profile_epoch && self.server.is_some() {
                        self.trigger_sync();
                        self.recheck_server_list();
                    }
                }
            }
            self.settle_devices();
            self.refresh_streams();
        }
        self.close_streams();
        let _ = self.closed.try_send(());
    }

    // ========================================================================
    // Lifecycle
    // ========================================================================

    fn profile_path(&self) -> PathBuf {
        self.data_dir.join("profile.json")
    }

    fn load_profile(&mut self) -> ProfileMode {
        let mut cfg = fs::read_to_string(self.profile_path())
            .ok()
            .and_then(|s| serde_json::from_str::<ProfileConfig>(&s).ok())
            .unwrap_or_default();
        if let Some(forced) = self.config.mcp_enabled {
            cfg.mcp_enabled = forced;
        }
        if let Some(forced) = self.config.cli_enabled {
            cfg.cli_enabled = forced;
        }
        self.profile.mcp_enabled = cfg.mcp_enabled;
        self.profile.cli_enabled = cfg.cli_enabled;
        cfg.mode
    }

    fn save_profile(&self) {
        let _ = fs::create_dir_all(&self.data_dir);
        if let Ok(json) = serde_json::to_string_pretty(&self.profile) {
            let _ = fs::write(self.profile_path(), json);
        }
    }

    /// Start or stop each local listener to match its own setting.
    fn sync_mcp_listener(&mut self) {
        for endpoint in [Endpoint::Mcp, Endpoint::Cli] {
            let (enabled, slot) = match endpoint {
                Endpoint::Mcp => (self.profile.mcp_enabled, &self.mcp_listener),
                Endpoint::Cli => (self.profile.cli_enabled, &self.cli_listener),
            };
            if enabled && slot.is_none() {
                let (call_tx, call_rx) = async_channel::unbounded::<AutomationCall>();
                let msg_tx = self.msg_tx.clone();
                let _ = thread::Builder::new()
                    .name("podlist-mcp-fwd".into())
                    .spawn(move || {
                        while let Ok(call) = call_rx.recv_blocking() {
                            if msg_tx.try_send(InternalMsg::Automation(call)).is_err() {
                                break;
                            }
                        }
                    });
                match start_listener(endpoint, self.data_dir.clone(), call_tx) {
                    Ok(handle) => match endpoint {
                        Endpoint::Mcp => self.mcp_listener = Some(handle),
                        Endpoint::Cli => self.cli_listener = Some(handle),
                    },
                    Err(err) => self.emit_error(match endpoint {
                        Endpoint::Mcp => format!("Could not start MCP server: {err}"),
                        Endpoint::Cli => format!("Could not start the command-line tool: {err}"),
                    }),
                }
            } else if !enabled {
                let handle = match endpoint {
                    Endpoint::Mcp => self.mcp_listener.take(),
                    Endpoint::Cli => self.cli_listener.take(),
                };
                if let Some(handle) = handle {
                    handle.stop();
                }
            }
        }
    }

    fn handle_start(&mut self) {
        let mode = self.load_profile();
        self.sync_mcp_listener();

        match mode {
            ProfileMode::Unconfigured => {
                self.busy = false;
                self.emit_library();
                self.emit_player();
            }
            ProfileMode::Standalone => {
                self.open_standalone();
            }
            ProfileMode::Connected { origin } => {
                if let Ok(address) = ServerAddress::parse(&origin, true) {
                    self.open_connected(address, true);
                } else {
                    self.busy = false;
                    self.emit_library();
                    self.emit_player();
                }
            }
        }
    }

    fn handle_quit(&mut self) {
        self.flush_playback_state();
        self.browse.save_facts();
        self.stop_live_updates();
        for handle in [self.mcp_listener.take(), self.cli_listener.take()]
            .into_iter()
            .flatten()
        {
            handle.stop();
        }
        self.playback.send(PlaybackCommand::Shutdown);
        self.close_streams();

        let last_sync = (self.server.clone(), self.db_path.clone());
        let last_sync = if let (Some(addr), Some(db_path)) = last_sync {
            let access = self.access.clone();
            Some(thread::spawn(move || {
                if let Ok(mut db) = LocalDatabase::open(&db_path)
                    && let Ok(outbox) = db.load_outbox()
                    && !outbox.is_empty()
                {
                    let transport = HttpTransport::new(addr, access);
                    let client = SyncClient::new(transport).merging_first();
                    let _ = client.sync_state(&mut db);
                }
            }))
        } else {
            None
        };
        self.finish_devices();
        if let Some(last_sync) = last_sync {
            let _ = last_sync.join();
        }

        let _ = self.events.try_send(Event::Closed);
        let _ = self.closed.try_send(());
    }

    fn stop_indexing(&mut self) {
        if let Some(stop) = self.index_stop.take() {
            stop.store(true, Ordering::Release);
        }
    }

    fn stop_live_updates(&mut self) {
        self.stop_indexing();
        if let Some(flag) = self.ws_stop.take() {
            flag.store(true, Ordering::SeqCst);
        }
    }

    fn reset_runtime_for_profile(&mut self) {
        self.profile_epoch = self.profile_epoch.wrapping_add(1);
        self.stop_live_updates();
        self.leave_devices();
        if self.active_track_loaded {
            self.playback.send(PlaybackCommand::Stop);
            self.active_track_loaded = false;
        }
        self.close_streams();
        self.context.clear();
        self.session = None;
        self.last_playback = None;
        self.played_elsewhere = false;
        self.gains = None;
        self.download_status.clear();
        self.player = Player {
            speed: 1.0,
            ..Default::default()
        };
        self.scope = "all".into();
        self.key.clear();
        self.query.clear();
        self.prior.clear();
        self.later.clear();
        self.history.clear();
        self.selected_id.clear();
        self.selected_index = 0;
        self.library_error.clear();
        self.in_flight_artwork.clear();
        self.sync_in_flight = false;
        self.sync_pending = false;
        self.order = None;
        self.browse.save_facts();
        self.browse = Browse::default();
        self.queue = queue_view::QueueViews::default();
        self.podcasts = podcasts::PodcastViews::default();
        self.reset_feed_jobs();
        self.reset_devices();
        self.reset_bring_over();
    }

    fn open_profile_storage(&mut self, server: Option<ServerAddress>) -> Result<(), String> {
        let (base, mode) = if let Some(address) = &server {
            let origin = address.origin().to_owned();
            let hash = format!("{:x}", Sha256::digest(origin.as_bytes()));
            (
                self.data_dir.join(format!("server-{}", &hash[..16])),
                ProfileMode::Connected { origin },
            )
        } else {
            (self.data_dir.join("standalone"), ProfileMode::Standalone)
        };
        fs::create_dir_all(&base).map_err(|e| e.to_string())?;
        let db_path = base.join("library.sqlite");
        let db = LocalDatabase::open(&db_path).map_err(|e| e.to_string())?;
        db.configure_interactive().map_err(|e| e.to_string())?;
        let merged = browse::state_merged(&db);
        let version = db.version().map_err(|e| e.to_string())?;
        let state = db.load_state().map_err(|e| e.to_string())?;
        let artwork = ArtworkCache::new(base.join("artwork")).map_err(|e| e.to_string())?;
        let downloads = DownloadFiles::new(base.join("downloads")).map_err(|e| e.to_string())?;

        // Quit sync uses the active server and database path together. Keep the
        // current profile intact until all fallible storage setup has succeeded.
        self.reset_runtime_for_profile();
        self.server = server;
        self.profile.mode = mode;
        self.save_profile();
        if let Ok(records) = db.list_downloads() {
            for rec in records {
                if downloads.exists(&rec.episode_id) {
                    self.download_status.insert(rec.episode_id, "stored".into());
                }
            }
        }

        self.db = Some(db);
        self.db_path = Some(db_path);
        self.artwork = Some(artwork);
        self.downloads = Some(downloads);
        self.gains = Some(DownloadGains::open(base.join("downloads")));
        self.open_streams(&base);
        self.state = state;
        self.browse.state_version = Some(version);
        self.browse.state_merged = merged;
        self.restore_facts();
        // Left by a session that closed before it needed them.
        if let Some(db) = self.db.as_ref() {
            first_merge::take_undo(db);
        }
        self.load_queue_target();
        self.restore_last_playback();
        self.look_at_position();
        self.look_at_speed();
        Ok(())
    }

    fn open_standalone(&mut self) {
        if let Err(err) = self.open_profile_storage(None) {
            self.emit_error(format!("Could not open local Library: {err}"));
            return;
        }
        self.state_came();
        self.busy = false;
        self.emit_library();
        self.emit_player();
    }

    fn open_connected(&mut self, address: ServerAddress, sync_now: bool) {
        let from_standalone = self.profile.mode == ProfileMode::Standalone;
        if let Err(err) = self.open_profile_storage(Some(address.clone())) {
            self.emit_error(format!("Could not open synced Library: {err}"));
            return;
        }

        self.join_devices(address);

        if sync_now {
            self.trigger_sync();
        } else {
            self.busy = false;
            self.emit_library();
        }
        self.bring_over_opened(from_standalone);
        self.emit_player();
    }

    fn restore_last_playback(&mut self) {
        let Some(db) = self.db.as_ref() else {
            return;
        };
        let saved = db
            .get_meta("last_playback")
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str::<LastPlayback>(&s).ok());
        let Some(last) = saved else {
            self.player.speed = self.state.playback_settings.speed;
            return;
        };
        self.show_paused(last);
    }

    fn show_paused(&mut self, last: LastPlayback) {
        // Shown at once. The server fills in an Episode the replica doesn't have yet.
        let detail = self.playback_detail(&last.episode_id);
        if detail.is_none() && self.server.is_none() {
            return;
        }
        self.player = Player {
            id: last.episode_id.clone(),
            key: last.playlist_id.clone(),
            speed: last.speed.clamp(0.5, 3.0),
            position: last.position.max(0.0),
            ..Default::default()
        };
        self.last_reported_position = last.position.max(0.0);
        self.active_track_loaded = false;
        let id = last.episode_id.clone();
        self.last_playback = Some(last);
        match detail {
            Some(detail) => self.describe_player(detail),
            None => self.describe_player_from_server(id),
        }
    }

    fn describe_player(&mut self, detail: PlaybackDetail) {
        self.player.chapter_list = ui_chapters(&detail.chapters);
        self.player.chapters = self.player.chapter_list.len();
        self.player.title = detail.title;
        self.player.podcast = detail.podcast_title;
        self.player.duration = detail.duration.unwrap_or(0.0);
        self.player.art = detail.artwork_url.unwrap_or_default();
        self.player.notes = detail.description;
    }

    fn save_last_playback(&self) {
        let Some(db) = self.db.as_ref() else {
            return;
        };
        if self.player.id.is_empty() {
            let _ = db.delete_meta("last_playback");
            return;
        }
        let lp = LastPlayback {
            episode_id: self.player.id.clone(),
            playlist_id: self.player.key.clone(),
            position: self.player.position,
            speed: self.player.speed,
        };
        if let Ok(json) = serde_json::to_string(&lp) {
            let _ = db.set_meta("last_playback", &json);
        }
    }

    fn reload_state_from_db(&mut self) {
        self.queue.catalogue = self.queue.catalogue.wrapping_add(1);
        self.podcasts.catalogue_changed();
        self.read_state();
    }

    fn trigger_sync(&mut self) {
        let Some(addr) = self.server.clone() else {
            let Some(db_path) = self.db_path.clone() else {
                return;
            };
            self.busy = true;
            self.emit_library();
            let epoch = self.profile_epoch;
            let msg_tx = self.msg_tx.clone();
            let _ = thread::Builder::new()
                .name("podlist-feed-refresh".into())
                .spawn(move || {
                    let result = LocalDatabase::open(&db_path)
                        .map_err(|e| e.to_string())
                        .and_then(|mut db| refresh_due_feeds(&mut db).map_err(|e| e.to_string()));
                    let _ = msg_tx.try_send(InternalMsg::FeedsRefreshed {
                        profile_epoch: epoch,
                        result,
                    });
                });
            return;
        };

        if self.sync_in_flight {
            self.sync_pending = true;
            self.browse.state_due.store(true, Ordering::Release);
            return;
        }
        let Some(db_path) = self.db_path.clone() else {
            return;
        };

        self.ask_version();
        self.stop_indexing();
        let stop = Arc::new(AtomicBool::new(false));
        self.index_stop = Some(stop.clone());
        self.sync_in_flight = true;
        if !self.busy || !self.browse.published() {
            self.busy = true;
            // A retry changes the status, not the provisional rows. Changing
            // their generation here would discard Select All and queued edits.
            if self.browse.search_preview() {
                self.republish();
            } else {
                self.emit_library();
            }
        }

        let access = self.access.clone();
        let epoch = self.profile_epoch;
        let msg_tx = self.msg_tx.clone();
        let device_name = device_display_name();
        let state_due = self.browse.state_due.clone();
        state_due.store(false, Ordering::Release);

        let _ = thread::Builder::new()
            .name("podlist-sync".into())
            .spawn(move || {
                let result = LocalDatabase::open(&db_path)
                    .map_err(|e| e.to_string())
                    .and_then(|mut db| {
                        db.configure_catalogue().map_err(|e| e.to_string())?;
                        let transport = Stoppable(HttpTransport::new(addr, access), stop.clone());
                        let mut client = SyncClient::new(transport).merging_first();
                        let mut progress = |step: ImportStep| {
                            let _ = msg_tx.try_send(InternalMsg::Task {
                                profile_epoch: epoch,
                                run: Box::new(move |session| match step {
                                    ImportStep::State => {
                                        session.server_heard();
                                        session.state_pulled(false);
                                    }
                                    ImportStep::Catalogue => session.catalogue_grew(),
                                }),
                            });
                        };
                        let hooks = ImportHooks {
                            defer: true,
                            state_due: &state_due,
                            progress: &mut progress,
                        };
                        client
                            .sync_inner(&mut db, &device_name, Some(hooks))
                            .map_err(|e| e.to_string())
                    });
                let _ = msg_tx.try_send(InternalMsg::SyncDone {
                    profile_epoch: epoch,
                    result,
                });
                // Edits go ahead meanwhile. Pending records survive shutdown and are
                // also drained on an unchanged/retried sync.
                if !stop.load(Ordering::Acquire)
                    && let Ok(mut db) = LocalDatabase::open(&db_path)
                {
                    if let Err(e) = db.configure_import() {
                        eprintln!("Search indexing paused: {e}");
                        return;
                    }
                    if let Err(e) = db.index_search(&mut |_| !stop.load(Ordering::Acquire)) {
                        eprintln!("Search indexing paused: {e}");
                    }
                }
            });
    }

    // ========================================================================
    // Command Dispatch
    // ========================================================================

    fn handle_command(&mut self, cmd: Command) {
        match cmd.action.as_str() {
            "start" => self.handle_start(),
            "standalone" => self.open_standalone(),
            "connect" => self.handle_connect(&cmd.value),
            "disconnect" => {
                if let Some(addr) = &self.server {
                    let _ = self.access.clear(addr.origin());
                }
                if cmd.id == "standalone" {
                    self.open_standalone();
                    if self.server.is_none() {
                        return;
                    }
                    // Even if the local Library failed to open, honor Disconnect.
                }
                self.reset_runtime_for_profile();
                self.server = None;
                self.db = None;
                self.db_path = None;
                self.artwork = None;
                self.downloads = None;
                self.state = State::default();
                self.profile.mode = ProfileMode::Unconfigured;
                self.save_profile();
                self.active_panel = PanelState::None;
                let _ = self.events.try_send(Event::Panel(PanelState::None));
                self.emit_library();
                self.emit_player();
            }
            "sync" => self.trigger_sync(),
            "browse" => self.navigate(&cmd.id, &cmd.value, "", true),
            "filter" => {
                let scope = self.scope.clone();
                let key = self.key.clone();
                self.navigate(&scope, &key, &cmd.value, true);
            }
            "search" => self.navigate("all", "", &cmd.value, true),
            "back" => self.navigate_back(),
            "forward" => self.navigate_forward(),
            "select" => self.handle_select(&cmd.id, &cmd.value, cmd.number as usize),
            "titleJump" => self.title_jump(&cmd),
            "range" => self.handle_range(&cmd.id, cmd.number as usize),
            "cancelRange" => self.handle_cancel_range(&cmd.id, cmd.number as usize),
            "cover" => self.handle_cover(&cmd.id),
            // A Playlist row names its Playlist. Play anywhere else names none.
            "play" if cmd.value.is_empty() => self.play_now(&cmd.id, ""),
            "play" => self.handle_play(&cmd.id, &cmd.value),
            // From a list: a Playlist's own row, or a row elsewhere when no Playlist is named.
            "playRow" if cmd.value.is_empty() => self.play_now(&cmd.id, ""),
            "playRow" => self.start_play(&cmd.id, &cmd.value, PlayOrder::Row, true),
            "playPlaylist" => self.play_playlist(&cmd.id),
            // `quietly` where no window may be there to ask in.
            "toggle" => self.toggle(cmd.value != "quietly"),
            // The other Device's Episode is shown, but these would change the one loaded here.
            "skip" | "seek" | "speed" | "chapter" | "sleep" if self.only_watches() => {}
            "stop" => self.handle_media_control(MediaControlAction::Stop),
            "skip" => self.press(
                PlayingButton::Skip {
                    seconds: cmd.number,
                },
                true,
            ),
            "seek" => self.press_place(cmd.number, true),
            // For all Podcasts, unless `id` says otherwise.
            "speed" => {
                let how = match cmd.id.as_str() {
                    "podcast" => across::SpeedFor::ThisPodcast,
                    "likeAll" => across::SpeedFor::NoLongerThisPodcast,
                    "playing" => across::SpeedFor::WhatPlays,
                    _ => across::SpeedFor::AllPodcasts,
                };
                self.press_speed(cmd.number, how, true);
            }
            "chapter" => self.press_chapter(cmd.number, true),
            "sleep" => self.handle_sleep(&cmd.value, cmd.number),
            "choose" => self.choose_device(&cmd.value),
            "lookedAt" => self.looked_at(),
            "networkCost" => self.set_network_cost(&cmd.value),
            "lookahead" => self.set_lookahead(cmd.number != 0.0),
            "ownPlayChoices" => self.take_own_choices(&cmd.value),
            "resumeContext" => {
                self.choose_play(PlayChoices {
                    resume_context: Some(cmd.number != 0.0),
                    ..Default::default()
                });
            }
            "playAtTop" => {
                self.choose_play(PlayChoices {
                    play_placement: Some(match cmd.number != 0.0 {
                        true => PlayPlacement::Top,
                        false => PlayPlacement::BeforeCurrent,
                    }),
                    ..Default::default()
                });
            }
            "playlistPlay" => {
                self.choose_play(PlayChoices {
                    playlist_play: Some(
                        serde_json::from_value(cmd.value.into()).unwrap_or_default(),
                    ),
                    ..Default::default()
                });
            }
            "star" => self.handle_star(&cmd.id, cmd.number != 0.0),
            "played" => self.handle_played(&cmd.id, cmd.number != 0.0),
            "create" => self.handle_create_playlist(&cmd.value),
            "rename" => self.handle_rename_playlist(&cmd.id, &cmd.value),
            "activate" => self.handle_activate_playlist(&cmd.id),
            "add" => self.handle_add_entry(&cmd.id, &cmd.value, cmd.number > 0.5),
            "remove" => self.handle_remove_entry(&cmd.id, &cmd.value),
            "move" => self.handle_move_entry(&cmd.id, &cmd.value, cmd.number),
            "batch" => self.handle_batch(&cmd.id, &cmd.value),
            "target" => self.handle_target(&cmd.id),
            "queueRange" => self.handle_queue_range(&cmd.id, &cmd.value, cmd.number as usize),
            "queueStep" => self.handle_queue_step(&cmd.id, &cmd.value, cmd.number),
            "queueMove" => self.handle_queue_move(&cmd.id, &cmd.value),
            "queue" => self.refresh_queues(true),
            "timeline" => {
                let id = if cmd.id.is_empty() {
                    self.key.clone()
                } else {
                    cmd.id
                };
                self.emit_timeline(&id, true);
            }
            "previewRewind" => self.handle_preview_rewind(&cmd.id, cmd.number as i64),
            "rewind" => self.handle_rewind(&cmd.id, cmd.number as i64),
            "inspect" => self.handle_inspect(&cmd.id, &cmd.value),
            "reveal" => self.handle_reveal(&cmd.id, &cmd.value),
            "undo" => self.handle_undo(false),
            "redo" => self.handle_undo(true),
            "download" => self.handle_download(&cmd.id),
            "removeDownload" => self.handle_remove_download(&cmd.id),
            "open" => self.handle_open_url(&cmd.value),
            "file" => self.handle_open_file(&cmd.value),
            "copy" => {
                if !cmd.id.is_empty() {
                    let text = PodListLink::Episode(cmd.id).to_url_string();
                    let _ = self.events.try_send(Event::Clipboard { text });
                    self.emit_notice("Copied episode link".into());
                }
            }
            "link" => {
                if let Some(url) = links::web_url(Some(&cmd.value)) {
                    let _ = self.events.try_send(Event::OpenUrl {
                        url: url.to_string(),
                    });
                }
            }
            "selectAll" => {
                let _ = self.events.try_send(Event::SelectAll);
            }
            "sidebar" => {
                let _ = self.events.try_send(Event::Sidebar);
            }
            "inspector" => {
                let _ = self.events.try_send(Event::Inspector);
            }
            "prompt" => self.handle_open_prompt(&cmd.id, &cmd.value),
            "settings" => self.open_settings_panel(),
            "guide" => {
                self.active_panel = PanelState::Guide;
                let _ = self.events.try_send(Event::Panel(PanelState::Guide));
            }
            "subscribe" => {
                let panel = PanelState::Subscribe {
                    query: String::new(),
                    busy: false,
                    error: String::new(),
                    results: Vec::new(),
                    preview: None,
                };
                self.active_panel = panel.clone();
                let _ = self.events.try_send(Event::Panel(panel));
            }
            "stats" => self.open_stats_panel(),
            "tools" => self.open_tools_panel(&cmd.id, &cmd.value),
            "closePanel" => {
                self.active_panel = PanelState::None;
                let _ = self.events.try_send(Event::Panel(PanelState::None));
            }
            "directorySearch" => self.handle_directory_search(&cmd.value),
            "subscribeFeed" => self.handle_subscribe_feed(&cmd.value),
            "unsubscribe" => self.handle_unsubscribe(&cmd.id),
            "importOpml" => self.handle_import_opml(&cmd.value),
            "exportOpml" => self.handle_export_opml(&cmd.value),
            "saveView" => self.handle_save_view(&cmd.value),
            "deleteView" => self.handle_delete_view(&cmd.id),
            "deletePlaylist" => self.handle_delete_playlist(&cmd.id),
            "restorePlaylist" => self.handle_restore_playlist(&cmd.id),
            "purgePlaylist" => self.handle_purge_playlist(&cmd.id),
            "setClearOnPlayed" => {
                self.apply_single_undoable(
                    "Playlist setting",
                    Change::SetClearOnPlayed {
                        playlist_id: cmd.id,
                        clear_on_played: cmd.number != 0.0,
                    },
                );
                self.refresh_active_panel();
            }
            "setAudioSettings" => self.handle_set_audio_settings(&cmd.id, &cmd.value),
            "setPlaybackSettings" => self.handle_set_playback_settings(&cmd.value),
            "setFeedRefreshInterval" => {
                let minutes = (cmd.number as i64).clamp(5, 1440);
                self.apply_single_undoable(
                    "Refresh interval",
                    Change::SetFeedRefreshInterval { minutes },
                );
                self.refresh_active_panel();
            }
            "setTrashDays" => {
                let days = (cmd.number as i64).clamp(1, 365);
                self.apply_single_undoable("Trash retention", Change::SetTrashDays { days });
                self.refresh_active_panel();
            }
            "setDownloadRule" => self.handle_set_download_rule(&cmd.id, &cmd.value, cmd.number),
            "setDownloadRules" => self.handle_set_download_rules(&cmd.id, &cmd.value),
            "markPodcastPlayed" => self.mark_podcast_played(&cmd.id),
            "setSubscriptionOverrides" => {
                self.handle_set_subscription_overrides(&cmd.id, &cmd.value)
            }
            "mcpToggle" | "cliToggle" => {
                let enabled = cmd.number != 0.0;
                if cmd.action == "mcpToggle" {
                    self.profile.mcp_enabled = enabled;
                } else {
                    self.profile.cli_enabled = enabled;
                }
                self.save_profile();
                self.sync_mcp_listener();
                self.refresh_active_panel();
            }
            "devices" => self.handle_devices(&cmd.id, &cmd.value, cmd.number),
            "bringOver" => self.handle_bring_over(&cmd.id),
            action if feed_jobs::ACTIONS.contains(&action) => self.handle_feed_command(&cmd),
            other => {
                self.emit_error(format!("Unknown action '{other}'"));
            }
        }
    }

    fn handle_connect(&mut self, input: &str) {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            self.emit_error("Enter a PodList server address or pairing link.".into());
            return;
        }

        if let Some(pairing) = PairingLink::parse(trimmed) {
            let Ok(addr) = ServerAddress::parse(&pairing.origin, true) else {
                self.emit_error("Invalid server address in pairing link.".into());
                return;
            };
            let transport = HttpTransport::new(addr.clone(), self.access.clone());
            if let Err(err) =
                self.access
                    .pair_with_transport(&addr, trimmed, &device_display_name(), |body| {
                        transport
                            .request("POST", "/api/access", Some(body))
                            .map_err(|e| e.to_string())
                    })
            {
                self.emit_error(format!("Pairing failed: {err}"));
                return;
            }
            self.active_panel = PanelState::None;
            let _ = self.events.try_send(Event::Panel(PanelState::None));
            self.open_connected(addr, true);
            return;
        }

        match ServerAddress::parse(trimmed, true) {
            Ok(addr) => {
                self.active_panel = PanelState::None;
                let _ = self.events.try_send(Event::Panel(PanelState::None));
                self.open_connected(addr, true);
            }
            Err(err) => {
                self.emit_error(err.to_string());
            }
        }
    }

    // ========================================================================
    // Navigation, Rows & Notes
    // ========================================================================

    fn navigate(&mut self, scope: &str, key: &str, query: &str, push_history: bool) {
        let next = NavLocation {
            scope: scope.to_owned(),
            key: key.to_owned(),
            query: query.trim().to_owned(),
        };
        let current = NavLocation {
            scope: self.scope.clone(),
            key: self.key.clone(),
            query: self.query.clone(),
        };
        if push_history && current != next {
            self.prior.push(current);
            if self.prior.len() > 100 {
                self.prior.remove(0);
            }
            self.later.clear();
        }
        self.scope = next.scope;
        self.key = next.key;
        self.query = next.query;

        if self.scope == "playlist" {
            if let Some(pl) = self.state.playlists.iter().find(|p| p.id == self.key) {
                // Show Restored Entries selects its Entry; otherwise the Cursor.
                self.selected_id = self
                    .queue
                    .reveal
                    .clone()
                    .or_else(|| pl.cursor.clone())
                    .unwrap_or_default();
                self.selected_index = 0;
            }
        } else if self.scope == "view" {
            // Retain the inspected episode when switching into a saved View if it matches.
            self.selected_index = 0;
        } else {
            self.selected_id.clear();
            self.selected_index = 0;
        }

        self.emit_library();
    }

    fn navigate_back(&mut self) {
        let Some(prev) = self.prior.pop() else {
            return;
        };
        self.later.push(NavLocation {
            scope: self.scope.clone(),
            key: self.key.clone(),
            query: self.query.clone(),
        });
        self.scope = prev.scope;
        self.key = prev.key;
        self.query = prev.query;
        self.selected_id.clear();
        self.selected_index = 0;
        self.emit_library();
    }

    fn navigate_forward(&mut self) {
        let Some(next) = self.later.pop() else {
            return;
        };
        self.prior.push(NavLocation {
            scope: self.scope.clone(),
            key: self.key.clone(),
            query: self.query.clone(),
        });
        self.scope = next.scope;
        self.key = next.key;
        self.query = next.query;
        self.selected_id.clear();
        self.selected_index = 0;
        self.emit_library();
    }

    // Process at most one chunk per command. A later key or a changed scope
    // supersedes the request before the client asks for the next chunk.
    fn title_jump(&mut self, cmd: &Command) {
        let Ok((generation, request, scanned)) = serde_json::from_str::<(u64, u64, usize)>(&cmd.id)
        else {
            return;
        };
        if self.order.is_none() && generation == self.generation {
            self.window_title_jump(cmd, request);
            return;
        }
        let (Some(order), Some(db)) = (&self.order, &self.db) else {
            return;
        };
        if generation != self.generation || scanned >= order.count() {
            return;
        }
        let first = (cmd.number as usize).min(order.count() - 1);
        let count = (order.count() - scanned).min(1024);
        let ids: Vec<_> = order.ids[first..]
            .iter()
            .chain(&order.ids[..first])
            .take(count)
            .collect();
        let Ok(encoded) = serde_json::to_string(&ids) else {
            return;
        };
        let prefix = crate::domain::mentions::fold(&cmd.value);
        let result = db.first_titled(&encoded, &prefix);
        match result {
            Ok(index) => {
                let _ = self.events.try_send(Event::TitleMatch {
                    generation,
                    request,
                    scanned: scanned + count,
                    index: index.map(|i| (first + i as usize) % order.count()),
                });
            }
            Err(error) => self.emit_error(format!("Could not find the Episode: {error}")),
        }
    }

    fn handle_select(&mut self, id: &str, generation_str: &str, index: usize) {
        if let Ok(gen_id) = generation_str.parse::<u64>()
            && gen_id == self.generation
        {
            self.selected_id = id.to_owned();
            self.selected_index = index;
        }
        let notes = self
            .db
            .as_ref()
            .and_then(|db| db.episode_detail(id).ok().flatten())
            .map(|d| d.episode.description);
        if notes.is_none() && self.server.is_some() && !id.is_empty() {
            self.request_notes(id);
        }
        let _ = self.events.try_send(Event::Notes {
            id: id.to_owned(),
            notes: notes.unwrap_or_default(),
        });
    }

    fn handle_range(&mut self, generation_str: &str, offset: usize) {
        let Ok(gen_id) = generation_str.parse::<u64>() else {
            return;
        };
        if gen_id != self.generation {
            return;
        }
        let (Some(order), Some(db)) = (self.order.as_ref(), self.db.as_ref()) else {
            self.window_range(offset);
            return;
        };
        match order.rows(db, offset) {
            Ok(Some(summaries)) => {
                self.scrolled_to(offset);
                let rows = self.order_rows(summaries);
                let _ = self.events.try_send(Event::Rows {
                    generation: gen_id,
                    offset,
                    rows,
                    error: String::new(),
                });
            }
            // A newer order is being read. The shell offers Retry meanwhile.
            Ok(None) if self.browse.reading_order() => {
                let _ = self.events.try_send(Event::Rows {
                    generation: gen_id,
                    offset,
                    rows: Vec::new(),
                    error: "This list is updating".into(),
                });
            }
            Ok(None) => {
                self.emit_library();
            }
            Err(err) => {
                let _ = self.events.try_send(Event::Rows {
                    generation: gen_id,
                    offset,
                    rows: Vec::new(),
                    error: err.to_string(),
                });
            }
        }
    }

    fn handle_cancel_range(&mut self, generation: &str, offset: usize) {
        if generation.parse() == Ok(self.generation) {
            self.cancel_window_range(offset);
        }
    }

    fn handle_cover(&mut self, url: &str) {
        if url.is_empty() || !self.in_flight_artwork.insert(url.to_owned()) {
            return;
        }
        let cache = self.artwork.clone();
        let server = self.server.clone();
        let access = self.access.clone();
        let url_owned = url.to_owned();
        let stored = self.audio_of_picture(url);
        let epoch = self.profile_epoch;
        let msg_tx = self.msg_tx.clone();

        let _ = thread::Builder::new()
            .name("podlist-artwork".into())
            .spawn(move || {
                let srv_ref = server.as_ref().map(|a| (a, &access));
                let png =
                    fetch_artwork_base64(&url_owned, srv_ref, cache.as_ref(), stored.as_deref());
                let _ = msg_tx.try_send(InternalMsg::ArtworkLoaded {
                    profile_epoch: epoch,
                    url: url_owned,
                    png,
                });
            });
    }

    /// The download that a picture inside audio is in.
    fn audio_of_picture(&self, url: &str) -> Option<PathBuf> {
        let (audio, _) = picture_in_audio(url)?;
        let id = self.db.as_ref()?.download_of(audio).ok()??;
        let files = self.downloads.as_ref()?;
        files.exists(&id).then(|| files.path_for(&id))
    }

    // ========================================================================
    // Library Snapshot Assembly
    // ========================================================================

    fn source_label(&self) -> String {
        match &self.profile.mode {
            ProfileMode::Unconfigured => String::new(),
            ProfileMode::Standalone => local_source_label().to_owned(),
            ProfileMode::Connected { .. } => self
                .server
                .as_ref()
                .map(|a| {
                    let u = a.url();
                    match (u.host_str(), u.port()) {
                        (Some(h), Some(p)) => format!("{h}:{p}"),
                        (Some(h), None) => h.to_owned(),
                        _ => a.origin().to_owned(),
                    }
                })
                .unwrap_or_default(),
        }
    }

    fn current_query(&self, db: &LocalDatabase, now: i64) -> (EpisodeListQuery, String) {
        let search = (!self.query.is_empty()).then(|| self.query.clone());
        match self.scope.as_str() {
            "downloads" => {
                let mut ids: Vec<String> = db
                    .list_downloads()
                    .unwrap_or_default()
                    .into_iter()
                    .map(|d| d.episode_id)
                    .collect();
                for (id, status) in &self.download_status {
                    if matches!(status.as_str(), "queued" | "transferring" | "stored")
                        && !ids.contains(id)
                    {
                        ids.push(id.clone());
                    }
                }
                (
                    EpisodeListQuery::Downloads { episode_ids: ids },
                    "Downloads".into(),
                )
            }
            "view" => {
                if let Some(view) = self.state.views.iter().find(|v| v.id == self.key) {
                    (
                        EpisodeListQuery::View {
                            view: view.clone(),
                            now,
                            search,
                        },
                        view.name.clone(),
                    )
                } else {
                    (
                        EpisodeListQuery::Search {
                            query: self.query.clone(),
                        },
                        "All Episodes".into(),
                    )
                }
            }
            "playlist" => {
                let name = self
                    .state
                    .playlists
                    .iter()
                    .find(|p| p.id == self.key)
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| "Playlist".into());
                (
                    EpisodeListQuery::Playlist {
                        playlist_id: self.key.clone(),
                        search,
                    },
                    name,
                )
            }
            "history" => {
                let name = self
                    .state
                    .playlists
                    .iter()
                    .find(|p| p.id == self.key)
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| "Playlist".into());
                (
                    EpisodeListQuery::History {
                        playlist_id: self.key.clone(),
                    },
                    name,
                )
            }
            "podcast" => {
                let name = db
                    .list_subscriptions(true)
                    .unwrap_or_default()
                    .into_iter()
                    .find(|s| s.id == self.key)
                    .map(|s| s.title)
                    .or_else(|| self.server_podcast_title(&self.key))
                    .unwrap_or_else(|| "Podcast".into());
                (
                    EpisodeListQuery::Podcast {
                        subscription_id: self.key.clone(),
                        search: self.query.clone(),
                    },
                    name,
                )
            }
            _ => {
                let title = if self.query.is_empty() {
                    "All Episodes".into()
                } else {
                    format!("Search · {}", self.query)
                };
                (
                    EpisodeListQuery::Search {
                        query: self.query.clone(),
                    },
                    title,
                )
            }
        }
    }

    fn download_state_for(&self, episode_id: &str) -> String {
        if let Some(status) = self.download_status.get(episode_id) {
            return status.clone();
        }
        if let Some(files) = self.downloads.as_ref()
            && files.exists(episode_id)
        {
            return "stored".into();
        }
        String::new()
    }

    fn ui_episode_from_summary(&self, s: EpisodeSummary, unknown: Unknown) -> UiEpisode {
        let download = self.download_state_for(&s.id);
        UiEpisode {
            id: s.id,
            title: s.title,
            podcast: s.podcast,
            date: format_date_ms(s.published),
            duration: s.duration.unwrap_or(0.0),
            position: s.entry_position.unwrap_or(0.0),
            played: s.played,
            starred: s.starred,
            played_unknown: unknown.played,
            starred_unknown: unknown.starred,
            cursor: s.is_cursor,
            art: s.artwork_url.unwrap_or_default(),
            download,
            url: s.website_url.unwrap_or_default(),
        }
    }

    fn emit_library(&mut self) {
        self.emit_library_rows();
        self.refresh_queues(false);
        self.refresh_timeline(false);
    }

    fn emit_library_rows(&mut self) {
        if self.db.is_none() {
            let _ = self.events.try_send(Event::Library(Library {
                block: BLOCK_SIZE,
                scope: "all".into(),
                title: "All Episodes".into(),
                source: self.source_label(),
                error: self.library_error.clone(),
                busy: self.busy,
                ..Default::default()
            }));
            return;
        }

        let missing_playlist =
            self.scope == "playlist" && !self.state.playlists.iter().any(|p| p.id == self.key);
        let missing_view =
            self.scope == "view" && !self.state.views.iter().any(|v| v.id == self.key);
        if missing_playlist || missing_view {
            self.scope = "all".into();
            self.key.clear();
        }

        self.forget_other_lists();
        let Some(db) = self.db.as_ref() else { return };
        let (query, _) = self.current_query(db, now_millis());
        match self.list_source(db, &query) {
            ListSource::Replica => self.show_replica(query),
            ListSource::Background(input, now) => self.show_background(query, input, now),
            ListSource::Server(input) => self.show_server(input),
            ListSource::Entries(ids) => self.show_entries(ids),
        }
    }

    /// Publish the Library around one block of rows.
    fn send_library(
        &mut self,
        revision: i64,
        total: usize,
        offset: usize,
        rows: Vec<UiEpisode>,
        loading: bool,
    ) {
        let podcast_counts = self.podcast_counts();
        let Some(db) = self.db.as_ref() else { return };

        // Sidebar items MUST be grouped: views -> playlists -> podcasts.
        let mut items = Vec::new();
        for view in &self.state.views {
            items.push(Item {
                scope: "view".into(),
                key: view.id.clone(),
                name: view.name.clone(),
                count: 0,
                active: false,
            });
        }
        for pl in &self.state.playlists {
            items.push(Item {
                scope: "playlist".into(),
                key: pl.id.clone(),
                name: pl.name.clone(),
                count: pl.entries.len(),
                active: pl.id == self.state.active_playlist_id,
            });
        }
        // Podcasts count their unplayed Episodes, as on the web.
        for (key, name, count) in self.sidebar_podcasts(db, &podcast_counts) {
            items.push(Item {
                scope: "podcast".into(),
                key,
                name,
                count,
                active: false,
            });
        }
        let (_, title) = self.current_query(db, now_millis());

        let _ = self.events.try_send(Event::Library(Library {
            revision,
            playlist_clear_on_played: self
                .state
                .playlists
                .iter()
                .any(|p| p.id == self.key && p.clear_on_played),
            undo_title: self.history.undo_step().map(|step| step.title.clone()),
            redo_title: self.history.redo_step().map(|step| step.title.clone()),
            generation: self.generation,
            block: BLOCK_SIZE,
            selection: if total == 0 { 0 } else { self.selected_index },
            items,
            rows,
            scope: self.scope.clone(),
            key: self.key.clone(),
            title,
            source: self.source_label(),
            query: self.query.clone(),
            error: self.library_error.clone(),
            busy: self.busy || loading,
            search_preview: self.browse.search_preview(),
            title_preview: self.browse.title_preview(),
            title_positions: self.browse.title_positions(self.generation).to_vec(),
            taken_out: self.browse.taken_out(self.generation).to_vec(),
            offset,
            total,
            unverified: self.unverified(),
            editable: true,
        }));
    }

    fn emit_player(&mut self) {
        self.describe_podcast();
        let _ = self.events.try_send(Event::Player(self.shown_player()));
    }

    fn emit_error(&self, message: String) {
        let _ = self.events.try_send(Event::Error { message });
    }

    fn emit_notice(&self, message: String) {
        let _ = self.events.try_send(Event::Notice { message });
    }

    // ========================================================================
    // Domain Edits, Undo / Redo & Batch Operations
    // ========================================================================

    fn ensure_device_id(&self) -> String {
        if let Some(db) = self.db.as_ref() {
            if let Ok(Some(id)) = db.get_meta("deviceId") {
                return id;
            }
            let id = Uuid::new_v4().to_string();
            let _ = db.set_meta("deviceId", &id);
            id
        } else {
            Uuid::new_v4().to_string()
        }
    }

    fn record_changes(&mut self, changes: Vec<Change>) {
        self.try_record_changes(changes);
    }

    fn try_record_changes(&mut self, changes: Vec<Change>) -> bool {
        let now = now_millis();
        self.try_record_dated(changes.into_iter().map(|c| (c, now)).collect())
    }

    fn try_record_dated(&mut self, changes: Vec<(Change, i64)>) -> bool {
        self.browse.last_edit = LastEdit::default();
        if changes.is_empty() {
            return true;
        }
        let unmerged = self.unmerged();
        let played_at = first_merge::played_at(&self.state, changes.iter().map(|(c, _)| c));
        self.queue.dirty = true;
        let connected = self.server.is_some();
        let device_id = self.ensure_device_id();
        let Some(db) = self.db.as_mut() else {
            return false;
        };
        let recorded = SyncClient::<HttpTransport>::record_dated(
            db, &device_id, changes, !connected, unmerged,
        );
        let Ok((recorded, after)) = recorded else {
            self.browse.last_edit = LastEdit::Lost;
            self.emit_error("Could not save changes to the Library.".into());
            return false;
        };
        self.browse.last_edit = match recorded {
            Recorded::Known => LastEdit::Known(played_at),
            Recorded::Waiting(ids) => LastEdit::Waiting(ids),
            Recorded::Merged(undo) => undo.map_or(LastEdit::Lost, LastEdit::Merged),
        };
        self.take_edited(after);
        if connected {
            self.trigger_sync();
        }
        true
    }

    fn apply_single_undoable(&mut self, title: &str, change: Change) {
        let inv = inverse_changes(&self.state, &change, now_millis());
        self.record_changes(vec![change]);
        self.record_step(title.to_owned(), inv);
        self.emit_library();
    }

    /// Undo of the edit just recorded. `undo` is what puts back the State it replaced, as
    /// far as that was known here.
    fn record_step(&mut self, title: String, undo: Vec<Change>) {
        let step = self
            .browse
            .step(title, |played_at| Undo::dated(undo, played_at));
        if !(step.changes.is_empty() && step.waiting.is_empty()) {
            self.history.record(step, None);
        }
    }

    fn record_rewind(&mut self, title: String, undo: Undo, rewind: Change) {
        let mut step = self.browse.step(title, |_| undo);
        if !(step.changes.is_empty() && step.waiting.is_empty()) {
            step.rewind = Some(rewind);
            self.history.record(step, None);
        }
    }

    fn handle_undo(&mut self, redo: bool) {
        if !self.ready_to_undo(redo) || self.undo_unsubscribe(redo) {
            return;
        }
        let step = if redo {
            self.history.redo_step().cloned()
        } else {
            self.history.undo_step().cloned()
        };
        let Some(step) = step else {
            return;
        };
        let now = now_millis();
        let named = step.changes.iter().map(|(change, _)| change);
        let mut forward_state = EditState::copy(&self.state, named);
        let mut changes = Vec::with_capacity(step.changes.len());
        let mut reverses = Vec::new();
        for (ch, at) in step.changes {
            let rewound = step.rewind.is_some();
            let (ch, at) = dated(ch, at, &forward_state, rewound, now);
            let inv = first_merge::undo_one(&forward_state, &ch, at);
            reducer::apply_in_place(&mut forward_state, &ch, at);
            reverses.push(inv);
            changes.push((ch, at));
        }
        // The last edit first, but each one's own changes in order: an Entry is added
        // before it's moved to its place.
        let mut reverse_undo = Undo::default();
        for undo in reverses.into_iter().rev() {
            reverse_undo.then(undo);
        }
        let rewind = match changes.as_slice() {
            [(rewind @ Change::Rewind { .. }, _)] => Some(rewind.clone()),
            _ => None,
        };
        // An Episode that has finished again since, or an Entry moved on another Device, can
        // keep a Rewind from being taken back as a whole. Then don't do part of it.
        let whole = match (&step.rewind, &rewind) {
            (Some(Change::Rewind { playlist_id, .. }), None) => {
                has_finishes(&forward_state, playlist_id, &step.finishes)
            }
            (_, Some(_)) => self.unmerged() || !reverse_undo.changes.is_empty(),
            _ => true,
        };
        if !whole {
            self.history.drop_step(redo);
            self.emit_error(if redo { REWIND_FINAL } else { REWIND_STAYS }.into());
            self.emit_library();
            return;
        }

        let entries = self.entry_sets();
        if !self.try_record_dated(changes) {
            return;
        }
        let mut reverse = self.browse.step(step.title, |_| reverse_undo);
        if let Some(again) = step.rewind.filter(|_| !redo) {
            reverse.changes = vec![(again, None)];
        }
        reverse.rewind = rewind;
        self.history.complete_reverse(reverse, redo);
        self.emit_library();
        // An open Library, Views or Settings page shows the step undone too.
        self.refresh_active_panel();
        self.offer_restored(&entries);
    }

    fn handle_star(&mut self, id: &str, starred: bool) {
        if id.is_empty() {
            return;
        }
        self.apply_single_undoable(
            if starred { "Star" } else { "Unstar" },
            Change::SetStar {
                episode_id: id.to_owned(),
                starred,
            },
        );
    }

    fn handle_played(&mut self, id: &str, played: bool) {
        if id.is_empty() {
            return;
        }
        let change = if played {
            Change::MarkPlayed {
                episode_id: id.to_owned(),
                source: PlayedSource::User {},
            }
        } else {
            Change::MarkUnplayed {
                episode_id: id.to_owned(),
            }
        };
        self.apply_single_undoable(
            if played {
                "Mark played"
            } else {
                "Mark unplayed"
            },
            change,
        );
    }

    fn handle_create_playlist(&mut self, raw_name: &str) {
        let trimmed = raw_name.trim();
        let name = if trimmed.is_empty() {
            next_free_playlist_name("Playlist", &self.state.playlists)
        } else {
            trimmed.to_owned()
        };
        let id = Uuid::new_v4().to_string();
        self.apply_single_undoable(
            "Create Playlist",
            Change::CreatePlaylist {
                playlist_id: id.clone(),
                name,
                clear_on_played: true,
            },
        );
        self.navigate("playlist", &id, "", true);
    }

    fn handle_rename_playlist(&mut self, id: &str, name: &str) {
        let trimmed = name.trim();
        if id.is_empty() || trimmed.is_empty() {
            return;
        }
        self.apply_single_undoable(
            "Rename Playlist",
            Change::RenamePlaylist {
                playlist_id: id.to_owned(),
                name: trimmed.to_owned(),
            },
        );
        self.refresh_active_panel();
    }

    fn handle_activate_playlist(&mut self, id: &str) {
        if id.is_empty() {
            return;
        }
        self.apply_single_undoable(
            "Set active Playlist",
            Change::SetActivePlaylist {
                playlist_id: id.to_owned(),
            },
        );
        self.refresh_active_panel();
    }

    fn handle_add_entry(&mut self, episode_id: &str, playlist_id: &str, next: bool) {
        if episode_id.is_empty() {
            return;
        }
        self.remember(episode_id);
        let target = if playlist_id.is_empty() {
            self.target_playlist_id()
        } else {
            playlist_id.to_owned()
        };
        self.apply_single_undoable(
            "Add to Playlist",
            Change::AddEntry {
                playlist_id: target,
                episode_id: episode_id.to_owned(),
                placement: if next {
                    Placement::Next
                } else {
                    Placement::Last
                },
            },
        );
    }

    fn handle_remove_entry(&mut self, episode_id: &str, playlist_id: &str) {
        if episode_id.is_empty() || playlist_id.is_empty() {
            return;
        }
        self.apply_single_undoable(
            "Remove from Playlist",
            Change::RemoveEntry {
                playlist_id: playlist_id.to_owned(),
                episode_id: episode_id.to_owned(),
            },
        );
    }

    fn handle_move_entry(&mut self, episode_id: &str, playlist_id: &str, delta: f64) {
        let Some(pl) = self.state.playlists.iter().find(|p| p.id == playlist_id) else {
            return;
        };
        let Some(idx) = pl.entries.iter().position(|e| e.episode_id == episode_id) else {
            return;
        };
        let target_idx = if delta < 0.0 {
            if idx == 0 {
                return;
            }
            idx - 1
        } else {
            if idx + 1 >= pl.entries.len() {
                return;
            }
            idx + 1
        };
        let after = if delta < 0.0 {
            if target_idx == 0 {
                None
            } else {
                Some(pl.entries[target_idx - 1].episode_id.clone())
            }
        } else {
            Some(pl.entries[target_idx].episode_id.clone())
        };
        if self.scope == "playlist" && self.key == playlist_id {
            self.selected_id = episode_id.to_owned();
            self.selected_index = target_idx;
        }
        self.apply_single_undoable(
            "Reorder Playlist",
            Change::MoveEntry {
                playlist_id: playlist_id.to_owned(),
                episode_id: episode_id.to_owned(),
                after,
            },
        );
    }

    fn handle_batch(&mut self, op: &str, payload: &str) {
        let Ok(mut sel) = serde_json::from_str::<BatchSelection>(payload) else {
            return;
        };
        let Some(order) = self.order.as_ref() else {
            self.window_batch(op, payload, &sel);
            return;
        };
        if sel.generation.wrapping_add(1) == order.generation {
            let positions = self.browse.title_positions(order.generation);
            if !positions.is_empty() && !sel.remap_titles(positions, order.generation) {
                self.stale_batch();
                return;
            }
        }
        if let Some(ids) = order.resolve_batch(&sel) {
            self.apply_batch(op, &sel, ids);
        } else {
            self.stale_batch();
        }
    }

    fn apply_batch(&mut self, op: &str, sel: &BatchSelection, ids: Vec<String>) {
        if ids.is_empty() {
            return;
        }
        let now = now_millis();

        let (title, changes, inv) = match op {
            "star" | "unstar" => {
                let starred = op == "star";
                let changes: Vec<Change> = ids
                    .iter()
                    .map(|id| Change::SetStar {
                        episode_id: id.clone(),
                        starred,
                    })
                    .collect();
                let inv = self.batch_inverse(&changes, now);
                (if starred { "Star" } else { "Unstar" }, changes, inv)
            }
            "played" | "unplayed" => {
                let played = op == "played";
                let changes: Vec<Change> = ids
                    .iter()
                    .map(|id| {
                        if played {
                            Change::MarkPlayed {
                                episode_id: id.clone(),
                                source: PlayedSource::User {},
                            }
                        } else {
                            Change::MarkUnplayed {
                                episode_id: id.clone(),
                            }
                        }
                    })
                    .collect();
                let inv = undo_played_changes(&self.state, &ids, now);
                (
                    if played {
                        "Mark played"
                    } else {
                        "Mark unplayed"
                    },
                    changes,
                    inv,
                )
            }
            "add" | "next" => {
                let target_id = if sel.target.is_empty() {
                    self.target_playlist_id()
                } else {
                    sel.target.clone()
                };
                let Some(pl) = self.state.playlists.iter().find(|p| p.id == target_id) else {
                    return;
                };
                let placement = if op == "next" {
                    Placement::Next
                } else {
                    Placement::Last
                };
                let changes = add_many_changes(&ids, pl, placement);
                let inv = undo_add_changes(pl, &ids);
                ("Add to Playlist", changes, inv)
            }
            "remove" => {
                if self.scope != "playlist" || self.key.is_empty() {
                    return;
                }
                let pl_id = self.key.clone();
                let changes: Vec<Change> = ids
                    .iter()
                    .map(|id| Change::RemoveEntry {
                        playlist_id: pl_id.clone(),
                        episode_id: id.clone(),
                    })
                    .collect();
                let inv = self.batch_inverse(&changes, now);
                ("Remove from Playlist", changes, inv)
            }
            "up" | "down" | "move" => {
                if self.scope != "playlist" || self.key.is_empty() || !self.query.is_empty() {
                    return;
                }
                let Some(pl) = self.state.playlists.iter().find(|p| p.id == self.key) else {
                    return;
                };
                let id_set: HashSet<String> = ids.iter().cloned().collect();
                let boundary = if op == "move" {
                    sel.boundary.unwrap_or(0)
                } else {
                    let down = op == "down";
                    if !can_move_selection(&id_set, pl, down) {
                        return;
                    }
                    let positions: Vec<usize> = pl
                        .entries
                        .iter()
                        .enumerate()
                        .filter(|(_, e)| id_set.contains(&e.episode_id))
                        .map(|(i, _)| i)
                        .collect();
                    if down {
                        positions.last().copied().unwrap_or(0) + 2
                    } else {
                        positions.first().copied().unwrap_or(1).saturating_sub(1)
                    }
                };
                let changes = move_selection_to_boundary(&id_set, pl, boundary);
                let inv = self.batch_inverse(&changes, now);
                ("Reorder Playlist", changes, inv)
            }
            _ => return,
        };

        if changes.is_empty() {
            return;
        }
        self.record_changes(changes);
        self.record_step(title.to_owned(), inv);
        self.emit_library();
    }

    fn batch_inverse(&self, changes: &[Change], now: i64) -> Vec<Change> {
        let mut state = EditState::copy(&self.state, changes);
        let mut groups = Vec::with_capacity(changes.len());
        for change in changes {
            groups.push(inverse_changes(&state, change, now));
            reducer::apply_in_place(&mut state, change, now);
        }
        // Undo edits last to first. Within each edit, restore the Entry before
        // moving it, restoring its saved position and selecting it.
        groups.into_iter().rev().flatten().collect()
    }

    // ========================================================================
    // Playback Control & Session Reporting
    // ========================================================================

    /// Play from the Playlist's own Cursor, even if it is outside the list viewport.
    fn play_playlist(&mut self, id: &str) {
        let Some(playlist) = self.state.playlists.iter().find(|p| p.id == id) else {
            return;
        };
        let (shown, key) = self.shown_entry();
        if id == self.state.active_playlist_id && id == key && !shown.is_empty() {
            self.handle_toggle();
        } else if let Some(start) = playlist
            .cursor
            .clone()
            .or_else(|| playlist.entries.first().map(|e| e.episode_id.clone()))
        {
            self.handle_play(&start, id);
        }
    }

    /// Play an Entry where it is in its Playlist.
    fn handle_play(&mut self, episode_id: &str, playlist_id: &str) {
        self.start_play(episode_id, playlist_id, PlayOrder::Keep, true);
    }

    /// Play an Episode that isn't started from a Playlist row. It is added to the Playlist,
    /// or moved there, where Settings puts it.
    fn play_now(&mut self, episode_id: &str, playlist_id: &str) {
        self.start_play(episode_id, playlist_id, PlayOrder::PlayNow, true);
    }

    /// What Play records for an Episode that was picked: its place and the Cursor.
    /// Whether that could be saved.
    fn record_play(&mut self, episode_id: &str, target_pl: &str, order: PlayOrder) -> bool {
        let choices = self.play_choices();
        let playlist = self.state.playlists.iter().find(|p| p.id == target_pl);
        let in_playlist =
            playlist.is_some_and(|p| p.entries.iter().any(|e| e.episode_id == episode_id));
        // Playing the current Episode of the Active Playlist changes nothing to undo.
        let moves = self.state.active_playlist_id != target_pl
            || playlist.is_none_or(|p| p.cursor.as_deref() != Some(episode_id));
        let placed = playlist.and_then(|p| match order {
            PlayOrder::Keep => None,
            PlayOrder::PlayNow => Some(play_changes(
                p,
                episode_id,
                choices.play_placement.unwrap_or_default(),
            )),
            // Without a move this is an ordinary Play, which isn't a step to Undo.
            PlayOrder::Row => Some(row_play_changes(
                p,
                episode_id,
                choices.playlist_play.unwrap_or_default(),
            ))
            .filter(|c| c.iter().any(|c| matches!(c, Change::MoveEntry { .. }))),
        });
        let mut changes = Vec::new();
        if self.state.active_playlist_id != target_pl {
            changes.push(Change::SetActivePlaylist {
                playlist_id: target_pl.to_owned(),
            });
        }
        if let Some(placed) = placed {
            changes.extend(placed);
            let undo = self.batch_inverse(&changes, now_millis());
            let saved = self.try_record_changes(changes);
            if saved && moves {
                self.record_step("Play Now".into(), undo);
            }
            saved
        } else {
            changes.push(if in_playlist {
                Change::SetCursor {
                    playlist_id: target_pl.to_owned(),
                    episode_id: Some(episode_id.to_owned()),
                }
            } else {
                Change::AddEntry {
                    playlist_id: target_pl.to_owned(),
                    episode_id: episode_id.to_owned(),
                    placement: Placement::Now,
                }
            });
            self.try_record_changes(changes)
        }
    }

    /// Load an Episode and play it from the place, at the speed and with the sleep timer of
    /// `item`. `order` is what to record for one that was picked. The same Entry going on
    /// records nothing.
    fn play_detail(
        &mut self,
        detail: PlaybackDetail,
        target_pl: String,
        order: Option<PlayOrder>,
        item: &PlayingItem,
    ) {
        self.flush_playback_state();
        let episode_id = detail.id.as_str();
        if order.is_some_and(|order| !self.record_play(episode_id, &target_pl, order)) {
            // It says why. What played here stays loaded, paused.
            self.send_playing(PlaybackCommand::Pause);
            self.emit_player();
            return self.start_failed();
        }

        let speed = item.speed.clamp(0.5, 3.0);
        let volume_boost = detail
            .playback_settings
            .volume_boost
            .unwrap_or(self.state.playback_settings.volume_boost);
        let audio_settings = resolve_audio_settings(
            self.state.audio_settings.as_ref(),
            &detail.subscription_id,
            volume_boost,
        );
        let start_position = item.position.max(0.0);

        let input = self.resolve_audio_input(episode_id, &detail.audio_url);
        let chapters = ui_chapters(&detail.chapters);
        let art = detail.artwork_url.unwrap_or_default();

        self.player = Player {
            chapters: chapters.len(),
            chapter_list: chapters,
            id: episode_id.to_owned(),
            key: target_pl.clone(),
            title: detail.title.clone(),
            podcast: detail.podcast_title.clone(),
            speed,
            playing: false,
            buffering: true,
            duration: detail.duration.unwrap_or(0.0),
            position: start_position,
            position_approximate: false,
            duration_approximate: false,
            remaining_approximate: false,
            art: art.clone(),
            sleep: self.player.sleep,
            sleep_mode: self.player.sleep_mode.clone(),
            sleep_left: self.player.sleep_left,
            error: String::new(),
            notes: detail.description.clone(),
            ..Default::default()
        };
        self.active_track_loaded = true;
        self.played_elsewhere = false;
        self.last_reported_position = start_position;
        self.chapters_asked.clear();

        let mut session = PlaybackSession::new(
            episode_id,
            target_pl.as_str(),
            start_position,
            speed,
            detail.duration,
            detail.played_threshold,
        );
        let reports = session.play(now_millis());
        self.session = Some(session);
        self.apply_session_reports(reports);

        let command = self
            .playback
            .send(PlaybackCommand::Load(Box::new(AudioTrack {
                episode_id: episode_id.to_owned(),
                playlist_id: target_pl,
                title: detail.title,
                podcast: detail.podcast_title,
                artwork_url: art,
                input,
                start_position,
                duration_hint: detail.duration,
                speed,
                skip_outro: detail
                    .playback_settings
                    .skip_outro
                    .unwrap_or(self.state.playback_settings.skip_outro),
                audio_settings,
                chapters: detail.chapters,
                autoplay: true,
            })));
        if let Some(session) = self.session.as_mut() {
            session.load_sent(command);
        }
        self.follow_sleep(item);

        self.save_last_playback();
        self.look_at_position();
        self.look_at_speed();
        self.emit_player();
        self.emit_library();
    }

    /// The audio for a load that is about to be sent, and the stream it replaces ends.
    fn resolve_audio_input(&mut self, episode_id: &str, remote_url: &str) -> AudioInput {
        self.context.clear();
        let input = self
            .downloaded_input(episode_id, remote_url)
            .unwrap_or_else(|| AudioInput::RemoteUrl {
                url: remote_url.to_owned(),
                bearer: None,
                hint: format_hint(remote_url),
            });
        self.begin_stream(episode_id, input)
    }

    fn downloaded_input(&self, episode_id: &str, remote_url: &str) -> Option<AudioInput> {
        let files = self.downloads.as_ref()?;
        files.exists(episode_id).then(|| AudioInput::LocalFile {
            path: files.path_for(episode_id),
            hint: format_hint(remote_url),
        })
    }

    /// A finished Download takes over from the stream at once, so losing the connection
    /// can no longer stop it.
    fn play_download(&mut self, episode_id: &str) {
        if !self.is_streaming(episode_id) {
            return;
        }
        let Some(detail) = self.playback_detail(episode_id) else {
            return;
        };
        if let Some(input) = self.downloaded_input(episode_id, &detail.audio_url) {
            // First, or the engine would hear that its stream failed.
            self.playback.send(PlaybackCommand::SwitchInput(input));
            self.end_playing_stream();
        }
    }

    /// Whether the Episode plays, or will once the engine catches up.
    fn wants_playback(&self) -> bool {
        self.session.as_ref().is_some_and(|s| s.is_playing())
    }

    fn handle_toggle(&mut self) {
        self.toggle(true);
    }

    /// Send the play or pause the session was just told about.
    fn send_playing(&mut self, command: PlaybackCommand) {
        let command = self.playback.send(command);
        if let Some(session) = self.session.as_mut() {
            session.playing_sent(command);
        }
    }

    fn handle_stop(&mut self) {
        self.play_request = self.play_request.wrapping_add(1);
        self.flush_playback_state();
        self.playback.send(PlaybackCommand::Stop);
        self.active_track_loaded = false;
        self.session = None;
        self.last_playback = None;
        self.played_elsewhere = false;
        self.player = Player {
            speed: self.player.speed,
            ..Default::default()
        };
        self.save_last_playback();
        self.emit_player();
        self.refresh_queues(false);
    }

    fn handle_skip(&mut self, delta: f64) {
        if !self.active_track_loaded {
            return;
        }
        let target = (self.player.position + delta).max(0.0);
        self.handle_seek(target);
    }

    fn handle_seek(&mut self, target: f64) {
        if !self.active_track_loaded {
            return;
        }
        let clamped = if self.player.duration > 0.0 {
            target.clamp(0.0, self.player.duration)
        } else {
            target.max(0.0)
        };
        if let Some(session) = self.session.as_mut() {
            let reports = session.seek(now_millis(), clamped);
            self.apply_session_reports(reports);
        }
        self.context.clear();
        self.player.position = clamped;
        self.player.position_approximate |= self.player.duration_approximate;
        let command = self.playback.send(PlaybackCommand::Seek(clamped));
        if let Some(session) = self.session.as_mut() {
            session.seek_sent(command);
        }
        self.persist_position_now(clamped);
        self.save_last_playback();
        self.emit_player();
    }

    fn apply_speed(&mut self, speed: f64) {
        self.player.speed = speed;
        if let Some(session) = self.session.as_mut() {
            let reports = session.set_speed(now_millis(), speed);
            self.apply_session_reports(reports);
        }
        self.playback.send(PlaybackCommand::SetSpeed(speed));
        self.save_last_playback();
    }

    /// The speed picked in the player. A Podcast with a speed of its own keeps that one when
    /// the speed of all is changed.
    fn save_speed(&mut self, speed: f64, how: across::SpeedFor) {
        let speed = speed.clamp(0.5, 3.0);
        let detail = self.playback_detail(&self.player.id);
        let detail = detail.filter(|d| !d.subscription_id.is_empty());
        let own = detail.as_ref().and_then(|d| d.playback_settings.speed);
        let all = self.state.playback_settings.speed;
        let for_podcast = match how {
            across::SpeedFor::AllPodcasts => false,
            across::SpeedFor::WhatPlays => own.is_some(),
            _ => true,
        };
        match detail {
            Some(detail) if for_podcast => {
                self.apply_speed(speed);
                let mut settings = detail.playback_settings;
                // The speed of all needs no copy here.
                let keeps = how != across::SpeedFor::NoLongerThisPodcast && speed != all;
                settings.speed = keeps.then_some(speed);
                if settings.speed != own {
                    self.record_changes(vec![Change::SetSubscriptionOverrides {
                        subscription_id: detail.subscription_id,
                        playback_settings: settings,
                        played_threshold: detail.played_threshold,
                    }]);
                }
                self.across.forget_podcast();
            }
            _ => {
                if own.is_none() {
                    self.apply_speed(speed);
                }
                if speed != all {
                    let mut settings = self.state.playback_settings.clone();
                    settings.speed = speed;
                    self.record_changes(vec![Change::SetPlaybackSettings { settings }]);
                }
            }
        }
        self.look_at_speed();
        self.emit_player();
        self.refresh_active_panel();
    }

    /// `value` "chapter" sleeps at the end of the playing Chapter. Otherwise
    /// `minutes` is a timer, a negative number the end of the Episode and
    /// zero turns the timer off.
    fn handle_sleep(&mut self, value: &str, minutes: f64) {
        let mode = if value == "chapter" {
            Some(SleepMode::ChapterEnd)
        } else if minutes == 0.0 {
            None
        } else if minutes < 0.0 {
            Some(SleepMode::EpisodeEnd)
        } else {
            Some(SleepMode::AfterSeconds(minutes * 60.0))
        };
        let sleep = across::sleep_of(mode);
        self.press(PlayingButton::SetSleep { sleep }, true);
    }

    fn set_sleep(&mut self, mode: Option<SleepMode>) {
        self.show_sleep(mode);
        self.playback.send(PlaybackCommand::SetSleep(mode));
    }

    fn show_sleep(&mut self, mode: Option<SleepMode>) {
        let (name, left) = sleep_fields(mode);
        self.player.sleep = mode.is_some();
        self.player.sleep_mode = name.to_owned();
        self.player.sleep_left = left;
    }

    fn handle_playback_event(&mut self, event: PlaybackEvent) {
        match event {
            PlaybackEvent::Snapshot(snap) => {
                let Some(session) = self.session.as_mut() else {
                    return;
                };
                let Some(reports) = session.observe_after(
                    now_millis(),
                    snap.command,
                    &PlaybackObservation {
                        episode_id: &snap.episode_id,
                        playlist_id: &snap.playlist_id,
                        position: snap.position,
                        duration: Some(snap.duration),
                        approximate: snap.remaining_approximate,
                        playing: snap.playing,
                        buffering: snap.buffering,
                        failed: !snap.error.is_empty(),
                    },
                ) else {
                    return;
                };
                let position = session.position();
                // Before the engine takes a play or pause, it says nothing about it.
                if !snap.buffering && snap.playing == session.is_playing() {
                    self.context
                        .observe(now_millis(), position, snap.playing, snap.speech);
                }
                let was_playing = self.player.playing;
                let wanted = session.is_playing();
                self.player.playing = wanted && !snap.buffering;
                self.player.buffering = snap.buffering;
                if snap.duration > 0.0 {
                    self.player.duration = snap.duration;
                }
                self.player.position = position;
                self.player.position_approximate = snap.position_approximate;
                self.player.duration_approximate = snap.duration_approximate;
                self.player.remaining_approximate = snap.remaining_approximate;
                self.player.speed = snap.speed;
                self.show_sleep(snap.sleep);
                self.player.sleep = snap.sleep_active;
                let failed = self.player.error.is_empty() && !snap.error.is_empty();
                self.player.error = snap.error;

                self.apply_session_reports(reports);

                if !was_playing && self.player.playing {
                    self.look_up_chapters();
                }
                let stopped = was_playing && !self.player.playing;
                let moved = (position - self.last_reported_position).abs() >= 10.0;
                // A replay is behind the saved Position, and waiting for its audio is
                // no reason to save that.
                let replaying = wanted && self.context.is_replaying(position);
                if (stopped || moved) && !replaying {
                    self.persist_position_now(position);
                }
                self.save_last_playback();
                self.emit_player();
                self.refresh_queues_after_tick();
                self.answer_yielded(snap.command);
                if self.played_elsewhere && !wanted {
                    self.follow_synced_finish();
                }
                if failed && !self.wants_playback() {
                    self.start_failed();
                }
            }
            PlaybackEvent::TrackEnded {
                episode_id,
                playlist_id,
                sleep_at_end,
                command,
            } => {
                let Some(session) = self.session.as_mut() else {
                    return;
                };
                let end =
                    session.audio_ended_after(now_millis(), command, &episode_id, &playlist_id);
                let (reports, advance) = match end {
                    AudioEnd::Stale => return,
                    AudioEnd::ResumeAfterSeek => {
                        if sleep_at_end {
                            // The end used up the timer the listener still expects.
                            self.playback.send(PlaybackCommand::SetSleep(Some(
                                if self.player.sleep_mode == "chapter" {
                                    SleepMode::ChapterEnd
                                } else {
                                    SleepMode::EpisodeEnd
                                },
                            )));
                        }
                        self.send_playing(PlaybackCommand::Play);
                        return;
                    }
                    AudioEnd::Completed { reports, advance } => (reports, advance),
                };
                self.context.clear();
                self.apply_session_reports(reports);
                self.emit_library();

                let next_ep = self
                    .state
                    .playlists
                    .iter()
                    .find(|p| p.id == playlist_id)
                    .and_then(|p| p.cursor.clone())
                    .filter(|id| id != &episode_id);

                match at_audio_end(sleep_at_end || !advance, next_ep.is_some()) {
                    AudioEndAction::Advance => {
                        if let Some(next_id) = next_ep {
                            self.play_next(&next_id, &playlist_id);
                        }
                    }
                    AudioEndAction::Sleep | AudioEndAction::Stop => {
                        self.player.playing = false;
                        self.save_last_playback();
                        self.emit_player();
                    }
                }
            }
        }
    }

    /// Media keys, the system's controls and automation, none of which can ask.
    fn handle_media_control(&mut self, action: MediaControlAction) {
        let controlling = self.controls_another();
        // Another Device's Episode is shown, and only Play works. The rest would change the one
        // that is loaded here, which nobody sees. Stop still ends a move.
        let plays = matches!(
            action,
            MediaControlAction::Play | MediaControlAction::Pause | MediaControlAction::Toggle
        );
        let ends_move = matches!(action, MediaControlAction::Stop) && self.is_moving();
        if self.only_watches() && !plays && !ends_move {
            return;
        }
        match action {
            // The system thinks that nothing plays while another Device is controlled, so it
            // may only ever send one of them.
            MediaControlAction::Play | MediaControlAction::Pause if controlling => {
                self.toggle(false)
            }
            MediaControlAction::Play => self.set_playing(true),
            MediaControlAction::Pause => self.set_playing(false),
            MediaControlAction::Toggle => self.toggle(false),
            MediaControlAction::Stop => {
                let stays = controlling || self.is_moving();
                // First, so that a start or a move that is under way ends too.
                self.press(PlayingButton::Pause {}, false);
                if !stays {
                    self.handle_stop();
                }
            }
            MediaControlAction::Next => self.press(PlayingButton::Next {}, false),
            MediaControlAction::Previous => self.press(PlayingButton::Previous {}, false),
            MediaControlAction::Seek(pos) => self.press_place(pos, false),
            MediaControlAction::Skip(seconds) => self.press(PlayingButton::Skip { seconds }, false),
        }
    }

    fn flush_playback_state(&mut self) {
        if let Some(session) = self.session.as_mut() {
            let reports = session.pause(now_millis());
            self.apply_session_reports(reports);
        }
        if !self.player.id.is_empty() {
            self.persist_position_now(self.player.position);
            self.save_last_playback();
        }
    }

    fn persist_position_now(&mut self, position: f64) {
        // Without a session nothing has played since the last report. Repeating an
        // old Position now would win over newer listening on another device.
        let Some(session) = self.session.as_ref() else {
            return;
        };
        if self.played_elsewhere
            || self.player.key.is_empty()
            || !should_report(
                position,
                self.last_reported_position,
                session.is_finished(),
                false,
            )
        {
            return;
        }
        self.last_reported_position = position;
        self.record_changes(vec![Change::ReportPosition {
            playlist_id: self.player.key.clone(),
            episode_id: self.player.id.clone(),
            position,
            listened_at: now_millis(),
            listening: None,
        }]);
    }

    fn apply_session_reports(&mut self, reports: Vec<SessionReport>) {
        if reports.is_empty() || self.player.id.is_empty() {
            return;
        }
        let now = now_millis();
        let (position, mut listened) = match self.session.as_mut() {
            Some(session) => (session.position(), session.take_listening()),
            None => (self.player.position, 0.0),
        };
        let sub_id = self.playing_subscription_id();
        let day = local_day_string(now);

        let mut changes = Vec::new();
        for report in reports {
            // A pause can flush both a Position and a Played mark. Neither should
            // overwrite a remote finish, even for a Playlist that keeps Played Entries.
            let report = if self.played_elsewhere {
                SessionReport::RecordListening
            } else {
                report
            };
            match report {
                SessionReport::ReportPosition => {
                    self.last_reported_position = position;
                    let listening_vec = (listened > 0.0 && !sub_id.is_empty()).then(|| {
                        vec![ListeningAmount {
                            day: day.clone(),
                            subscription_id: sub_id.clone(),
                            seconds: std::mem::take(&mut listened),
                        }]
                    });
                    if !self.player.key.is_empty() {
                        changes.push(Change::ReportPosition {
                            playlist_id: self.player.key.clone(),
                            episode_id: self.player.id.clone(),
                            position,
                            listened_at: now,
                            listening: listening_vec,
                        });
                    }
                }
                SessionReport::RecordListening => {
                    if listened > 0.0 && !sub_id.is_empty() {
                        changes.push(Change::RecordListening {
                            amounts: vec![ListeningAmount {
                                day: day.clone(),
                                subscription_id: sub_id.clone(),
                                seconds: std::mem::take(&mut listened),
                            }],
                        });
                    }
                }
                SessionReport::MarkPlayed => {
                    changes.push(Change::MarkPlayed {
                        episode_id: self.player.id.clone(),
                        source: PlayedSource::Playback {
                            playlist_id: self.player.key.clone(),
                        },
                    });
                }
            }
        }
        if !changes.is_empty() {
            self.record_changes(changes);
        }
    }

    fn playing_subscription_id(&self) -> String {
        self.playback_detail(&self.player.id)
            .map(|d| d.subscription_id)
            .unwrap_or_default()
    }

    // ========================================================================
    // Downloads, Deep Links & Files
    // ========================================================================

    fn handle_download(&mut self, episode_id: &str) {
        if episode_id.is_empty() {
            return;
        }
        if let Some(detail) = self.playback_detail(episode_id) {
            self.start_download(episode_id, detail);
        } else {
            self.remember(episode_id);
            self.download_pending(episode_id.to_owned());
        }
    }

    fn start_download(&mut self, episode_id: &str, detail: PlaybackDetail) {
        let (Some(db_path), Some(files)) = (self.db_path.clone(), self.downloads.clone()) else {
            return;
        };

        self.download_status
            .insert(episode_id.to_owned(), "transferring".into());
        self.emit_library();

        let ep_id = episode_id.to_owned();
        let audio_url = detail.audio_url;
        let server = self.server.clone();
        let access = self.access.clone();
        let epoch = self.profile_epoch;
        let msg_tx = self.msg_tx.clone();

        let _ = thread::Builder::new()
            .name("podlist-download".into())
            .spawn(move || {
                let srv_ref = server.as_ref().map(|a| (a, &access));
                let result = (|| -> Result<(), String> {
                    let bytes =
                        fetch_episode_audio(&audio_url, srv_ref).map_err(|e| e.to_string())?;
                    let len = bytes.len() as i64;
                    files.write(&ep_id, &bytes).map_err(|e| e.to_string())?;
                    let mut db = LocalDatabase::open(&db_path).map_err(|e| e.to_string())?;
                    // From the file. Only one without chapters asks the server, and what fails
                    // is for the next play.
                    let transport = server
                        .as_ref()
                        .map(|a| HttpTransport::new(a.clone(), access.clone()));
                    let ask = transport.as_ref().map(|t| t as &dyn SyncTransport);
                    let _ = look_up_chapters(&mut db, &ep_id, ask, Some(&files.path_for(&ep_id)));
                    db.record_download(&DownloadRecord {
                        episode_id: ep_id.clone(),
                        manual: true,
                        bytes: len,
                        saved_at: now_millis(),
                    })
                    .map_err(|e| e.to_string())?;
                    Ok(())
                })();
                let _ = msg_tx.try_send(InternalMsg::DownloadDone {
                    profile_epoch: epoch,
                    episode_id: ep_id,
                    result,
                });
            });
    }

    /// Playback began: what the player's Episode has for chapters and a cover, unless that is known.
    fn look_up_chapters(&mut self) {
        let id = self.player.id.clone();
        let Some(db_path) = self.db_path.clone().filter(|_| self.chapters_asked != id) else {
            return;
        };
        self.chapters_asked.clone_from(&id);
        let transport = (self.server.clone()).map(|a| HttpTransport::new(a, self.access.clone()));
        let files = self.downloads.as_ref().filter(|files| files.exists(&id));
        let stored = files.map(|files| files.path_for(&id));
        let episode = id.clone();
        self.spawn_task(
            "podlist-chapters",
            move || {
                let ask = transport.as_ref().map(|t| t as &dyn SyncTransport);
                LocalDatabase::open(&db_path)
                    .map_err(|e| e.to_string())
                    .and_then(|mut db| look_up_chapters(&mut db, &episode, ask, stored.as_deref()))
            },
            move |session, found| match found {
                Ok(true) => {
                    session.show_chapters(&id);
                    session.emit_library();
                }
                Ok(false) => {}
                // The next play asks again.
                Err(_) if session.chapters_asked == id => session.chapters_asked.clear(),
                Err(_) => {}
            },
        );
    }

    /// The player takes the saved chapters and artwork of its Episode.
    fn show_chapters(&mut self, episode_id: &str) {
        if self.player.id != episode_id {
            return;
        }
        let Some(detail) = self.playback_detail(episode_id) else {
            return;
        };
        let chapters = ui_chapters(&detail.chapters);
        let art = detail.artwork_url.unwrap_or_default();
        if chapters == self.player.chapter_list && art == self.player.art {
            return;
        }
        self.player.chapters = chapters.len();
        self.player.chapter_list = chapters;
        self.player.art = art;
        self.playback
            .send(PlaybackCommand::SetChapters(detail.chapters));
        self.emit_player();
    }

    fn download_stored(&mut self, episode_id: String) {
        if let (Some(files), Some(gains)) = (&self.downloads, &self.gains) {
            gains.completed(files.path_for(&episode_id));
        }
        self.download_status.insert(episode_id, "stored".into());
    }

    fn handle_remove_download(&mut self, episode_id: &str) {
        if episode_id.is_empty() {
            return;
        }
        self.download_status.remove(episode_id);
        if let Some(files) = self.downloads.as_ref() {
            let _ = files.remove(episode_id);
            if let Some(gains) = self.gains.as_ref() {
                gains.removed(&files.path_for(episode_id));
            }
        }
        if let Some(db) = self.db.as_ref() {
            let _ = db.delete_download(episode_id);
        }
        self.emit_library();
    }

    fn handle_open_url(&mut self, raw: &str) {
        if PairingLink::parse(raw).is_some() {
            self.handle_connect(raw);
            return;
        }
        if let Some(link) = PodListLink::parse(raw) {
            match link {
                PodListLink::Playlist(id) => self.navigate("playlist", &id, "", true),
                PodListLink::View(id) => self.navigate("view", &id, "", true),
                PodListLink::Podcast(id) => self.navigate("podcast", &id, "", true),
                PodListLink::Episode(id) => {
                    self.selected_id = id;
                    self.navigate("all", "", "", true);
                }
            }
            return;
        }
        if raw.ends_with(".opml") || raw.ends_with(".xml") {
            let path = raw.strip_prefix("file://").unwrap_or(raw);
            self.handle_import_opml(path);
        }
    }

    fn handle_open_file(&mut self, path: &str) {
        let lower = path.to_ascii_lowercase();
        if lower.ends_with(".opml") || lower.ends_with(".xml") {
            self.handle_import_opml(path);
        }
    }

    // ========================================================================
    // Native GPUI Secondary Panels & Prompts
    // ========================================================================

    fn handle_open_prompt(&mut self, kind: &str, value: &str) {
        let title = match kind {
            "connect" => "Connect to PodList server",
            "filter" => "Find in current list",
            "search" => "Search Library",
            "create" => "New Playlist",
            "rename" => "Rename Playlist",
            _ => "Enter value",
        };
        let _ = self.events.try_send(Event::Prompt {
            prompt: kind.to_owned(),
            title: title.to_owned(),
            value: value.to_owned(),
            target_id: if kind == "rename" {
                self.key.clone()
            } else {
                String::new()
            },
        });
    }

    fn build_settings_snapshot(&self) -> SettingsSnapshot {
        let mode = match &self.profile.mode {
            ProfileMode::Unconfigured => "unconfigured".into(),
            ProfileMode::Standalone => "standalone".into(),
            ProfileMode::Connected { .. } => "connected".into(),
        };
        let server_origin = self
            .server
            .as_ref()
            .map(|s| s.origin().to_owned())
            .unwrap_or_default();
        let paired = self
            .server
            .as_ref()
            .is_some_and(|s| self.access.lookup(s.origin()).is_some());
        let audio = resolve_audio_settings(
            self.state.audio_settings.as_ref(),
            "",
            self.state.playback_settings.volume_boost,
        );
        let raw_audio = self.state.audio_settings.clone().unwrap_or_default();
        let mcp_command = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join(mcp_binary_name())))
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| mcp_binary_name().to_owned());
        let cli_command = cli_command_path();

        SettingsSnapshot {
            mode,
            server_origin,
            paired,
            playback: self.state.playback_settings.clone(),
            play: self.play_choices(),
            play_shared: self.shares_choices(),
            audio,
            raw_audio,
            feed_refresh_minutes: self.state.feed_refresh_minutes_or_default(),
            trash_days: self.state.trash_days_or_default(),
            mcp_enabled: self.profile.mcp_enabled,
            mcp_command,
            cli_enabled: self.profile.cli_enabled,
            cli_command,
        }
    }

    fn open_settings_panel(&mut self) {
        let panel = PanelState::Settings(self.build_settings_snapshot());
        self.active_panel = panel.clone();
        let _ = self.events.try_send(Event::Panel(panel));
    }

    fn build_stats_snapshot(&self) -> StatsSnapshot {
        let now = now_millis();
        let Some(db) = self.db.as_ref() else {
            return StatsSnapshot::default();
        };
        let subs = db.list_subscriptions(true).unwrap_or_default();
        let sub_names: HashMap<String, String> =
            subs.into_iter().map(|s| (s.id, s.title)).collect();
        let all_ids = db
            .list_episode_ids(&EpisodeListQuery::Search {
                query: String::new(),
            })
            .unwrap_or_default();
        let stored_set: HashSet<String> = all_ids.into_iter().collect();
        let played_refs = listening::played_for_stored_episodes(
            self.state
                .episode_states
                .iter()
                .map(|(id, st)| (id.as_str(), st.played.as_ref())),
            &stored_set,
        );
        let ts = jiff::Timestamp::from_millisecond(now).unwrap_or(jiff::Timestamp::UNIX_EPOCH);
        let zdt = ts.to_zoned(jiff::tz::TimeZone::system());
        let local_now = zdt.datetime();
        let offset_minutes = -(zdt.offset().seconds() as i64) / 60;
        let empty_log = Default::default();
        let log = self.state.listening_log.as_ref().unwrap_or(&empty_log);
        let computed = listening::stats(log, &played_refs, local_now, offset_minutes);

        let top_podcasts: Vec<PodcastStatRow> = computed
            .podcasts
            .into_iter()
            .take(8)
            .map(|(sub_id, seconds)| PodcastStatRow {
                title: sub_names.get(&sub_id).cloned().unwrap_or(sub_id),
                seconds,
            })
            .collect();

        let recent_days = computed
            .days
            .into_iter()
            .map(|d| DayStatRow {
                date: d.day,
                seconds: d.seconds,
            })
            .collect();

        StatsSnapshot {
            week_seconds: computed.totals[0].seconds,
            week_episodes: computed.totals[0].finished,
            month_seconds: computed.totals[1].seconds,
            month_episodes: computed.totals[1].finished,
            all_time_seconds: computed.totals[2].seconds,
            all_time_episodes: computed.totals[2].finished,
            current_streak_days: computed.streak,
            longest_streak_days: listening::longest_streak(log, local_now.date()),
            top_podcasts,
            recent_days,
        }
    }

    fn open_stats_panel(&mut self) {
        let panel = PanelState::Stats(self.build_stats_snapshot());
        self.active_panel = panel.clone();
        let _ = self.events.try_send(Event::Panel(panel));
    }

    fn build_tools_snapshot(&mut self, tab: &str, focus_key: &str) -> ToolsSnapshot {
        let normalized_tab = match tab {
            "view" | "views" => "views",
            "playlist" | "playlists" | "history" => "playlists",
            "podcast" | "podcasts" => "podcasts",
            "trash" => "trash",
            _ => "views",
        };
        let now = now_millis();
        let views = self
            .state
            .views
            .iter()
            .map(|v| {
                let q = ViewQueryInput {
                    filter: v.filter.clone(),
                    sort: v.sort,
                    limit: v.limit,
                };
                let count = self
                    .db
                    .as_ref()
                    .and_then(|db| db.query_view_count(&q, now, true).ok())
                    .unwrap_or(0);
                ToolViewRow {
                    id: v.id.clone(),
                    name: v.name.clone(),
                    filter: v.filter.clone(),
                    sort: v.sort,
                    limit: v.limit,
                    count: count.max(0) as usize,
                }
            })
            .collect();

        let playlists = self
            .state
            .playlists
            .iter()
            .map(|p| ToolPlaylistRow {
                id: p.id.clone(),
                name: p.name.clone(),
                count: p.entries.len(),
                active: p.id == self.state.active_playlist_id,
                clear_on_played: p.clear_on_played,
            })
            .collect();

        let podcasts = self.tool_podcast_rows();

        let trash = available_trash(&self.state, now)
            .into_iter()
            .map(|t| ToolTrashRow {
                id: t.playlist.id,
                name: t.playlist.name,
                count: t.playlist.entries.len(),
                deleted_at: t.deleted_at,
            })
            .collect();

        ToolsSnapshot {
            tab: normalized_tab.to_owned(),
            focus_key: focus_key.to_owned(),
            views,
            playlists,
            podcasts,
            trash,
            playback_defaults: self.state.playback_settings.clone(),
            audio_defaults: self
                .state
                .audio_settings
                .as_ref()
                .map(|a| a.defaults.clone())
                .unwrap_or_default(),
        }
    }

    fn open_tools_panel(&mut self, tab: &str, focus_key: &str) {
        let panel = PanelState::Tools(self.build_tools_snapshot(tab, focus_key));
        self.active_panel = panel.clone();
        let _ = self.events.try_send(Event::Panel(panel));
    }

    fn refresh_active_panel(&mut self) {
        match self.active_panel.clone() {
            PanelState::None | PanelState::Guide => {}
            PanelState::Settings(_) => self.open_settings_panel(),
            PanelState::Stats(_) => self.open_stats_panel(),
            PanelState::Tools(t) => self.open_tools_panel(&t.tab, &t.focus_key),
            PanelState::Subscribe {
                query,
                busy,
                error,
                mut results,
                mut preview,
            } => {
                let subscribed = self.subscribed_feed_urls();
                for r in &mut results {
                    r.subscribed = subscribed.contains(&r.feed_url);
                }
                if let Some(p) = preview.as_mut() {
                    p.subscribed = subscribed.contains(&p.feed_url);
                }
                let panel = PanelState::Subscribe {
                    query,
                    busy,
                    error,
                    results,
                    preview,
                };
                self.active_panel = panel.clone();
                let _ = self.events.try_send(Event::Panel(panel));
            }
        }
    }

    fn subscribed_feed_urls(&self) -> HashSet<String> {
        self.db
            .as_ref()
            .and_then(|db| db.list_subscriptions(false).ok())
            .unwrap_or_default()
            .into_iter()
            .map(|s| s.feed_url)
            .collect()
    }

    fn handle_directory_search(&mut self, raw_query: &str) {
        let query = raw_query.trim().to_owned();
        if query.is_empty() {
            return;
        }
        let panel = PanelState::Subscribe {
            query: query.clone(),
            busy: true,
            error: String::new(),
            results: Vec::new(),
            preview: None,
        };
        self.active_panel = panel.clone();
        let _ = self.events.try_send(Event::Panel(panel));

        let msg_tx = self.msg_tx.clone();
        let server = self.server.clone();
        let access = self.access.clone();
        let _ = thread::Builder::new()
            .name("podlist-dir-search".into())
            .spawn(move || {
                let result = feed_jobs::directory_results(server, access, &query);
                let _ = msg_tx.try_send(InternalMsg::DirectoryResults { query, result });
            });
    }

    fn handle_subscribe_feed(&mut self, feed_url: &str) {
        let trimmed = feed_url.trim().to_owned();
        if trimmed.is_empty() {
            return;
        }
        let Some(db_path) = self.db_path.clone() else {
            return;
        };
        self.busy = true;
        self.emit_library();
        let server = self.server.clone();
        let access = self.access.clone();
        let epoch = self.profile_epoch;
        let msg_tx = self.msg_tx.clone();

        let _ = thread::Builder::new()
            .name("podlist-subscribe".into())
            .spawn(move || {
                let result = if let Some(addr) = server {
                    feed_jobs::subscribe_connected(&HttpTransport::new(addr, access), &trimmed)
                } else {
                    LocalDatabase::open(&db_path)
                        .map_err(|e| e.to_string())
                        .and_then(|mut db| {
                            subscribe_feed(&mut db, &trimmed)
                                .map(|sub| sub.title)
                                .map_err(|e| e.to_string())
                        })
                };
                let _ = msg_tx.try_send(InternalMsg::SubscribeDone {
                    profile_epoch: epoch,
                    result,
                });
            });
    }

    fn handle_export_opml(&mut self, path: &str) {
        let Some(db) = self.db.as_ref() else {
            return;
        };
        match export_opml(db) {
            Ok(xml) => match fs::write(path, xml) {
                Ok(()) => self.emit_notice(format!("Exported OPML to {path}")),
                Err(err) => self.emit_error(format!("Could not write OPML: {err}")),
            },
            Err(err) => self.emit_error(format!("Could not export OPML: {err}")),
        }
    }

    fn handle_save_view(&mut self, json_str: &str) {
        let Ok(view) = serde_json::from_str::<View>(json_str) else {
            self.emit_error("Invalid view definition.".into());
            return;
        };
        self.apply_single_undoable("Save View", Change::SaveView { view });
        self.refresh_active_panel();
    }

    fn handle_delete_view(&mut self, view_id: &str) {
        if view_id.is_empty() {
            return;
        }
        self.apply_single_undoable(
            "Delete View",
            Change::DeleteView {
                view_id: view_id.to_owned(),
            },
        );
        self.refresh_active_panel();
    }

    fn handle_delete_playlist(&mut self, playlist_id: &str) {
        if playlist_id.is_empty() {
            return;
        }
        self.apply_single_undoable(
            "Delete Playlist",
            Change::DeletePlaylist {
                playlist_id: playlist_id.to_owned(),
            },
        );
        self.refresh_active_panel();
    }

    fn handle_restore_playlist(&mut self, playlist_id: &str) {
        if playlist_id.is_empty() {
            return;
        }
        let changes = restore_playlist_changes(&self.state, playlist_id, now_millis());
        self.record_changes(changes);
        self.emit_library();
        self.refresh_active_panel();
    }

    fn handle_purge_playlist(&mut self, playlist_id: &str) {
        if playlist_id.is_empty() {
            return;
        }
        self.record_changes(vec![Change::PurgePlaylist {
            playlist_id: playlist_id.to_owned(),
        }]);
        self.emit_library();
        self.refresh_active_panel();
    }

    fn handle_set_audio_settings(&mut self, subscription_id: &str, json_str: &str) {
        let Ok(settings) = serde_json::from_str::<AudioChoices>(json_str) else {
            return;
        };
        let sub = (!subscription_id.is_empty()).then(|| subscription_id.to_owned());
        self.record_changes(vec![Change::SetAudioSettings {
            subscription_id: sub,
            settings,
        }]);
        self.apply_current_preferences(false);
        self.refresh_active_panel();
    }

    // A changed intro belongs to the next start, never seek a listener backwards
    // when they edit preferences. The other settings can change during playback.
    fn apply_current_preferences(&mut self, update_speed: bool) {
        self.look_at_speed();
        let Some(detail) = self.playback_detail(&self.player.id) else {
            return;
        };
        let options = detail.playback_settings;
        let defaults = &self.state.playback_settings;
        let speed = options.speed.unwrap_or(defaults.speed).clamp(0.5, 3.);
        let resolved = resolve_audio_settings(
            self.state.audio_settings.as_ref(),
            &detail.subscription_id,
            options.volume_boost.unwrap_or(defaults.volume_boost),
        );
        self.playback
            .send(PlaybackCommand::SetAudioSettings(resolved));
        self.playback.send(PlaybackCommand::SetSkipOutro(
            options.skip_outro.unwrap_or(defaults.skip_outro),
        ));
        if update_speed && self.player.speed != speed {
            self.player.speed = speed;
            if let Some(session) = self.session.as_mut() {
                let reports = session.set_speed(now_millis(), speed);
                self.apply_session_reports(reports);
            }
            self.playback.send(PlaybackCommand::SetSpeed(speed));
            self.save_last_playback();
            self.emit_player();
        }
    }

    fn handle_set_playback_settings(&mut self, json_str: &str) {
        let Ok(settings) = serde_json::from_str::<PlaybackSettings>(json_str) else {
            return;
        };
        let update_speed = self.state.playback_settings.speed != settings.speed;
        self.record_changes(vec![Change::SetPlaybackSettings { settings }]);
        if self.player.id.is_empty() {
            self.player.speed = self.state.playback_settings.speed.clamp(0.5, 3.);
            self.emit_player();
        } else {
            self.apply_current_preferences(update_speed);
        }
        self.refresh_active_panel();
    }

    fn handle_set_download_rule(&mut self, subscription_id: &str, mode_str: &str, count: f64) {
        if subscription_id.is_empty() {
            return;
        }
        let mode = match mode_str {
            "onEntry" => DownloadMode::OnEntry,
            "allNew" => DownloadMode::AllNew,
            _ => DownloadMode::Never,
        };
        let device_id = self.ensure_device_id();
        self.record_changes(vec![Change::SetDownloadRule {
            rule: DownloadRule {
                subscription_id: subscription_id.to_owned(),
                device_id,
                mode,
                keep_at_most: (count > 0.0).then_some(count as i64),
                since: None,
            },
        }]);
        self.refresh_active_panel();
    }

    // ========================================================================
    // Live MCP Automation Executor (All 16 Tools)
    // ========================================================================

    fn handle_automation(&mut self, tool: &str, args: &Value) -> Result<Value, String> {
        let Some(db) = self.db.as_ref() else {
            return Err("Open PodList and choose a Library first.".into());
        };
        let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
        let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(100) as usize;
        let now = now_millis();

        match tool {
            "list_views" => {
                let total = self.state.views.len();
                let mut rows = Vec::new();
                for view in self.state.views.iter().skip(offset).take(limit) {
                    let q = ViewQueryInput {
                        filter: view.filter.clone(),
                        sort: view.sort,
                        limit: view.limit,
                    };
                    let count = db.query_view_count(&q, now, true).unwrap_or(0);
                    rows.push(json!({
                        "id": view.id,
                        "name": view.name,
                        "count": count
                    }));
                }
                Ok(mcp_page(rows, total, offset, limit, "views"))
            }
            "list_playlists" => {
                let total = self.state.playlists.len();
                let rows: Vec<Value> = self
                    .state
                    .playlists
                    .iter()
                    .skip(offset)
                    .take(limit)
                    .map(|p| {
                        json!({
                            "id": p.id,
                            "name": p.name,
                            "count": p.entries.len(),
                            "active": p.id == self.state.active_playlist_id
                        })
                    })
                    .collect();
                Ok(mcp_page(rows, total, offset, limit, "playlists"))
            }
            "list_episodes" | "search_episodes" => {
                let (query, playlist_id) = if tool == "search_episodes" {
                    let text = args
                        .get("text")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned();
                    (EpisodeListQuery::Search { query: text }, None)
                } else {
                    let view_id = args.get("view_id").and_then(Value::as_str);
                    let pl_id = args.get("playlist_id").and_then(Value::as_str);
                    match (view_id, pl_id) {
                        (Some(vid), None) => {
                            let Some(view) = self.state.views.iter().find(|v| v.id == vid) else {
                                return Err("View unavailable. List Views again.".into());
                            };
                            (
                                EpisodeListQuery::View {
                                    view: view.clone(),
                                    now,
                                    search: None,
                                },
                                None,
                            )
                        }
                        (None, Some(pid)) => {
                            if !self.state.playlists.iter().any(|p| p.id == pid) {
                                return Err("Playlist unavailable. List Playlists again.".into());
                            }
                            (
                                EpisodeListQuery::Playlist {
                                    playlist_id: pid.to_owned(),
                                    search: None,
                                },
                                Some(pid),
                            )
                        }
                        _ => return Err("Supply exactly one of view_id or playlist_id.".into()),
                    }
                };

                let ids = db.list_episode_ids(&query).map_err(|e| e.to_string())?;
                let total = ids.len();
                let end = total.min(offset.saturating_add(limit));
                let slice = if offset < total {
                    &ids[offset..end]
                } else {
                    &[]
                };
                let summaries = db
                    .summaries_by_ids(slice, playlist_id)
                    .map_err(|e| e.to_string())?;
                let summaries = self.with_local_facts(summaries, None);
                let rows: Vec<Value> = summaries
                    .into_iter()
                    .map(|(r, unknown)| {
                        let mut row = json!({
                            "id": r.id,
                            "title": r.title,
                            "podcast": r.podcast,
                            "position": r.entry_position.map(|p| json!(p)).unwrap_or(Value::Null),
                            "starred": r.starred,
                            "played": r.played
                        });
                        // Said only when it applies: until the first sync finishes.
                        if unknown.played {
                            row["played_unknown"] = json!(true);
                        }
                        if unknown.starred {
                            row["starred_unknown"] = json!(true);
                        }
                        row
                    })
                    .collect();
                Ok(mcp_page(rows, total, offset, limit, "episodes"))
            }
            "now_playing" => Ok(self.mcp_now_playing()),
            "skip_back" | "skip_forward" | "seek" | "set_speed" if self.only_watches() => {
                let name = self.shown_player().elsewhere.name;
                Err(format!(
                    "This Episode is on {name}. Play moves it here. To work {name} itself, choose Control in PodList."
                ))
            }
            "play" | "pause" => {
                self.set_playing(tool == "play");
                Ok(self.mcp_now_playing())
            }
            "toggle" | "skip_back" | "skip_forward" => {
                self.handle_media_control(match tool {
                    "toggle" => MediaControlAction::Toggle,
                    "skip_back" => MediaControlAction::Skip(-15.0),
                    _ => MediaControlAction::Skip(30.0),
                });
                Ok(self.mcp_now_playing())
            }
            "play_in_playlist" => {
                let ep_id = args.get("episode_id").and_then(Value::as_str).unwrap_or("");
                let pl_id = args
                    .get("playlist_id")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let Some(pl) = self.state.playlists.iter().find(|p| p.id == pl_id) else {
                    return Err("Playlist unavailable. List Playlists again.".into());
                };
                if !pl.entries.iter().any(|e| e.episode_id == ep_id) {
                    return Err("The Episode is not in that Playlist.".into());
                }
                self.start_play(ep_id, pl_id, PlayOrder::Keep, false);
                Ok(json!({
                    "playlist_id": pl_id,
                    "episode_ids": [ep_id],
                    "undo": "Play episode"
                }))
            }
            "play_episode" | "add_episodes" | "add_current" => {
                let ids: Vec<String> = if tool == "play_episode" {
                    vec![
                        args.get("episode_id")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned(),
                    ]
                } else if tool == "add_current" {
                    let (current, _) = self.shown_entry();
                    if current.is_empty() {
                        return Err("There is no current Episode.".into());
                    }
                    vec![current]
                } else {
                    args.get("episode_ids")
                        .and_then(Value::as_array)
                        .map(|arr| {
                            arr.iter()
                                .filter_map(Value::as_str)
                                .map(str::to_owned)
                                .collect()
                        })
                        .unwrap_or_default()
                };

                for id in &ids {
                    if !db.contains_episode(id).unwrap_or(false) {
                        return Err(
                            "An Episode is unavailable. Search or list Episodes again.".into()
                        );
                    }
                }
                let target_pl = args
                    .get("playlist_id")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .unwrap_or_else(|| self.state.active_playlist_id.clone());
                let Some(pl) = self.state.playlists.iter().find(|p| p.id == target_pl) else {
                    return Err("Playlist unavailable. List Playlists again.".into());
                };

                if tool == "play_episode" {
                    self.start_play(&ids[0], &target_pl, PlayOrder::PlayNow, false);
                } else {
                    let placement = if args.get("placement").and_then(Value::as_str) == Some("next")
                    {
                        Placement::Next
                    } else {
                        Placement::Last
                    };
                    let changes = add_many_changes(&ids, pl, placement);
                    let inv = undo_add_changes(pl, &ids);
                    self.record_changes(changes);
                    self.record_step("Add Episodes".into(), inv);
                    self.emit_library();
                }

                Ok(json!({
                    "playlist_id": target_pl,
                    "episode_ids": ids,
                    "undo": if tool == "play_episode" { "Play Now" } else { "Add Episodes" }
                }))
            }
            "set_starred" | "set_played" => {
                let ids: Vec<String> = args
                    .get("episode_ids")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                for id in &ids {
                    if !db.contains_episode(id).unwrap_or(false) {
                        return Err(
                            "An Episode is unavailable. Search or list Episodes again.".into()
                        );
                    }
                }
                let changes: Vec<Change> = if tool == "set_starred" {
                    let starred = args
                        .get("starred")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    ids.iter()
                        .map(|id| Change::SetStar {
                            episode_id: id.clone(),
                            starred,
                        })
                        .collect()
                } else {
                    let played = args.get("played").and_then(Value::as_bool).unwrap_or(false);
                    ids.iter()
                        .map(|id| {
                            if played {
                                Change::MarkPlayed {
                                    episode_id: id.clone(),
                                    source: PlayedSource::User {},
                                }
                            } else {
                                Change::MarkUnplayed {
                                    episode_id: id.clone(),
                                }
                            }
                        })
                        .collect()
                };
                let inv = self.batch_inverse(&changes, now);
                self.record_changes(changes);
                self.record_step(tool.to_owned(), inv);
                self.emit_library();
                Ok(json!({
                    "episode_ids": ids,
                    "undo": tool
                }))
            }
            // CLI-only tools. The caller has checked the listener.
            "set_speed" => {
                let speed = args.get("speed").and_then(Value::as_f64).unwrap_or(1.0);
                self.press_speed(speed, across::SpeedFor::WhatPlays, false);
                Ok(self.cli_now_playing())
            }
            "seek" => {
                if !self.active_track_loaded && !self.controls_another() {
                    return Err("The Active Playlist has no current Episode.".into());
                }
                let position = args.get("position").and_then(Value::as_f64);
                match (position, args.get("offset").and_then(Value::as_f64)) {
                    (Some(position), None) => self.press_place(position, false),
                    (None, Some(seconds)) => self.press(PlayingButton::Skip { seconds }, false),
                    _ => return Err("Supply exactly one of position or offset.".into()),
                }
                Ok(self.cli_now_playing())
            }
            "undo" | "redo" => {
                let redo = tool == "redo";
                let step = if redo {
                    self.history.redo_step()
                } else {
                    self.history.undo_step()
                };
                let Some(title) = step.map(|s| s.title.clone()) else {
                    return Err(format!("Nothing to {tool}."));
                };
                let (past, future) = self.history.depth();
                self.handle_undo(redo);
                let reversed = match redo {
                    true => (past + 1, future - 1),
                    false => (past - 1, future + 1),
                };
                if self.history.depth() != reversed {
                    return Err(format!("Could not {tool} {title}. Check PodList."));
                }
                Ok(json!({ "reversed": tool, "title": title }))
            }
            _ => Err("Unknown action.".into()),
        }
    }

    /// `now_playing` with the speed, for the CLI's playback tools.
    fn cli_now_playing(&self) -> Value {
        let mut value = self.mcp_now_playing();
        value["speed"] = json!(self.shown_player().speed);
        value
    }

    fn mcp_now_playing(&self) -> Value {
        let active_name = self
            .state
            .playlists
            .iter()
            .find(|p| p.id == self.state.active_playlist_id)
            .map(|p| Value::String(p.name.clone()))
            .unwrap_or(Value::Null);
        let player = self.shown_player();
        let has_track = !player.id.is_empty();
        let mut value = json!({
            "episode_id": if has_track { json!(player.id) } else { Value::Null },
            "title": if has_track { json!(player.title) } else { Value::Null },
            "podcast": if has_track { json!(player.podcast) } else { Value::Null },
            "position": if has_track { json!(player.position) } else { Value::Null },
            "position_approximate": has_track && player.position_approximate,
            "playing": player.playing,
            "active_playlist": {
                "id": self.state.active_playlist_id,
                "name": active_name
            }
        });
        // Said only when it applies.
        let elsewhere = player.elsewhere;
        if elsewhere.is_shown() {
            value["playing_on"] = json!(elsewhere.name);
            value["controlling"] = json!(elsewhere.controlling);
        }
        if elsewhere.moving {
            value["moving_here"] = json!(true);
        }
        value
    }
}

// ============================================================================
// Helpers
// ============================================================================

/// The player's Chapters, each with its own artwork URL when it has one.
/// An edit of an Undo step with the time to record it at. An Entry the step has just put
/// back takes its Position, which the time of the original edit would be too old for. So
/// does one that was `rewound` and listened to since.
/// The extension of the audio's address, which says what its format may be.
fn format_hint(url: &str) -> Option<String> {
    url.split('?')
        .next()
        .and_then(|s| s.rsplit('.').next())
        .filter(|ext| ext.len() <= 5 && ext.chars().all(|c| c.is_ascii_alphanumeric()))
        .map(str::to_owned)
}

fn dated(
    mut change: Change,
    at: Option<i64>,
    state: &State,
    rewound: bool,
    now: i64,
) -> (Change, i64) {
    if let Change::ReportPosition {
        playlist_id,
        episode_id,
        listened_at,
        ..
    } = &mut change
    {
        let playlist = state.playlists.iter().find(|p| p.id == *playlist_id);
        let entry = playlist.and_then(|p| p.entries.iter().find(|e| e.episode_id == *episode_id));
        if rewound || entry.is_some_and(|e| e.position_at == now) {
            *listened_at = now.max(*listened_at);
        }
    }
    (change, at.unwrap_or(now))
}

fn ui_chapters(chapters: &[crate::domain::types::Chapter]) -> Vec<UiChapter> {
    chapters
        .iter()
        .map(|c| UiChapter {
            title: c.title.clone(),
            start: c.start,
            art: c
                .artwork
                .as_ref()
                .map(|a| a.url.clone())
                .unwrap_or_default(),
        })
        .collect()
}

/// `Player.sleep_mode` and `Player.sleep_left` for a sleep timer mode.
fn sleep_fields(mode: Option<SleepMode>) -> (&'static str, f64) {
    match mode {
        None => ("", 0.0),
        Some(SleepMode::AfterSeconds(left)) => ("timer", left.max(0.0)),
        Some(SleepMode::ChapterEnd) => ("chapter", 0.0),
        Some(SleepMode::EpisodeEnd) => ("episode", 0.0),
    }
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn local_day_string(ms: i64) -> String {
    let ts = jiff::Timestamp::from_millisecond(ms).unwrap_or(jiff::Timestamp::UNIX_EPOCH);
    let zdt = ts.to_zoned(jiff::tz::TimeZone::system());
    listening::format_date(zdt.date())
}

fn device_display_name() -> String {
    if cfg!(target_os = "macos") {
        "PodList Desktop (macOS)".into()
    } else if cfg!(target_os = "windows") {
        "PodList Desktop (Windows)".into()
    } else {
        "PodList Desktop (Linux)".into()
    }
}

/// The `podlist` command beside this app. Installed Windows and Linux builds
/// name the app `podlist-gpui` and the command `podlist`. Portable folders and
/// Mac bundles keep the app as `podlist` beside `podlist-cli`.
fn cli_command_path() -> String {
    let exe = std::env::current_exe().ok();
    let name = if exe
        .as_ref()
        .and_then(|p| p.file_stem())
        .is_some_and(|s| s == "podlist-gpui")
    {
        "podlist"
    } else {
        "podlist-cli"
    };
    let name = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    exe.and_then(|p| p.parent().map(|d| d.join(&name)))
        .map(|p| p.display().to_string())
        .unwrap_or(name)
}

fn mcp_binary_name() -> &'static str {
    if cfg!(windows) {
        "podlist-mcp.exe"
    } else {
        "podlist-mcp"
    }
}

fn format_date_ms(ms: i64) -> String {
    if ms <= 0 {
        return String::new();
    }
    let Ok(ts) = jiff::Timestamp::from_millisecond(ms) else {
        return String::new();
    };
    let zdt = ts.to_zoned(jiff::tz::TimeZone::system());
    let months = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let month = months
        .get((zdt.month() as usize).saturating_sub(1))
        .copied()
        .unwrap_or("");
    format!("{month} {}, {}", zdt.day(), zdt.year())
}

fn mcp_page(values: Vec<Value>, total: usize, offset: usize, limit: usize, key: &str) -> Value {
    let mut map = serde_json::Map::new();
    map.insert(key.to_owned(), Value::Array(values));
    map.insert("total".into(), json!(total));
    map.insert("offset".into(), json!(offset));
    map.insert(
        "has_more".into(),
        json!(offset.saturating_add(limit) < total),
    );
    Value::Object(map)
}

#[cfg(test)]
mod player_tests {
    use super::*;
    use crate::domain::types::{Artwork, Chapter};

    #[test]
    fn player_chapters_carry_their_own_artwork() {
        let chapters = [
            Chapter {
                start: 0.0,
                title: "Intro".into(),
                artwork: Some(Artwork {
                    url: "https://example.org/intro.jpg".into(),
                }),
                url: None,
            },
            Chapter {
                start: 60.0,
                title: "Talk".into(),
                artwork: None,
                url: None,
            },
        ];
        let ui = ui_chapters(&chapters);
        assert_eq!(ui[0].art, "https://example.org/intro.jpg");
        assert_eq!(ui[1].art, "");
        assert_eq!((ui[1].title.as_str(), ui[1].start), ("Talk", 60.0));
    }

    #[test]
    fn sleep_modes_read_as_player_fields() {
        assert_eq!(sleep_fields(None), ("", 0.0));
        assert_eq!(
            sleep_fields(Some(SleepMode::AfterSeconds(90.0))),
            ("timer", 90.0)
        );
        assert_eq!(sleep_fields(Some(SleepMode::ChapterEnd)), ("chapter", 0.0));
        assert_eq!(sleep_fields(Some(SleepMode::EpisodeEnd)), ("episode", 0.0));
    }
}
