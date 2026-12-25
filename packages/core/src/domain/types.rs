//! Core wire-compatible PodList domain types (protocol v13).

use super::play_choices::PlayChoices;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const DEFAULT_PLAYLIST_ID: &str = "default";
pub const HISTORY_LIMIT: usize = 500;
pub const DEFAULT_TRASH_DAYS: i64 = 30;
pub const DEFAULT_FEED_REFRESH_MINUTES: i64 = 30;
pub const DEFAULT_PLAYED_THRESHOLD: f64 = 30.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Placement {
    Now,
    Next,
    Last,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrimSilence {
    Off,
    Gentle,
    Balanced,
    Aggressive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EnhanceSpeech {
    Off,
    Light,
    Strong,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioChoices {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trim_silence: Option<TrimSilence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normalize_volume: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enhance_speech: Option<EnhanceSpeech>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mono_audio: Option<bool>,
}

impl AudioChoices {
    pub fn is_empty(&self) -> bool {
        self.trim_silence.is_none()
            && self.normalize_volume.is_none()
            && self.enhance_speech.is_none()
            && self.mono_audio.is_none()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioSettings {
    #[serde(default)]
    pub defaults: AudioChoices,
    #[serde(default)]
    pub subscriptions: BTreeMap<String, AudioChoices>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedAudioSettings {
    pub trim_silence: TrimSilence,
    pub normalize_volume: bool,
    pub enhance_speech: EnhanceSpeech,
    pub mono_audio: bool,
    pub volume_boost: bool,
}

impl Default for ResolvedAudioSettings {
    fn default() -> Self {
        Self {
            trim_silence: TrimSilence::Off,
            normalize_volume: false,
            enhance_speech: EnhanceSpeech::Off,
            mono_audio: false,
            volume_boost: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackSettings {
    pub speed: f64,
    pub skip_intro: f64,
    pub skip_outro: f64,
    pub volume_boost: bool,
}

impl Default for PlaybackSettings {
    fn default() -> Self {
        Self {
            speed: 1.0,
            skip_intro: 0.0,
            skip_outro: 0.0,
            volume_boost: false,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackSettingsOverride {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skip_intro: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skip_outro: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume_boost: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Artwork {
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chapter {
    pub start: f64,
    pub title: String,
    pub artwork: Option<Artwork>,
    pub url: Option<String>,
}

fn deserialize_optional_nullable<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Ok(Some(Option::deserialize(deserializer)?))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Subscription {
    pub id: String,
    pub feed_url: String,
    /// `None` = omitted (preserve existing on upsert), `Some(None)` = explicit null (clear),
    /// `Some(Some(url))` = set publisher website URL.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_nullable"
    )]
    pub website_url: Option<Option<String>>,
    pub title: String,
    pub author: Option<String>,
    pub description: Option<String>,
    pub artwork: Option<Artwork>,
    pub subscribed_at: i64,
    pub unsubscribed_at: Option<i64>,
    pub played_threshold: Option<f64>,
    #[serde(default)]
    pub playback_settings: PlaybackSettingsOverride,
}

impl Subscription {
    pub fn website_url_str(&self) -> Option<&str> {
        self.website_url.as_ref().and_then(|o| o.as_deref())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Episode {
    pub id: String,
    pub subscription_id: String,
    pub guid: String,
    pub title: String,
    pub description: String,
    pub published: i64,
    pub duration: Option<f64>,
    pub audio_url: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_nullable"
    )]
    pub website_url: Option<Option<String>>,
    pub artwork: Option<Artwork>,
    #[serde(default)]
    pub chapters: Vec<Chapter>,
    pub audio_updated_at: Option<i64>,
}

impl Episode {
    pub fn website_url_str(&self) -> Option<&str> {
        self.website_url.as_ref().and_then(|o| o.as_deref())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "_tag")]
pub enum PlayedSource {
    Playback {
        #[serde(rename = "playlistId")]
        playlist_id: String,
    },
    User {},
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Played {
    pub at: i64,
    pub source: PlayedSource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EpisodeState {
    pub episode_id: String,
    pub played: Option<Played>,
    pub starred: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub episode_id: String,
    pub position: f64,
    pub position_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItem {
    pub episode_id: String,
    pub finished_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub followed_by: Option<Option<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelinePoint {
    pub at: i64,
    pub episode_id: String,
    pub position: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlaylistEditKind {
    Added,
    Moved,
    Removed,
    MarkedPlayed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistEdit {
    pub at: i64,
    pub kind: PlaylistEditKind,
    pub episode_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub clear_on_played: bool,
    #[serde(default)]
    pub entries: Vec<Entry>,
    pub cursor: Option<String>,
    #[serde(default)]
    pub history: Vec<HistoryItem>,
    #[serde(default)]
    pub timeline: Vec<TimelinePoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edits: Option<Vec<PlaylistEdit>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrashedPlaylist {
    pub playlist: Playlist,
    pub deleted_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeviceKind {
    Pwa,
    Desktop,
    Android,
    Web,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    pub kind: DeviceKind,
    pub registered_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DownloadMode {
    Never,
    OnEntry,
    AllNew,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadRule {
    pub subscription_id: String,
    pub device_id: String,
    pub mode: DownloadMode,
    pub keep_at_most: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "_tag")]
pub enum PublishedFilter {
    LastDays { days: i64 },
    Between { from: Option<i64>, to: Option<i64> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PodcastFilterMode {
    Include,
    Exclude,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PodcastFilter {
    pub mode: PodcastFilterMode,
    pub subscription_ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlayedFilter {
    Unplayed,
    InProgress,
    Played,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewFilter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published: Option<PublishedFilter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub podcasts: Option<PodcastFilter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub played: Option<PlayedFilter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starred: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_in_any_playlist: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_duration: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_duration: Option<f64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ViewSort {
    #[default]
    PublishedDesc,
    PublishedAsc,
    DurationAsc,
    DurationDesc,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub id: String,
    pub name: String,
    pub filter: ViewFilter,
    pub sort: ViewSort,
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListeningAmount {
    pub day: String,
    pub subscription_id: String,
    pub seconds: f64,
}

pub type ListeningLog = BTreeMap<String, BTreeMap<String, f64>>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub playlists: Vec<Playlist>,
    pub active_playlist_id: String,
    pub episode_states: BTreeMap<String, EpisodeState>,
    pub views: Vec<View>,
    pub download_rules: Vec<DownloadRule>,
    pub playback_settings: PlaybackSettings,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_settings: Option<AudioSettings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub play_choices: Option<PlayChoices>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trash: Option<Vec<TrashedPlaylist>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trash_days: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listening_log: Option<ListeningLog>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feed_refresh_minutes: Option<i64>,
}

impl Default for State {
    fn default() -> Self {
        Self::initial(PlaybackSettings::default())
    }
}

impl State {
    pub fn initial(playback_settings: PlaybackSettings) -> Self {
        Self {
            playlists: vec![Playlist {
                id: DEFAULT_PLAYLIST_ID.into(),
                name: "Default".into(),
                is_default: true,
                clear_on_played: true,
                entries: Vec::new(),
                cursor: None,
                history: Vec::new(),
                timeline: Vec::new(),
                edits: None,
            }],
            active_playlist_id: DEFAULT_PLAYLIST_ID.into(),
            episode_states: BTreeMap::new(),
            views: Vec::new(),
            download_rules: Vec::new(),
            playback_settings,
            audio_settings: None,
            play_choices: None,
            trash: None,
            trash_days: None,
            listening_log: None,
            feed_refresh_minutes: None,
        }
    }

    pub fn trash_slice(&self) -> &[TrashedPlaylist] {
        self.trash.as_deref().unwrap_or(&[])
    }

    pub fn trash_days_or_default(&self) -> i64 {
        self.trash_days.unwrap_or(DEFAULT_TRASH_DAYS)
    }

    pub fn feed_refresh_minutes_or_default(&self) -> i64 {
        self.feed_refresh_minutes
            .unwrap_or(DEFAULT_FEED_REFRESH_MINUTES)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag")]
pub enum Change {
    AddEntry {
        #[serde(rename = "playlistId")]
        playlist_id: String,
        #[serde(rename = "episodeId")]
        episode_id: String,
        placement: Placement,
    },
    MoveEntry {
        #[serde(rename = "playlistId")]
        playlist_id: String,
        #[serde(rename = "episodeId")]
        episode_id: String,
        after: Option<String>,
    },
    RemoveEntry {
        #[serde(rename = "playlistId")]
        playlist_id: String,
        #[serde(rename = "episodeId")]
        episode_id: String,
    },
    SetCursor {
        #[serde(rename = "playlistId")]
        playlist_id: String,
        #[serde(rename = "episodeId")]
        episode_id: Option<String>,
    },
    ReportPosition {
        #[serde(rename = "playlistId")]
        playlist_id: String,
        #[serde(rename = "episodeId")]
        episode_id: String,
        position: f64,
        #[serde(rename = "listenedAt")]
        listened_at: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        listening: Option<Vec<ListeningAmount>>,
    },
    RecordListening {
        amounts: Vec<ListeningAmount>,
    },
    MarkPlayed {
        #[serde(rename = "episodeId")]
        episode_id: String,
        source: PlayedSource,
    },
    MarkUnplayed {
        #[serde(rename = "episodeId")]
        episode_id: String,
    },
    MarkSubscriptionPlayed {
        #[serde(rename = "subscriptionId")]
        subscription_id: String,
    },
    SetStar {
        #[serde(rename = "episodeId")]
        episode_id: String,
        starred: bool,
    },
    CreatePlaylist {
        #[serde(rename = "playlistId")]
        playlist_id: String,
        name: String,
        #[serde(rename = "clearOnPlayed")]
        clear_on_played: bool,
    },
    RenamePlaylist {
        #[serde(rename = "playlistId")]
        playlist_id: String,
        name: String,
    },
    SetClearOnPlayed {
        #[serde(rename = "playlistId")]
        playlist_id: String,
        #[serde(rename = "clearOnPlayed")]
        clear_on_played: bool,
    },
    DeletePlaylist {
        #[serde(rename = "playlistId")]
        playlist_id: String,
    },
    PurgePlaylist {
        #[serde(rename = "playlistId")]
        playlist_id: String,
    },
    RestorePlaylist {
        #[serde(rename = "playlistId")]
        playlist_id: String,
    },
    SetTrashDays {
        days: i64,
    },
    SetFeedRefreshInterval {
        minutes: i64,
    },
    SetActivePlaylist {
        #[serde(rename = "playlistId")]
        playlist_id: String,
    },
    Rewind {
        #[serde(rename = "playlistId")]
        playlist_id: String,
        to: i64,
    },
    SaveView {
        view: View,
    },
    DeleteView {
        #[serde(rename = "viewId")]
        view_id: String,
    },
    SetDownloadRule {
        rule: DownloadRule,
    },
    SetAudioSettings {
        #[serde(rename = "subscriptionId")]
        subscription_id: Option<String>,
        settings: AudioChoices,
    },
    /// Sets the choices given. With `if_unset`, only those that nobody has chosen yet.
    SetPlayChoices {
        choices: PlayChoices,
        #[serde(rename = "ifUnset")]
        if_unset: bool,
    },
    SetPlaybackSettings {
        settings: PlaybackSettings,
    },
    SetSubscriptionOverrides {
        #[serde(rename = "subscriptionId")]
        subscription_id: String,
        #[serde(rename = "playbackSettings")]
        playback_settings: PlaybackSettingsOverride,
        #[serde(rename = "playedThreshold")]
        played_threshold: Option<f64>,
    },
}

impl Change {
    /// These changes need ordered replay to retain Playlist history on transfer.
    #[cfg(feature = "storage")]
    pub(crate) fn affects_playlist_history(&self) -> bool {
        matches!(
            self,
            Self::AddEntry { .. }
                | Self::MoveEntry { .. }
                | Self::RemoveEntry { .. }
                | Self::SetCursor { .. }
                | Self::ReportPosition { .. }
                | Self::MarkPlayed { .. }
                | Self::MarkUnplayed { .. }
                | Self::CreatePlaylist { .. }
                | Self::RenamePlaylist { .. }
                | Self::SetClearOnPlayed { .. }
                | Self::DeletePlaylist { .. }
                | Self::RestorePlaylist { .. }
                | Self::PurgePlaylist { .. }
                | Self::SetActivePlaylist { .. }
                | Self::Rewind { .. }
                | Self::SetTrashDays { .. }
        )
    }

    pub fn tag(&self) -> &'static str {
        match self {
            Self::AddEntry { .. } => "AddEntry",
            Self::MoveEntry { .. } => "MoveEntry",
            Self::RemoveEntry { .. } => "RemoveEntry",
            Self::SetCursor { .. } => "SetCursor",
            Self::ReportPosition { .. } => "ReportPosition",
            Self::RecordListening { .. } => "RecordListening",
            Self::MarkPlayed { .. } => "MarkPlayed",
            Self::MarkUnplayed { .. } => "MarkUnplayed",
            Self::MarkSubscriptionPlayed { .. } => "MarkSubscriptionPlayed",
            Self::SetStar { .. } => "SetStar",
            Self::CreatePlaylist { .. } => "CreatePlaylist",
            Self::RenamePlaylist { .. } => "RenamePlaylist",
            Self::SetClearOnPlayed { .. } => "SetClearOnPlayed",
            Self::DeletePlaylist { .. } => "DeletePlaylist",
            Self::PurgePlaylist { .. } => "PurgePlaylist",
            Self::RestorePlaylist { .. } => "RestorePlaylist",
            Self::SetTrashDays { .. } => "SetTrashDays",
            Self::SetFeedRefreshInterval { .. } => "SetFeedRefreshInterval",
            Self::SetActivePlaylist { .. } => "SetActivePlaylist",
            Self::Rewind { .. } => "Rewind",
            Self::SaveView { .. } => "SaveView",
            Self::DeleteView { .. } => "DeleteView",
            Self::SetDownloadRule { .. } => "SetDownloadRule",
            Self::SetAudioSettings { .. } => "SetAudioSettings",
            Self::SetPlayChoices { .. } => "SetPlayChoices",
            Self::SetPlaybackSettings { .. } => "SetPlaybackSettings",
            Self::SetSubscriptionOverrides { .. } => "SetSubscriptionOverrides",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Operation {
    pub id: String,
    pub device_id: String,
    pub sequence: i64,
    pub recorded_at: i64,
    pub change: Change,
}
