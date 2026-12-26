//! `POST /api/playing` and the `Playing` message on the live connection (protocol 13).
//! `packages/domain/src/Playing.ts` has the same shapes and is the source of the schemas.
//!
//! No clock of a Device is ever compared with another. What the server says has an age in
//! milliseconds. What a Device says has a time of the server's clock, which every status shows:
//! the Device adds what passed on its own clock since. The way of that status isn't counted, so
//! such a time is never later than it really was, however long a request waits on its way.

use crate::domain::types::DeviceKind;
use serde::{Deserialize, Serialize};

/// A press that is older than this does nothing any more, here or on another Device.
pub const COMMAND_LIFE_MILLIS: i64 = 5_000;
/// A playing Device that hasn't been heard from for this long is lost.
pub const LOST_AFTER_MILLIS: i64 = 30_000;
/// How long a takeover waits for the other Device's exact place.
pub const YIELD_WAIT_MILLIS: i64 = 3_000;

/// What a Device has loaded: everything another one needs to go on from there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayingItem {
    pub episode_id: String,
    /// The Playlist it plays from. `None` for an Episode outside any Playlist.
    pub playlist_id: Option<String>,
    /// Seconds.
    pub position: f64,
    pub duration: Option<f64>,
    /// The speed it plays at, wherever that was chosen.
    pub speed: f64,
    pub sleep: Option<PlayingSleep>,
}

impl PlayingItem {
    /// The same Episode in the same Playlist, or outside any. A Position belongs to that, and
    /// says nothing about the Episode in another Playlist (ADR 0001).
    pub fn same_entry(&self, other: &Self) -> bool {
        self.episode_id == other.episode_id && self.playlist_id == other.playlist_id
    }
}

/// The sleep timer that is running.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all_fields = "camelCase")]
pub enum PlayingSleep {
    After { remaining_seconds: f64 },
    ChapterEnd {},
    EpisodeEnd {},
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all_fields = "camelCase")]
pub enum PlayingButton {
    Play {},
    Pause {},
    /// Seconds from the start.
    Seek {
        position: f64,
    },
    /// Forwards, or backwards when negative.
    Skip {
        seconds: f64,
    },
    Next {},
    Previous {},
    SetSpeed {
        speed: f64,
    },
    SetSleep {
        sleep: Option<PlayingSleep>,
    },
    /// Play this one instead of what is loaded.
    PlayEntry {
        item: PlayingItem,
    },
}

/// Why sound can't start on the Playing Device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlayingProblem {
    /// The browser there wants a click first.
    NeedsClick,
    /// The Episode can't be played there.
    CannotPlay,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayingRequest {
    pub device_id: String,
    /// One running app or browser tab, made up at each start. Several can share a Device.
    pub instance: String,
    #[serde(flatten)]
    pub action: PlayingAction,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all_fields = "camelCase")]
pub enum PlayingAction {
    /// What is happening on this Device. Never pauses another Device that started later.
    Announce {
        /// The takeover this Device last held, if any.
        takeover: Option<i64>,
        /// `None` when there is nothing to say about playback here.
        item: Option<PlayingItem>,
        playing: bool,
        /// When Play was last pressed here, on the server's clock. `None` for never.
        pressed_at: Option<i64>,
        /// That was after `takeover`, and the server may not have heard of it. Otherwise it
        /// knows the order itself, better than by a time that a Device estimates.
        pressed_since: bool,
        problem: Option<PlayingProblem>,
        /// The latest commands that were carried out.
        handled: Vec<String>,
    },
    /// Become the Playing Device. Answers when the other one has stopped, or after 3 seconds.
    Take {
        item: PlayingItem,
        /// False to only stop the other Device, before a Rewind.
        playing: bool,
        /// Go on from the other Device's place, instead of from `item`.
        continues: bool,
        /// The [`PlayingDevice::press`] that the person saw and moved from, so they pressed after
        /// it, whatever the times say.
        from: Option<i64>,
        /// When Play was pressed, on the server's clock. A later press elsewhere wins.
        pressed_at: i64,
        /// When this Device was ready and asked. It may be long after the press, when the audio
        /// took its time. Refused when that is over 5 seconds ago.
        asked_at: i64,
    },
    /// This Device has stopped, here.
    Yield { takeover: i64, item: PlayingItem },
    /// Work the buttons of the Playing Device.
    Command {
        takeover: i64,
        /// What the person saw there.
        episode_id: String,
        /// Made up by the sender. A repeat with the same id counts once.
        id: String,
        /// On the server's clock.
        pressed_at: i64,
        button: PlayingButton,
    },
    /// Fetch the commands for this Device. Each is given out once.
    Claim {},
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all_fields = "camelCase")]
pub enum PlayingAnswer {
    Announced {
        status: PlayingStatus,
    },
    Taken {
        takeover: i64,
        item: PlayingItem,
        /// The other Device said this is its place. Otherwise it is the last that was known.
        exact: bool,
        status: PlayingStatus,
    },
    /// Another Device took over while this one waited.
    Superseded {
        takeover: i64,
        status: PlayingStatus,
    },
    Yielded {
        status: PlayingStatus,
    },
    Accepted {
        status: PlayingStatus,
    },
    Refused {
        reason: PlayingRefusal,
        status: PlayingStatus,
    },
    Commands {
        commands: Vec<PlayingCommand>,
        status: PlayingStatus,
    },
}

impl PlayingAnswer {
    pub fn status(&self) -> &PlayingStatus {
        match self {
            Self::Announced { status }
            | Self::Taken { status, .. }
            | Self::Superseded { status, .. }
            | Self::Yielded { status }
            | Self::Accepted { status }
            | Self::Refused { status, .. }
            | Self::Commands { status, .. } => status,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlayingRefusal {
    /// No Device plays.
    Nobody,
    /// Playback has moved since.
    Moved,
    /// Another Episode is loaded there now.
    Episode,
    /// It isn't connected, so it would hear of this too late.
    Unreachable,
    /// Too many commands are waiting.
    Busy,
    /// It was asked over 5 seconds ago.
    Late,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayingCommand {
    pub id: String,
    pub episode_id: String,
    pub button: PlayingButton,
    /// Since the press.
    pub ago_millis: i64,
}

/// Who plays, for one Device: `here` and `offer` depend on who asks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayingStatus {
    /// Rises with every change, also across restarts of the server.
    pub revision: i64,
    /// The server's clock when it said this: milliseconds, and never back.
    #[serde(default)]
    pub clock: i64,
    pub device: Option<PlayingDevice>,
    /// Another Device was further along in the Episode that goes on here.
    pub offer: Option<PlayingOffer>,
    /// A Device that is too old to take part played lately.
    pub recent: Option<PlayingRecent>,
    /// Commands wait for this Device. It fetches them with `Claim`.
    pub commands: usize,
}

impl PlayingStatus {
    /// Nothing happened between the two, apart from time.
    pub fn same_as(&self, other: &Self) -> bool {
        let timeless = |status: &Self| {
            let mut status = status.clone();
            status.clock = 0;
            if let Some(device) = &mut status.device {
                device.item_ago_millis = 0;
                device.heard_ago_millis = 0;
            }
            if let Some(recent) = &mut status.recent {
                recent.ago_millis = 0;
            }
            status
        };
        self.revision == other.revision && timeless(self) == timeless(other)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlayingState {
    Playing,
    Paused,
    /// Was playing, then stopped answering.
    Lost,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayingDevice {
    pub id: String,
    pub name: String,
    pub kind: DeviceKind,
    /// The Device and instance that asks.
    pub here: bool,
    /// Rises each time playback moves, also across restarts of the server.
    pub takeover: i64,
    /// Which press of Play it goes by. Rises with each one that the server hears of, there or
    /// on another Device, and stays when the next Episode starts by itself.
    pub press: i64,
    pub state: PlayingState,
    /// It is connected, so it can be controlled.
    pub reachable: bool,
    pub item: PlayingItem,
    /// The age of `item`. While playing, its Position has gone on since.
    pub item_ago_millis: i64,
    pub heard_ago_millis: i64,
    pub problem: Option<PlayingProblem>,
    pub handled: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayingOffer {
    pub id: i64,
    pub name: String,
    /// It is a place in this Entry.
    pub episode_id: String,
    pub playlist_id: Option<String>,
    pub position: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayingRecent {
    pub id: String,
    pub name: String,
    pub kind: DeviceKind,
    pub episode_id: String,
    pub playlist_id: String,
    pub position: f64,
    pub ago_millis: i64,
}
