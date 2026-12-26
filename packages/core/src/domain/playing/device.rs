//! What one Device does about the Playing Device: what its playback bar shows, when it asks,
//! and when it may start sound.
//!
//! The host (an app) says what happens with [`PlayingEvent`]s and carries out
//! [`PlayingEffect`]s with its own audio player. The live connection does the same with
//! [`PlayingNews`] and the requests to send. Everything is decided here, without a clock or a
//! network of its own, so every client follows packages/domain/protocol/playing-device.json.
//!
//! `at` is milliseconds of a clock that never goes back and goes on while the Device sleeps.
//!
//! Only [`PlayingEffect::Start`] starts sound. It comes right after a press here, within 5
//! seconds of one on another Device, when a move that shows it is on its way is ready, or at the
//! end of an interruption that nothing overtook.

use super::wire::*;
use crate::domain::types::DeviceKind;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A playing Device says so this often.
const ANNOUNCE_EVERY: i64 = 10_000;
const RETRY: i64 = 2_000;
/// After the connection breaks, what was known counts this long. Then this Device is offline.
const KNOWN_FOR: i64 = 10_000;
/// A takeover that isn't answered by then doesn't do anything here any more.
const TAKE_LIFE: i64 = COMMAND_LIFE_MILLIS;
/// A Rewind waits this long for the other Device to stop, and then goes on without.
const REWIND_WAIT: i64 = 4_500;
/// How long a player may take to stop.
const PAUSE_WAIT: i64 = 1_000;
const PREPARE_LIFE: i64 = 30_000;
const COMMAND_WAIT: i64 = COMMAND_LIFE_MILLIS + 1_000;
const RESUME_WAIT: i64 = 3_000;
/// A Device that paused keeps its connection for this long, so it can be controlled.
const LINGER: i64 = 60_000;
/// The other Device's place counts for this long after it stopped. By then it has synced.
const PLACE_LIFE: i64 = 120_000;
/// Positions are saved every 15 seconds, so the Library may be behind by this much.
const PLACE_LAG: f64 = 20.0;
/// A server that takes part says so right after connecting.
const OLDER_AFTER: i64 = 5_000;
const RECENT: i64 = 3_600_000;
/// A Position that is off by this much was moved by someone.
const SEEK: f64 = 2.0;
const HANDLED: usize = 8;

/// What happens in the app.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all_fields = "camelCase")]
pub enum PlayingEvent {
    /// The app or tab came on screen, or left it.
    OnScreen {
        visible: bool,
    },
    /// The player here: at every change, and every 10 seconds or so while playing.
    Player {
        item: Option<PlayingItem>,
        playing: bool,
    },
    /// A button, a media key, Siri or anything else a person used to work playback.
    /// `PlayEntry` plays something picked; `Play` goes on with what is loaded.
    Press {
        button: PlayingButton,
        /// False when no question can be shown: headphones, lock screen, car, automation.
        can_ask: bool,
        /// The person chose this very place, like a chapter.
        exact: bool,
    },
    Choose {
        choice: PlayingChoice,
    },
    /// [`PlayingEffect::Prepare`] is ready to start at once.
    Prepared {
        id: u64,
    },
    PrepareFailed {
        id: u64,
    },
    /// The sound of [`PlayingEffect::Start`] didn't come.
    StartFailed {
        needs_click: bool,
    },
    /// The answer to [`PlayingEffect::PauseAndReport`].
    Yielded {
        item: PlayingItem,
    },
    /// The app would go on by itself now.
    WantsToResume {
        reason: ResumeReason,
    },
    /// The headphones were pulled out, or the speaker that played went away. Also while nothing
    /// plays here. What waits to start would come out of another one now.
    OutputLost {},
    /// A person chose Rewind for this Playlist. Exactly one [`PlayingEffect::Rewind`] or
    /// [`PlayingEffect::RewindDropped`] with the same Playlist follows, within 5 seconds unless
    /// the app was suspended.
    WantsToRewind {
        playlist_id: String,
    },
    /// The time in [`PlayingRules::wake_at`] has come.
    Tick {},
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlayingChoice {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ResumeReason {
    /// A phone call, an alarm or another app's sound ended.
    Interruption,
    /// The computer woke up.
    Wake,
}

/// What the live connection says.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all_fields = "camelCase")]
pub enum PlayingNews {
    Connected {},
    Disconnected {},
    /// A `Playing` message.
    Received {
        status: PlayingStatus,
    },
    Answered {
        id: u64,
        answer: PlayingAnswer,
    },
    /// No answer. `unavailable` when the server can't do this at all.
    Failed {
        id: u64,
        unavailable: bool,
    },
    /// The app quits, or goes to another server. What must still be said comes at once, also
    /// while another request is on its way.
    Leaving {},
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all_fields = "camelCase")]
pub enum PlayingEffect {
    /// Load this and buffer at its Position, without sound. What plays or is loaded now stays
    /// until `Start`. Answer `Prepared` or `PrepareFailed` with the same id.
    Prepare { id: u64, item: PlayingItem },
    /// Start sound now: this Episode, place, speed and sleep timer.
    Start {
        item: PlayingItem,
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
    Do { button: PlayingButton },
    /// Go on with the oldest Rewind of this Playlist that waits.
    Rewind { playlist_id: String },
    /// That Rewind was pressed over 5 seconds ago. Forget it, and record nothing.
    RewindDropped { playlist_id: String },
    /// Say this once, briefly.
    Tell { message: PlayingMessage },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all_fields = "camelCase")]
pub enum PlayingMessage {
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

/// Another Device, for the playback bar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayingOther {
    pub id: String,
    pub name: String,
    pub kind: DeviceKind,
    pub item: PlayingItem,
    /// When `item` had its Position. While playing, it has gone on since.
    pub as_of: i64,
    pub heard_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename_all_fields = "camelCase")]
pub enum PlayingBar {
    /// Show this Device's own player.
    Nothing {},
    /// "Playing on Pixel", with Control and Move here.
    PlayingOn {
        device: PlayingOther,
        /// False while it is paused, which shows only when controlling it.
        playing: bool,
        controlling: bool,
        /// It can be reached.
        can_control: bool,
        /// A button was pressed and it hasn't said that it did it.
        waiting: bool,
    },
    /// It stopped answering. Offer Continue here, and say when it was last heard.
    Lost { device: PlayingOther },
    /// "Played on Pixel 2 minutes ago".
    RecentlyPlayed {
        name: String,
        episode_id: String,
        position: f64,
        at: i64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayingQuestion {
    pub name: String,
    /// True: Move here or Control. False: play it here or there. The same Episode in another
    /// Playlist has a place of its own, so that is another one.
    pub same_episode: bool,
    pub here: PlayingItem,
    pub there: PlayingItem,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayingView {
    /// False on an older server, without one, and offline: hide everything about it.
    pub available: bool,
    pub bar: PlayingBar,
    pub question: Option<PlayingQuestion>,
    /// Playback is on its way to this Device.
    pub moving: bool,
    /// Another Device was further along: "Jump to 34:10, from Pixel".
    pub offer: Option<PlayingOffer>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayingRequestOut {
    pub id: u64,
    pub action: PlayingAction,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayingOutput {
    pub effects: Vec<PlayingEffect>,
    /// In this order, each after the one before was answered.
    pub requests: Vec<PlayingRequestOut>,
}

/// For [`PlayingRules::step`].
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::large_enum_variant, reason = "one at a time")]
pub enum PlayingInput {
    Event(PlayingEvent),
    News(PlayingNews),
}

/// Everything to know after a step.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayingStep {
    #[serde(flatten)]
    pub output: PlayingOutput,
    pub view: PlayingView,
    pub wants_connection: bool,
    pub wake_at: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Preparing,
    Taking,
    /// Playback is ours, but it was another Episode than the one prepared.
    PreparingAgain,
}

#[derive(Debug, Clone)]
struct Move {
    id: u64,
    /// With the place that was last heard of, for when nobody says where it stopped.
    item: PlayingItem,
    continues: bool,
    picked: bool,
    exact: bool,
    /// The place that the Library gave this Episode here since.
    newer: Option<f64>,
    phase: Phase,
    since: i64,
    pressed_at: i64,
    /// Whose playback it is.
    from: Option<Source>,
}

#[derive(Debug, Clone, PartialEq)]
struct Source {
    device_id: String,
    name: String,
    press: i64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum TakeFor {
    /// Sound has started here already.
    Sound,
    /// The move with this id. By the time of the answer it may be cancelled or another.
    Move(u64),
    Rewind,
    /// Nothing waits for the answer any more.
    Nothing,
}

#[derive(Debug, Clone)]
struct Question {
    item: PlayingItem,
    picked: bool,
    exact: bool,
    device_id: String,
}

#[derive(Debug, Clone)]
struct Pressed {
    request: u64,
    command: String,
    at: i64,
}

/// What was last announced, to see whether there is something new to say.
#[derive(Debug, Clone, PartialEq)]
struct Announced {
    item: Option<PlayingItem>,
    playing: bool,
    at: i64,
}

#[derive(Debug)]
pub struct PlayingRules {
    device_id: String,
    instance: String,
    next: u64,
    out: PlayingOutput,

    on_screen: bool,
    item: Option<PlayingItem>,
    item_at: i64,
    /// When the place of `item` was last made here, by listening or by a person.
    placed_at: Option<i64>,
    /// The last Rewind of each Playlist here. The Library has its places since.
    rewound: HashMap<String, i64>,
    /// Rewinds that wait for the other Device to stop, with the time of the press.
    rewinding: Vec<(String, i64)>,
    playing: bool,
    /// Sound was asked for with `Start` and the player hasn't said yet that it plays.
    starting: bool,
    /// Another Device had this one paused, and the player hasn't said yet that it stopped. It
    /// counts as paused until then, or until this time if the player goes on.
    pausing: Option<i64>,
    pressed_at: Option<i64>,
    /// When the server had last heard of a press here.
    press_told_at: Option<i64>,
    paused_at: Option<i64>,
    problem: Option<PlayingProblem>,
    handled: Vec<String>,

    connected: bool,
    connected_at: i64,
    /// When the connection broke.
    broke_at: Option<i64>,
    /// This connection has said that its server takes part, with a first `Playing` message.
    confirmed: bool,
    available: bool,
    /// A server took part at some time, so playback may have moved while this one is offline.
    known: bool,
    /// The server knows what plays here, so its word counts.
    settled: bool,
    status: Option<(PlayingStatus, i64)>,
    /// The name of the last Playing Device that wasn't this one.
    last_other: String,
    /// How far the server's clock is ahead of the one here, at least, and when that was heard.
    ahead: Option<(i64, i64)>,
    /// The takeover this Device holds, or held when it was last heard.
    held: Option<i64>,
    /// A takeover got no answer, so the server may think that this Device plays.
    unsure: bool,
    /// Playback went to another Device and hasn't been started here since.
    moved: bool,

    announcing: Option<u64>,
    announced: Option<Announced>,
    announce_again: bool,
    retry_at: Option<i64>,
    taking: Option<(u64, TakeFor, i64)>,
    claiming: Option<(u64, i64)>,
    pressed: Vec<Pressed>,

    moving: Option<Move>,
    question: Option<Question>,
    /// The Device whose buttons are worked from here.
    controlling: Option<String>,
    yielding: bool,
    resuming: Option<(ResumeReason, i64)>,
    dismissed: i64,
}

impl PlayingRules {
    /// `instance` is made up at each start of the app or tab.
    pub fn new(device_id: String, instance: String) -> Self {
        Self {
            device_id,
            instance,
            next: 0,
            out: PlayingOutput::default(),
            on_screen: false,
            item: None,
            item_at: 0,
            placed_at: None,
            rewound: HashMap::new(),
            rewinding: Vec::new(),
            playing: false,
            starting: false,
            pausing: None,
            pressed_at: None,
            press_told_at: None,
            paused_at: None,
            problem: None,
            handled: Vec::new(),
            connected: false,
            connected_at: 0,
            broke_at: None,
            confirmed: false,
            available: false,
            known: false,
            settled: false,
            status: None,
            last_other: String::new(),
            ahead: None,
            held: None,
            unsure: false,
            moved: false,
            announcing: None,
            announced: None,
            announce_again: false,
            retry_at: None,
            taking: None,
            claiming: None,
            pressed: Vec::new(),
            moving: None,
            question: None,
            controlling: None,
            yielding: false,
            resuming: None,
            dismissed: 0,
        }
    }

    /// Something happened in the app.
    pub fn event(&mut self, at: i64, event: PlayingEvent) -> PlayingOutput {
        self.expire(at);
        match event {
            PlayingEvent::OnScreen { visible } => self.on_screen = visible,
            PlayingEvent::Player { item, playing } => self.player(at, item, playing),
            PlayingEvent::Press {
                button,
                can_ask,
                exact,
            } => self.press(at, button, can_ask, exact),
            PlayingEvent::Choose { choice } => self.choose(at, choice),
            PlayingEvent::Prepared { id } => self.prepared(at, id),
            PlayingEvent::PrepareFailed { id } => {
                if self.moving.as_ref().is_some_and(|m| m.id == id) {
                    self.cannot_play_here(at);
                }
            }
            PlayingEvent::StartFailed { needs_click } => {
                self.starting = false;
                self.playing = false;
                // It can still be asked again from afar.
                self.paused_at = Some(at);
                self.problem = Some(match needs_click {
                    true => PlayingProblem::NeedsClick,
                    false => PlayingProblem::CannotPlay,
                });
                self.announce(at);
            }
            PlayingEvent::Yielded { item } => self.yielded(at, item),
            PlayingEvent::WantsToResume { reason } => self.wants_to_resume(at, reason),
            PlayingEvent::OutputLost {} => self.output_lost(at),
            PlayingEvent::WantsToRewind { playlist_id } => self.wants_to_rewind(at, playlist_id),
            PlayingEvent::Tick {} => {}
        }
        self.finish(at)
    }

    /// The live connection said something.
    pub fn news(&mut self, at: i64, news: PlayingNews) -> PlayingOutput {
        // Even late, this says that the server takes part.
        if !matches!(news, PlayingNews::Received { .. }) {
            self.expire(at);
        }
        match news {
            PlayingNews::Connected {} => {
                self.connected = true;
                self.connected_at = at;
                self.ahead = None;
                self.confirmed = false;
                self.settled = false;
                self.retry_at = None;
                self.announcing = None;
                self.claiming = None;
            }
            PlayingNews::Disconnected {} => {
                if self.connected {
                    self.connected = false;
                    self.settled = false;
                    self.broke_at = Some(at);
                }
            }
            PlayingNews::Received { status } => {
                if self.confirmed {
                    self.received(at, status);
                } else {
                    // The first of a connection counts in any case, also from a server that
                    // forgot what it said before.
                    self.adopt(at, status);
                }
                self.confirmed = true;
                self.available = true;
                self.known = true;
                if !self.settled && self.announcing.is_none() {
                    self.announce(at);
                }
            }
            PlayingNews::Answered { id, answer } => self.answered(at, id, answer),
            PlayingNews::Failed { id, unavailable } => self.failed(at, id, unavailable),
            PlayingNews::Leaving {} => self.leave(at),
        }
        self.finish(at)
    }

    /// An event or news with all that follows from it, for a host that brings its own network.
    pub fn step(&mut self, at: i64, input: PlayingInput) -> PlayingStep {
        PlayingStep {
            output: match input {
                PlayingInput::Event(event) => self.event(at, event),
                PlayingInput::News(news) => self.news(at, news),
            },
            view: self.view(at),
            wants_connection: self.wants_connection(at),
            wake_at: self.wake_at(at),
        }
    }

    /// The connection is wanted: on screen, playing, or shortly after a pause.
    pub fn wants_connection(&self, at: i64) -> bool {
        self.on_screen
            || self.playing
            || self.starting
            || self.moving.is_some()
            || self.taking.is_some()
            || self.resuming.is_some()
            || self.paused_at.is_some_and(|paused| at < paused + LINGER)
    }

    /// When to send `Tick`, if nothing else happens before.
    pub fn wake_at(&self, at: i64) -> Option<i64> {
        let announce = (self.playing && self.settled)
            .then_some(self.announced.as_ref())
            .flatten()
            .map(|a| a.at + ANNOUNCE_EVERY);
        [
            announce,
            self.retry_at,
            self.pausing,
            self.moving.as_ref().map(|m| match m.phase {
                Phase::Taking => m.since + TAKE_LIFE,
                Phase::Preparing | Phase::PreparingAgain => m.since + PREPARE_LIFE,
            }),
            self.rewinding.first().map(|(_, since)| since + REWIND_WAIT),
            (self.connected && !self.confirmed).then_some(self.connected_at + OLDER_AFTER),
            self.resuming.map(|(_, until)| until),
            self.pressed.iter().map(|p| p.at + COMMAND_WAIT).min(),
            self.broke_at
                .filter(|_| !self.live())
                .map(|broke| broke + KNOWN_FOR),
            self.paused_at.map(|paused| paused + LINGER),
        ]
        .into_iter()
        .flatten()
        .filter(|time| *time > at)
        .min()
    }

    pub fn view(&self, at: i64) -> PlayingView {
        let available = self.informed(at);
        let (Some((status, since)), true) = (&self.status, available) else {
            return PlayingView {
                available: false,
                bar: PlayingBar::Nothing {},
                question: None,
                moving: self.moving.is_some(),
                offer: None,
            };
        };
        let device = status.device.as_ref().filter(|d| !self.same_device(d));
        let other = |d: &PlayingDevice| {
            let (item, as_of) = match d.state {
                PlayingState::Lost => self.newest(d),
                _ => (d.item.clone(), since - d.item_ago_millis),
            };
            PlayingOther {
                id: d.id.clone(),
                name: d.name.clone(),
                kind: d.kind,
                item,
                as_of,
                heard_at: since - d.heard_ago_millis,
            }
        };
        let bar = match device {
            Some(d) if d.state == PlayingState::Lost => PlayingBar::Lost { device: other(d) },
            Some(d) if d.state == PlayingState::Playing || self.controls(d) => {
                PlayingBar::PlayingOn {
                    device: other(d),
                    playing: d.state == PlayingState::Playing,
                    controlling: self.controls(d),
                    can_control: d.reachable,
                    waiting: !self.pressed.is_empty(),
                }
            }
            _ if self.playing || self.starting => PlayingBar::Nothing {},
            // An older app says less, but what it says is newer than this.
            _ => match (&status.recent, device) {
                (Some(r), _) => PlayingBar::RecentlyPlayed {
                    name: r.name.clone(),
                    episode_id: r.episode_id.clone(),
                    position: r.position,
                    at: since - r.ago_millis,
                },
                (None, Some(d)) if at - (since - d.item_ago_millis) <= RECENT => {
                    PlayingBar::RecentlyPlayed {
                        name: d.name.clone(),
                        episode_id: d.item.episode_id.clone(),
                        position: d.item.position,
                        at: since - d.item_ago_millis,
                    }
                }
                _ => PlayingBar::Nothing {},
            },
        };
        PlayingView {
            available,
            bar,
            question: self
                .question
                .as_ref()
                .zip(self.other(at))
                .map(|(q, d)| PlayingQuestion {
                    name: d.name.clone(),
                    same_episode: q.item.same_entry(&d.item),
                    here: q.item.clone(),
                    there: d.item.clone(),
                }),
            moving: self.moving.is_some(),
            offer: status
                .offer
                .clone()
                .filter(|offer| offer.id > self.dismissed),
        }
    }

    // What is known

    /// What the server said still counts.
    fn informed(&self, at: i64) -> bool {
        self.available && (self.live() || self.broke_at.is_some_and(|broke| at < broke + KNOWN_FOR))
    }

    /// The server can be asked.
    fn live(&self) -> bool {
        self.connected && self.confirmed
    }

    /// Another tab of this browser counts as this Device.
    fn same_device(&self, device: &PlayingDevice) -> bool {
        device.here || device.id == self.device_id
    }

    /// The Playing Device, when that is not this app or tab. Nor one of this Device that is no
    /// longer connected: the app was killed or the page reloaded, and nobody is left to move from.
    fn other(&self, at: i64) -> Option<&PlayingDevice> {
        let (status, _) = self.status.as_ref().filter(|_| self.informed(at))?;
        let gone = |d: &PlayingDevice| self.same_device(d) && !d.reachable;
        status.device.as_ref().filter(|d| !d.here && !gone(d))
    }

    fn sounds_elsewhere(&self, at: i64) -> Option<&PlayingDevice> {
        self.other(at).filter(|d| d.state == PlayingState::Playing)
    }

    fn controls(&self, device: &PlayingDevice) -> bool {
        self.controlling.as_ref() == Some(&device.id)
    }

    fn controlled(&self, at: i64) -> Option<&PlayingDevice> {
        self.other(at).filter(|d| self.controls(d))
    }

    /// Where that Device is by now.
    fn there(&self, at: i64, device: &PlayingDevice) -> PlayingItem {
        let since = self.status.as_ref().map_or(at, |(_, since)| *since);
        let as_of = since - device.item_ago_millis;
        match device.state {
            PlayingState::Playing => gone_on(&device.item, at - as_of),
            // Never skip what may not have been heard.
            PlayingState::Lost | PlayingState::Paused => device.item.clone(),
        }
    }

    /// Where to go on from a Device that stopped, and when it was there. A newer place from here
    /// counts instead.
    fn newest(&self, device: &PlayingDevice) -> (PlayingItem, i64) {
        let since = self.status.as_ref().map_or(0, |(_, since)| *since);
        let as_of = since - device.item_ago_millis;
        match (&self.item, self.placed_at) {
            (Some(item), Some(placed)) if placed >= as_of && item.same_entry(&device.item) => {
                (item.clone(), placed)
            }
            _ => (device.item.clone(), as_of),
        }
    }

    /// When the Playlist of this Entry was rewound here.
    fn rewound_at(&self, item: &PlayingItem) -> Option<i64> {
        self.rewound.get(item.playlist_id.as_ref()?).copied()
    }

    /// Where this very Entry plays here now. The Library hears of that a little later.
    fn heard_here(&self, at: i64, item: &PlayingItem) -> Option<f64> {
        let rewound = self.rewound_at(item);
        self.now(at)
            .filter(|here| self.playing && here.same_entry(item))
            .filter(|_| rewound.is_none_or(|rewound| rewound < self.item_at))
            .map(|here| here.position)
    }

    /// The place of a Device that stopped, if that is newer than what the app says of the same
    /// Entry. The app has it from the Library, which hears of it a little later, or not at all
    /// without a connection.
    fn newer_there(&self, at: i64, item: &PlayingItem) -> Option<PlayingItem> {
        let (status, since) = self.status.as_ref()?;
        let device = status
            .device
            .as_ref()
            .filter(|d| !d.here && d.item.same_entry(item) && status.recent.is_none())?;
        let as_of = since - device.item_ago_millis;
        let placed = self
            .item
            .as_ref()
            .filter(|i| i.same_entry(item))
            .and(self.placed_at);
        let rewound = self.rewound_at(item);
        if placed.max(rewound).is_some_and(|here| here >= as_of) {
            return None;
        }
        let further = device.item.position - item.position;
        // The same listening, only saved a little earlier.
        let behind = further > 0.0 && further <= PLACE_LAG;
        // Another run of this very app has nothing that its own Library doesn't.
        let fresh = at - as_of <= PLACE_LIFE && !self.same_device(device);
        // If it still plays by now, that isn't known: this Device is offline.
        (behind || fresh).then(|| device.item.clone())
    }

    /// A time here on the server's clock, never later than it was. See [`super::wire`].
    fn on_server(&self, at: i64) -> i64 {
        at + self.ahead.map_or(0, |(ahead, _)| ahead)
    }

    fn hear_clock(&mut self, at: i64, clock: i64) {
        let ahead = clock - at;
        // The least delayed says most. But the clocks don't run equally fast, so not for long.
        if self
            .ahead
            .is_none_or(|(best, heard)| ahead >= best || at - heard > 60_000)
        {
            self.ahead = Some((ahead, at));
        }
    }

    /// The server thinks that this app or tab is the Playing Device.
    fn is_named(&self) -> bool {
        self.status
            .as_ref()
            .and_then(|(s, _)| s.device.as_ref())
            .is_some_and(|d| d.here)
    }

    /// Whether this app or tab has the role, as far as the server said.
    fn has_it(&self) -> bool {
        self.settled && self.is_named()
    }

    /// The server says that this Device plays, but it is silent.
    fn is_wronged(&self) -> bool {
        self.settled
            && !(self.playing || self.starting || self.yielding)
            && self.moving.is_none()
            && self.status.as_ref().is_some_and(|(s, _)| {
                s.device
                    .as_ref()
                    .is_some_and(|d| d.here && d.state == PlayingState::Playing)
            })
    }

    /// Another Device was asked to stop, and may still play.
    fn is_waiting(&self) -> bool {
        self.live() && self.taking.is_some_and(|(_, why, _)| why != TakeFor::Sound)
    }

    /// A Rewind waits for the other Device to stop. The places here change with it, so nothing
    /// is played before.
    fn rewinds(&self) -> bool {
        !self.rewinding.is_empty()
    }

    // The app

    fn player(&mut self, at: i64, item: Option<PlayingItem>, playing: bool) {
        let was = (self.playing, self.item.take());
        let asked = self.starting;
        // The player may say that it is still paused while it loads.
        self.starting &= !playing;
        let same = match (&was.1, &item) {
            (Some(was), Some(now)) => was.same_entry(now),
            (was, now) => was.is_none() && now.is_none(),
        };
        if playing || was.0 {
            self.placed_at = Some(at);
        } else if !same {
            self.placed_at = None;
        }
        if !(playing || was.0 || asked) {
            self.moved_on(was.1.as_ref(), item.as_ref());
        }
        self.item = item;
        self.item_at = at;
        self.playing = playing;
        // Where it stopped is only known now.
        let paused = !playing && self.pausing.take().is_some() && self.held.is_some();
        if self.yielding {
            return;
        }
        if playing {
            self.problem = None;
            self.paused_at = None;
        } else if was.0 {
            self.paused_at = Some(at);
        }
        if playing && !was.0 && !asked {
            // Sound that didn't go through a press, like an app that goes on after an update.
            self.pressed_at = Some(at);
            self.moved = false;
            self.take_sound(at);
        }
        if paused || self.news_about_player(at) {
            self.announce(at);
        }
    }

    /// The Library has a newer place of the Entry that is loaded here, paused. It counts too for
    /// a Play of that Entry which still waits, for an answer or for the other Device.
    fn moved_on(&mut self, was: Option<&PlayingItem>, now: Option<&PlayingItem>) {
        let Some(now) = now.filter(|now| {
            was.is_some_and(|was| was.same_entry(now) && was.position != now.position)
        }) else {
            return;
        };
        let same = |item: &PlayingItem| item.same_entry(now);
        if let Some(q) = self.question.as_mut().filter(|q| !q.exact && same(&q.item)) {
            q.item.position = now.position;
        }
        if let Some(m) = self.moving.as_mut().filter(|m| !m.exact && same(&m.item)) {
            m.newer = Some(now.position);
            // Otherwise the place there counts, as long as it plays.
            if !m.continues {
                m.item.position = now.position;
            }
        }
    }

    fn news_about_player(&self, at: i64) -> bool {
        // Or it will hold it, once the server has answered.
        let taking = matches!(self.taking, Some((_, TakeFor::Sound, _)));
        if !self.playing && self.held.is_none() && !taking {
            return false;
        }
        let Some(last) = &self.announced else {
            return true;
        };
        let expected = last.item.as_ref().map(|i| match last.playing {
            true => gone_on(i, at - last.at),
            false => i.clone(),
        });
        let same = match (&expected, &self.item) {
            (Some(a), Some(b)) => {
                (a.position - b.position).abs() <= SEEK
                    && match (a.sleep, b.sleep) {
                        (
                            Some(PlayingSleep::After {
                                remaining_seconds: a,
                            }),
                            Some(PlayingSleep::After {
                                remaining_seconds: b,
                            }),
                        ) => (a - b).abs() <= SEEK,
                        (a, b) => a == b,
                    }
                    && PlayingItem {
                        position: a.position,
                        sleep: a.sleep,
                        ..b.clone()
                    } == *a
            }
            (None, None) => true,
            _ => false,
        };
        !same || last.playing != self.sounds(at)
    }

    fn press(&mut self, at: i64, button: PlayingButton, can_ask: bool, exact: bool) {
        self.resuming = None;
        self.question = None;
        if let Some(device) = self.controlled(at) {
            let other_episode = matches!(&button, PlayingButton::PlayEntry { item }
                if item.episode_id != device.item.episode_id);
            // An Episode has its own place in each Playlist.
            let same_entry = matches!(&button, PlayingButton::PlayEntry { item }
                if item.same_entry(&device.item));
            let button = match button {
                PlayingButton::PlayEntry { item } if other_episode && can_ask => {
                    let device_id = device.id.clone();
                    self.question = Some(Question {
                        item,
                        picked: true,
                        exact,
                        device_id,
                    });
                    return;
                }
                PlayingButton::PlayEntry { item } if same_entry && exact => {
                    PlayingButton::PlayEntry {
                        item: PlayingItem {
                            position: item.position,
                            ..self.there(at, device)
                        },
                    }
                }
                PlayingButton::PlayEntry { .. } if same_entry => PlayingButton::Play {},
                button => button,
            };
            self.command(at, button);
            return;
        }
        let picked = matches!(button, PlayingButton::PlayEntry { .. });
        let item = match button {
            PlayingButton::PlayEntry { item } => item,
            PlayingButton::Play {} => match self.now(at) {
                Some(item) if !self.playing => item,
                _ => return,
            },
            // Where it goes on isn't known before it is here.
            PlayingButton::Seek { .. } | PlayingButton::Skip { .. } if self.moving.is_some() => {
                return;
            }
            button => {
                self.work(at, button);
                return;
            }
        };
        if self.rewinds() {
            return;
        }
        // It is coming here already.
        if let Some(m) = &self.moving
            && (!picked || (!exact && m.item.same_entry(&item)))
        {
            return;
        }
        if self.moving.is_some() || self.is_waiting() {
            self.begin_move(at, item, picked, exact);
            return;
        }
        let Some(device) = self.sounds_elsewhere(at) else {
            self.start(at, item, picked, exact);
            return;
        };
        if can_ask && !self.same_device(device) {
            let device_id = device.id.clone();
            self.question = Some(Question {
                item,
                picked,
                exact,
                device_id,
            });
            return;
        }
        self.begin_move(at, item, picked, exact);
    }

    fn place(&mut self, at: i64, to: impl FnOnce(f64) -> f64) {
        if let Some(mut item) = self.now(at) {
            item.position = to(item.position).min(item.duration.unwrap_or(f64::MAX));
            self.item = Some(item);
            self.item_at = at;
            self.placed_at = Some(at);
        }
    }

    /// A button that never starts sound, for the player here.
    fn work(&mut self, at: i64, button: PlayingButton) {
        match button {
            PlayingButton::Pause {} => {
                self.abandon();
                self.starting = false;
            }
            // Play may follow before the player has said where it is now.
            PlayingButton::Seek { position } => self.place(at, |_| position),
            PlayingButton::Skip { seconds } => self.place(at, |now| (now + seconds).max(0.0)),
            _ => {}
        }
        self.out.effects.push(PlayingEffect::Do { button });
    }

    fn choose(&mut self, at: i64, choice: PlayingChoice) {
        let question = self.question.take();
        let there = self.other(at).map(|d| match d.state {
            PlayingState::Playing => (d.id.clone(), d.state, Some(self.there(at, d))),
            // After an hour or a Rewind nothing is offered.
            _ => {
                let (item, as_of) = self.newest(d);
                let offered = d.state == PlayingState::Lost || at - as_of <= RECENT;
                (d.id.clone(), d.state, offered.then_some(item))
            }
        });
        match (choice, there) {
            (
                PlayingChoice::MoveHere | PlayingChoice::PlayHere | PlayingChoice::ContinueHere,
                Some((_, state, there)),
            ) => {
                let (item, picked, exact) = match (question, there) {
                    _ if self.rewinds() => return,
                    (Some(q), _) => (q.item, q.picked, q.exact),
                    (None, Some(there)) => (there, false, false),
                    (None, None) => return,
                };
                match state {
                    PlayingState::Playing => self.begin_move(at, item, picked, exact),
                    _ => self.start(at, item, picked, exact),
                }
            }
            (PlayingChoice::Control, Some((id, ..))) => self.controlling = Some(id),
            (PlayingChoice::PlayThere, Some((id, _, there))) => {
                if let Some(q) = question {
                    self.controlling = Some(id);
                    // It may have got to that Entry by itself while the question stood.
                    let same = there.is_some_and(|t| t.same_entry(&q.item)) && !q.exact;
                    let button = match same {
                        true => PlayingButton::Play {},
                        false => PlayingButton::PlayEntry { item: q.item },
                    };
                    self.command(at, button);
                }
            }
            (PlayingChoice::ReleaseControl, _) => self.controlling = None,
            (PlayingChoice::Jump | PlayingChoice::DismissJump, _) => {
                let offer = self.status.as_ref().and_then(|(s, _)| s.offer.clone());
                if let Some(offer) = offer {
                    self.dismissed = offer.id;
                    let here = self.item.as_ref().is_some_and(|i| {
                        i.episode_id == offer.episode_id && i.playlist_id == offer.playlist_id
                    });
                    if choice == PlayingChoice::Jump && here {
                        let position = offer.position;
                        self.work(at, PlayingButton::Seek { position });
                    }
                }
            }
            (PlayingChoice::Cancel, _) => self.abandon(),
            _ => {}
        }
    }

    /// Nothing plays elsewhere, or it can't be known: start at once.
    fn start(&mut self, at: i64, item: PlayingItem, picked: bool, exact: bool) {
        self.abandon();
        let item = if exact {
            item
        } else if let Some(position) = self.heard_here(at, &item) {
            PlayingItem { position, ..item }
        } else if let Some(there) = self.newer_there(at, &item) {
            there
        } else {
            item
        };
        self.pressed_at = Some(at);
        self.sound(at, item, picked);
        self.take_sound(at);
    }

    fn sound(&mut self, at: i64, item: PlayingItem, picked: bool) {
        self.abandon();
        self.moved = false;
        self.starting = true;
        self.pausing = None;
        self.problem = None;
        self.controlling = None;
        self.question = None;
        self.item = Some(item.clone());
        self.item_at = at;
        self.placed_at = Some(at);
        self.out.effects.push(PlayingEffect::Start { item, picked });
    }

    /// Sound started here: the others have to know, but it doesn't wait for them.
    fn take_sound(&mut self, at: i64) {
        if self.has_it() || !self.live() {
            return;
        }
        if let Some(item) = self.now(at) {
            let pressed_at = self.pressed_at.unwrap_or(at);
            self.take(at, TakeFor::Sound, item, (true, false), None, pressed_at);
        }
    }

    fn begin_move(&mut self, at: i64, item: PlayingItem, picked: bool, exact: bool) {
        self.abandon();
        self.controlling = None;
        self.question = None;
        // When it was on its way here already, the server has the place.
        let device = self
            .status
            .as_ref()
            .filter(|_| self.informed(at))
            .and_then(|(s, _)| s.device.as_ref())
            .filter(|d| !d.here || self.is_waiting());
        let same = device
            .filter(|d| d.item.same_entry(&item) && !exact)
            .map(|d| (self.there(at, d), d.item.clone()));
        let from = device.map(|d| Source {
            device_id: d.id.clone(),
            name: d.name.clone(),
            press: d.press,
        });
        let continues = same.is_some();
        // By now it is probably further, so buffer there. But that it got there is a guess, and
        // what wasn't heard must not be skipped.
        let (soon, item) = same.unwrap_or_else(|| (item.clone(), item));
        let id = self.id();
        self.out
            .effects
            .push(PlayingEffect::Prepare { id, item: soon });
        self.moving = Some(Move {
            id,
            item,
            continues,
            picked: picked && !continues,
            exact,
            newer: None,
            phase: Phase::Preparing,
            since: at,
            pressed_at: at,
            from,
        });
    }

    fn prepared(&mut self, at: i64, id: u64) {
        let nobody = self.sounds_elsewhere(at).is_none();
        let Some(m) = self.moving.as_mut().filter(|m| m.id == id) else {
            return;
        };
        if let Some(position) = m.newer.filter(|_| nobody && m.phase == Phase::Preparing) {
            m.item.position = position;
        }
        let m = m.clone();
        match m.phase {
            Phase::Preparing if self.live() => {
                if let Some(m) = &mut self.moving {
                    m.phase = Phase::Taking;
                    m.since = at;
                }
                let from = m.from.map(|from| from.press);
                let how = (true, m.continues);
                self.take(at, TakeFor::Move(id), m.item, how, from, m.pressed_at);
            }
            // The server went away meanwhile. This Device plays by itself, as when offline.
            Phase::Preparing | Phase::PreparingAgain => {
                self.moving = None;
                self.pressed_at = Some(m.pressed_at);
                self.sound(at, m.item, m.picked);
            }
            Phase::Taking => {}
        }
    }

    fn cannot_play_here(&mut self, at: i64) {
        let late = self
            .moving
            .take()
            .is_some_and(|m| m.phase != Phase::Preparing);
        self.tell(PlayingMessage::CannotPlayHere {});
        if late {
            self.problem = Some(PlayingProblem::CannotPlay);
            self.announce(at);
        }
    }

    fn abandon(&mut self) {
        if let Some(m) = self.moving.take() {
            self.out.effects.push(PlayingEffect::Abandon { id: m.id });
        }
    }

    fn wants_to_resume(&mut self, at: i64, reason: ResumeReason) {
        if self.playing || self.moved || self.item.is_none() {
            return;
        }
        if !self.known {
            // No server that keeps track: as ever.
            if let Some(item) = self.item.clone() {
                self.sound(at, item, false);
            }
            return;
        }
        self.resuming = Some((reason, at + RESUME_WAIT));
        // What the connection said before the interruption may be old.
        self.settled = false;
        self.announce(at);
    }

    /// Whatever waits to start here doesn't any more, and what plays pauses. Another Device that
    /// is controlled plays on.
    fn output_lost(&mut self, at: i64) {
        self.resuming = None;
        if self.playing || self.starting {
            self.work(at, PlayingButton::Pause {});
        } else {
            self.abandon();
        }
    }

    /// Playback moved to another Device before this one had started. Or `None`: nobody says.
    fn overtaken(&mut self, by: Option<&PlayingDevice>) {
        if self.moving.is_none() {
            return;
        }
        self.abandon();
        match by {
            Some(device) if self.same_device(device) => {}
            Some(device) => {
                let name = device.name.clone();
                self.tell(PlayingMessage::Moved { name });
            }
            None => {
                let name = self.last_other.clone();
                self.tell(PlayingMessage::NoAnswer { name });
            }
        }
    }

    /// Whether playback is still here is known now, or won't be.
    fn resume(&mut self, at: i64) {
        let Some((reason, until)) = self.resuming else {
            return;
        };
        // The app was suspended meanwhile. Sound that comes so late surprises.
        if at >= until - RESUME_WAIT + COMMAND_LIFE_MILLIS {
            self.resuming = None;
            return;
        }
        let nobody = self
            .status
            .as_ref()
            .is_some_and(|(s, _)| s.device.is_none());
        let stays = if !self.known {
            // It turned out to be a server that doesn't keep track.
            true
        } else if self.settled && self.connected {
            self.has_it() || nobody
        } else if at >= until {
            // Unknown. A call that ends on a phone without a network goes on, as ever. A
            // computer that wakes up in another room must not.
            reason == ResumeReason::Interruption
        } else {
            return;
        };
        self.resuming = None;
        if let Some(item) = self.item.clone().filter(|_| stays) {
            self.sound(at, item, false);
            self.take_sound(at);
        }
    }

    fn wants_to_rewind(&mut self, at: i64, playlist_id: String) {
        let ours = |item: &PlayingItem| item.playlist_id.as_ref() == Some(&playlist_id);
        let coming = self.moving.as_ref().is_some_and(|m| ours(&m.item));
        if coming {
            self.abandon();
        }
        let there = self
            .sounds_elsewhere(at)
            .filter(|d| ours(&d.item))
            .map(|d| (self.there(at, d), d.press));
        let again = self.rewinding.iter().any(|(id, _)| *id == playlist_id);
        let stops = coming || again || there.is_some();
        let waits = self.live()
            && match (&mut self.taking, there) {
                // It was asked to stop already: for a Rewind just before, or for a move that
                // ends now.
                (Some((_, why @ (TakeFor::Rewind | TakeFor::Move(_)), _)), _) if stops => {
                    *why = TakeFor::Rewind;
                    true
                }
                (None, Some((item, press))) => {
                    self.take(at, TakeFor::Rewind, item, (false, true), Some(press), at);
                    true
                }
                _ => false,
            };
        if waits {
            self.rewinding.push((playlist_id, at));
        } else {
            self.rewound.insert(playlist_id.clone(), at);
            self.out.effects.push(PlayingEffect::Rewind { playlist_id });
        }
    }

    /// The other Device has stopped, or it took too long. Every Rewind that waited ends here.
    fn rewind(&mut self, at: i64) {
        let mut dropped = false;
        for (playlist_id, since) in std::mem::take(&mut self.rewinding) {
            self.out.effects.push(if at < since + TAKE_LIFE {
                self.rewound.insert(playlist_id.clone(), at);
                PlayingEffect::Rewind { playlist_id }
            } else {
                dropped = true;
                PlayingEffect::RewindDropped { playlist_id }
            });
        }
        if dropped {
            let name = self.last_other.clone();
            self.tell(PlayingMessage::NoAnswer { name });
        } else {
            // Where that leaves the Episode here, the player says next.
            self.announce_again &= self.item.is_none();
        }
    }

    fn yielded(&mut self, at: i64, item: PlayingItem) {
        if !std::mem::replace(&mut self.yielding, false) {
            return;
        }
        self.item = Some(item);
        self.item_at = at;
        self.placed_at = Some(at);
        self.playing = false;
        self.starting = false;
        self.paused_at = Some(at);
        self.give_up();
    }

    /// Says where this Device stopped, for the one that waits for it.
    fn give_up(&mut self) {
        if let (Some(takeover), Some(item)) = (self.held.take(), self.item.clone()) {
            self.send(PlayingAction::Yield { takeover, item });
        }
        self.announced = None;
    }

    // The server

    fn send(&mut self, action: PlayingAction) -> u64 {
        let id = self.id();
        self.out.requests.push(PlayingRequestOut { id, action });
        id
    }

    fn id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    fn tell(&mut self, message: PlayingMessage) {
        self.out.effects.push(PlayingEffect::Tell { message });
    }

    /// The loaded Episode, where it is by now.
    fn now(&self, at: i64) -> Option<PlayingItem> {
        let item = self.item.as_ref()?;
        Some(match self.playing {
            true => gone_on(item, at - self.item_at),
            false => item.clone(),
        })
    }

    /// Whether sound comes from here, or will at once.
    fn sounds(&self, at: i64) -> bool {
        self.starting || (self.playing && self.pausing.is_none_or(|until| at >= until))
    }

    fn announce(&mut self, at: i64) {
        if !self.live() || self.yielding {
            return;
        }
        if self.announcing.is_some() || self.taking.is_some() {
            self.announce_again = true;
            return;
        }
        let playing = self.sounds(at);
        // A Device with nothing to say isn't one that paused.
        let named = self.held.is_some() || self.unsure || self.is_named();
        let item = self
            .now(at)
            .filter(|_| playing || named || self.resuming.is_some());
        if item.is_none() && !named {
            self.settled = true;
            return;
        }
        self.retry_at = None;
        self.announce_again = false;
        self.announced = Some(Announced {
            item: item.clone(),
            playing,
            at,
        });
        let unloaded = item.is_none();
        let action = self.announcement(item, playing);
        self.announcing = Some(self.send(action));
        if unloaded {
            self.held = None;
        }
    }

    fn announcement(&self, item: Option<PlayingItem>, playing: bool) -> PlayingAction {
        PlayingAction::Announce {
            takeover: self.held,
            item,
            playing,
            pressed_at: self.pressed_at.map(|pressed| self.on_server(pressed)),
            pressed_since: self.pressed_at > self.press_told_at,
            problem: self.problem,
            handled: self.handled.clone(),
        }
    }

    /// The last word: nothing plays here any more.
    fn leave(&mut self, at: i64) {
        let last = self.now(at);
        let was = self.playing || self.starting || self.yielding;
        self.playing = false;
        self.starting = false;
        self.resuming = None;
        self.moving = None;
        for (playlist_id, _) in std::mem::take(&mut self.rewinding) {
            let dropped = PlayingEffect::RewindDropped { playlist_id };
            self.out.effects.push(dropped);
        }
        // What is on its way may never be sent.
        let owes = was
            || self.taking.is_some()
            || self.announcing.is_some()
            || self.unsure
            || self.news_about_player(at);
        let named = self.held.is_some() || self.is_named() || self.taking.is_some() || self.unsure;
        if self.live() && owes && named {
            let action = match self.held.filter(|_| self.yielding) {
                Some(takeover) => last.map(|item| PlayingAction::Yield { takeover, item }),
                None => Some(self.announcement(last, false)),
            };
            if let Some(action) = action {
                self.send(action);
            }
        }
        // Nothing may follow.
        self.connected = false;
        self.announce_again = false;
        self.retry_at = None;
    }

    fn take(
        &mut self,
        at: i64,
        why: TakeFor,
        item: PlayingItem,
        (playing, continues): (bool, bool),
        from: Option<i64>,
        pressed_at: i64,
    ) {
        self.announced = Some(Announced {
            item: Some(item.clone()),
            playing,
            at,
        });
        let id = self.send(PlayingAction::Take {
            item,
            playing,
            continues,
            from,
            pressed_at: self.on_server(pressed_at),
            asked_at: self.on_server(at),
        });
        self.taking = Some((id, why, at));
    }

    fn command(&mut self, at: i64, button: PlayingButton) {
        let Some(device) = self.other(at) else {
            return;
        };
        let (takeover, episode_id) = (device.takeover, device.item.episode_id.clone());
        let command = format!("{}-{}", self.instance, self.next + 1);
        let request = self.send(PlayingAction::Command {
            takeover,
            episode_id,
            id: command.clone(),
            pressed_at: self.on_server(at),
            button,
        });
        self.pressed.push(Pressed {
            request,
            command,
            at,
        });
    }

    /// What the server has said later than this.
    fn heard_since(&self, status: &PlayingStatus) -> Option<&PlayingStatus> {
        let (last, _) = self.status.as_ref()?;
        (last.revision > status.revision).then_some(last)
    }

    fn received(&mut self, at: i64, status: PlayingStatus) {
        // Answers and messages can overtake each other. And when only the clock is new, a place
        // that is as old as before must not move.
        let known = self.heard_since(&status).is_some()
            || (self.status.as_ref()).is_some_and(|(last, _)| last.same_as(&status));
        if known {
            self.hear_clock(at, status.clock);
            self.follow(at);
        } else {
            self.adopt(at, status);
        }
    }

    fn adopt(&mut self, at: i64, status: PlayingStatus) {
        self.hear_clock(at, status.clock);
        if let Some(device) = status.device.as_ref().filter(|d| !d.here) {
            let before = self.pressed.len();
            self.pressed
                .retain(|p| !device.handled.contains(&p.command));
            let done = self.pressed.len() < before;
            // Sound may fail a while after the button was pressed over there.
            let last = self.status.as_ref().and_then(|(s, _)| s.device.as_ref());
            let new = self.controls(device)
                && last.is_some_and(|l| l.id == device.id && l.problem != device.problem);
            if (done || new)
                && let Some(problem) = device.problem
            {
                let name = device.name.clone();
                self.tell(match problem {
                    PlayingProblem::NeedsClick => PlayingMessage::NeedsClick { name },
                    PlayingProblem::CannotPlay => PlayingMessage::CannotPlayThere { name },
                });
            }
            self.last_other.clone_from(&device.name);
        } else {
            self.pressed.clear();
        }
        self.status = Some((status, at));
        self.follow(at);
    }

    /// Goes by what the server said last.
    fn follow(&mut self, at: i64) {
        let Some(device) = self.status.as_ref().map(|(s, _)| s.device.clone()) else {
            return;
        };
        if let Some(d) = &device {
            let gone = d.state == PlayingState::Lost
                || (d.state == PlayingState::Paused && !d.reachable)
                || d.here;
            if self.controls(d) && gone || self.controlling.is_some() && !self.controls(d) {
                self.controlling = None;
            }
            // The question was about that Device playing.
            if self
                .question
                .as_ref()
                .is_some_and(|q| q.device_id != d.id || gone)
            {
                self.question = None;
            }
        } else {
            self.controlling = None;
            self.question = None;
        }
        // Until the server has heard what plays here, it can't have decided about it. And a
        // takeover on its way will be answered.
        if !self.settled || self.taking.is_some() || self.yielding {
            return;
        }
        // Play was pressed here just before this got here, and the server hasn't heard of it. It
        // may be the later press, so ask before anything stops.
        let elsewhere = device.as_ref().is_some_and(|d| !d.here);
        let sounds = self.playing || self.starting;
        if elsewhere && sounds && self.held.is_some() && self.pressed_at > self.press_told_at {
            let asked = self.announced.as_ref().map(|a| a.at);
            if self.announcing.is_none() || asked < self.pressed_at {
                self.announce(at);
            }
            return;
        }
        match device {
            Some(d) if d.here => {
                self.held = Some(d.takeover);
                let waiting = self.status.as_ref().is_some_and(|(s, _)| s.commands > 0);
                if waiting && self.claiming.is_none() {
                    let id = self.send(PlayingAction::Claim {});
                    self.claiming = Some((id, at));
                }
            }
            Some(d) => {
                match self.moving.as_ref().map(|m| (m.phase, m.from.as_ref())) {
                    // It was here already, and never made a sound.
                    Some((Phase::PreparingAgain, _)) => {
                        let item = self.moving.as_ref().map(|m| m.item.clone());
                        if let (Some(takeover), Some(item)) = (self.held.take(), item) {
                            self.send(PlayingAction::Yield { takeover, item });
                        }
                        self.announced = None;
                        self.moved = true;
                        self.overtaken(Some(&d));
                    }
                    Some((_, from))
                        if d.state == PlayingState::Playing
                            && from.is_none_or(|from| from.device_id != d.id) =>
                    {
                        self.overtaken(Some(&d));
                    }
                    _ => {}
                }
                if sounds || self.held.is_some() {
                    self.moved = true;
                    self.resuming = None;
                }
                if sounds {
                    self.starting = false;
                    self.yielding = true;
                    self.out.effects.push(PlayingEffect::PauseAndReport {});
                    if !self.same_device(&d) {
                        self.tell(PlayingMessage::Moved { name: d.name });
                    }
                } else if self.held.is_some() {
                    self.give_up();
                }
            }
            // The server forgot, or this Device was never announced.
            None if self.playing || self.held.is_some() => self.announce(at),
            None => {}
        }
    }

    fn answered(&mut self, at: i64, id: u64, answer: PlayingAnswer) {
        if self.announcing == Some(id) {
            self.announcing = None;
            self.settled = self.connected;
            self.unsure = false;
            // Whoever it decided for, the server knows of that press now.
            self.press_told_at = self.announced.as_ref().map(|a| a.at);
            self.received(at, answer.status().clone());
            return;
        }
        if let Some((_, why, since)) = self.taking.take_if(|t| t.0 == id) {
            self.taken(at, why, since, answer);
            return;
        }
        if let Some((_, since)) = self.claiming.take_if(|c| c.0 == id) {
            let status = answer.status().clone();
            if let PlayingAnswer::Commands { commands, .. } = answer {
                self.obey(at, at - since, commands, &status);
            }
            self.received(at, status);
            return;
        }
        if let Some(i) = self.pressed.iter().position(|p| p.request == id)
            && let PlayingAnswer::Refused { reason, status } = &answer
        {
            self.pressed.remove(i);
            let name = self.name_there(status);
            self.tell(match reason {
                PlayingRefusal::Unreachable | PlayingRefusal::Busy => {
                    PlayingMessage::NoAnswer { name }
                }
                _ => PlayingMessage::Changed { name },
            });
        }
        self.received(at, answer.status().clone());
    }

    fn taken(&mut self, at: i64, why: TakeFor, since: i64, answer: PlayingAnswer) {
        self.settled = self.connected;
        self.unsure = false;
        // For the other two, the Take said what plays here.
        self.announce_again |= matches!(why, TakeFor::Rewind | TakeFor::Nothing);
        let status = answer.status().clone();
        if !matches!(answer, PlayingAnswer::Refused { .. }) {
            self.press_told_at = Some(since);
        }
        // It was here only until this answer arrived: another Device has taken over since.
        let since_then = self.heard_since(&status).and_then(|s| s.device.clone());
        if let PlayingAnswer::Taken { takeover, item, .. } = &answer
            && let Some(device) = &since_then
            && !device.here
            && device.takeover > *takeover
            && why != TakeFor::Sound
        {
            self.held = None;
            self.moved = true;
            // That one may wait for the place, and what is loaded here isn't it.
            self.send(PlayingAction::Yield {
                takeover: *takeover,
                item: item.clone(),
            });
            match why {
                TakeFor::Rewind => self.rewind(at),
                TakeFor::Move(id) if self.moving.as_ref().is_some_and(|m| m.id == id) => {
                    self.overtaken(Some(device));
                }
                _ => {}
            }
            self.received(at, status);
            return;
        }
        match answer {
            PlayingAnswer::Taken { takeover, item, .. } => {
                self.held = Some(takeover);
                self.moved = false;
                match why {
                    TakeFor::Sound | TakeFor::Nothing => {}
                    TakeFor::Rewind => self.rewind(at),
                    TakeFor::Move(id) => self.arrive(at, id, item),
                }
            }
            PlayingAnswer::Superseded { takeover, .. } => {
                self.held = Some(takeover);
                match why {
                    TakeFor::Sound | TakeFor::Nothing => {}
                    TakeFor::Rewind => self.rewind(at),
                    TakeFor::Move(id) => {
                        self.held = None;
                        if self.moving.as_ref().is_some_and(|m| m.id == id) {
                            let by = since_then.as_ref().or(status.device.as_ref());
                            self.overtaken(by);
                        }
                    }
                }
            }
            // It got there too late to change anything.
            PlayingAnswer::Refused { .. } => match why {
                // What plays here is still news, and may have been pressed last.
                TakeFor::Sound => {
                    self.settled = false;
                    self.announce_again = true;
                }
                TakeFor::Nothing => {}
                TakeFor::Rewind => self.rewind(at),
                TakeFor::Move(id) => {
                    if self.moving.as_ref().is_some_and(|m| m.id == id) {
                        self.overtaken(None);
                    }
                }
            },
            _ => {}
        }
        self.received(at, status);
    }

    /// The other Device has stopped. Go on where it was. What is loaded here stays until then:
    /// when the move was cancelled, playback is here, paused.
    fn arrive(&mut self, at: i64, id: u64, item: PlayingItem) {
        let Some(m) = self.moving.clone().filter(|m| m.id == id) else {
            return;
        };
        if item.same_entry(&m.item) {
            self.moving = None;
            self.pressed_at = Some(m.pressed_at);
            // The server only repeats what this Device picked, and here it may be newer by now.
            let mut item = if m.continues { item } else { m.item.clone() };
            // Nor did it hear of a place since, so what the Library said meanwhile is newer.
            if let Some(newer) = m.newer.filter(|_| item.position == m.item.position) {
                item.position = newer;
            }
            self.sound(at, item, m.picked);
        } else {
            // It went on to another Entry while this one got ready.
            self.pressed_at = Some(m.pressed_at);
            let id = self.id();
            self.out.effects.push(PlayingEffect::Abandon { id: m.id });
            self.out.effects.push(PlayingEffect::Prepare {
                id,
                item: item.clone(),
            });
            self.moving = Some(Move {
                id,
                item,
                phase: Phase::PreparingAgain,
                since: at,
                ..m
            });
        }
    }

    fn failed(&mut self, at: i64, id: u64, unavailable: bool) {
        if self.announcing == Some(id) {
            self.announcing = None;
            self.retry_at = Some(at + RETRY);
        } else if let Some((_, why, _)) = self.taking.take_if(|t| t.0 == id) {
            self.settled = false;
            self.unsure = !unavailable;
            self.retry_at = Some(at + RETRY);
            match why {
                TakeFor::Sound | TakeFor::Nothing => {}
                TakeFor::Rewind => self.rewind(at),
                TakeFor::Move(id) => {
                    if let Some(m) = self.moving.take_if(|m| m.id == id) {
                        // As when offline: it plays here, and is settled later.
                        self.pressed_at = Some(m.pressed_at);
                        self.sound(at, m.item, m.picked);
                    }
                }
            }
        } else if self.claiming.take_if(|c| c.0 == id).is_some() {
            // The commands are too old by the time it could be asked again.
        } else if let Some(i) = self.pressed.iter().position(|p| p.request == id) {
            self.pressed.remove(i);
            self.no_answer(at);
        }
        if unavailable {
            self.without_server();
        }
    }

    fn no_answer(&mut self, at: i64) {
        let name = self.other(at).map_or(&self.last_other, |d| &d.name).clone();
        self.tell(PlayingMessage::NoAnswer { name });
    }

    /// It was put back to a version from before 13, or never had one. What a newer one said is
    /// from before, and the places in the Library count alone.
    fn without_server(&mut self) {
        self.status = None;
        self.question = None;
        self.controlling = None;
        self.available = false;
        self.confirmed = false;
        self.known = false;
        self.held = None;
        self.unsure = false;
    }

    /// Carries out what another Device asked of this one, if it is still about what plays here.
    fn obey(&mut self, at: i64, took: i64, commands: Vec<PlayingCommand>, status: &PlayingStatus) {
        let ours = status
            .device
            .as_ref()
            .is_some_and(|d| d.here && Some(d.takeover) == self.held);
        for command in commands {
            let ago = command.ago_millis + took.max(0);
            let late = ago >= COMMAND_LIFE_MILLIS;
            let loaded = self.item.as_ref().map(|i| i.episode_id.as_str());
            if late || !ours || self.yielding || loaded != Some(command.episode_id.as_str()) {
                continue;
            }
            self.resuming = None;
            match command.button {
                PlayingButton::Play {} => {
                    let paused = !self.playing || self.pausing.is_some();
                    if let Some(item) = self.now(at).filter(|_| paused) {
                        self.pressed_at = Some(at - ago);
                        self.sound(at, item, false);
                    }
                }
                PlayingButton::PlayEntry { mut item } => {
                    // A timer that runs here goes on, as when the Episode is picked here.
                    let runs = self.now(at).and_then(|here| here.sleep);
                    let runs = runs.filter(|s| matches!(s, PlayingSleep::After { .. }));
                    item.sleep = item.sleep.or(runs);
                    self.pressed_at = Some(at - ago);
                    self.sound(at, item, true);
                }
                button => {
                    if matches!(button, PlayingButton::Pause {}) {
                        self.pausing = self.playing.then_some(at + PAUSE_WAIT);
                    }
                    self.work(at, button);
                }
            }
            self.handled.push(command.id);
            if self.handled.len() > HANDLED {
                self.handled.remove(0);
            }
            self.announce_again = true;
        }
    }

    fn name_there(&self, status: &PlayingStatus) -> String {
        let device = |s: &PlayingStatus| s.device.as_ref().map(|d| d.name.clone());
        self.status
            .as_ref()
            .and_then(|(s, _)| device(s))
            .or_else(|| device(status))
            .unwrap_or_default()
    }

    /// What had its time before this came in, so that it can't count any more. A Tick may be
    /// late: the app was suspended, or the computer slept.
    ///
    /// The other deadlines wait until after the event, see [`Self::finish`]: what comes in
    /// there is the better answer, or a press that takes the place of what waited.
    fn expire(&mut self, at: i64) {
        if let Some(m) = &self.moving {
            let (phase, id) = (m.phase, m.id);
            match phase {
                Phase::Taking if at >= m.since + TAKE_LIFE => self.overtaken(None),
                Phase::Preparing | Phase::PreparingAgain if at >= m.since + PREPARE_LIFE => {
                    self.out.effects.push(PlayingEffect::Abandon { id });
                    self.cannot_play_here(at);
                }
                _ => {}
            }
        }
        if self.connected && !self.confirmed && at >= self.connected_at + OLDER_AFTER {
            self.without_server();
        }
        if !self.informed(at) {
            self.controlling = None;
            self.question = None;
        }
    }

    /// Everything that is due by now, whatever came in.
    fn finish(&mut self, at: i64) -> PlayingOutput {
        self.expire(at);
        if let Some((_, since)) = self.rewinding.first()
            && at >= since + REWIND_WAIT
        {
            if let Some((_, why @ TakeFor::Rewind, _)) = &mut self.taking {
                *why = TakeFor::Nothing;
            }
            self.rewind(at);
        }
        self.resume(at);
        while let Some(i) = self.pressed.iter().position(|p| at >= p.at + COMMAND_WAIT) {
            self.pressed.remove(i);
            self.no_answer(at);
        }
        if self.paused_at.is_some_and(|paused| at >= paused + LINGER) {
            self.paused_at = None;
        }
        // It was told to stop and plays on, so say so.
        let plays_on = self.pausing.is_some_and(|until| at >= until);
        if plays_on {
            self.pausing = None;
        }
        let due = self.announce_again
            || plays_on
            || self
                .retry_at
                .map_or_else(|| self.is_wronged(), |retry| at >= retry)
            || (self.settled
                && self.playing
                && self
                    .announced
                    .as_ref()
                    .is_none_or(|a| at >= a.at + ANNOUNCE_EVERY));
        if due && self.announcing.is_none() && self.taking.is_none() {
            self.announce_again = false;
            self.retry_at = None;
            self.announce(at);
        }
        std::mem::take(&mut self.out)
    }
}

pub(crate) fn gone_on(item: &PlayingItem, millis: i64) -> PlayingItem {
    let seconds = millis.max(0) as f64 / 1000.0;
    let end = item.duration.unwrap_or(f64::MAX).max(item.position);
    PlayingItem {
        position: (item.position + seconds * item.speed).min(end),
        sleep: item.sleep.map(|sleep| match sleep {
            PlayingSleep::After { remaining_seconds } => PlayingSleep::After {
                remaining_seconds: (remaining_seconds - seconds).max(0.0),
            },
            sleep => sleep,
        }),
        ..item.clone()
    }
}
