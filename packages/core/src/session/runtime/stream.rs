//! A Playlist can arrive before its Episodes. Fetch only the requested track
//! and leave the mirror and its cursor exclusively to catalogue sync.
use super::{HttpTransport, SessionActor, SyncTransport};
use crate::domain::types::{Chapter, PlaybackSettingsOverride};
use crate::storage::EpisodeDetail;
use serde::Deserialize;

#[derive(Deserialize)]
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

fn fetch(transport: &impl SyncTransport, id: &str) -> Option<PlaybackDetail> {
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

    pub(super) fn stream_pending_entry(&self, id: String, playlist: String) {
        let Some(addr) = self.server.clone() else {
            return;
        };
        let transport = HttpTransport::new(addr, self.access.clone());
        let request = self.play_request;
        let episode = id.clone();
        self.spawn_task(
            "podlist-play-lookup",
            move || fetch(&transport, &episode),
            move |actor, remote| {
                // spawn_task also rejects a response for a previous profile.
                if request != actor.play_request || !actor.has_entry(&playlist, &id) {
                    return;
                }
                let local = actor
                    .db
                    .as_ref()
                    .and_then(|db| db.episode_detail(&id).ok().flatten());
                if let Some(track) = local.map(PlaybackDetail::from).or(remote) {
                    actor.play_detail(track, playlist);
                } else {
                    actor.emit_error(
                        "Could not stream this Episode while the Library is syncing. Try again."
                            .into(),
                    );
                }
            },
        );
    }
}
