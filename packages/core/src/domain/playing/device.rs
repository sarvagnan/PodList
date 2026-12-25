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
//! Only [`PlayingEffect::Start`] starts sound. It comes right after a press here, a command
//! that is younger than 5 seconds, or the end of an interruption that nothing overtook.

use super::wire::*;
use crate::domain::types::DeviceKind;
use serde::{Deserialize, Serialize};

/// A playing Device says so this often.
const ANNOUNCE_EVERY: i64 = 10_000;
const RETRY: i64 = 2_000;
/// After the connection breaks, what was known counts this long. Then this Device is offline.
const KNOWN_FOR: i64 = 10_000;
/// A takeover that was answered later than this doesn't start sound any more.
const TAKE_LIFE: i64 = 10_000;
const PREPARE_LIFE: i64 = 30_000;
const COMMAND_WAIT: i64 = COMMAND_LIFE_MILLIS + 1_000;
const RESUME_WAIT: i64 = 3_000;
/// A Device that paused keeps its connection for this long, so it can be controlled.
const LINGER: i64 = 60_000;
/// The other Device's place counts for this long after it paused. By then it has synced.
const PLACE_LIFE: i64 = 120_000;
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
    /// A person chose Rewind for this Playlist.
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
    /// Go on with the Rewind.
    Rewind {},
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
    /// True: Move here or Control. False: play it here or there.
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
    item: PlayingItem,
    continues: bool,
    picked: bool,
    phase: Phase,
    since: i64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum TakeFor {
    /// Sound has started here already.
    Sound,
    Move,
    Rewind,
}

#[derive(Debug, Clone)]
struct Question {
    item: PlayingItem,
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
    playing: bool,
    /// Sound was asked for with `Start` and the player hasn't said yet that it plays.
    starting: bool,
    pressed_at: Option<i64>,
    /// When the server had last heard of a press here.
    press_told_at: Option<i64>,
    paused_at: Option<i64>,
    problem: Option<PlayingProblem>,
    handled: Vec<String>,

    connected: bool,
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
    /// The takeover this Device holds, or held when it was last heard.
    held: Option<i64>,
    /// Playback went to another Device and hasn't been started here since.
    moved: bool,

    announcing: Option<u64>,
    announced: Option<Announced>,
    announce_again: bool,
    retry_at: Option<i64>,
    taking: Option<(u64, TakeFor, i64)>,
    claiming: Option<(u64, i64)>,
    pressed: Vec<Pressed>,
    /// A button was carried out there. Until then, a problem that is announced is its problem.
    done_until: Option<i64>,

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
            playing: false,
            starting: false,
            pressed_at: None,
            press_told_at: None,
            paused_at: None,
            problem: None,
            handled: Vec::new(),
            connected: false,
            broke_at: None,
            confirmed: false,
            available: false,
            known: false,
            settled: false,
            status: None,
            held: None,
            moved: false,
            announcing: None,
            announced: None,
            announce_again: false,
            retry_at: None,
            taking: None,
            claiming: None,
            pressed: Vec::new(),
            done_until: None,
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
                self.problem = Some(match needs_click {
                    true => PlayingProblem::NeedsClick,
                    false => PlayingProblem::CannotPlay,
                });
                self.announce(at);
            }
            PlayingEvent::Yielded { item } => self.yielded(at, item),
            PlayingEvent::WantsToResume { reason } => self.wants_to_resume(at, reason),
            PlayingEvent::WantsToRewind { playlist_id } => self.wants_to_rewind(at, &playlist_id),
            PlayingEvent::Tick {} => {}
        }
        self.finish(at)
    }

    /// The live connection said something.
    pub fn news(&mut self, at: i64, news: PlayingNews) -> PlayingOutput {
        match news {
            PlayingNews::Connected {} => {
                self.connected = true;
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
                self.received(at, status);
                self.confirmed = true;
                self.available = true;
                self.known = true;
                if !self.settled && self.announcing.is_none() {
                    self.announce(at);
                }
            }
            PlayingNews::Answered { id, answer } => self.answered(at, id, answer),
            PlayingNews::Failed { id, unavailable } => self.failed(at, id, unavailable),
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
            self.moving.as_ref().map(|m| m.since + PREPARE_LIFE),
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
        let other = |d: &PlayingDevice| PlayingOther {
            id: d.id.clone(),
            name: d.name.clone(),
            kind: d.kind,
            item: d.item.clone(),
            as_of: since - d.item_ago_millis,
            heard_at: since - d.heard_ago_millis,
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
                    same_episode: q.item.episode_id == d.item.episode_id,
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

    /// Whether this app or tab has the role, as far as the server said.
    fn has_it(&self) -> bool {
        self.settled
            && self
                .status
                .as_ref()
                .and_then(|(s, _)| s.device.as_ref())
                .is_some_and(|d| d.here)
    }

    // The app

    fn player(&mut self, at: i64, item: Option<PlayingItem>, playing: bool) {
        let was = (self.playing, self.item.take());
        let asked = self.starting;
        // The player may say that it is still paused while it loads.
        self.starting &= !playing;
        self.item = item;
        self.item_at = at;
        self.playing = playing;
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
        if self.news_about_player(at) {
            self.announce(at);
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
        !same || last.playing != (self.playing || self.starting)
    }

    fn press(&mut self, at: i64, button: PlayingButton, can_ask: bool, exact: bool) {
        self.resuming = None;
        self.question = None;
        if let Some(device) = self.controlled(at) {
            let other_episode = matches!(&button, PlayingButton::PlayEntry { item }
                if item.episode_id != device.item.episode_id);
            let button = match button {
                PlayingButton::PlayEntry { item } if other_episode && can_ask => {
                    let device_id = device.id.clone();
                    self.question = Some(Question {
                        item,
                        exact,
                        device_id,
                    });
                    return;
                }
                PlayingButton::PlayEntry { .. } if !other_episode => PlayingButton::Play {},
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
            button => {
                if matches!(button, PlayingButton::Pause {}) {
                    self.abandon();
                    self.starting = false;
                }
                self.out.effects.push(PlayingEffect::Do { button });
                return;
            }
        };
        let Some(device) = self.sounds_elsewhere(at) else {
            self.start(at, item, picked, exact);
            return;
        };
        if can_ask && !self.same_device(device) {
            let device_id = device.id.clone();
            self.question = Some(Question {
                item,
                exact,
                device_id,
            });
            return;
        }
        self.begin_move(at, item, picked, exact);
    }

    fn choose(&mut self, at: i64, choice: PlayingChoice) {
        let question = self.question.take();
        let there = self
            .other(at)
            .map(|d| (d.id.clone(), d.state, self.there(at, d)));
        match (choice, there) {
            (
                PlayingChoice::MoveHere | PlayingChoice::PlayHere | PlayingChoice::ContinueHere,
                Some((_, state, there)),
            ) => {
                let (item, picked, exact) = match question {
                    Some(q) => (q.item, true, q.exact),
                    None => (there, false, false),
                };
                match state {
                    PlayingState::Playing => self.begin_move(at, item, picked, exact),
                    _ => self.start(at, item, picked, exact),
                }
            }
            (PlayingChoice::Control, Some((id, ..))) => self.controlling = Some(id),
            (PlayingChoice::PlayThere, Some((id, ..))) => {
                if let Some(q) = question {
                    self.controlling = Some(id);
                    self.command(at, PlayingButton::PlayEntry { item: q.item });
                }
            }
            (PlayingChoice::ReleaseControl, _) => self.controlling = None,
            (PlayingChoice::Jump | PlayingChoice::DismissJump, _) => {
                let offer = self.status.as_ref().and_then(|(s, _)| s.offer.clone());
                if let Some(offer) = offer {
                    self.dismissed = offer.id;
                    let here = self.item.as_ref().map(|i| i.episode_id.as_str());
                    if choice == PlayingChoice::Jump && here == Some(offer.episode_id.as_str()) {
                        self.out.effects.push(PlayingEffect::Do {
                            button: PlayingButton::Seek {
                                position: offer.position,
                            },
                        });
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
        let mut item = item;
        let newer = self
            .status
            .as_ref()
            .is_some_and(|(s, _)| s.recent.is_some());
        let other = self.other(at).filter(|d| {
            let age = at - self.status.as_ref().map_or(at, |(_, since)| *since) + d.item_ago_millis;
            d.item.episode_id == item.episode_id
                && (d.state == PlayingState::Lost || age <= PLACE_LIFE)
        });
        if let Some(device) = other.filter(|_| !newer && !exact) {
            item = PlayingItem {
                playlist_id: item.playlist_id,
                ..self.there(at, device)
            };
        }
        self.pressed_at = Some(at);
        self.sound(at, item, picked);
        self.take_sound(at);
    }

    fn sound(&mut self, at: i64, item: PlayingItem, picked: bool) {
        self.moved = false;
        self.starting = true;
        self.problem = None;
        self.controlling = None;
        self.question = None;
        self.item = Some(item.clone());
        self.item_at = at;
        self.out.effects.push(PlayingEffect::Start { item, picked });
    }

    /// Sound started here: the others have to know, but it doesn't wait for them.
    fn take_sound(&mut self, at: i64) {
        if self.has_it() || !self.live() {
            return;
        }
        if let Some(item) = self.now(at) {
            self.take(at, TakeFor::Sound, item, true, false);
        }
    }

    fn begin_move(&mut self, at: i64, item: PlayingItem, picked: bool, exact: bool) {
        self.abandon();
        self.controlling = None;
        self.question = None;
        let same = self
            .other(at)
            .filter(|d| d.item.episode_id == item.episode_id && !exact)
            .map(|d| self.there(at, d));
        let continues = same.is_some();
        let item = same.unwrap_or(item);
        let id = self.id();
        self.out.effects.push(PlayingEffect::Prepare {
            id,
            item: item.clone(),
        });
        self.moving = Some(Move {
            id,
            item,
            continues,
            picked: picked && !continues,
            phase: Phase::Preparing,
            since: at,
        });
    }

    fn prepared(&mut self, at: i64, id: u64) {
        let Some(m) = self.moving.clone().filter(|m| m.id == id) else {
            return;
        };
        match m.phase {
            Phase::Preparing if self.live() => {
                if let Some(m) = &mut self.moving {
                    m.phase = Phase::Taking;
                    m.since = at;
                }
                self.take(at, TakeFor::Move, m.item, true, m.continues);
            }
            // The server went away meanwhile. This Device plays by itself, as when offline.
            Phase::Preparing | Phase::PreparingAgain => {
                self.moving = None;
                self.pressed_at = Some(m.since);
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

    /// Whether playback is still here is known now, or won't be.
    fn resume(&mut self, at: i64) {
        let Some((reason, until)) = self.resuming else {
            return;
        };
        let nobody = self
            .status
            .as_ref()
            .is_some_and(|(s, _)| s.device.is_none());
        let stays = if self.settled && self.connected {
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

    fn wants_to_rewind(&mut self, at: i64, playlist_id: &str) {
        let there = self
            .sounds_elsewhere(at)
            .filter(|d| d.item.playlist_id.as_deref() == Some(playlist_id))
            .map(|d| self.there(at, d));
        match there {
            Some(item) if self.live() && self.taking.is_none() => {
                self.take(at, TakeFor::Rewind, item, false, true);
            }
            _ => self.out.effects.push(PlayingEffect::Rewind {}),
        }
    }

    fn yielded(&mut self, at: i64, item: PlayingItem) {
        if !std::mem::replace(&mut self.yielding, false) {
            return;
        }
        self.item = Some(item);
        self.item_at = at;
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

    fn announce(&mut self, at: i64) {
        if !self.live() || self.yielding {
            return;
        }
        if self.announcing.is_some() || self.taking.is_some() {
            self.announce_again = true;
            return;
        }
        let playing = self.playing || self.starting;
        // A Device with nothing to say isn't one that paused.
        let item = self
            .now(at)
            .filter(|_| playing || self.held.is_some() || self.resuming.is_some());
        if item.is_none() && self.held.is_none() {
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
        let action = PlayingAction::Announce {
            takeover: self.held,
            item,
            playing,
            pressed_ago_millis: self
                .pressed_at
                .map_or(RECENT * 24, |pressed| (at - pressed).max(0)),
            pressed_since: self.pressed_at > self.press_told_at,
            problem: self.problem,
            handled: self.handled.clone(),
        };
        self.announcing = Some(self.send(action));
        if unloaded {
            self.held = None;
        }
    }

    fn take(&mut self, at: i64, why: TakeFor, item: PlayingItem, playing: bool, continues: bool) {
        self.announced = Some(Announced {
            item: Some(item.clone()),
            playing,
            at,
        });
        let id = self.send(PlayingAction::Take {
            item,
            playing,
            continues,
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
            button,
        });
        self.pressed.push(Pressed {
            request,
            command,
            at,
        });
    }

    fn received(&mut self, at: i64, status: PlayingStatus) {
        // Answers and messages can overtake each other.
        if self.confirmed
            && self
                .status
                .as_ref()
                .is_some_and(|(old, _)| old.revision > status.revision)
        {
            self.follow(at);
            return;
        }
        if let Some(device) = status.device.as_ref().filter(|d| !d.here) {
            let before = self.pressed.len();
            self.pressed
                .retain(|p| !device.handled.contains(&p.command));
            if self.pressed.len() < before {
                self.done_until = Some(at + COMMAND_WAIT);
            }
            // A player can refuse to start a moment after it was told to.
            if let Some(problem) = device.problem
                && self.done_until.take().is_some_and(|until| at < until)
            {
                let name = device.name.clone();
                self.tell(match problem {
                    PlayingProblem::NeedsClick => PlayingMessage::NeedsClick { name },
                    PlayingProblem::CannotPlay => PlayingMessage::CannotPlayThere { name },
                });
            }
        } else {
            self.pressed.clear();
            self.done_until = None;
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
                let sounds = self.playing || self.starting;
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
            if answer.status().device.as_ref().is_some_and(|d| d.here) {
                self.press_told_at = self.announced.as_ref().map(|a| a.at);
            }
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
        self.press_told_at = Some(since);
        self.settled = self.connected;
        // For the other two, the Take said what plays here.
        self.announce_again |= why == TakeFor::Rewind;
        let status = answer.status().clone();
        match answer {
            PlayingAnswer::Taken { takeover, item, .. } => {
                self.held = Some(takeover);
                self.moved = false;
                match why {
                    TakeFor::Sound => {}
                    TakeFor::Rewind => self.out.effects.push(PlayingEffect::Rewind {}),
                    TakeFor::Move => self.arrive(at, since, item),
                }
            }
            PlayingAnswer::Superseded { takeover, .. } => {
                self.held = Some(takeover);
                match why {
                    TakeFor::Sound => {}
                    TakeFor::Rewind => self.out.effects.push(PlayingEffect::Rewind {}),
                    TakeFor::Move => {
                        self.held = None;
                        self.abandon();
                        if let Some(d) = status.device.as_ref().filter(|d| !self.same_device(d)) {
                            let name = d.name.clone();
                            self.tell(PlayingMessage::Moved { name });
                        }
                    }
                }
            }
            _ => {}
        }
        self.received(at, status);
    }

    /// The other Device has stopped. Go on where it was.
    fn arrive(&mut self, at: i64, since: i64, item: PlayingItem) {
        let Some(m) = self.moving.take() else {
            // Cancelled: it stays paused, here.
            self.announce_again = true;
            self.item = Some(item);
            self.item_at = at;
            return;
        };
        self.pressed_at = Some(since);
        if at - since > TAKE_LIFE {
            self.announce_again = true;
            self.item = Some(item);
            self.item_at = at;
            self.out.effects.push(PlayingEffect::Abandon { id: m.id });
        } else if item.episode_id == m.item.episode_id {
            self.sound(at, item, m.picked);
        } else {
            // It went on to the next Episode while this one got ready.
            let id = self.id();
            self.out.effects.push(PlayingEffect::Abandon { id: m.id });
            self.out.effects.push(PlayingEffect::Prepare {
                id,
                item: item.clone(),
            });
            self.item = Some(item.clone());
            self.item_at = at;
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
        if unavailable {
            self.available = false;
            self.confirmed = false;
            self.known = false;
            self.held = None;
        }
        if self.announcing == Some(id) {
            self.announcing = None;
            self.retry_at = Some(at + RETRY);
        } else if let Some((_, why, since)) = self.taking.take_if(|t| t.0 == id) {
            self.settled = false;
            self.retry_at = Some(at + RETRY);
            match why {
                TakeFor::Sound => {}
                TakeFor::Rewind => self.out.effects.push(PlayingEffect::Rewind {}),
                TakeFor::Move => {
                    if let Some(m) = self.moving.take() {
                        if at - since > TAKE_LIFE {
                            self.out.effects.push(PlayingEffect::Abandon { id: m.id });
                        } else {
                            // As when offline: it plays here, and is settled later.
                            self.pressed_at = Some(since);
                            self.sound(at, m.item, m.picked);
                        }
                    }
                }
            }
        } else if self.claiming.take_if(|c| c.0 == id).is_some() {
            // The commands are too old by the time it could be asked again.
        } else if let Some(i) = self.pressed.iter().position(|p| p.request == id) {
            self.pressed.remove(i);
            let name = self
                .other(at)
                .map_or_else(String::new, |device| device.name.clone());
            self.tell(PlayingMessage::NoAnswer { name });
        }
    }

    /// Carries out what another Device asked of this one, if it is still about what plays here.
    fn obey(&mut self, at: i64, took: i64, commands: Vec<PlayingCommand>, status: &PlayingStatus) {
        let ours = status
            .device
            .as_ref()
            .is_some_and(|d| d.here && Some(d.takeover) == self.held);
        for command in commands {
            let late = command.ago_millis + took.max(0) >= COMMAND_LIFE_MILLIS;
            let loaded = self.item.as_ref().map(|i| i.episode_id.as_str());
            if late || !ours || self.yielding || loaded != Some(command.episode_id.as_str()) {
                continue;
            }
            self.resuming = None;
            match command.button {
                PlayingButton::Play {} => {
                    if let Some(item) = self.item.clone().filter(|_| !self.playing) {
                        self.pressed_at = Some(at);
                        self.sound(at, item, false);
                    }
                }
                PlayingButton::PlayEntry { item } => {
                    self.pressed_at = Some(at);
                    self.sound(at, item, true);
                }
                button => {
                    if matches!(button, PlayingButton::Pause {}) {
                        self.starting = false;
                    }
                    self.out.effects.push(PlayingEffect::Do { button });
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

    /// Everything that is due by now, whatever came in.
    fn finish(&mut self, at: i64) -> PlayingOutput {
        if self
            .moving
            .as_ref()
            .is_some_and(|m| m.phase != Phase::Taking && at >= m.since + PREPARE_LIFE)
        {
            if let Some(id) = self.moving.as_ref().map(|m| m.id) {
                self.out.effects.push(PlayingEffect::Abandon { id });
            }
            self.cannot_play_here(at);
        }
        self.resume(at);
        while let Some(i) = self.pressed.iter().position(|p| at >= p.at + COMMAND_WAIT) {
            self.pressed.remove(i);
            let name = self.other(at).map_or_else(String::new, |d| d.name.clone());
            self.tell(PlayingMessage::NoAnswer { name });
        }
        if !self.informed(at) {
            self.controlling = None;
            self.question = None;
        }
        if self.paused_at.is_some_and(|paused| at >= paused + LINGER) {
            self.paused_at = None;
        }
        let due = self.announce_again
            || self.retry_at.is_some_and(|retry| at >= retry)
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

fn gone_on(item: &PlayingItem, millis: i64) -> PlayingItem {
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
