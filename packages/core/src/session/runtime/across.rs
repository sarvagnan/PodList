//! One Device plays at a time (docs/design/playing-across-devices.md), for this session.
//!
//! Every way to work playback becomes a [`PlayingButton`]. With a server, the shared rules
//! ([`PlayingClient`]) get it and answer with what to do. Without one it is done at once.
//! Either way only [`SessionActor::begin_here`] starts sound.

use super::stream::PlaybackDetail;
use super::{InternalMsg, LastPlayback, PlayOrder, SessionActor, ui_chapters};
use crate::domain::play_choices::{self, PlayChoices, Replaced};
use crate::domain::playing::device::{
    PlayingBar, PlayingChoice, PlayingEffect, PlayingEvent, PlayingMessage, PlayingOther,
    PlayingView, ResumeReason, gone_on,
};
use crate::domain::playing::wire::{PlayingButton, PlayingItem, PlayingSleep};
use crate::domain::types::{Change, DeviceKind, Entry, State};
use crate::platform::{MediaControls, NowPlayingMetadata};
use crate::playback::{PlaybackCommand, SleepMode};
use crate::session::{Elsewhere, Event, PlaceOffer, PlayQuestion, Player};
use crate::sync::playing::PlayingServer;
use crate::sync::{
    Health, HttpTransport, PlayingClient, PlayingHost, ServerAddress, SyncClient, SyncTransport,
};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

/// The tools that press a button, so what became of it is known a moment later.
const PRESSES: [&str; 9] = [
    "play",
    "pause",
    "toggle",
    "skip_back",
    "skip_forward",
    "seek",
    "set_speed",
    "play_in_playlist",
    "play_episode",
];
/// A playing Device says where it is at least this often.
const SAY_EVERY: f64 = 10.0;
/// A place that is off by this much is news.
const MOVED: f64 = 2.0;
/// Closer than this, the loaded audio needs no seek.
const SAME_PLACE: f64 = 0.5;
/// The computer slept if its clock moved this much more than the session did.
const SLEPT: Duration = Duration::from_secs(10);
/// How long quitting waits for the server to hear of the pause.
const LAST_WORDS: Duration = Duration::from_millis(1_500);
/// An engine that doesn't say where it stopped doesn't keep the other Device waiting.
const STOP_WAIT: Duration = Duration::from_secs(1);
/// A press is known to the library long before this.
const PRESS_KNOWN: Duration = Duration::from_millis(500);
/// The first protocol with Play choices in the State.
const SHARES_CHOICES: i64 = 13;
/// Where the Library keeps [`SessionActor::unheard`].
const UNHEARD: &str = "unheardPlayChoices";
/// Without a live connection, and after a sync that failed.
const SYNC_EVERY: u64 = 300;
const RETRY_FIRST: u64 = 15;
const RETRY_LAST: u64 = 60;

/// What the speed menu's pick is saved for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum SpeedFor {
    AllPodcasts,
    ThisPodcast,
    /// This Podcast goes back to the speed of all.
    NoLongerThisPodcast,
    /// Whichever of the two what plays goes by, for another Device or a tool, which can't say more.
    #[default]
    WhatPlays,
}

struct Pick {
    episode_id: String,
    playlist_id: String,
    order: PlayOrder,
}

struct Told {
    item: Option<PlayingItem>,
    playing: bool,
    at: Instant,
}

struct Yielding {
    /// The engine has stopped once it has taken this command.
    command: u64,
    sleep: Option<PlayingSleep>,
}

/// Ends its thread when it is dropped.
struct Clock(Arc<AtomicBool>);

impl Drop for Clock {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

/// Play or Pause was pressed for the other Device, which hasn't said yet that it did it. Until
/// then the button shows what was asked, so that a second press means the opposite.
struct Asked {
    plays: bool,
    /// Where the Episode was, and when.
    item: PlayingItem,
    as_of: i64,
    at: Instant,
    /// The library knows of the press.
    known: bool,
}

pub(super) struct Across {
    client: Option<PlayingClient>,
    view: PlayingView,
    asked: Option<Asked>,
    /// What was picked last, for the `Start` that follows.
    pick: Option<Pick>,
    preparing: Option<(u64, Arc<AtomicBool>)>,
    /// What was made ready, in case the Library here doesn't have it.
    prepared: Option<PlaybackDetail>,
    /// The `play_request` that waits for the server to describe its Episode.
    waiting: Option<u64>,
    yielding: Option<Yielding>,
    told: Option<Told>,
    /// Rewinds that wait for the library's word: the Playlist and moment, and whether to sync
    /// first.
    rewinds: Vec<(String, i64, bool)>,
    rewinds_after_sync: Vec<(String, i64)>,
    speed_for: SpeedFor,
    /// The next press goes to a place the listener chose.
    exact: bool,
    /// What the other Device's Episode is called here.
    other: Option<PlaybackDetail>,
    ticking: Option<Clock>,
    /// By the steady clock and the one that goes on while the computer sleeps.
    looked: Option<(Instant, SystemTime)>,
    /// The Entry's Position in the State when it was last looked at.
    followed: Option<(String, f64, i64)>,
    /// The speed that the loaded Episode goes by, as it was saved when last looked at.
    saved_speed: Option<(String, f64)>,
    /// Play choices from before they were shared, or for a server that can't.
    own: PlayChoices,
    /// The protocol of the server, once it has said so.
    version: Option<i64>,
    /// The last message, for whoever has to answer a press.
    said: Option<String>,
    controls: Option<Arc<Controls>>,
    /// The Podcast of the loaded Episode and its own speed.
    podcast: Option<(String, String, Option<f64>)>,
}

impl Across {
    pub(super) fn new(controls: Option<Arc<Controls>>) -> Self {
        Self {
            client: None,
            asked: None,
            view: nothing(),
            pick: None,
            preparing: None,
            prepared: None,
            waiting: None,
            yielding: None,
            told: None,
            rewinds: Vec::new(),
            rewinds_after_sync: Vec::new(),
            speed_for: SpeedFor::default(),
            exact: false,
            other: None,
            ticking: None,
            looked: None,
            followed: None,
            saved_speed: None,
            own: PlayChoices::default(),
            version: None,
            said: None,
            controls,
            podcast: None,
        }
    }

    /// The other Device while its Episode is shown, and whether it plays.
    fn shown(&self) -> Option<(&PlayingOther, bool)> {
        match &self.view.bar {
            PlayingBar::PlayingOn {
                device, playing, ..
            } => Some((device, *playing)),
            PlayingBar::Lost { device } => Some((device, false)),
            _ => None,
        }
    }

    /// The other Device while the buttons here work it, and whether it plays.
    fn controlled(&self) -> Option<(&PlayingOther, bool)> {
        self.shown().filter(|_| {
            matches!(
                self.view.bar,
                PlayingBar::PlayingOn {
                    controlling: true,
                    ..
                }
            )
        })
    }

    /// Before a button goes to the other Device.
    fn expect(&mut self, button: &PlayingButton, now: i64) -> bool {
        let plays = match button {
            PlayingButton::Play {} => true,
            PlayingButton::Pause {} => false,
            PlayingButton::PlayEntry { .. } => {
                self.asked = None;
                return false;
            }
            _ => return false,
        };
        let Some((device, playing)) = self.controlled() else {
            return false;
        };
        let item = match playing {
            true => gone_on(&device.item, now - device.as_of),
            false => device.item.clone(),
        };
        self.asked = Some(Asked {
            plays,
            item,
            as_of: now,
            at: Instant::now(),
            known: false,
        });
        true
    }

    fn as_asked(&mut self, mut view: PlayingView) -> PlayingView {
        let Some(asked) = &mut self.asked else {
            return view;
        };
        if let PlayingBar::PlayingOn {
            device,
            playing,
            controlling: true,
            waiting,
            ..
        } = &mut view.bar
            && device.item.same_entry(&asked.item)
            // The first view after the press may be from before it.
            && (*waiting || !asked.known && asked.at.elapsed() < PRESS_KNOWN)
        {
            asked.known |= *waiting;
            *playing = asked.plays;
            device.item.position = asked.item.position;
            device.item.sleep = asked.item.sleep;
            device.as_of = asked.as_of;
        } else {
            self.asked = None;
        }
        view
    }

    pub(super) fn detail(&self, id: &str) -> Option<&PlaybackDetail> {
        [&self.other, &self.prepared]
            .into_iter()
            .flatten()
            .find(|d| d.id == id)
    }

    /// Whatever it knew about the loaded Episode's Podcast may have changed.
    pub(super) fn forget_podcast(&mut self) {
        self.podcast = None;
    }
}

fn nothing() -> PlayingView {
    PlayingView {
        available: false,
        bar: PlayingBar::Nothing {},
        question: None,
        moving: false,
        offer: None,
    }
}

/// Hands everything to the session's own thread, in order.
struct Host {
    messages: async_channel::Sender<InternalMsg>,
    profile_epoch: u64,
}

impl Host {
    fn hand(&self, run: impl FnOnce(&mut SessionActor) + Send + 'static) {
        let _ = self.messages.try_send(InternalMsg::Task {
            profile_epoch: self.profile_epoch,
            run: Box::new(run),
        });
    }
}

impl PlayingHost for Host {
    fn perform(&self, effect: PlayingEffect) {
        self.hand(move |session| session.perform(effect));
    }

    fn show(&self, view: PlayingView) {
        self.hand(move |session| session.show_across(view));
    }

    fn sync_wanted(&self) {
        let _ = self.messages.try_send(InternalMsg::LiveWakeup {
            profile_epoch: self.profile_epoch,
        });
    }
}

/// The system's media controls. The engine fills them in, except while another Device is
/// controlled: then they show that Device's Episode, so that the media keys reach PodList.
pub(super) struct Controls {
    system: Box<dyn MediaControls>,
    shown: Mutex<Shown>,
}

#[derive(Default)]
struct Shown {
    own: Option<NowPlayingMetadata>,
    other: Option<NowPlayingMetadata>,
}

impl Controls {
    pub(super) fn new(system: Box<dyn MediaControls>) -> Self {
        Self {
            system,
            shown: Mutex::default(),
        }
    }

    fn change(&self, change: impl FnOnce(&mut Shown)) {
        let mut shown = self.shown.lock().unwrap_or_else(PoisonError::into_inner);
        let was = shown.other.clone();
        change(&mut shown);
        match (&shown.other, &shown.own) {
            (Some(other), _) if was.as_ref() == Some(other) => {}
            (Some(metadata), _) | (None, Some(metadata)) => self.system.update(metadata),
            (None, None) => self.system.clear(),
        }
    }
}

impl MediaControls for Controls {
    fn update(&self, metadata: &NowPlayingMetadata) {
        self.change(|shown| shown.own = Some(metadata.clone()));
    }

    fn clear(&self) {
        self.change(|shown| shown.own = None);
    }
}

/// Whether it is a phone or a tablet. The iPhone and iPad apps are of the kind `Desktop` too, so
/// their names tell, as in the Apple apps.
fn held(device: &PlayingOther) -> (bool, bool) {
    let name = device.name.to_lowercase();
    let phone = device.kind == DeviceKind::Android || name.contains("iphone");
    (phone, !phone && name.contains("ipad"))
}

fn mode_of(sleep: Option<PlayingSleep>) -> Option<SleepMode> {
    Some(match sleep? {
        PlayingSleep::After { remaining_seconds } => SleepMode::AfterSeconds(remaining_seconds),
        PlayingSleep::ChapterEnd {} => SleepMode::ChapterEnd,
        PlayingSleep::EpisodeEnd {} => SleepMode::EpisodeEnd,
    })
}

/// The timer that `mode` sets.
pub(super) fn sleep_of(mode: Option<SleepMode>) -> Option<PlayingSleep> {
    Some(match mode? {
        SleepMode::AfterSeconds(remaining_seconds) => PlayingSleep::After { remaining_seconds },
        SleepMode::ChapterEnd => PlayingSleep::ChapterEnd {},
        SleepMode::EpisodeEnd => PlayingSleep::EpisodeEnd {},
    })
}

fn same_sleep(a: Option<PlayingSleep>, b: Option<PlayingSleep>) -> bool {
    match (a, b) {
        (
            Some(PlayingSleep::After {
                remaining_seconds: a,
            }),
            Some(PlayingSleep::After {
                remaining_seconds: b,
            }),
        ) => (a - b).abs() <= MOVED,
        (a, b) => a == b,
    }
}

/// Whether the rules should hear of this. A place that went on as expected is no news.
fn is_news(told: &Told, item: Option<&PlayingItem>, playing: bool) -> bool {
    let passed = told.at.elapsed().as_secs_f64();
    if told.playing != playing || (playing && passed >= SAY_EVERY) {
        return true;
    }
    let (Some(a), Some(b)) = (&told.item, item) else {
        return told.item.is_some() != item.is_some();
    };
    let gone_on = if playing { passed } else { 0.0 };
    let sleep = match a.sleep {
        Some(PlayingSleep::After { remaining_seconds }) => Some(PlayingSleep::After {
            remaining_seconds: remaining_seconds - gone_on,
        }),
        sleep => sleep,
    };
    (a.position + gone_on * a.speed - b.position).abs() > MOVED
        || !same_sleep(sleep, b.sleep)
        || (&a.episode_id, &a.playlist_id, a.duration, a.speed)
            != (&b.episode_id, &b.playlist_id, b.duration, b.speed)
}

fn words(message: &PlayingMessage) -> String {
    match message {
        PlayingMessage::Moved { name } => format!("Now playing on {name}"),
        PlayingMessage::CannotPlayHere {} => "This Episode can’t be played here".into(),
        PlayingMessage::CannotPlayThere { name } => format!("{name} can’t play this Episode"),
        PlayingMessage::NeedsClick { name } => format!("Click Play on {name} first"),
        PlayingMessage::Changed { name } => format!("{name} is playing something else now"),
        PlayingMessage::NoAnswer { name } => format!("{name} didn’t answer"),
    }
}

/// One message for all the choices of this Device that another one's took the place of.
fn replaced_words(replaced: &[Replaced]) -> Option<String> {
    let [one] = replaced else {
        return (!replaced.is_empty())
            .then(|| "Your Play settings are now those of your other devices.".into());
    };
    let to = one.to.as_str().unwrap_or_default();
    let says = match (one.setting, to) {
        ("playPlacement", "top") => {
            "Play puts an Episode is now “At the top of the Playlist”".to_owned()
        }
        ("playPlacement", _) => {
            "Play puts an Episode is now “Before the current Episode”".to_owned()
        }
        ("playlistPlay", "top") => {
            "Playing from a Playlist is now “Moves it to the top”".to_owned()
        }
        ("playlistPlay", "beforeCurrent") => {
            "Playing from a Playlist is now “Moves it before the current Episode”".to_owned()
        }
        ("playlistPlay", _) => "Playing from a Playlist is now “Keeps the order”".to_owned(),
        _ => format!(
            "Resume with context is now {}",
            if one.to == json!(true) { "on" } else { "off" }
        ),
    };
    Some(format!("{says}, as on your other devices."))
}

/// Whether the computer slept between two looks at the clocks.
fn slept(steady: Duration, wall: Duration) -> bool {
    // The steady clock of Windows goes on during sleep. A long silence says it there: the
    // engine speaks several times a second while it plays.
    if cfg!(windows) {
        wall >= SLEPT * 3
    } else {
        wall.saturating_sub(steady) >= SLEPT
    }
}

impl SessionActor {
    // Setting up

    /// The live connection and who plays, for the Library that has just been opened.
    pub(super) fn join_devices(&mut self, address: ServerAddress) {
        let host = Host {
            messages: self.msg_tx.clone(),
            profile_epoch: self.profile_epoch,
        };
        let server = PlayingServer {
            transport: Arc::new(HttpTransport::new(address.clone(), self.access.clone())),
            address,
            access: self.access.clone(),
        };
        match PlayingClient::start(Some(server), self.ensure_device_id(), Arc::new(host)) {
            Ok(client) => {
                // It can be reached for as long as it runs: a computer keeps PodList going
                // behind other windows, or without one.
                client.send(PlayingEvent::OnScreen { visible: true });
                self.across.client = Some(client);
                self.tell_player(true);
            }
            Err(error) => eprintln!("PodList can't hear from other devices: {error}"),
        }
        self.sync_by_the_clock();
    }

    /// Before another Library opens. The server hears that this Device stopped.
    pub(super) fn leave_devices(&mut self) {
        let client = self.last_words();
        let fresh = Across::new(self.across.controls.take());
        let own = std::mem::replace(&mut self.across, fresh).own;
        self.across.own = own;
        if let Some(controls) = &self.across.controls {
            controls.change(|shown| shown.other = None);
        }
        if let Some(client) = client {
            let _ = thread::Builder::new()
                .name("podlist-playing-end".into())
                .spawn(move || client.finish(LAST_WORDS));
        }
    }

    /// For quitting, once playback has been paused.
    pub(super) fn finish_devices(&mut self) {
        if let Some(client) = self.last_words() {
            client.finish(LAST_WORDS);
        }
    }

    fn last_words(&mut self) -> Option<PlayingClient> {
        let client = self.across.client.take()?;
        let item = self.own_item();
        client.send(PlayingEvent::Player {
            item,
            playing: false,
        });
        Some(client)
    }

    /// For when the live connection is down: it says when to sync otherwise.
    fn sync_by_the_clock(&mut self) {
        let stop = Arc::new(AtomicBool::new(false));
        self.ws_stop = Some(stop.clone());
        self.live_retry = Arc::new(AtomicBool::new(false));
        let failed = self.live_retry.clone();
        let (messages, profile_epoch) = (self.msg_tx.clone(), self.profile_epoch);
        let _ = thread::Builder::new()
            .name("podlist-sync-clock".into())
            .spawn(move || {
                let (mut waited, mut patience) = (0, RETRY_FIRST);
                loop {
                    thread::sleep(Duration::from_secs(1));
                    if stop.load(Ordering::Acquire) {
                        return;
                    }
                    waited += 1;
                    let failed = failed.load(Ordering::Acquire);
                    if waited < if failed { patience } else { SYNC_EVERY } {
                        continue;
                    }
                    waited = 0;
                    patience = match failed {
                        true => (patience * 2).min(RETRY_LAST),
                        false => RETRY_FIRST,
                    };
                    if messages
                        .try_send(InternalMsg::LiveWakeup { profile_epoch })
                        .is_err()
                    {
                        return;
                    }
                }
            });
    }

    // Pressing

    /// Someone worked playback. `can_ask` is false where no question can be shown.
    pub(super) fn press(&mut self, button: PlayingButton, can_ask: bool) {
        let exact = std::mem::take(&mut self.across.exact);
        self.across.said = None;
        if self.across.client.is_none() {
            return match button {
                PlayingButton::Play {} => {
                    if let Some(item) = self.own_item() {
                        self.begin_here(item, false);
                    }
                }
                PlayingButton::PlayEntry { item } => self.begin_here(item, true),
                button => self.work(button),
            };
        }
        self.tell_player(true);
        let asked = self.across.expect(&button, super::now_millis());
        self.say(PlayingEvent::Press {
            button,
            can_ask,
            exact,
        });
        if asked {
            self.show_across(self.across.view.clone());
        }
    }

    fn say(&self, event: PlayingEvent) {
        if let Some(client) = &self.across.client {
            client.send(event);
        }
    }

    /// Another Device's Episode is shown, and the buttons here don't work it.
    pub(super) fn only_watches(&self) -> bool {
        self.across.shown().is_some() && !self.controls_another()
    }

    /// Playback is on its way here.
    pub(super) fn is_moving(&self) -> bool {
        self.across.view.moving
    }

    /// Play or Pause as such. Nothing happens where it is so already.
    pub(super) fn set_playing(&mut self, plays: bool) {
        let already = match self.across.controlled() {
            Some((_, playing)) => playing,
            None => self.wants_playback() || self.is_getting_ready(),
        };
        if already != plays {
            self.toggle(false);
        }
    }

    /// Play or Pause, whichever it is for what the player shows.
    pub(super) fn toggle(&mut self, can_ask: bool) {
        if let Some((_, playing)) = self.across.controlled() {
            let button = match playing {
                true => PlayingButton::Pause {},
                false => PlayingButton::Play {},
            };
            return self.press(button, can_ask);
        }
        if self.is_getting_ready() || self.wants_playback() {
            return self.press(PlayingButton::Pause {}, can_ask);
        }
        if can_ask && self.only_watches() {
            // The question is about what the player shows, not what is loaded behind it.
            let (id, key) = self.shown_entry();
            let item = self.item_for(&id, &key);
            self.across.pick = None;
            return self.press(PlayingButton::PlayEntry { item }, can_ask);
        }
        if self.session.as_ref().is_some_and(|s| s.load_failed()) {
            // The engine has nothing to play. Load again from the Entry's Position.
            self.active_track_loaded = false;
            self.session = None;
            let (id, key) = (self.player.id.clone(), self.player.key.clone());
            return self.start_play(&id, &key, PlayOrder::Keep, can_ask);
        }
        if !self.player.id.is_empty() {
            return self.press(PlayingButton::Play {}, can_ask);
        }
        let active = &self.state.active_playlist_id;
        let start = self
            .state
            .playlists
            .iter()
            .find(|p| p.id == *active)
            .and_then(|p| {
                let first = || p.entries.first().map(|e| e.episode_id.clone());
                Some((p.cursor.clone().or_else(first)?, p.id.clone()))
            });
        if let Some((episode, playlist)) = start {
            self.start_play(&episode, &playlist, PlayOrder::Keep, can_ask);
        }
    }

    pub(super) fn controls_another(&self) -> bool {
        self.across.controlled().is_some()
    }

    pub(super) fn stop_waiting(&mut self) {
        self.across.waiting = None;
    }

    /// The sleep timer of what starts here.
    pub(super) fn follow_sleep(&mut self, item: &PlayingItem) {
        if !same_sleep(self.own_sleep(), item.sleep) {
            self.set_sleep(mode_of(item.sleep));
        }
    }

    /// Sound was asked for and is on its way.
    pub(super) fn is_getting_ready(&self) -> bool {
        self.across.view.moving || self.across.waiting == Some(self.play_request)
    }

    /// Play something picked. What plays here already is paused instead, as its button says.
    pub(super) fn start_play(
        &mut self,
        episode_id: &str,
        playlist_id: &str,
        order: PlayOrder,
        can_ask: bool,
    ) {
        self.start_play_at(episode_id, playlist_id, order, can_ask, None);
    }

    pub(super) fn start_play_at(
        &mut self,
        episode_id: &str,
        playlist_id: &str,
        order: PlayOrder,
        can_ask: bool,
        position: Option<f64>,
    ) {
        if episode_id.is_empty() {
            self.play_request = self.play_request.wrapping_add(1);
            return;
        }
        let playlist = if playlist_id.is_empty() {
            self.state.active_playlist_id.clone()
        } else {
            playlist_id.to_owned()
        };
        let is_shown = match self.across.controlled() {
            // A row that names no Playlist is for the Episode wherever it plays.
            Some((device, _)) => {
                device.item.episode_id == episode_id
                    && (playlist_id.is_empty()
                        || device.item.playlist_id.as_ref() == Some(&playlist))
            }
            None => {
                self.active_track_loaded
                    && self.player.id == episode_id
                    && self.player.key == playlist
                    && self.state.active_playlist_id == playlist
            }
        };
        if is_shown {
            if let Some(seconds) = position {
                return self.press_place(seconds, can_ask);
            }
            return self.toggle(can_ask);
        }
        let mut item = self.item_for(episode_id, &playlist);
        if let Some(seconds) = position {
            item.position = seconds;
        }
        self.across.pick = Some(Pick {
            episode_id: episode_id.to_owned(),
            playlist_id: playlist,
            order,
        });
        self.press(PlayingButton::PlayEntry { item }, can_ask);
    }

    /// The next Entry, after the one before it has ended. Nobody is asked.
    pub(super) fn play_next(&mut self, episode_id: &str, playlist_id: &str) {
        let item = self.item_for(episode_id, playlist_id);
        self.across.pick = Some(Pick {
            episode_id: episode_id.to_owned(),
            playlist_id: playlist_id.to_owned(),
            order: PlayOrder::Keep,
        });
        self.begin_here(item, true);
    }

    /// A button of the line about the other Device, or of the question.
    pub(super) fn choose_device(&mut self, choice: &str) {
        let Ok(choice) = serde_json::from_value::<PlayingChoice>(choice.into()) else {
            return;
        };
        self.across.said = None;
        self.tell_player(true);
        self.say(PlayingEvent::Choose { choice });
    }

    /// A person looks at PodList now, so a connection that may be dead isn't waited for.
    pub(super) fn looked_at(&mut self) {
        self.say(PlayingEvent::OnScreen { visible: true });
    }

    /// Go to a place the listener chose, like a Chapter.
    pub(super) fn press_place(&mut self, position: f64, can_ask: bool) {
        self.across.exact = true;
        self.press(PlayingButton::Seek { position }, can_ask);
    }

    pub(super) fn press_chapter(&mut self, delta: f64, can_ask: bool) {
        let player = self.shown_player();
        let starts: Vec<f64> = player.chapter_list.iter().map(|c| c.start).collect();
        let forward = delta >= 0.0;
        if let Some(target) =
            crate::domain::playback_session::chapter_target(&starts, player.position, forward)
        {
            self.press_place(target, can_ask);
        }
    }

    pub(super) fn press_speed(&mut self, speed: f64, how: SpeedFor, can_ask: bool) {
        // The other Device decides for itself what its speed is saved for.
        self.across.speed_for = match self.controls_another() {
            true => SpeedFor::default(),
            false => how,
        };
        let speed = match how {
            SpeedFor::NoLongerThisPodcast => self.state.playback_settings.speed,
            _ => speed,
        };
        self.press(
            PlayingButton::SetSpeed {
                speed: speed.clamp(0.5, 3.0),
            },
            can_ask,
        );
    }

    /// Answers a tool once what follows from its press is known.
    pub(super) fn answer(
        &mut self,
        tool: &str,
        result: Result<Value, String>,
        reply: async_channel::Sender<Result<Value, String>>,
    ) {
        let waits = result.is_ok() && PRESSES.contains(&tool);
        let (Some(client), true) = (&self.across.client, waits) else {
            // Standalone picks run synchronously. The press has already reported
            // whether the Playlist change could be saved.
            if result.is_ok()
                && matches!(tool, "play_episode" | "play_in_playlist")
                && let Some(reason) = self.across.said.take()
            {
                let _ = reply.try_send(Err(reason));
                return;
            }
            let _ = reply.try_send(result);
            return;
        };
        let host = Host {
            messages: self.msg_tx.clone(),
            profile_epoch: self.profile_epoch,
        };
        let tool = tool.to_owned();
        client.then(move || {
            host.hand(move |session| {
                let result = match (session.across.said.take(), tool.as_str()) {
                    (Some(said), _) => Err(said),
                    (None, "seek" | "set_speed") => Ok(session.cli_now_playing()),
                    (None, "play_in_playlist" | "play_episode") => result,
                    (None, _) => Ok(session.mcp_now_playing()),
                };
                let _ = reply.try_send(result);
            });
        });
    }

    // Doing

    fn perform(&mut self, effect: PlayingEffect) {
        match effect {
            PlayingEffect::Prepare { id, item } => self.prepare(id, item),
            PlayingEffect::Start { item, picked } => self.begin_here(item, picked),
            PlayingEffect::Abandon { id } => {
                if self.across.preparing.as_ref().is_some_and(|p| p.0 == id) {
                    self.stop_preparing();
                }
            }
            PlayingEffect::PauseAndReport {} => self.yield_playback(),
            PlayingEffect::Do { button } => self.work(button),
            PlayingEffect::Rewind { playlist_id } => self.go_on_rewinding(&playlist_id),
            // A message says that the other Device didn't answer.
            PlayingEffect::RewindDropped { playlist_id } => {
                self.take_rewind(&playlist_id);
            }
            PlayingEffect::Tell { message } => {
                let words = words(&message);
                self.across.said = Some(words.clone());
                self.emit_notice(words);
            }
        }
    }

    /// What a button does on this Device. None of them starts sound.
    pub(super) fn work(&mut self, button: PlayingButton) {
        match button {
            PlayingButton::Play {} | PlayingButton::PlayEntry { .. } => {}
            PlayingButton::Pause {} => {
                self.play_request = self.play_request.wrapping_add(1);
                if self.wants_playback() {
                    self.flush_playback_state();
                    self.send_playing(PlaybackCommand::Pause);
                }
            }
            PlayingButton::Seek { position } => self.handle_seek(position),
            PlayingButton::Skip { seconds } => self.handle_skip(seconds),
            // As the media keys of this app do.
            PlayingButton::Next {} => self.handle_skip(30.0),
            PlayingButton::Previous {} => self.handle_skip(-15.0),
            PlayingButton::SetSpeed { speed } => {
                let how = std::mem::take(&mut self.across.speed_for);
                self.save_speed(speed, how);
            }
            PlayingButton::SetSleep { sleep } => {
                self.set_sleep(mode_of(sleep));
                self.emit_player();
            }
        }
    }

    /// Start sound: this Episode, place, speed and sleep timer.
    pub(super) fn begin_here(&mut self, item: PlayingItem, picked: bool) {
        self.play_request = self.play_request.wrapping_add(1);
        self.across.waiting = None;
        self.across.preparing = None;
        let episode = item.episode_id.clone();
        let playlist = match (&item.playlist_id, picked) {
            (Some(id), _) => id.clone(),
            (None, true) => self.state.active_playlist_id.clone(),
            (None, false) => String::new(),
        };
        let pick = self.across.pick.take();
        let order = picked.then(|| {
            match pick.filter(|p| p.episode_id == episode && p.playlist_id == playlist) {
                Some(pick) => pick.order,
                // Picked on another Device. An Entry stays where it is.
                None if self.has_entry(&playlist, &episode) => PlayOrder::Keep,
                None => PlayOrder::PlayNow,
            }
        });
        let is_loaded = self.active_track_loaded
            && self.player.id == episode
            && self.player.key == playlist
            && self.session.as_ref().is_some_and(|s| !s.load_failed());
        if order.is_none() && is_loaded {
            return self.go_on(&item);
        }
        if let Some(detail) = self.playback_detail(&episode) {
            self.play_detail(detail, playlist, order, &item);
        } else if self.server.is_some() {
            self.across.waiting = Some(self.play_request);
            if picked {
                self.remember(&episode);
            }
            self.play_when_described(playlist, order, item);
        } else {
            self.emit_error("Episode not found in Library.".into());
            self.start_failed();
        }
    }

    /// The loaded Episode again, at this place.
    fn go_on(&mut self, item: &PlayingItem) {
        let Some(session) = self.session.as_ref() else {
            return;
        };
        if (session.position() - item.position).abs() > SAME_PLACE {
            self.handle_seek(item.position);
        }
        if (self.player.speed - item.speed).abs() > 0.001 {
            self.apply_speed(item.speed);
        }
        self.follow_sleep(item);
        if self.wants_playback() {
            return;
        }
        if let Some(session) = self.session.as_mut() {
            let reports = session.play(super::now_millis());
            self.apply_session_reports(reports);
            self.replay_context();
            self.send_playing(PlaybackCommand::Play);
        }
    }

    fn prepare(&mut self, id: u64, item: PlayingItem) {
        self.stop_preparing();
        self.across.preparing = Some((id, Arc::new(AtomicBool::new(false))));
        let episode = item.episode_id.clone();
        if let Some(detail) = self.playback_detail(&episode) {
            return self.get_audio_ready(id, detail, &item);
        }
        // Added on the other Device a moment ago.
        self.trigger_sync();
        self.ask_detail(episode, move |session, detail| {
            if session.across.preparing.as_ref().is_none_or(|p| p.0 != id) {
                return;
            }
            match detail {
                Some(detail) => session.get_audio_ready(id, detail, &item),
                None => session.say(PlayingEvent::PrepareFailed { id }),
            }
        });
    }

    fn get_audio_ready(&mut self, id: u64, detail: PlaybackDetail, item: &PlayingItem) {
        let Some((_, cancelled)) = &self.across.preparing else {
            return;
        };
        let cancelled = cancelled.clone();
        let (episode, url) = (detail.id.clone(), detail.audio_url.clone());
        self.across.prepared = Some(detail);
        if self.downloaded_input(&episode, &url).is_some() {
            return self.say(PlayingEvent::Prepared { id });
        }
        self.get_ready(
            &episode,
            &url,
            item.position,
            item.duration,
            cancelled,
            move |session, ready| {
                if session.across.preparing.as_ref().is_some_and(|p| p.0 == id) {
                    session.say(match ready {
                        true => PlayingEvent::Prepared { id },
                        false => PlayingEvent::PrepareFailed { id },
                    });
                }
            },
        );
    }

    fn stop_preparing(&mut self) {
        if let Some((_, cancelled)) = self.across.preparing.take() {
            cancelled.store(true, Ordering::Release);
        }
    }

    /// Playback moved away. The other Device waits for the place where this one stops.
    fn yield_playback(&mut self) {
        self.play_request = self.play_request.wrapping_add(1);
        self.across.waiting = None;
        // Before it is switched off: it goes along.
        let sleep = self.own_sleep();
        let stops = self.wants_playback();
        if stops {
            self.flush_playback_state();
            self.send_playing(PlaybackCommand::Pause);
        }
        self.show_sleep(None);
        let command = self.playback.send(PlaybackCommand::SetSleep(None));
        self.across.yielding = Some(Yielding { command, sleep });
        if !stops {
            return self.answer_yielded(command);
        }
        self.spawn_task(
            "podlist-yield",
            || thread::sleep(STOP_WAIT),
            move |session, ()| session.answer_yielded(command),
        );
    }

    /// The engine has taken `command`, so its last Position is where it stopped.
    pub(super) fn answer_yielded(&mut self, command: u64) {
        let Some(yielding) = self.across.yielding.take_if(|y| command >= y.command) else {
            return;
        };
        self.persist_position_now(self.player.position);
        self.trigger_sync();
        self.emit_player();
        if let Some(item) = self.own_item() {
            let sleep = yielding.sleep;
            self.say(PlayingEvent::Yielded {
                item: PlayingItem { sleep, ..item },
            });
        }
    }

    /// A Rewind of a Playlist that another Device plays first stops it there.
    pub(super) fn handle_rewind(&mut self, playlist_id: &str, to: i64) {
        if self.across.client.is_none() {
            return self.rewind_now(playlist_id, to);
        }
        let playlist = Some(playlist_id);
        let plays_there = self
            .across
            .shown()
            .is_some_and(|(device, _)| device.item.playlist_id.as_deref() == playlist);
        let rewind = (playlist_id.to_owned(), to, plays_there);
        self.across.rewinds.push(rewind);
        self.say(PlayingEvent::WantsToRewind {
            playlist_id: playlist_id.to_owned(),
        });
    }

    /// The oldest one of this Playlist that waits.
    fn take_rewind(&mut self, playlist_id: &str) -> Option<(String, i64, bool)> {
        let waiting = &mut self.across.rewinds;
        let first = waiting.iter().position(|(id, ..)| id == playlist_id)?;
        Some(waiting.remove(first))
    }

    fn go_on_rewinding(&mut self, playlist_id: &str) {
        match self.take_rewind(playlist_id) {
            // Its last report has to be here, or the Undo wouldn't know of it.
            Some((playlist, to, true)) => {
                self.across.rewinds_after_sync.push((playlist, to));
                self.trigger_sync();
            }
            Some((playlist, to, false)) => self.rewind_now(&playlist, to),
            None => {}
        }
    }

    // Telling

    /// The Episode that is loaded here, where it is now.
    pub(super) fn own_item(&self) -> Option<PlayingItem> {
        let player = &self.player;
        (!player.id.is_empty()).then(|| PlayingItem {
            episode_id: player.id.clone(),
            playlist_id: (!player.key.is_empty()).then(|| player.key.clone()),
            position: self
                .session
                .as_ref()
                .map_or(player.position, |s| s.position()),
            duration: (player.duration > 0.0).then_some(player.duration),
            speed: player.speed,
            sleep: self.own_sleep(),
        })
    }

    fn own_sleep(&self) -> Option<PlayingSleep> {
        let player = &self.player;
        player.sleep.then_some(match player.sleep_mode.as_str() {
            "chapter" => PlayingSleep::ChapterEnd {},
            "episode" => PlayingSleep::EpisodeEnd {},
            _ => PlayingSleep::After {
                remaining_seconds: player.sleep_left,
            },
        })
    }

    /// An Episode with the place, speed and sleep timer it would have here.
    fn item_for(&self, episode_id: &str, playlist_id: &str) -> PlayingItem {
        let defaults = &self.state.playback_settings;
        let detail = self.playback_detail(episode_id);
        let own = detail.as_ref().map(|d| &d.playback_settings);
        let saved = self
            .entry(playlist_id, episode_id)
            .map_or(0.0, |entry| entry.position);
        let intro = own
            .and_then(|own| own.skip_intro)
            .unwrap_or(defaults.skip_intro);
        PlayingItem {
            episode_id: episode_id.to_owned(),
            playlist_id: Some(playlist_id.to_owned()),
            position: if saved > 1.0 { saved } else { intro.max(0.0) },
            duration: detail.as_ref().and_then(|d| d.duration),
            speed: own
                .and_then(|own| own.speed)
                .unwrap_or(defaults.speed)
                .clamp(0.5, 3.0),
            sleep: self.own_sleep(),
        }
    }

    pub(super) fn entry(&self, playlist: &str, episode: &str) -> Option<&Entry> {
        let playlist = self.state.playlists.iter().find(|p| p.id == playlist)?;
        playlist.entries.iter().find(|e| e.episode_id == episode)
    }

    /// Tell the rules what the player does, when that is news or a press follows.
    fn tell_player(&mut self, always: bool) {
        // Until the Episode is described or the engine has stopped, the old one would be told.
        if self.across.client.is_none()
            || self.across.yielding.is_some()
            || self.across.waiting == Some(self.play_request)
        {
            return;
        }
        let (item, playing) = (self.own_item(), self.wants_playback());
        let told = self.across.told.as_ref();
        if !always && told.is_some_and(|told| !is_news(told, item.as_ref(), playing)) {
            return;
        }
        self.across.told = Some(Told {
            item: item.clone(),
            playing,
            at: Instant::now(),
        });
        self.say(PlayingEvent::Player { item, playing });
    }

    pub(super) fn play_save_failed(&mut self) {
        if self.across.client.is_none() {
            self.across.said = Some(super::SAVE_FAILED.into());
        }
        self.start_failed();
    }

    /// The engine couldn't play what it was told to.
    pub(super) fn start_failed(&mut self) {
        self.say(PlayingEvent::StartFailed { needs_click: false });
        // Then what is loaded here, which the rules took to be the other one.
        self.across.told = None;
    }

    /// Before each message of the session.
    pub(super) fn look_at_the_clock(&mut self) {
        let now = (Instant::now(), SystemTime::now());
        let Some((steady, wall)) = self.across.looked.replace(now) else {
            return;
        };
        let wall = now.1.duration_since(wall).unwrap_or_default();
        if !slept(now.0.duration_since(steady), wall)
            || self.across.client.is_none()
            || !self.wants_playback()
        {
            return;
        }
        // It would go on by itself now, whoever plays by this time.
        self.flush_playback_state();
        self.send_playing(PlaybackCommand::Pause);
        self.tell_player(true);
        self.say(PlayingEvent::WantsToResume {
            reason: ResumeReason::Wake,
        });
    }

    /// After each message of the session.
    pub(super) fn settle_devices(&mut self) {
        self.follow_choices();
        self.tell_player(false);
    }

    // Showing

    pub(super) fn show_across(&mut self, view: PlayingView) {
        let came = view.available && !self.across.view.available;
        self.across.view = self.across.as_asked(view);
        // The server is back, so what couldn't be synced can be now.
        if came && self.live_retry.load(Ordering::Acquire) {
            self.trigger_sync();
        }
        let shown = self
            .across
            .shown()
            .map(|(device, playing)| (device.item.episode_id.clone(), playing));
        match &shown {
            Some((episode, _)) if self.across.other.as_ref().is_none_or(|d| d.id != *episode) => {
                self.across.other = self.playback_detail(episode);
                if self.across.other.is_none() {
                    self.ask_detail(episode.clone(), |session, detail| {
                        let shown = session.across.shown().map(|(d, _)| &d.item.episode_id);
                        if let Some(detail) = detail.filter(|d| Some(&d.id) == shown) {
                            session.across.other = Some(detail);
                            session.show_devices();
                        }
                    });
                }
            }
            None => self.across.other = None,
            _ => {}
        }
        match shown.is_some_and(|(_, playing)| playing) {
            false => self.across.ticking = None,
            true if self.across.ticking.is_none() => self.across.ticking = Some(self.tick()),
            true => {}
        }
        self.show_devices();
    }

    fn show_devices(&mut self) {
        self.fill_in_controls();
        self.emit_player();
        self.refresh_queues(false);
    }

    /// The other Device's Position goes on without a word from it.
    fn tick(&self) -> Clock {
        let stop = Arc::new(AtomicBool::new(false));
        let host = Host {
            messages: self.msg_tx.clone(),
            profile_epoch: self.profile_epoch,
        };
        let stopped = stop.clone();
        let _ = thread::Builder::new()
            .name("podlist-elsewhere".into())
            .spawn(move || {
                loop {
                    thread::sleep(Duration::from_secs(1));
                    if stopped.load(Ordering::Acquire) {
                        return;
                    }
                    host.hand(|session| session.emit_player());
                }
            });
        Clock(stop)
    }

    /// While another Device is controlled, the media keys have to reach PodList, and the system
    /// sends them to what it shows. So it shows that Episode, with the Device's name, but never
    /// as playing: the sound isn't here.
    fn fill_in_controls(&self) {
        let Some(controls) = &self.across.controls else {
            return;
        };
        let other = self.across.controlled().map(|(device, _)| {
            let player = self.shown_player();
            NowPlayingMetadata {
                title: player.title,
                podcast: format!("On {}", device.name),
                artwork_url: (!player.art.is_empty()).then_some(player.art),
                duration_seconds: (player.duration > 0.0).then_some(player.duration),
                position_seconds: device.item.position,
                playing: false,
                rate: player.speed,
            }
        });
        controls.change(|shown| shown.other = other);
    }

    /// The Episode and Playlist that the player shows.
    pub(super) fn shown_entry(&self) -> (String, String) {
        match self.across.shown() {
            Some((device, _)) => (
                device.item.episode_id.clone(),
                device.item.playlist_id.clone().unwrap_or_default(),
            ),
            None => (self.player.id.clone(), self.player.key.clone()),
        }
    }

    /// What the player shows: another Device's Episode while that one plays, else its own.
    pub(super) fn shown_player(&self) -> Player {
        let mut player = match self.across.shown() {
            None => self.player.clone(),
            Some((device, playing)) => self.player_of(device, playing),
        };
        player.all_speed = self.state.playback_settings.speed;
        if let Some((episode, podcast, speed)) = &self.across.podcast
            && *episode == player.id
        {
            player.podcast_id = podcast.clone();
            player.podcast_speed = *speed;
        }
        player.elsewhere = self.elsewhere();
        player
    }

    fn player_of(&self, device: &PlayingOther, playing: bool) -> Player {
        let item = &device.item;
        let detail = self
            .across
            .other
            .clone()
            .filter(|d| d.id == item.episode_id);
        let duration = item
            .duration
            .or(detail.as_ref().and_then(|d| d.duration))
            .unwrap_or(0.0);
        let since = match playing {
            true => (super::now_millis() - device.as_of).max(0) as f64 / 1000.0,
            false => 0.0,
        };
        let position = item.position + since * item.speed;
        let sleep = match item.sleep {
            Some(PlayingSleep::After { remaining_seconds }) => Some(SleepMode::AfterSeconds(
                (remaining_seconds - since).max(0.0),
            )),
            sleep => mode_of(sleep),
        };
        let (sleep_mode, sleep_left) = super::sleep_fields(sleep);
        let mut player = Player {
            id: item.episode_id.clone(),
            key: item.playlist_id.clone().unwrap_or_default(),
            speed: item.speed,
            playing,
            duration,
            position: if duration > 0.0 {
                position.min(duration)
            } else {
                position
            },
            sleep: sleep.is_some(),
            sleep_mode: sleep_mode.into(),
            sleep_left,
            ..Default::default()
        };
        if let Some(detail) = detail {
            player.chapter_list = ui_chapters(&detail.chapters);
            player.chapters = player.chapter_list.len();
            player.title = detail.title;
            player.podcast = detail.podcast_title;
            player.art = detail.artwork_url.unwrap_or_default();
            player.notes = detail.description;
        }
        player
    }

    fn elsewhere(&self) -> Elsewhere {
        let view = &self.across.view;
        let mut said = Elsewhere {
            moving: view.moving,
            question: view.question.as_ref().map(|question| PlayQuestion {
                name: question.name.clone(),
                same_episode: question.same_episode,
                title: self
                    .playback_detail(&question.here.episode_id)
                    .map(|d| d.title)
                    .unwrap_or_default(),
            }),
            offer: view.offer.as_ref().map(|offer| PlaceOffer {
                name: offer.name.clone(),
                position: offer.position,
            }),
            ..Default::default()
        };
        match &view.bar {
            PlayingBar::Nothing {} => {}
            PlayingBar::PlayingOn {
                device,
                playing,
                controlling,
                can_control,
                waiting,
            } => {
                said.status = if *playing { "playing" } else { "paused" }.into();
                said.name = device.name.clone();
                (said.phone, said.tablet) = held(device);
                said.controlling = *controlling;
                said.can_control = *can_control;
                said.waiting = *waiting;
            }
            PlayingBar::Lost { device } => {
                said.status = "lost".into();
                said.name = device.name.clone();
                (said.phone, said.tablet) = held(device);
                said.at = device.heard_at;
            }
            PlayingBar::RecentlyPlayed { name, at, .. } => {
                said.status = "recent".into();
                said.name = name.clone();
                said.at = *at;
            }
        }
        said
    }

    /// Which Podcast plays and its own speed, once for each Episode and change of the Library.
    pub(super) fn describe_podcast(&mut self) {
        let (id, _) = self.shown_entry();
        if self.across.podcast.as_ref().is_some_and(|p| p.0 == id) {
            return;
        }
        self.across.podcast = self.playback_detail(&id).map(|detail| {
            let speed = detail.playback_settings.speed;
            (id, detail.subscription_id, speed)
        });
    }

    // The State from other Devices

    pub(super) fn check_synced_finish(&mut self, before: &State) {
        let id = &self.player.id;
        if id.is_empty() {
            return;
        }
        let played = self
            .state
            .episode_states
            .get(id)
            .and_then(|s| s.played.as_ref());
        if played.is_none() {
            self.played_elsewhere = false;
            return;
        }
        // A deliberate replay survives unrelated syncs. A stale restore point can
        // predate this process, so the Played mark may already be in both snapshots.
        let previous = before
            .episode_states
            .get(id)
            .and_then(|s| s.played.as_ref());
        let removed = self.session.is_none() && self.entry(&self.player.key, id).is_none();
        if removed
            || (played != previous && !self.session.as_ref().is_some_and(|s| s.is_finished()))
        {
            self.played_elsewhere = true;
        }
        if self.played_elsewhere {
            self.follow_synced_finish();
        }
    }

    pub(super) fn follow_synced_finish(&mut self) {
        if self.wants_playback() || self.is_getting_ready() || self.across.yielding.is_some() {
            return;
        }
        let key = &self.state.active_playlist_id;
        let next = self
            .state
            .playlists
            .iter()
            .find(|p| &p.id == key)
            .and_then(|p| p.cursor.as_deref())
            .and_then(|id| self.entry(key, id));
        let Some(entry) = next else {
            self.context.clear();
            self.handle_stop();
            return;
        };
        if self.player.key == *key && self.player.id == entry.episode_id {
            self.played_elsewhere = false;
            return;
        }
        let last = LastPlayback {
            episode_id: entry.episode_id.clone(),
            playlist_id: key.clone(),
            position: entry.position,
            speed: self.item_for(&entry.episode_id, key).speed,
        };
        // Replace the hidden local player too. The remote mirror may still be visible.
        if self.active_track_loaded {
            self.playback.send(PlaybackCommand::Stop);
        }
        self.session = None;
        self.context.clear();
        self.played_elsewhere = false;
        self.show_paused(last);
        self.look_at_position();
        self.look_at_speed();
        self.save_last_playback();
        self.emit_player();
    }

    /// The Library has a newer State.
    pub(super) fn state_came(&mut self) {
        self.across.forget_podcast();
        self.follow_position();
        self.follow_speed();
        self.settle_choices();
    }

    /// A sync has ended, whether it worked or not.
    pub(super) fn sync_ended(&mut self) {
        for (playlist, to) in std::mem::take(&mut self.across.rewinds_after_sync) {
            self.rewind_now(&playlist, to);
        }
    }

    /// Where the State has the loaded Entry, before anything newer comes.
    pub(super) fn look_at_position(&mut self) {
        self.across.followed = self
            .entry(&self.player.key, &self.player.id)
            .map(|e| (e.episode_id.clone(), e.position, e.position_at));
    }

    /// The speed that is saved for the loaded Episode, before anything newer comes.
    pub(super) fn look_at_speed(&mut self) -> Option<f64> {
        let id = &self.player.id;
        let speed = self.playback_detail(id).map(|detail| {
            let own = detail.playback_settings.speed;
            own.unwrap_or(self.state.playback_settings.speed)
        });
        let was = std::mem::replace(
            &mut self.across.saved_speed,
            speed.map(|speed| (id.clone(), speed)),
        );
        let changed = was.is_some_and(|(of, was)| of == self.player.id && speed != Some(was));
        speed.filter(|_| changed)
    }

    /// A speed saved on another Device counts at once. One that came along when playback moved
    /// stays until then.
    fn follow_speed(&mut self) {
        if self.look_at_speed().is_some() {
            self.apply_current_preferences(true);
            self.emit_player();
        }
    }

    /// While paused, the Entry goes where another Device listened to.
    fn follow_position(&mut self) {
        let was = self.across.followed.take();
        self.look_at_position();
        let Some((episode, position, _)) = &self.across.followed else {
            return;
        };
        let changed =
            was.is_some_and(|was| was.0 == *episode && Some(&was) != self.across.followed.as_ref());
        let position = *position;
        let stays = self.wants_playback()
            || self.across.yielding.is_some()
            || self.session.as_ref().is_some_and(|s| s.is_finished());
        if !changed || stays || (position - self.player.position).abs() < 1.0 {
            return;
        }
        if let Some(session) = self.session.as_mut() {
            let reports = session.adopt_position(position);
            self.apply_session_reports(reports);
            self.context.clear();
            let command = self.playback.send(PlaybackCommand::Seek(position));
            if let Some(session) = self.session.as_mut() {
                session.seek_sent(command);
            }
        }
        self.player.position = position;
        self.last_reported_position = position;
        self.save_last_playback();
        self.emit_player();
    }

    // How Play behaves

    /// The choices to go by, with every field present.
    pub(super) fn play_choices(&self) -> PlayChoices {
        play_choices::resolve(self.state.play_choices.as_ref(), &self.across.own)
    }

    /// A server from before protocol 13 can't share them.
    pub(super) fn shares_choices(&self) -> bool {
        // A State that has some came from a server that can. What the Library remembers of the
        // server's version is put back while an edit waits for it, so it can't say no.
        self.db.as_ref().is_some_and(|db| {
            self.server.is_none()
                || self.state.play_choices.is_some()
                || self.across.version.map_or_else(
                    || SyncClient::<HttpTransport>::server_protocol_version(db).ok(),
                    Some,
                ) >= Some(SHARES_CHOICES)
        })
    }

    /// Refresh the version alongside sync until the server understands all our edits.
    pub(super) fn ask_version(&self) {
        if self.across.version >= Some(crate::domain::protocol::PROTOCOL_VERSION) {
            return;
        }
        let Some(address) = self.server.clone() else {
            return;
        };
        let transport = HttpTransport::new(address, self.access.clone());
        let (messages, profile_epoch) = (self.msg_tx.clone(), self.profile_epoch);
        let _ = thread::Builder::new()
            .name("podlist-server-version".into())
            .spawn(move || {
                let Ok(text) = transport.request("GET", "/api/health", None) else {
                    return;
                };
                let Ok(health) = serde_json::from_str::<Health>(&text) else {
                    return;
                };
                if health.status != "ok" {
                    return;
                }
                let _ = messages.try_send(InternalMsg::Task {
                    profile_epoch,
                    run: Box::new(move |session| session.server_is(health.protocol_version)),
                });
            });
    }

    fn server_is(&mut self, version: i64) {
        let shared = self.shares_choices();
        self.across.version = Some(version);
        if version < SHARES_CHOICES {
            // From now on it is a choice from before they were shared.
            self.set_unheard(&PlayChoices::default());
        }
        if let Some(db) = &self.db
            && SyncClient::<HttpTransport>::server_protocol_version(db).ok() != Some(version)
        {
            // For the next start without the server.
            let _ = db.set_meta("serverProtocolVersion", &version.to_string());
        }
        self.settle_choices();
        if self.shares_choices() != shared {
            self.follow_choices();
            self.refresh_active_panel();
        }
    }

    /// What the shell kept from an earlier start.
    pub(super) fn take_own_choices(&mut self, json: &str) {
        self.across.own = serde_json::from_str(json).unwrap_or_default();
        self.settle_choices();
        self.follow_choices();
    }

    /// Chosen before the server said whether it shares the choices, so they are newer than what it
    /// has. In the Library, as PodList may be closed before the server can be reached.
    fn unheard(&self) -> PlayChoices {
        let kept = self.db.as_ref().and_then(|db| db.get_meta(UNHEARD).ok()?);
        kept.and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default()
    }

    fn set_unheard(&self, choices: &PlayChoices) {
        if *choices != self.unheard()
            && let (Some(db), Ok(json)) = (&self.db, serde_json::to_string(choices))
        {
            let _ = db.set_meta(UNHEARD, &json);
        }
    }

    /// Someone chose how Play behaves. Answers whether that could be saved.
    pub(super) fn choose_play(&mut self, choices: PlayChoices) -> bool {
        if self.shares_choices() {
            if !self.try_record_changes(vec![Change::SetPlayChoices {
                choices: choices.clone(),
                if_unset: false,
            }]) {
                return false;
            }
            // It takes the place of what was chosen here before.
            let own = &mut self.across.own;
            own.play_placement
                .take_if(|_| choices.play_placement.is_some());
            own.playlist_play
                .take_if(|_| choices.playlist_play.is_some());
            own.resume_context
                .take_if(|_| choices.resume_context.is_some());
        } else {
            let with = |old| play_choices::update(Some(old), &choices, false).unwrap_or_default();
            if self.across.version.is_none() {
                self.set_unheard(&with(self.unheard()));
            }
            self.across.own = with(self.across.own.clone());
        }
        self.keep_own_choices();
        self.follow_choices();
        self.refresh_active_panel();
        true
    }

    fn keep_own_choices(&self) {
        let own = self.across.own.clone();
        let _ = self.events.try_send(Event::OwnPlayChoices(own));
    }

    /// The resume rule has a state of its own.
    fn follow_choices(&mut self) {
        let on = self.play_choices().resume_context == Some(true);
        if self.context.is_on() != on {
            self.context.set(on);
        }
    }

    /// Carries over what was chosen here before the choices were shared (client-duties.md).
    fn settle_choices(&mut self) {
        if self.across.own == PlayChoices::default() || !self.shares_choices() || self.unmerged() {
            return;
        }
        let unheard = self.unheard();
        if unheard != PlayChoices::default() {
            // The State can come before the server's version, and until then the change can't be
            // recorded. It must not lose to what the State has: this is tried again with the version.
            let heard = self.server.is_none() || self.across.version.is_some();
            if !heard || !self.choose_play(unheard) {
                return;
            }
            self.set_unheard(&PlayChoices::default());
        }
        let waits = self.db.as_ref().and_then(|db| db.load_outbox().ok());
        let waits = waits.is_none_or(|outbox| {
            outbox
                .iter()
                .any(|op| matches!(op.change, Change::SetPlayChoices { .. }))
        });
        if waits {
            return;
        }
        let shared = self.state.play_choices.clone();
        let settled = play_choices::settle(shared.as_ref(), &self.across.own);
        if let Some(choices) = settled.carry {
            self.record_changes(vec![Change::SetPlayChoices {
                choices,
                if_unset: true,
            }]);
            if self.server.is_some() {
                // Another Device can still be first. The next State says.
                return;
            }
        }
        self.across.own = PlayChoices::default();
        self.keep_own_choices();
        if let Some(words) = replaced_words(&settled.replaced) {
            self.emit_notice(words);
        }
        self.refresh_active_panel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(position: f64) -> PlayingItem {
        PlayingItem {
            episode_id: "a".into(),
            playlist_id: Some("q".into()),
            position,
            duration: Some(600.0),
            speed: 2.0,
            sleep: None,
        }
    }

    #[test]
    fn a_button_shows_what_was_asked_until_the_other_device_did_it() {
        let view = |playing, waiting| PlayingView {
            available: true,
            bar: PlayingBar::PlayingOn {
                device: PlayingOther {
                    id: "pixel".into(),
                    name: "Pixel".into(),
                    kind: DeviceKind::Android,
                    item: item(100.0),
                    as_of: 1_000,
                    heard_at: 1_000,
                },
                playing,
                controlling: true,
                can_control: true,
                waiting,
            },
            ..nothing()
        };
        let mut across = Across::new(None);
        let show = |across: &mut Across, seen| {
            across.view = across.as_asked(seen);
            let shown = across.controlled();
            shown.map(|(device, playing)| (playing, device.item.position, device.as_of))
        };
        assert_eq!(
            show(&mut across, view(true, false)),
            Some((true, 100.0, 1_000))
        );
        // 5 seconds later, at double speed.
        assert!(across.expect(&PlayingButton::Pause {}, 6_000));
        // Also on a view from before the press.
        assert_eq!(
            show(&mut across, view(true, false)),
            Some((false, 110.0, 6_000))
        );
        assert_eq!(
            show(&mut across, view(true, true)),
            Some((false, 110.0, 6_000))
        );
        assert!(across.expect(&PlayingButton::Play {}, 7_000));
        assert_eq!(
            show(&mut across, view(false, true)),
            Some((true, 110.0, 7_000))
        );
        // It has done both, or it didn't answer. What it says counts.
        assert_eq!(
            show(&mut across, view(false, false)),
            Some((false, 100.0, 1_000))
        );
        assert_eq!(
            show(&mut across, view(true, true)),
            Some((true, 100.0, 1_000))
        );
        assert!(!across.expect(&PlayingButton::Skip { seconds: 30.0 }, 8_000));
    }

    #[test]
    fn only_news_is_told() {
        let told = |ago: u64, playing| Told {
            item: Some(item(100.0)),
            playing,
            at: Instant::now()
                .checked_sub(Duration::from_secs(ago))
                .unwrap_or_else(Instant::now),
        };
        assert!(!is_news(&told(4, true), Some(&item(108.0)), true));
        assert!(!is_news(&told(60, false), Some(&item(100.0)), false));
        assert!(is_news(&told(4, true), Some(&item(108.0)), false));
        assert!(is_news(&told(4, true), Some(&item(120.0)), true));
        assert!(is_news(&told(11, true), Some(&item(122.0)), true));
        assert!(is_news(&told(0, false), None, false));
        let sleep = Some(PlayingSleep::EpisodeEnd {});
        let timed = PlayingItem {
            sleep,
            ..item(100.0)
        };
        assert!(is_news(&told(0, false), Some(&timed), false));
    }

    #[test]
    #[cfg(not(windows))]
    fn sleep_is_a_clock_that_ran_ahead() {
        let seconds = Duration::from_secs;
        assert!(slept(seconds(1), seconds(3600)));
        assert!(!slept(seconds(3600), seconds(3600)));
        assert!(!slept(seconds(5), seconds(9)));
        // Set back.
        assert!(!slept(seconds(5), seconds(0)));
    }

    #[test]
    fn the_system_never_shows_another_devices_sound_as_playing_here() {
        #[derive(Default)]
        struct Seen(Arc<Mutex<Vec<Option<NowPlayingMetadata>>>>);
        impl MediaControls for Seen {
            fn update(&self, metadata: &NowPlayingMetadata) {
                let mut seen = self.0.lock().unwrap_or_else(PoisonError::into_inner);
                seen.push(Some(metadata.clone()));
            }
            fn clear(&self) {
                let mut seen = self.0.lock().unwrap_or_else(PoisonError::into_inner);
                seen.push(None);
            }
        }
        let seen = Seen::default();
        let log = Arc::clone(&seen.0);
        let last = move || {
            let log = log.lock().unwrap_or_else(PoisonError::into_inner);
            log.last().cloned().flatten()
        };
        let controls = Controls::new(Box::new(seen));
        let own = NowPlayingMetadata {
            title: "Mine".into(),
            ..Default::default()
        };
        let other = NowPlayingMetadata {
            title: "Theirs".into(),
            ..Default::default()
        };
        controls.update(&own);
        assert_eq!(last(), Some(own.clone()));
        controls.change(|shown| shown.other = Some(other.clone()));
        // The engine goes on talking about what is loaded here.
        controls.update(&own);
        controls.clear();
        assert_eq!(last(), Some(other));
        controls.update(&own);
        controls.change(|shown| shown.other = None);
        assert_eq!(last(), Some(own));
        controls.clear();
        assert_eq!(last(), None);
    }

    #[test]
    fn a_replaced_choice_is_said_once_and_briefly() {
        let replaced = |setting, to: Value| Replaced {
            setting,
            from: Value::Null,
            to,
        };
        assert_eq!(replaced_words(&[]), None);
        assert_eq!(
            replaced_words(&[replaced("resumeContext", json!(true))]).as_deref(),
            Some("Resume with context is now on, as on your other devices.")
        );
        assert_eq!(
            replaced_words(&[
                replaced("playPlacement", json!("top")),
                replaced("playlistPlay", json!("keep"))
            ])
            .as_deref(),
            Some("Your Play settings are now those of your other devices.")
        );
    }
}
