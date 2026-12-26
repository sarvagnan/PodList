//! The open Library's streamed audio: what plays now, and the start of the next Entry
//! fetched ahead of its turn.
//!
//! Every Library gets its own [`StreamCache`] in its own directory. Closing the
//! Library ends its streams and deletes their audio, so nothing fetched with one
//! server's credential is ever read by another Library.

use super::SessionActor;
use crate::domain::stream_policy::{
    PrefetchDecision, PrefetchFacts, SleepStop, can_prefetch, prefetch_decision,
};
use crate::playback::AudioInput;
use crate::playback::stream::{Prefetched, StreamCache, StreamControl, StreamRequest};
use crate::storage::EpisodeDetail;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const DIRECTORY: &str = "streams";

#[derive(Default)]
pub(super) struct Streams {
    cache: Option<StreamCache>,
    playing: Option<Playing>,
    prefetch: Option<Prefetch>,
    /// The connection is known to be free to use. False until the shell reports it,
    /// and on a system that can't tell, so an unknown cost counts as metered.
    unmetered: bool,
    /// The listener turned lookahead off on this computer.
    lookahead_off: bool,
}

/// The loaded Episode's audio.
struct Playing {
    episode_id: String,
    /// None for a Download, all of which is here.
    control: Option<StreamControl>,
    /// Its Podcast's own Skip Outro.
    skip_outro: Option<f64>,
}

struct Prefetch {
    target: Target,
    cancelled: Arc<AtomicBool>,
    /// Finished or given up. Kept so the same audio isn't asked for again.
    ended: bool,
}

/// What the next Entry would play, and from where.
struct Target {
    episode_id: String,
    request: StreamRequest,
    start: f64,
    duration: Option<f64>,
}

impl Target {
    fn same(&self, other: &Self) -> bool {
        self.episode_id == other.episode_id
            && self.start == other.start
            && self.request.same_audio(&other.request)
    }
}

impl SessionActor {
    pub(super) fn open_streams(&mut self, library: &Path) {
        self.streams.cache = Some(StreamCache::new(library.join(DIRECTORY)));
    }

    /// Before another Library opens, or on quitting.
    pub(super) fn close_streams(&mut self) {
        self.stop_streams();
        if let Some(cache) = self.streams.cache.take() {
            cache.close();
        }
    }

    /// The next load won't wait behind a host that the old stream waits for.
    fn stop_streams(&mut self) {
        self.cancel_prefetch();
        if let Some(control) = self.streams.playing.take().and_then(|p| p.control) {
            control.cancel();
        }
    }

    /// The loaded Episode's audio comes from its host.
    pub(super) fn is_streaming(&self, episode_id: &str) -> bool {
        let playing = self.streams.playing.as_ref();
        playing.is_some_and(|p| p.episode_id == episode_id && p.control.is_some())
    }

    /// The engine plays a Download instead. What the next Entry fetches goes on.
    pub(super) fn end_playing_stream(&mut self) {
        let playing = self.streams.playing.as_mut();
        if let Some(control) = playing.and_then(|p| p.control.take()) {
            control.cancel();
        }
    }

    /// `networkCost` from the shell: "metered", "unmetered" or "unknown". Only the
    /// prefetch depends on it. Playback and Downloads were asked for.
    pub(super) fn set_network_cost(&mut self, cost: &str) {
        self.streams.unmetered = cost == "unmetered";
    }

    /// `lookahead` from the shell, which keeps the choice.
    pub(super) fn set_lookahead(&mut self, on: bool) {
        self.streams.lookahead_off = !on;
    }

    fn cancel_prefetch(&mut self) {
        if let Some(prefetch) = self.streams.prefetch.take() {
            prefetch.cancelled.store(true, Ordering::Release);
        }
    }

    /// The credential, for audio on the Library's own server and nowhere else.
    fn audio_bearer(&self, remote_url: &str) -> Option<String> {
        let server = self.server.as_ref()?;
        let audio = url::Url::parse(remote_url).ok()?;
        let own = server.url();
        (audio.scheme() == own.scheme()
            && audio.host_str() == own.host_str()
            && audio.port_or_known_default() == own.port_or_known_default())
        .then(|| self.access.bearer_header(server.origin()))?
    }

    /// `input` for a load that is about to be sent. Ends the stream it replaces.
    pub(super) fn begin_stream(&mut self, episode_id: &str, input: AudioInput) -> AudioInput {
        self.stop_streams();
        let stored = self.stored_detail(episode_id);
        let input = match input {
            AudioInput::RemoteUrl { url, hint, .. } => {
                match self.stream_request(&url, stored.as_ref()) {
                    Some(request) => AudioInput::Stream { request, hint },
                    None => AudioInput::RemoteUrl {
                        bearer: self.audio_bearer(&url),
                        url,
                        hint,
                    },
                }
            }
            input => input,
        };
        self.streams.playing = Some(Playing {
            episode_id: episode_id.to_owned(),
            control: match &input {
                AudioInput::Stream { request, .. } => Some(request.control()),
                _ => None,
            },
            skip_outro: stored.and_then(|d| d.playback_settings.skip_outro),
        });
        input
    }

    /// None without a cache.
    fn stream_request(&self, url: &str, stored: Option<&EpisodeDetail>) -> Option<StreamRequest> {
        Some(StreamRequest::new(
            url.to_owned(),
            self.audio_bearer(url),
            stored.and_then(|d| d.episode.audio_updated_at),
            self.streams.cache.clone()?,
        ))
    }

    /// Fetches the audio around a place that may be played soon, whatever the connection
    /// costs, because a person asked for it. Then tells `done` whether it can be played.
    pub(super) fn get_ready(
        &self,
        episode_id: &str,
        url: &str,
        start: f64,
        duration: Option<f64>,
        cancelled: Arc<AtomicBool>,
        done: impl FnOnce(&mut SessionActor, bool) + Send + 'static,
    ) {
        let request = self.stream_request(url, self.stored_detail(episode_id).as_ref());
        self.spawn_task(
            "podlist-get-ready",
            move || {
                request.is_none_or(|request| {
                    // Some hosts can't give a part of a file. It is fetched when it plays.
                    request.prefetch(start, duration, &cancelled) == Prefetched::Done
                        || request.answers()
                })
            },
            done,
        );
    }

    fn stored_detail(&self, episode_id: &str) -> Option<EpisodeDetail> {
        self.db.as_ref()?.episode_detail(episode_id).ok().flatten()
    }

    /// Start, keep or cancel the prefetch after anything that may have changed what
    /// plays next. Never touches the disk or the network on this thread, beyond one
    /// indexed read of the next Episode near the end of the playing one.
    pub(super) fn refresh_streams(&mut self) {
        if !self.active_track_loaded {
            self.stop_streams();
            return;
        }
        // Before the decision, which lets a running fetch finish while paused.
        if self.streams.lookahead_off || !self.streams.unmetered {
            return self.cancel_prefetch();
        }
        let decision = self
            .prefetch_facts()
            .map_or(PrefetchDecision::Cancel, |facts| prefetch_decision(&facts));
        match decision {
            PrefetchDecision::Cancel => return self.cancel_prefetch(),
            // Nothing is running that a change could make useless.
            PrefetchDecision::Wait if self.streams.prefetch.as_ref().is_none_or(|p| p.ended) => {
                return;
            }
            _ => {}
        }
        let next = self.prefetch_target();
        if let (Some(running), Some(next)) = (&self.streams.prefetch, &next)
            && running.target.same(next)
        {
            return;
        }
        self.cancel_prefetch();
        if decision == PrefetchDecision::Fetch
            && let Some(next) = next
        {
            self.start_prefetch(next);
        }
    }

    fn prefetch_facts(&self) -> Option<PrefetchFacts> {
        let playing = self.streams.playing.as_ref()?;
        let player = &self.player;
        if playing.episode_id != player.id {
            return None;
        }
        let duration = Some(player.duration).filter(|&duration| duration > 0.0);
        let (buffered_to, waiting) = match &playing.control {
            None => (f64::INFINITY, false),
            Some(control) => match control.loaded() {
                // Not opened yet, or the engine gave up on it.
                None => (0.0, player.playing),
                Some(loaded) => {
                    let share = loaded.ahead as f64 / loaded.total.max(1) as f64;
                    let ahead = duration.map_or(0.0, |duration| share * duration);
                    (player.position + ahead, loaded.waiting)
                }
            },
        };
        Some(PrefetchFacts {
            position: player.position,
            duration,
            buffered_to,
            speed: player.speed,
            skip_outro: playing
                .skip_outro
                .unwrap_or(self.state.playback_settings.skip_outro),
            playing: player.playing && player.error.is_empty(),
            buffering: player.buffering || waiting,
            metered: !self.streams.unmetered,
            sleep: match (player.sleep, player.sleep_mode.as_str()) {
                (false, _) => None,
                (true, "timer") => Some(SleepStop::After(player.sleep_left)),
                (true, _) => Some(SleepStop::BeforeNextEpisode),
            },
        })
    }

    /// The Entry that the end of the playing one leads to, by the rule its end uses.
    fn next_entry(&self) -> Option<&crate::domain::types::Entry> {
        let playlist = self
            .state
            .playlists
            .iter()
            .find(|p| p.id == self.player.key)?;
        let cursor = playlist.cursor.as_deref()?;
        let place = playlist
            .entries
            .iter()
            .position(|e| e.episode_id == cursor)?;
        // The Cursor has moved on already once the playing Entry counts as Played.
        let place = place + usize::from(cursor == self.player.id);
        playlist
            .entries
            .get(place)
            .filter(|entry| entry.episode_id != self.player.id)
    }

    /// None when nothing comes next or its audio is already on this device.
    fn prefetch_target(&self) -> Option<Target> {
        let entry = self.next_entry()?;
        let id = &entry.episode_id;
        if self
            .downloads
            .as_ref()
            .is_some_and(|files| files.exists(id))
        {
            return None;
        }
        let detail = self.stored_detail(id)?;
        let url = detail.episode.audio_url;
        if !can_prefetch(&url) {
            return None;
        }
        let start = if entry.position > 1.0 {
            entry.position
        } else {
            detail
                .playback_settings
                .skip_intro
                .unwrap_or(self.state.playback_settings.skip_intro)
                .max(0.0)
        };
        Some(Target {
            episode_id: id.clone(),
            request: StreamRequest::new(
                url.clone(),
                self.audio_bearer(&url),
                detail.episode.audio_updated_at,
                self.streams.cache.clone()?,
            ),
            start,
            duration: detail.episode.duration,
        })
    }

    fn start_prefetch(&mut self, target: Target) {
        let cancelled = Arc::new(AtomicBool::new(false));
        let (request, start, duration) = (target.request.clone(), target.start, target.duration);
        self.streams.prefetch = Some(Prefetch {
            target,
            cancelled: cancelled.clone(),
            ended: false,
        });
        let stop = cancelled.clone();
        self.spawn_task(
            "podlist-prefetch",
            move || request.prefetch(start, duration, &stop),
            move |actor, outcome| {
                let streams = &mut actor.streams;
                let Some(prefetch) = streams.prefetch.as_mut() else {
                    return;
                };
                if !Arc::ptr_eq(&prefetch.cancelled, &cancelled) {
                    return;
                }
                if outcome == Prefetched::Yielded {
                    // The next time there is audio to spare it goes on where it stopped.
                    streams.prefetch = None;
                } else {
                    prefetch.ended = true;
                }
            },
        );
    }
}
