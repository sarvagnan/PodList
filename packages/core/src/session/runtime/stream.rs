//! A Playlist can arrive before its Episodes. Fetch only the requested track
//! and leave the mirror and its cursor exclusively to catalogue sync.
use super::{HttpTransport, PlayOrder, SessionActor, SyncTransport};
use crate::domain::types::{Chapter, PlaybackSettingsOverride};
use crate::storage::EpisodeDetail;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PlaybackDetail {
    pub id: String,
    pub title: String,
    pub subscription_id: String,
    #[serde(rename = "podcast")]
    pub podcast_title: String,
    pub artwork_url: Option<String>,
    pub audio_url: String,
    pub description: String,
    pub duration: Option<f64>,
    pub chapters: Vec<Chapter>,
    #[serde(rename = "threshold")]
    pub played_threshold: Option<f64>,
    #[serde(rename = "override")]
    pub playback_settings: PlaybackSettingsOverride,
}

impl From<EpisodeDetail> for PlaybackDetail {
    fn from(detail: EpisodeDetail) -> Self {
        let e = detail.episode;
        Self {
            id: e.id,
            title: e.title,
            subscription_id: e.subscription_id,
            podcast_title: detail.podcast_title,
            artwork_url: e.artwork.map(|a| a.url).or(detail.podcast_artwork),
            audio_url: e.audio_url,
            description: e.description,
            duration: e.duration,
            chapters: e.chapters,
            played_threshold: detail.played_threshold,
            playback_settings: detail.playback_settings,
        }
    }
}

const PENDING: &str = "Could not stream this Episode while the Library is syncing. Try again.";

pub(super) fn fetch(transport: &impl SyncTransport, id: &str) -> Option<PlaybackDetail> {
    if matches!(id, "" | "." | "..") {
        return None;
    }
    let encoded = url::form_urlencoded::byte_serialize(id.as_bytes())
        .collect::<String>()
        .replace('+', "%20");
    let text = transport
        .request("GET", &format!("/api/reads/episodes/{encoded}"), None)
        .ok()?;
    let track: PlaybackDetail = serde_json::from_str(&text).ok()?;
    let url = url::Url::parse(&track.audio_url).ok()?;
    (track.id == id && matches!(url.scheme(), "https" | "http")).then_some(track)
}

impl SessionActor {
    pub(super) fn has_entry(&self, playlist: &str, episode: &str) -> bool {
        self.state
            .playlists
            .iter()
            .any(|p| p.id == playlist && p.entries.iter().any(|e| e.episode_id == episode))
    }

    /// What playing an Episode needs, from the replica or as the server last sent it.
    pub(super) fn playback_detail(&self, id: &str) -> Option<PlaybackDetail> {
        self.db
            .as_ref()
            .and_then(|db| db.episode_detail(id).ok().flatten())
            .map(PlaybackDetail::from)
            .or_else(|| self.browse.detail.clone().filter(|d| d.id == id))
    }

    fn ask_detail(
        &self,
        id: String,
        done: impl FnOnce(&mut SessionActor, Option<PlaybackDetail>) + Send + 'static,
    ) {
        let Some(addr) = self.server.clone() else {
            return;
        };
        let transport = HttpTransport::new(addr, self.access.clone());
        let episode = id.clone();
        self.spawn_task(
            "podlist-play-lookup",
            move || fetch(&transport, &episode),
            // spawn_task also rejects a response for a previous profile.
            move |actor, remote| {
                let detail = actor.playback_detail(&id).or(remote);
                done(actor, detail);
            },
        );
    }

    pub(super) fn stream_pending(&self, id: String, playlist: String, order: PlayOrder) {
        let request = self.play_request;
        let entry = self.has_entry(&playlist, &id);
        self.ask_detail(id.clone(), move |actor, track| {
            if request != actor.play_request || (entry && !actor.has_entry(&playlist, &id)) {
                return;
            }
            if let Some(track) = track {
                actor.browse.detail = Some(track.clone());
                actor.play_detail(track, playlist, order);
            } else {
                actor.emit_error(PENDING.into());
            }
        });
    }

    /// Resume the restored Episode once the server has described it.
    pub(super) fn resume_pending(&self, id: String) {
        let request = self.play_request;
        self.ask_detail(id, move |actor, track| {
            if request != actor.play_request {
                return;
            }
            if let Some(track) = track {
                actor.browse.detail = Some(track);
                actor.handle_toggle();
            } else {
                actor.emit_error(PENDING.into());
            }
        });
    }

    pub(super) fn describe_player_from_server(&self, id: String) {
        self.ask_detail(id, |actor, track| {
            if let Some(track) = track
                && track.id == actor.player.id
                && !actor.active_track_loaded
            {
                actor.browse.detail = Some(track.clone());
                actor.describe_player(track);
                actor.emit_player();
            }
        });
    }

    pub(super) fn download_pending(&self, id: String) {
        self.ask_detail(id.clone(), move |actor, track| match track {
            Some(track) => actor.start_download(&id, track),
            None => actor.emit_error("Could not download this Episode. Try again.".into()),
        });
    }
}
