//! One Device plays at a time. "What an app has to do" in
//! docs/design/playing-across-devices.md says how a host uses this.
//!
//! The types repeat those of [`device`] and [`wire`] under a `Core` name, so a change there
//! doesn't compile until it is repeated here.

use crate::{CoreBrowserServer, CoreFfiError, CoreLibrary, err_msg};
use podlist_core::domain::playing::{device, wire};
use podlist_core::domain::types::DeviceKind;
use podlist_core::sync::playing::PlayingServer;
use podlist_core::sync::{HttpTransport, PlayingClient, PlayingHost, ServerAddress};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

pub type CoreDeviceKind = DeviceKind;
pub type CorePlayingItem = wire::PlayingItem;
pub type CorePlayingSleep = wire::PlayingSleep;
pub type CorePlayingButton = wire::PlayingButton;
pub type CorePlayingOffer = wire::PlayingOffer;
pub type CorePlayingEvent = device::PlayingEvent;
pub type CorePlayingChoice = device::PlayingChoice;
pub type CoreResumeReason = device::ResumeReason;
pub type CorePlayingEffect = device::PlayingEffect;
pub type CorePlayingMessage = device::PlayingMessage;
pub type CorePlayingOther = device::PlayingOther;
pub type CorePlayingBar = device::PlayingBar;
pub type CorePlayingQuestion = device::PlayingQuestion;
pub type CorePlayingView = device::PlayingView;

#[uniffi::remote(Enum)]
pub enum CoreDeviceKind {
    Pwa,
    Desktop,
    Android,
    Web,
}

/// What a Device has loaded: everything another one needs to go on from there.
#[uniffi::remote(Record)]
pub struct CorePlayingItem {
    pub episode_id: String,
    /// The Playlist it plays from. None for an Episode outside any Playlist.
    pub playlist_id: Option<String>,
    /// Seconds.
    pub position: f64,
    pub duration: Option<f64>,
    /// The speed it plays at, wherever that was chosen.
    pub speed: f64,
    pub sleep: Option<CorePlayingSleep>,
}

/// The sleep timer that is running.
#[uniffi::remote(Enum)]
pub enum CorePlayingSleep {
    After { remaining_seconds: f64 },
    ChapterEnd {},
    EpisodeEnd {},
}

#[uniffi::remote(Enum)]
pub enum CorePlayingButton {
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
        sleep: Option<CorePlayingSleep>,
    },
    /// Play this one instead of what is loaded.
    PlayEntry {
        item: CorePlayingItem,
    },
}

/// What happens in the app.
#[uniffi::remote(Enum)]
pub enum CorePlayingEvent {
    /// The app came on screen, or left it.
    OnScreen {
        visible: bool,
    },
    /// The player here: at every change, and every 10 seconds or so while playing.
    Player {
        item: Option<CorePlayingItem>,
        playing: bool,
    },
    /// A button, a media key, Siri or anything else a person used to work playback.
    /// `PlayEntry` plays something picked; `Play` goes on with what is loaded.
    Press {
        button: CorePlayingButton,
        /// False when no question can be shown: headphones, lock screen, car, automation.
        can_ask: bool,
        /// The person chose this very place, like a Chapter.
        exact: bool,
    },
    Choose {
        choice: CorePlayingChoice,
    },
    /// `Prepare` is ready to start at once.
    Prepared {
        id: u64,
    },
    PrepareFailed {
        id: u64,
    },
    /// The sound of `Start` didn't come.
    StartFailed {
        needs_click: bool,
    },
    /// The answer to `PauseAndReport`.
    Yielded {
        item: CorePlayingItem,
    },
    /// The app would go on by itself now.
    WantsToResume {
        reason: CoreResumeReason,
    },
    /// The headphones were pulled out, or the speaker that played went away. Also while nothing
    /// plays here. What waits to start would come out of another one now.
    OutputLost {},
    /// A person chose Rewind for this Playlist. Exactly one `Rewind` or `RewindDropped` with the
    /// same Playlist follows, within 5 seconds unless the app was suspended.
    WantsToRewind {
        playlist_id: String,
    },
    /// [`CorePlaying`] sends this itself.
    Tick {},
}

#[uniffi::remote(Enum)]
pub enum CorePlayingChoice {
    /// The same Episode goes on here.
    MoveHere,
    /// Another Episode plays here and the other Device pauses.
    PlayHere,
    /// Another Episode plays over there.
    PlayThere,
    /// The buttons here work the other Device.
    Control,
    ReleaseControl,
    /// Go on from the last known place of a Device that is lost or paused.
    ContinueHere,
    /// Take the place that was offered.
    Jump,
    DismissJump,
    /// Close the question, or stop a move that is still getting ready.
    Cancel,
}

#[uniffi::remote(Enum)]
pub enum CoreResumeReason {
    /// A phone call, an alarm or another app's sound ended.
    Interruption,
    /// The computer woke up.
    Wake,
}

#[uniffi::remote(Enum)]
pub enum CorePlayingEffect {
    /// Load this and buffer at its Position, without sound. What plays or is loaded now stays
    /// until `Start`. Answer `Prepared` or `PrepareFailed` with the same id.
    Prepare { id: u64, item: CorePlayingItem },
    /// Start sound now: this Episode, place, speed and sleep timer. Nothing else may.
    Start {
        item: CorePlayingItem,
        /// Record what Play records for an Episode that was picked: its place in the Playlist
        /// and the Cursor. Otherwise it is the same Entry going on, and nothing is recorded.
        picked: bool,
    },
    /// Forget what was prepared.
    Abandon { id: u64 },
    /// Playback moved away. Pause, save the Position and listening time, and switch the sleep
    /// timer off. Then answer `Yielded`.
    PauseAndReport {},
    /// What this button does on this Device.
    Do { button: CorePlayingButton },
    /// Go on with the oldest Rewind of this Playlist that waits.
    Rewind { playlist_id: String },
    /// That Rewind was pressed over 5 seconds ago. Forget it, and record nothing.
    RewindDropped { playlist_id: String },
    /// Say this once, briefly.
    Tell { message: CorePlayingMessage },
}

#[uniffi::remote(Enum)]
pub enum CorePlayingMessage {
    /// It plays on that Device now, so this one stopped.
    Moved { name: String },
    /// The Episode can't be played here. The other Device goes on.
    CannotPlayHere {},
    /// The other Device can't play it.
    CannotPlayThere { name: String },
    /// The browser over there wants a click first.
    NeedsClick { name: String },
    /// The button did nothing: what plays there has changed.
    Changed { name: String },
    /// The button did nothing: that Device or the server didn't answer.
    NoAnswer { name: String },
}

/// Another Device. While it plays, its Position is `item.position` plus `item.speed` for each
/// second since `as_of`.
#[uniffi::remote(Record)]
pub struct CorePlayingOther {
    pub id: String,
    pub name: String,
    pub kind: CoreDeviceKind,
    pub item: CorePlayingItem,
    /// Milliseconds since the epoch.
    pub as_of: i64,
    /// Milliseconds since the epoch.
    pub heard_at: i64,
}

#[uniffi::remote(Enum)]
pub enum CorePlayingBar {
    /// Show this Device's own player.
    Nothing {},
    /// "Playing on Pixel", with Control and Move here.
    PlayingOn {
        device: CorePlayingOther,
        /// False while it is paused, which shows only when controlling it.
        playing: bool,
        controlling: bool,
        /// It can be reached.
        can_control: bool,
        /// A button was pressed and it hasn't said that it did it.
        waiting: bool,
    },
    /// It stopped answering. Offer Continue here, and say when it was last heard.
    Lost { device: CorePlayingOther },
    /// "Played on Pixel 2 minutes ago".
    RecentlyPlayed {
        name: String,
        episode_id: String,
        position: f64,
        /// Milliseconds since the epoch.
        at: i64,
    },
}

#[uniffi::remote(Record)]
pub struct CorePlayingQuestion {
    pub name: String,
    /// The same Episode in the same Playlist. True: Move here or Control. False: play it here or
    /// there.
    pub same_episode: bool,
    pub here: CorePlayingItem,
    pub there: CorePlayingItem,
}

#[uniffi::remote(Record)]
pub struct CorePlayingOffer {
    pub id: i64,
    pub name: String,
    pub episode_id: String,
    pub playlist_id: Option<String>,
    pub position: f64,
}

#[uniffi::remote(Record)]
pub struct CorePlayingView {
    /// False on an older server, without one, and offline: hide everything about it.
    pub available: bool,
    pub bar: CorePlayingBar,
    pub question: Option<CorePlayingQuestion>,
    /// Playback is on its way to this Device.
    pub moving: bool,
    /// Another Device was further along: "Jump to 34:10, from Pixel".
    pub offer: Option<CorePlayingOffer>,
}

/// The app. Called on a thread of the library, one call at a time and in order. Return at once:
/// hand each call to the main thread in the same order.
#[uniffi::export(callback_interface)]
pub trait CorePlayingHost: Send + Sync {
    /// Do this, in this order.
    fn perform(&self, effect: CorePlayingEffect);
    /// What to show from now on.
    fn show(&self, view: CorePlayingView);
    /// Something changed on the server: sync now.
    fn sync_wanted(&self);
}

struct Host(Box<dyn CorePlayingHost>);

impl PlayingHost for Host {
    fn perform(&self, effect: device::PlayingEffect) {
        self.0.perform(effect);
    }
    fn show(&self, view: device::PlayingView) {
        self.0.show(view);
    }
    fn sync_wanted(&self) {
        self.0.sync_wanted();
    }
}

/// Systems end an app that takes longer to quit.
const LONGEST_FINISH: Duration = Duration::from_secs(5);

/// This Device among the others of its Library. One for each running app, kept until the
/// server or the profile changes.
#[derive(uniffi::Object)]
pub struct CorePlaying {
    client: PlayingClient,
}

#[uniffi::export]
impl CorePlaying {
    /// Something happened in the app. Never blocks. What follows from it comes to the host.
    pub fn send(&self, event: CorePlayingEvent) {
        self.client.send(event);
    }

    /// The last view that was shown.
    pub fn view(&self) -> CorePlayingView {
        self.client.view()
    }

    /// Disconnects. If playback is here, the server first hears that it paused, so this can take
    /// up to a second. Afterwards the host hears nothing more, apart from a call under way.
    pub fn stop(&self) {
        self.client.stop();
    }

    /// For an app that quits: the same, but it waits up to `wait_millis` on a slow network, and
    /// 5 seconds at most. Without anything to say it returns at once.
    pub fn finish(&self, wait_millis: u32) {
        let wait = Duration::from_millis(u64::from(wait_millis));
        self.client.finish(wait.min(LONGEST_FINISH));
    }
}

#[uniffi::export]
impl CoreLibrary {
    /// `server` is None for a Standalone Device: then every press just plays here, so the app
    /// needs only one way of playing. `device_id` is the one its edits are recorded with.
    ///
    /// Connects only while the app is on screen or plays.
    pub fn playing(
        &self,
        server: Option<CoreBrowserServer>,
        device_id: String,
        host: Box<dyn CorePlayingHost>,
    ) -> Result<Arc<CorePlaying>, CoreFfiError> {
        let server = match server {
            Some(server) => {
                let address = ServerAddress::parse(&server.origin, server.allow_insecure_localhost)
                    .map_err(err_msg)?;
                let transport = HttpTransport::new(address.clone(), self.access.clone())
                    .with_user_agent(server.user_agent);
                Some(PlayingServer {
                    address,
                    access: self.access.clone(),
                    transport: Arc::new(transport),
                })
            }
            None => None,
        };
        let client =
            PlayingClient::start(server, device_id, Arc::new(Host(host))).map_err(err_msg)?;
        Ok(Arc::new(CorePlaying { client }))
    }
}

/// The rules without a network, to run packages/domain/protocol/playing-device.json through the
/// bindings. An app uses [`CorePlaying`].
#[derive(uniffi::Object)]
pub struct CorePlayingRules {
    rules: Mutex<device::PlayingRules>,
}

#[uniffi::export]
impl CorePlayingRules {
    #[uniffi::constructor]
    pub fn new(device_id: String, instance: String) -> Arc<Self> {
        Arc::new(Self {
            rules: Mutex::new(device::PlayingRules::new(device_id, instance)),
        })
    }

    /// `input` is `{"event": …}` or `{"news": …}`. The answer has `effects`, `requests`, `view`,
    /// `wantsConnection` and `wakeAt`.
    pub fn step_json(&self, at: i64, input: String) -> Result<String, CoreFfiError> {
        let input = serde_json::from_str(&input).map_err(err_msg)?;
        let mut rules = self.rules.lock().unwrap_or_else(PoisonError::into_inner);
        serde_json::to_string(&rules.step(at, input)).map_err(err_msg)
    }
}
