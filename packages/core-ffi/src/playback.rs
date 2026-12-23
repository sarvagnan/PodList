//! The shared playback decisions for Media3 and AVPlayer.
//! [`playback_contract`](podlist_core::domain::playback_contract) says what a
//! transport and its adapter owe. The types here are its own under a `Core` name,
//! so a change there doesn't compile until it is repeated here.
//!
//! Sound, networking, the audio session and media controls stay in the host. So do
//! threads: send each input, and carry out each answer, from one serial place. The
//! lock only keeps two calls apart. It can't put them in the order they happened.

use podlist_core::domain::{playback_contract as contract, stream_policy};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub type CoreClockAnchor = contract::ClockAnchor;
pub type CoreTransportTime = contract::TransportTime;
pub type CoreLoadRequest = contract::LoadRequest;
pub type CoreSleepRequest = contract::SleepRequest;
pub type CoreFailureReason = contract::FailureReason;
pub type CoreStreamFailure = stream_policy::StreamFailure;
pub type CoreTransportEvent = contract::TransportEvent;
pub type CorePlaybackInput = contract::PlaybackInput;
pub type CorePlaybackEffect = contract::PlaybackEffect;
pub type CoreSleepStatus = contract::SleepStatus;
pub type CorePlaybackStatus = contract::PlaybackStatus;
pub type CorePrefetchInput = contract::PrefetchInput;
pub type CorePrefetchDecision = stream_policy::PrefetchDecision;

/// From `output` seconds of sound on, the source moves `rate` seconds for each.
#[uniffi::remote(Record)]
pub struct CoreClockAnchor {
    pub output: f64,
    pub source: f64,
    pub rate: f64,
}

/// A moment in the Episode, by whichever clock the transport has.
#[uniffi::remote(Enum)]
pub enum CoreTransportTime {
    /// Seconds into the Episode as published.
    Source { seconds: f64 },
    /// Seconds of sound played. A seek, a new speed or a trimmed pause is a new anchor.
    Output {
        seconds: f64,
        anchor: CoreClockAnchor,
    },
}

#[uniffi::remote(Record)]
pub struct CoreLoadRequest {
    pub episode_id: String,
    pub playlist_id: String,
    pub position: f64,
    pub speed: f64,
    /// The feed's duration, until the transport knows better.
    pub duration: Option<f64>,
    pub played_threshold: Option<f64>,
    pub play: bool,
}

#[uniffi::remote(Enum)]
pub enum CoreSleepRequest {
    /// Real time. It goes on into the next Episode.
    After {
        seconds: f64,
    },
    /// The end of the Chapter playing now, or of the one a seek lands in.
    ChapterEnd {
        starts: Vec<f64>,
    },
    EpisodeEnd,
}

#[uniffi::remote(Enum)]
pub enum CoreFailureReason {
    Network,
    /// The audio can't be read or decoded.
    Media,
    /// The output device or audio session.
    Output,
}

#[uniffi::remote(Enum)]
pub enum CoreStreamFailure {
    /// No usable response: refused, reset or timed out.
    Connection,
    /// The body ended before its promised length.
    Truncated,
    Status(u16),
}

#[uniffi::remote(Enum)]
pub enum CoreTransportEvent {
    /// Opening the audio, or waiting for more of it. Lasts until the next `State`.
    Buffering,
    /// Audio is open: sent when that happens, when `playing` changes, after a seek
    /// lands, and regularly while playing.
    State {
        position: CoreTransportTime,
        duration: Option<f64>,
        playing: bool,
    },
    /// A request for audio failed. A transport that retries by itself doesn't send this.
    Interrupted {
        failure: CoreStreamFailure,
        retry_after_millis: Option<u64>,
    },
    /// Bytes arrive again after `Interrupted`.
    Recovered,
    /// Final for its load.
    Failed {
        reason: CoreFailureReason,
        position: Option<CoreTransportTime>,
    },
    Ended,
}

#[uniffi::remote(Enum)]
pub enum CorePlaybackInput {
    /// Replaces the loaded Entry. Nothing it says afterwards counts.
    Load(CoreLoadRequest),
    Play,
    Pause,
    Seek {
        position: f64,
    },
    SetSpeed {
        speed: f64,
    },
    SetSleep {
        sleep: Option<CoreSleepRequest>,
    },
    /// Report what hasn't been. Nothing else changes, and the transport isn't told.
    Flush,
    /// The feed's duration and the Played threshold, when they arrive late or change.
    SetDetails {
        duration: Option<f64>,
        played_threshold: Option<f64>,
    },
    /// Go where another Device listened to, without reporting that Position.
    /// Ignored while playing and once Played.
    AdoptPosition {
        position: f64,
    },
    /// Played was taken back: report it again at the next finish. Ignored at the end
    /// and within the threshold.
    MarkedUnplayed,
    /// The time in `CoreSleepStatus.until` has come.
    Tick,
    /// Unloads the Entry and forgets the Sleep timer.
    Stop,
    /// `command` is the newest one the transport had taken when this happened.
    Transport {
        command: u64,
        event: CoreTransportEvent,
    },
}

/// Those with a `command` are for the transport, the others for the adapter.
#[uniffi::remote(Enum)]
pub enum CorePlaybackEffect {
    Load {
        command: u64,
        episode_id: String,
        playlist_id: String,
        position: f64,
        speed: f64,
        play: bool,
    },
    Play {
        command: u64,
    },
    Pause {
        command: u64,
    },
    Seek {
        command: u64,
        position: f64,
    },
    SetSpeed {
        command: u64,
        speed: f64,
    },
    Stop {
        command: u64,
    },
    /// Repeat the interrupted request, unless a load, seek or stop comes first.
    Retry {
        delay_millis: u64,
    },
    ReportPosition {
        episode_id: String,
        playlist_id: String,
        position: f64,
        listened_seconds: f64,
    },
    RecordListening {
        episode_id: String,
        playlist_id: String,
        listened_seconds: f64,
    },
    MarkPlayed {
        episode_id: String,
        playlist_id: String,
    },
    /// This Entry is over: finish storing the effects before this one, then load the
    /// Playlist's next Entry and play it, if there is one.
    Advance {
        episode_id: String,
        playlist_id: String,
    },
}

#[uniffi::remote(Enum)]
pub enum CoreSleepStatus {
    /// Milliseconds since the epoch.
    Until {
        at: i64,
    },
    ChapterEnd {
        position: f64,
    },
    EpisodeEnd,
}

/// What to show. `playing` is what the listener wants, also while buffering.
#[uniffi::remote(Record)]
pub struct CorePlaybackStatus {
    pub episode_id: String,
    pub playlist_id: String,
    /// The number of the newest load.
    pub load: u64,
    pub position: f64,
    pub duration: Option<f64>,
    pub speed: f64,
    pub playing: bool,
    pub buffering: bool,
    /// Played was reported.
    pub finished: bool,
    pub ended: bool,
    pub failure: Option<CoreFailureReason>,
    pub sleep: Option<CoreSleepStatus>,
}

/// What only the adapter knows about fetching the next Entry ahead.
#[uniffi::remote(Record)]
pub struct CorePrefetchInput {
    pub buffered_to: f64,
    pub skip_outro: f64,
    pub metered: bool,
}

#[uniffi::remote(Enum)]
pub enum CorePrefetchDecision {
    /// The next Entry may be fetched now.
    Fetch,
    /// Start nothing. A fetch that is already running may finish.
    Wait,
    /// Stop a running fetch as well.
    Cancel,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CorePlaybackAnswer {
    /// Carry them out in order. They are given once and never repeated.
    pub effects: Vec<CorePlaybackEffect>,
    /// None when nothing is loaded.
    pub status: Option<CorePlaybackStatus>,
}

/// One for each transport, kept as long as it: command numbers must never repeat.
/// Apply `Stop` before letting go of it to get the last reports.
#[derive(Default, uniffi::Object)]
pub struct CorePlaybackContract {
    contract: Mutex<contract::PlaybackContract>,
}

impl CorePlaybackContract {
    fn contract(&self) -> MutexGuard<'_, contract::PlaybackContract> {
        self.contract.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// `at` is milliseconds since the epoch.
#[uniffi::export]
impl CorePlaybackContract {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::default()
    }

    /// Never blocks on I/O. An event that no longer counts gives no effects.
    pub fn apply(&self, at: i64, input: CorePlaybackInput) -> CorePlaybackAnswer {
        let mut contract = self.contract();
        CorePlaybackAnswer {
            effects: contract.apply(at, input),
            status: contract.status(),
        }
    }

    pub fn status(&self) -> Option<CorePlaybackStatus> {
        self.contract().status()
    }

    pub fn prefetch(&self, at: i64, input: CorePrefetchInput) -> CorePrefetchDecision {
        self.contract().prefetch(at, input)
    }
}
