//! Which Device plays, as the server knows it. In memory only: Devices announce themselves
//! again after a restart.
//!
//! `now` is milliseconds of one clock that never goes back. The caller locks, waits and sends.

use super::wire::*;
use crate::domain::types::DeviceKind;
use std::collections::{HashMap, HashSet, VecDeque};

const COMMANDS: usize = 16;
const HANDLED: usize = 8;
/// Places further apart than this are worth a jump, in seconds.
const JUMP: f64 = 60.0;
const RECENT_MILLIS: i64 = 3_600_000;
const LONGEST_AGO: i64 = 30 * 86_400_000;
/// Devices remembered by name. Ids come from clients, so this can't grow without end.
const NAMES: usize = 1_024;
/// A player that left while another of the same Device is connected was closed, or started
/// again. A connection that only broke is back by then.
const GONE: i64 = 5_000;

/// One running app or browser tab.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Who {
    pub device_id: String,
    pub instance: String,
}

#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant, reason = "never stored")]
pub enum TakeResult {
    /// Ask again when something changed, or at this time.
    Wait(i64),
    Answer(PlayingAnswer),
}

/// What a Device wants when it takes over.
#[derive(Debug, Clone, PartialEq)]
pub struct Taking {
    pub item: PlayingItem,
    pub playing: bool,
    pub continues: bool,
    pub from: Option<i64>,
    pub pressed_at: i64,
    pub asked_at: i64,
}

#[derive(Debug)]
struct Holder {
    who: Who,
    /// The pairing it came in with, to close it when that is removed.
    access: String,
    takeover: i64,
    /// Which press of Play it goes by.
    press: i64,
    /// The takeover it said it held when this server first heard of it, if it went on from that.
    claim: Option<i64>,
    item: PlayingItem,
    item_at: i64,
    /// `item` is what the Device before said about itself after stopping.
    exact: bool,
    /// Its takeover goes on from the Device before, whose place is awaited until then.
    continues: bool,
    awaits: i64,
    playing: bool,
    pressed_at: i64,
    heard_at: i64,
    /// Its last connection closed.
    left_at: Option<i64>,
    problem: Option<PlayingProblem>,
    handled: Vec<String>,
    /// With the time of the press.
    commands: VecDeque<(PlayingCommand, i64)>,
}

/// A Device that was told to stop and hasn't said where yet.
#[derive(Debug)]
struct Yielding {
    who: Who,
    takeover: i64,
    until: i64,
    place: Option<PlayingItem>,
}

#[derive(Debug, Default)]
struct Connection {
    open: usize,
    heard_at: i64,
}

#[derive(Debug)]
struct Recent {
    device_id: String,
    episode_id: String,
    playlist_id: String,
    position: f64,
    at: i64,
}

#[derive(Debug)]
pub struct Hub {
    /// Takeovers up to this one are of an earlier run of the server. Also what the clock that
    /// Devices see began with.
    first: i64,
    takeover: i64,
    press: i64,
    revision: i64,
    holder: Option<Holder>,
    yields: Vec<Yielding>,
    offer: Option<(Who, PlayingOffer)>,
    connections: HashMap<Who, Connection>,
    names: HashMap<String, (String, DeviceKind)>,
    /// Devices that take part, so their reported Positions say nothing new.
    modern: HashSet<String>,
    recent: Option<Recent>,
}

impl Hub {
    /// `first` must be above every number of the server's last run: its start in epoch
    /// milliseconds is.
    pub fn new(first: i64) -> Self {
        Self {
            first,
            takeover: first,
            press: first,
            revision: first,
            holder: None,
            yields: Vec::new(),
            offer: None,
            connections: HashMap::new(),
            names: HashMap::new(),
            modern: HashSet::new(),
            recent: None,
        }
    }

    pub fn revision(&self) -> i64 {
        self.revision
    }

    pub fn knows(&self, device_id: &str) -> bool {
        self.names.contains_key(device_id)
    }

    pub fn name(&mut self, device_id: &str, name: String, kind: DeviceKind) {
        if self.names.len() >= NAMES && !self.names.contains_key(device_id) {
            self.names.clear();
        }
        let named = (name, kind);
        if self.names.get(device_id) != Some(&named) {
            self.names.insert(device_id.to_owned(), named);
            self.touch();
        }
    }

    pub fn connected(&mut self, who: &Who, now: i64) {
        let connection = self.connections.entry(who.clone()).or_default();
        connection.open += 1;
        connection.heard_at = now;
        if let Some(holder) = self.holder.as_mut().filter(|h| h.who == *who) {
            holder.left_at = None;
        }
        if self.modern.len() >= NAMES {
            self.modern.clear();
        }
        self.modern.insert(who.device_id.clone());
        self.recent
            .take_if(|recent| recent.device_id == who.device_id);
        self.touch();
    }

    pub fn disconnected(&mut self, who: &Who, now: i64) {
        let Some(connection) = self.connections.get_mut(who) else {
            return;
        };
        connection.open -= 1;
        if connection.open == 0 {
            self.connections.remove(who);
            if let Some(holder) = self.holder.as_mut().filter(|h| h.who == *who) {
                holder.left_at = Some(now);
            }
            // Nobody is left to answer.
            self.yields.retain(|y| y.who != *who || y.place.is_some());
            self.touch();
        }
    }

    /// Something came in from this Device, even if only the answer to a ping.
    pub fn heard(&mut self, who: &Who, now: i64) {
        if let Some(connection) = self.connections.get_mut(who) {
            connection.heard_at = now;
        }
        if let Some(holder) = self.holder.as_mut().filter(|h| h.who == *who) {
            let lost = lost(holder, now);
            holder.heard_at = now;
            if lost {
                self.touch();
            }
        }
    }

    /// This pairing was removed. Its Device vanishes at once.
    pub fn revoked(&mut self, access: &str) {
        if let Some(gone) = self.holder.take_if(|h| h.access == access) {
            self.yields.retain(|y| y.who != gone.who);
            self.offer = None;
            self.touch();
        }
    }

    /// Every pairing was removed.
    pub fn revoked_all(&mut self) {
        self.holder = None;
        self.yields.clear();
        self.offer = None;
        self.recent = None;
        self.touch();
    }

    /// A Device reported a Position. That is all that is known of a client before version 13. Of
    /// a later one it is news when it listened without a connection, or its app was closed before
    /// it could say so.
    pub fn reported(
        &mut self,
        device_id: &str,
        episode_id: &str,
        playlist_id: &str,
        position: f64,
        ago: i64,
        now: i64,
    ) {
        self.settle(now);
        let at = now - ago.max(0);
        if self.modern.contains(device_id) {
            if let Some(h) = self.holder.as_mut().filter(|h| {
                // The same Episode in another Playlist has a place of its own.
                h.item.episode_id == episode_id
                    && h.item.playlist_id.as_deref() == Some(playlist_id)
                    && (!h.playing
                        || lost(h, now)
                        || h.left_at.is_some() && h.who.device_id == device_id)
                    && at > h.item_at
                    && now >= h.awaits
            }) {
                h.item.position = position;
                h.item_at = at;
                self.touch();
            }
            return;
        }
        if ago > RECENT_MILLIS || self.recent.as_ref().is_some_and(|r| r.at > at) {
            return;
        }
        self.recent = Some(Recent {
            device_id: device_id.to_owned(),
            episode_id: episode_id.to_owned(),
            playlist_id: playlist_id.to_owned(),
            position,
            at,
        });
        self.touch();
    }

    /// A person rewound this Playlist. The places of its Episodes come from the Library now, not
    /// from who played last.
    pub fn rewound(&mut self, playlist_id: &str, now: i64) {
        self.settle(now);
        if let Some(h) = self.holder.as_mut().filter(|h| {
            h.item.playlist_id.as_deref() == Some(playlist_id) && (!h.playing || lost(h, now))
        }) {
            h.item_at = now - LONGEST_AGO;
            h.playing = false;
            self.touch();
        }
    }

    /// When a status changes without anything coming in.
    pub fn changes_at(&self, now: i64) -> Option<i64> {
        let holder = self.holder.as_ref().filter(|h| h.playing)?;
        let lost = (!lost(holder, now)).then_some(holder.heard_at + LOST_AFTER_MILLIS);
        lost.into_iter().chain(self.gone_at(holder)).min()
    }

    fn gone_at(&self, holder: &Holder) -> Option<i64> {
        let left = holder.left_at.filter(|_| holder.playing)?;
        self.connections
            .keys()
            .any(|who| who.device_id == holder.who.device_id)
            .then_some(left + GONE)
    }

    /// What time alone has changed.
    fn settle(&mut self, now: i64) {
        let gone = self.holder.as_ref().and_then(|h| self.gone_at(h));
        if let Some(holder) = &mut self.holder
            && gone.is_some_and(|gone| now >= gone)
        {
            holder.playing = false;
            self.touch();
        }
    }

    pub fn status(&mut self, who: &Who, now: i64) -> PlayingStatus {
        self.settle(now);
        let ago = |at: i64| (now - at).max(0);
        let named = |id: &str| {
            let (name, kind) = self
                .names
                .get(id)
                .cloned()
                .unwrap_or_else(|| ("Another Device".to_owned(), DeviceKind::Web));
            (name, kind)
        };
        let device = self.holder.as_ref().map(|h| {
            let (name, kind) = named(&h.who.device_id);
            PlayingDevice {
                id: h.who.device_id.clone(),
                name,
                kind,
                here: h.who == *who,
                takeover: h.takeover,
                press: h.press,
                state: match h.playing {
                    true if lost(h, now) => PlayingState::Lost,
                    true => PlayingState::Playing,
                    false => PlayingState::Paused,
                },
                reachable: self.reachable(&h.who, now),
                item: h.item.clone(),
                item_ago_millis: ago(h.item_at),
                heard_ago_millis: ago(h.heard_at),
                problem: h.problem,
                handled: h.handled.clone(),
            }
        });
        // A playing Device says more, and so does one that was heard from later.
        let newest = self
            .holder
            .as_ref()
            .map_or(i64::MIN, |h| if h.playing { i64::MAX } else { h.item_at });
        let recent = self
            .recent
            .as_ref()
            .filter(|r| r.at > newest && ago(r.at) <= RECENT_MILLIS)
            .map(|r| {
                let (name, kind) = named(&r.device_id);
                PlayingRecent {
                    id: r.device_id.clone(),
                    name,
                    kind,
                    episode_id: r.episode_id.clone(),
                    playlist_id: r.playlist_id.clone(),
                    position: r.position,
                    ago_millis: ago(r.at),
                }
            });
        PlayingStatus {
            revision: self.revision,
            clock: self.first + now,
            device,
            offer: self
                .offer
                .as_ref()
                .filter(|(to, _)| to == who)
                .map(|(_, offer)| offer.clone()),
            recent,
            commands: self
                .holder
                .as_ref()
                .filter(|h| h.who == *who)
                .map_or(0, |h| h.commands.iter().filter(|c| fresh(c, now)).count()),
        }
    }

    /// Everything but a takeover, which has to wait: see [`Hub::take`].
    pub fn act(
        &mut self,
        who: &Who,
        access: &str,
        action: PlayingAction,
        now: i64,
    ) -> Option<PlayingAnswer> {
        self.heard(who, now);
        self.settle(now);
        Some(match action {
            PlayingAction::Take { .. } => return None,
            PlayingAction::Announce {
                takeover,
                item,
                playing,
                pressed_at,
                pressed_since,
                problem,
                handled,
            } => {
                let pressed_at = pressed_at.map_or(now - LONGEST_AGO, |at| self.time(at, now));
                match item {
                    Some(item) => {
                        let said = Said {
                            takeover,
                            item,
                            playing,
                            pressed_at,
                            pressed_since,
                            problem,
                            handled,
                        };
                        self.announce(who, access, said, now);
                    }
                    // It unloaded what it had.
                    None => {
                        if self.holder.take_if(|h| h.who == *who).is_some() {
                            self.offer = None;
                            self.touch();
                        }
                    }
                }
                PlayingAnswer::Announced {
                    status: self.status(who, now),
                }
            }
            PlayingAction::Yield { takeover, item } => {
                if let Some(y) = self
                    .yields
                    .iter_mut()
                    .find(|y| y.who == *who && y.takeover == takeover)
                {
                    y.place = Some(item);
                    self.touch();
                } else if let Some(h) = self
                    .holder
                    .as_mut()
                    .filter(|h| h.who == *who && h.takeover == takeover)
                {
                    h.playing = false;
                    h.item = item;
                    h.item_at = now;
                    self.touch();
                }
                PlayingAnswer::Yielded {
                    status: self.status(who, now),
                }
            }
            PlayingAction::Command {
                takeover,
                episode_id,
                id,
                pressed_at,
                button,
            } => {
                let command = PlayingCommand {
                    id,
                    episode_id,
                    button,
                    ago_millis: 0,
                };
                let pressed_at = self.time(pressed_at, now);
                let refused = self.command(takeover, command, pressed_at, now);
                let status = self.status(who, now);
                match refused {
                    None => PlayingAnswer::Accepted { status },
                    Some(reason) => PlayingAnswer::Refused { reason, status },
                }
            }
            PlayingAction::Claim {} => {
                let commands = match self.holder.as_mut().filter(|h| h.who == *who) {
                    Some(holder) => holder
                        .commands
                        .drain(..)
                        .filter(|c| fresh(c, now))
                        .map(|(command, at)| PlayingCommand {
                            ago_millis: now - at,
                            ..command
                        })
                        .collect(),
                    None => Vec::new(),
                };
                PlayingAnswer::Commands {
                    commands,
                    status: self.status(who, now),
                }
            }
        })
    }

    fn announce(&mut self, who: &Who, access: &str, said: Said, now: i64) {
        let Said {
            takeover,
            item,
            playing,
            pressed_at,
            pressed_since,
            problem,
            handled,
        } = said;
        // Commands on their way and a Device that controls this one are still right about it, so
        // the takeover stays. Only a move that began before this press comes too late.
        let press = pressed_since.then(|| self.pressed());
        if let Some(h) = self.holder.as_mut().filter(|h| h.who == *who) {
            // Another Entry is not what was offered a jump in.
            if !h.item.same_entry(&item) {
                self.offer = None;
            }
            h.press = press.unwrap_or(h.press);
            h.item = item;
            h.item_at = now;
            h.awaits = 0;
            h.playing = playing;
            h.pressed_at = pressed_at;
            h.problem = problem;
            h.handled = newest(handled);
            self.touch();
            return;
        }
        let wins = match &self.holder {
            // Only a Device that held playback before says something by being paused.
            None => playing || takeover.is_some(),
            Some(h) if !playing => {
                !h.playing && h.claim.is_some_and(|c| takeover.is_some_and(|t| t > c))
            }
            Some(h) if lost(h, now) => true,
            Some(h) => match (takeover.filter(|_| !pressed_since), h.claim) {
                // This server heard of that press, and of what came after it.
                (Some(t), _) if t > self.first && t <= self.takeover => false,
                // Both go on from before the server started, and it had put them in order.
                (Some(t), Some(c)) => t > c,
                _ => pressed_at > h.pressed_at || (!h.playing && takeover.is_none()),
            },
        };
        if !wins {
            // It goes on here, but it had got somewhere else over there.
            if playing
                && let Some(h) = &self.holder
                && self.offer.as_ref().is_none_or(|(to, _)| *to != h.who)
                && let Some(offer) = self.offer_for(h, &item, who, now)
            {
                self.offer = Some((h.who.clone(), offer));
                self.touch();
            }
            return;
        }
        let number = self.number(takeover);
        let last = self.holder.take();
        self.offer = None;
        let holder = Holder {
            who: who.clone(),
            access: access.to_owned(),
            takeover: number,
            press: self.pressed(),
            claim: takeover.filter(|_| !pressed_since),
            item,
            item_at: now,
            exact: false,
            continues: false,
            awaits: 0,
            playing,
            pressed_at,
            heard_at: now,
            left_at: self.left(who, now),
            problem,
            handled: newest(handled),
            commands: VecDeque::new(),
        };
        if let Some(last) = last.filter(|l| l.playing) {
            let (there, at) = (place(&last, now), last.who.clone());
            let item = PlayingItem {
                position: there,
                ..last.item
            };
            self.offer = self
                .offer_for(&holder, &item, &at, now)
                .map(|offer| (who.clone(), offer));
        }
        self.holder = Some(holder);
        self.touch();
    }

    fn offer_for(
        &self,
        holder: &Holder,
        other: &PlayingItem,
        from: &Who,
        now: i64,
    ) -> Option<PlayingOffer> {
        (holder.item.same_entry(other) && (place(holder, now) - other.position).abs() > JUMP).then(
            || PlayingOffer {
                id: self.revision,
                name: self
                    .names
                    .get(&from.device_id)
                    .map_or_else(|| "Another Device".to_owned(), |n| n.0.clone()),
                episode_id: other.episode_id.clone(),
                playlist_id: other.playlist_id.clone(),
                position: other.position,
            },
        )
    }

    /// Starts a takeover and answers its number. The other Device hears of it at once. Then
    /// ask [`Hub::taken`] until it has an answer. An error is the answer already.
    pub fn take(
        &mut self,
        who: &Who,
        access: &str,
        taking: Taking,
        now: i64,
    ) -> Result<i64, Box<PlayingAnswer>> {
        self.heard(who, now);
        self.settle(now);
        if now - self.time(taking.asked_at, now) >= COMMAND_LIFE_MILLIS {
            return Err(Box::new(PlayingAnswer::Refused {
                reason: PlayingRefusal::Late,
                status: self.status(who, now),
            }));
        }
        let pressed_at = self.time(taking.pressed_at, now);
        if let Some(h) = &self.holder
            && h.who != *who
            && h.playing
            && !lost(h, now)
            && taking.from != Some(h.press)
            && h.pressed_at > pressed_at
        {
            // Play was pressed over there since, which this Device hadn't seen. This Device comes just before it.
            let takeover = h.takeover - 1;
            return Err(Box::new(PlayingAnswer::Superseded {
                takeover,
                status: self.status(who, now),
            }));
        }
        let number = self.number(None);
        let last = self.holder.take();
        // A takeover that nobody answered yet never made sound, so the one before counts.
        let unanswered = last.as_ref().is_some_and(|l| now < l.awaits);
        if !unanswered {
            self.yields.clear();
        }
        self.yields.retain(|y| y.who != *who);
        if let Some(last) = &last
            && last.who != *who
            && last.playing
            && !unanswered
            && self.reachable(&last.who, now)
        {
            self.yields.push(Yielding {
                who: last.who.clone(),
                takeover: last.takeover,
                until: now + YIELD_WAIT_MILLIS,
                place: None,
            });
        }
        let continues = taking.continues && last.is_some();
        let (item, exact) = match last {
            Some(last) if continues => {
                let exact = match unanswered {
                    true => last.exact,
                    // It moved here before, and the person cancelled that.
                    false => !last.playing || last.who == *who,
                };
                (last.item, exact)
            }
            _ => (taking.item, true),
        };
        self.offer = None;
        self.holder = Some(Holder {
            who: who.clone(),
            access: access.to_owned(),
            takeover: number,
            press: self.pressed(),
            claim: None,
            item,
            item_at: now,
            exact,
            continues,
            awaits: self.yields.iter().map(|y| y.until).max().unwrap_or(now),
            playing: taking.playing,
            pressed_at,
            heard_at: now,
            left_at: self.left(who, now),
            problem: None,
            handled: Vec::new(),
            commands: VecDeque::new(),
        });
        self.touch();
        Ok(number)
    }

    pub fn taken(&mut self, who: &Who, takeover: i64, now: i64) -> TakeResult {
        let Some(holder) = self
            .holder
            .as_mut()
            .filter(|h| h.who == *who && h.takeover == takeover)
        else {
            return TakeResult::Answer(PlayingAnswer::Superseded {
                takeover,
                status: self.status(who, now),
            });
        };
        let until = self
            .yields
            .iter()
            .filter(|y| y.place.is_none())
            .map(|y| y.until)
            .max();
        if let Some(until) = until.filter(|until| now < *until) {
            return TakeResult::Wait(until);
        }
        let place = self
            .yields
            .drain(..)
            .filter(|y| y.place.is_some())
            .max_by_key(|y| y.takeover)
            .and_then(|y| y.place);
        if holder.continues
            && let Some(place) = place
        {
            holder.item = place;
            holder.exact = true;
        }
        holder.awaits = 0;
        holder.item_at = now;
        holder.heard_at = now;
        let (item, exact) = (holder.item.clone(), holder.exact);
        self.touch();
        TakeResult::Answer(PlayingAnswer::Taken {
            takeover,
            item,
            exact,
            status: self.status(who, now),
        })
    }

    fn command(
        &mut self,
        takeover: i64,
        command: PlayingCommand,
        pressed_at: i64,
        now: i64,
    ) -> Option<PlayingRefusal> {
        let reachable = self
            .holder
            .as_ref()
            .is_some_and(|h| self.reachable(&h.who, now));
        let Some(holder) = self.holder.as_mut() else {
            return Some(PlayingRefusal::Nobody);
        };
        if holder.takeover != takeover {
            return Some(PlayingRefusal::Moved);
        }
        if holder.handled.contains(&command.id)
            || holder.commands.iter().any(|(c, _)| c.id == command.id)
        {
            return None;
        }
        // Not the Entry: a Pause for the Episode that is heard is still right when it was picked
        // from another Playlist meanwhile, and so is a place in it.
        if holder.item.episode_id != command.episode_id {
            return Some(PlayingRefusal::Episode);
        }
        if !reachable {
            return Some(PlayingRefusal::Unreachable);
        }
        let command = (command, pressed_at);
        if !fresh(&command, now) {
            return Some(PlayingRefusal::Late);
        }
        holder.commands.retain(|c| fresh(c, now));
        if holder.commands.len() >= COMMANDS {
            return Some(PlayingRefusal::Busy);
        }
        holder.commands.push_back(command);
        self.touch();
        None
    }

    /// A time that a Device gave on the clock it sees, on the one used here.
    fn time(&self, clock: i64, now: i64) -> i64 {
        clock
            .saturating_sub(self.first)
            .clamp(now - LONGEST_AGO, now)
    }

    /// It speaks without a connection.
    fn left(&self, who: &Who, now: i64) -> Option<i64> {
        (!self.connections.contains_key(who)).then_some(now)
    }

    fn reachable(&self, who: &Who, now: i64) -> bool {
        self.connections
            .get(who)
            .is_some_and(|c| now - c.heard_at <= LOST_AFTER_MILLIS)
    }

    fn number(&mut self, above: Option<i64>) -> i64 {
        self.takeover = self.takeover.max(above.unwrap_or(0)) + 1;
        self.takeover
    }

    /// Play was pressed.
    fn pressed(&mut self) -> i64 {
        self.press += 1;
        self.press
    }

    fn touch(&mut self) {
        self.revision += 1;
    }
}

struct Said {
    takeover: Option<i64>,
    item: PlayingItem,
    playing: bool,
    pressed_at: i64,
    pressed_since: bool,
    problem: Option<PlayingProblem>,
    handled: Vec<String>,
}

fn lost(holder: &Holder, now: i64) -> bool {
    holder.playing && now - holder.heard_at > LOST_AFTER_MILLIS
}

fn fresh((_, at): &(PlayingCommand, i64), now: i64) -> bool {
    now - at < COMMAND_LIFE_MILLIS
}

/// Where it is by now.
fn place(holder: &Holder, now: i64) -> f64 {
    let since = match holder.playing {
        true => (now.min(holder.heard_at) - holder.item_at).max(0) as f64 / 1000.0,
        false => 0.0,
    };
    let end = holder.item.duration.unwrap_or(f64::MAX);
    (holder.item.position + since * holder.item.speed).min(end)
}

fn newest(mut handled: Vec<String>) -> Vec<String> {
    let extra = handled.len().saturating_sub(HANDLED);
    handled.drain(..extra);
    handled
}
