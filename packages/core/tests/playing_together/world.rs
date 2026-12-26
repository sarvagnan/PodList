//! The real [`Hub`] and the real [`PlayingRules`] of a few Devices, with a pretend network,
//! Library and player, in virtual time.

pub use podlist_core::domain::playing::{device::*, hub::*, wire::*};
use podlist_core::domain::types::DeviceKind;
use std::collections::{HashMap, VecDeque};

const BEGAN: i64 = 1_800_000_000_000;
/// Positions are saved this often while playing.
const SAVE: i64 = 15_000;
const TIMEOUT: i64 = 8_000;

/// "e" is in the Playlist "default", and "e@walk" the same Episode in another one.
pub fn item(entry: &str, position: f64) -> PlayingItem {
    let (episode, playlist) = entry.split_once('@').unwrap_or((entry, "default"));
    PlayingItem {
        episode_id: episode.into(),
        playlist_id: Some(playlist.into()),
        position,
        duration: Some(36_000.0),
        speed: 1.0,
        sleep: None,
    }
}

/// The same as [`item`] was given.
pub fn entry(item: &PlayingItem) -> String {
    match item.playlist_id.as_deref() {
        Some("default") => item.episode_id.clone(),
        playlist => format!("{}@{}", item.episode_id, playlist.unwrap_or_default()),
    }
}

/// Position of each Entry and when it was listened to.
type Library = HashMap<String, (f64, i64)>;

#[allow(clippy::large_enum_variant, reason = "one for each Device")]
enum Stage {
    Going,
    Waiting(i64),
    Back(PlayingAnswer),
}
struct Flight {
    sent: i64,
    due: i64,
    request: PlayingRequestOut,
    stage: Stage,
}

pub struct Dev {
    pub who: Who,
    pub rules: PlayingRules,
    // The app
    pub item: Option<PlayingItem>,
    pub since: Option<i64>,
    pub log: Vec<(i64, PlayingEffect)>,
    pub library: Library,
    /// What it knew of the places when a person last did something.
    knew: Library,
    knew_at: i64,
    pressed_at: Option<i64>,
    events: VecDeque<(i64, PlayingEvent)>,
    pub needs_click: bool,
    pub prepare_ms: i64,
    /// Rewinds that wait for their one end, by Playlist.
    rewinding: Vec<String>,
    /// The headphones were pulled out, and nobody has pressed Play since.
    pub no_output: bool,
    /// Last time that audio for a move got ready.
    ready_at: i64,
    last_report: i64,
    /// A player takes a moment to say that it stopped.
    reports_at: Option<i64>,
    last_save: i64,
    silent_since: i64,
    /// Last time that nothing got through.
    stood_at: i64,
    // The network
    pub up: bool,
    /// Nothing gets through, but nothing breaks either.
    pub still: bool,
    pub latency: i64,
    connected_since: Option<i64>,
    connect_at: i64,
    told: Option<PlayingStatus>,
    /// The last status that got here.
    hears: Option<PlayingStatus>,
    down: VecDeque<(i64, PlayingNews)>,
    queue: VecDeque<PlayingRequestOut>,
    flight: Option<Flight>,
    /// Given up here, but still on their way.
    ghosts: Vec<PlayingRequestOut>,
    heard: i64,
}

pub struct World {
    pub now: i64,
    pub hub: Hub,
    hub_began: i64,
    pub devs: Vec<Dev>,
    /// What the server synced.
    library: Library,
    /// Where each Entry was really heard last, on whichever Device.
    truth: HashMap<String, Vec<(f64, i64)>>,
    /// Places that a person chose exactly.
    chosen: Vec<f64>,
    /// What must never happen.
    pub wrong: Vec<String>,
}

fn dev(id: &str, instance: &str) -> Dev {
    Dev {
        who: Who {
            device_id: id.into(),
            instance: instance.into(),
        },
        rules: PlayingRules::new(id.into(), instance.into()),
        item: None,
        since: None,
        log: vec![],
        library: HashMap::new(),
        knew: HashMap::new(),
        knew_at: 0,
        pressed_at: None,
        events: VecDeque::new(),
        needs_click: false,
        prepare_ms: 200,
        rewinding: vec![],
        no_output: false,
        ready_at: 0,
        last_report: 0,
        reports_at: None,
        last_save: 0,
        silent_since: 0,
        stood_at: 0,
        up: true,
        still: false,
        latency: 20,
        connected_since: None,
        connect_at: 0,
        told: None,
        hears: None,
        down: VecDeque::new(),
        queue: VecDeque::new(),
        flight: None,
        ghosts: vec![],
        heard: 0,
    }
}

impl Dev {
    /// The newest place of every Episode, from the Library and from the server.
    fn known(&self, now: i64, moves: bool) -> Library {
        let mut known = self.library.clone();
        if let Some(status) = &self.hears
            && let Some(device) = &status.device
        {
            let mut at = status.clock - BEGAN - device.item_ago_millis;
            // Its own place it knows better than the server, which hears of it later.
            let elsewhere = !device.here && device.id != self.who.device_id;
            // Move here asks for the place there, also just after the connection broke, while the
            // bar still says that it plays.
            let connected = self.connected_since.is_some();
            let settled = self.connected_since.is_some_and(|at| now - at > 2_000);
            // And Continue here for the one that the bar shows. The rules know of no newer place
            // of an Episode that isn't loaded here, without a connection.
            let loaded = self.item.as_ref();
            let counts = match device.state {
                PlayingState::Playing => moves || connected,
                // The server needs a moment to hear what was listened to without it.
                _ => moves && !settled && loaded.is_none_or(|l| !l.same_entry(&device.item)),
            };
            if elsewhere && counts {
                // It goes on, but what it was heard to say is all that is sure.
                at = now;
            }
            let place = known.entry(entry(&device.item)).or_insert((0.0, i64::MIN));
            if at > place.1 {
                *place = (device.item.position, at);
            }
        }
        known
    }
}

impl World {
    /// `count` Devices, "d0" and up, all on screen and connected.
    pub fn new(count: usize) -> Self {
        let mut world = Self {
            now: 0,
            hub: Hub::new(BEGAN),
            hub_began: 0,
            devs: (0..count).map(|i| dev(&format!("d{i}"), "1")).collect(),
            library: HashMap::new(),
            truth: HashMap::new(),
            chosen: vec![],
            wrong: vec![],
        };
        world.introduce();
        for i in 0..count {
            world.send(i, PlayingEvent::OnScreen { visible: true });
        }
        world.run(300);
        world
    }

    fn introduce(&mut self) {
        for d in &self.devs {
            let id = &d.who.device_id;
            self.hub.name(id, id.to_uppercase(), DeviceKind::Desktop);
        }
    }

    fn hub_now(&self) -> i64 {
        self.now - self.hub_began
    }

    pub fn status(&mut self) -> PlayingStatus {
        let now = self.hub_now();
        let nobody = Who {
            device_id: "tv".into(),
            instance: "1".into(),
        };
        self.hub.status(&nobody, now)
    }

    pub fn restart_server(&mut self) {
        self.hub_began = self.now;
        self.hub = Hub::new(BEGAN + self.now);
        self.introduce();
        for i in 0..self.devs.len() {
            self.disconnect(i, false);
        }
    }

    fn disconnect(&mut self, i: usize, tell: bool) {
        let (now, hub_now) = (self.now, self.hub_now());
        let d = &mut self.devs[i];
        if d.connected_since.take().is_some() {
            d.told = None;
            d.down.clear();
            d.down.push_back((now, PlayingNews::Disconnected {}));
            d.connect_at = now + 1_000;
            if tell {
                self.hub.disconnected(&d.who, hub_now);
            }
        }
    }

    pub fn network(&mut self, i: usize, up: bool) {
        self.devs[i].up = up;
        self.devs[i].still = false;
        if up {
            self.devs[i].connect_at = self.now;
        } else {
            self.disconnect(i, true);
            self.devs[i].ghosts.clear();
        }
    }

    /// The system ended the app without a word, and a person opened it again.
    pub fn relaunch(&mut self, i: usize) {
        self.save(i);
        self.disconnect(i, true);
        let old = &self.devs[i];
        let run: u32 = old.who.instance.parse().unwrap();
        let mut new = dev(&old.who.device_id, &(run + 1).to_string());
        new.up = old.up;
        new.still = old.still;
        new.latency = old.latency;
        new.prepare_ms = old.prepare_ms;
        new.library = old.library.clone();
        new.connect_at = self.now;
        new.silent_since = self.now;
        new.item = old.item.clone().map(|loaded| PlayingItem {
            position: old
                .library
                .get(&entry(&loaded))
                .map_or(0.0, |(position, _)| *position),
            ..loaded
        });
        let loaded = new.item.clone();
        self.devs[i] = new;
        self.send(
            i,
            PlayingEvent::Player {
                item: loaded,
                playing: false,
            },
        );
        self.send(i, PlayingEvent::OnScreen { visible: true });
    }

    pub fn send(&mut self, i: usize, event: PlayingEvent) {
        let now = self.now;
        if matches!(event, PlayingEvent::Prepared { .. }) {
            self.devs[i].ready_at = now;
        }
        if let PlayingEvent::Press {
            button: PlayingButton::PlayEntry { item },
            exact: true,
            ..
        } = &event
        {
            self.chosen.push(item.position);
        }
        if matches!(event, PlayingEvent::Press { .. }) {
            self.devs[i].pressed_at = Some(now);
        }
        if matches!(
            event,
            PlayingEvent::Press { .. } | PlayingEvent::Choose { .. }
        ) {
            self.devs[i].no_output = false;
        }
        let moves = matches!(
            event,
            PlayingEvent::Choose {
                choice: PlayingChoice::MoveHere | PlayingChoice::ContinueHere
            }
        );
        let acts = match event {
            PlayingEvent::Press { .. } | PlayingEvent::WantsToResume { .. } => true,
            // A question is about the place that the app had when it was asked.
            PlayingEvent::Choose { .. } => self.view(i).question.is_none(),
            _ => false,
        };
        if acts {
            for j in 0..self.devs.len() {
                if let Some(item) = self.place(j).filter(|_| self.plays(j)) {
                    self.really(&entry(&item), item.position);
                }
            }
            for (j, d) in self.devs.iter_mut().enumerate() {
                // What somebody does elsewhere is no news for a press that still waits here.
                let view = d.rules.view(now);
                if j == i || !view.moving && view.question.is_none() {
                    d.knew = d.known(now, moves && j == i);
                    d.knew_at = now;
                }
            }
        }
        let out = self.devs[i].rules.event(now, event);
        self.carry_out(i, out);
    }
    pub fn press(&mut self, i: usize, button: PlayingButton, can_ask: bool, exact: bool) {
        self.send(
            i,
            PlayingEvent::Press {
                button,
                can_ask,
                exact,
            },
        );
    }
    pub fn pick(&mut self, i: usize, item: PlayingItem) {
        self.press(i, PlayingButton::PlayEntry { item }, true, false);
    }
    pub fn pause(&mut self, i: usize) {
        self.press(i, PlayingButton::Pause {}, true, false);
    }
    pub fn play(&mut self, i: usize) {
        self.press(i, PlayingButton::Play {}, true, false);
    }
    pub fn choose(&mut self, i: usize, choice: PlayingChoice) {
        self.send(i, PlayingEvent::Choose { choice });
    }
    pub fn rewind(&mut self, i: usize) {
        self.rewind_of(i, "default");
    }
    pub fn rewind_of(&mut self, i: usize, playlist: &str) {
        self.devs[i].rewinding.push(playlist.into());
        let playlist_id = playlist.into();
        self.send(i, PlayingEvent::WantsToRewind { playlist_id });
    }
    fn rewind_ended(&mut self, i: usize, playlist: &str) {
        let waiting = &mut self.devs[i].rewinding;
        match waiting.iter().position(|p| p == playlist) {
            Some(first) => drop(waiting.remove(first)),
            None => {
                let wrong = format!("{} d{i} ends a Rewind that nobody waits for", self.now);
                self.wrong.push(wrong);
            }
        }
    }
    pub fn rewinds(&self, i: usize) -> usize {
        self.devs[i].rewinding.len()
    }
    /// The headphones are pulled out. While it plays, the player here stops at once.
    pub fn output_lost(&mut self, i: usize) {
        self.devs[i].no_output = true;
        self.send(i, PlayingEvent::OutputLost {});
    }
    /// The Episode as a list in the app would play it.
    pub fn listed(&self, i: usize, episode: &str) -> PlayingItem {
        let place = self.devs[i].library.get(episode).map_or(0.0, |(p, _)| *p);
        item(episode, place)
    }
    /// A phone call: the system pauses the player.
    pub fn interrupt(&mut self, i: usize) {
        self.save(i);
        self.devs[i].item = self.place(i);
        self.devs[i].since = None;
        self.devs[i].silent_since = self.now;
        self.report(i);
    }
    /// The Playlist goes on by itself.
    pub fn next_episode(&mut self, i: usize, episode: &str) {
        self.save(i);
        self.devs[i].item = Some(item(episode, 0.0));
        self.devs[i].since = Some(self.now);
        self.save(i);
        self.report(i);
    }

    pub fn view(&self, i: usize) -> PlayingView {
        self.devs[i].rules.view(self.now)
    }
    pub fn plays(&self, i: usize) -> bool {
        self.devs[i].since.is_some()
    }
    pub fn place(&self, i: usize) -> Option<PlayingItem> {
        let d = &self.devs[i];
        let mut item = d.item.clone()?;
        if let Some(since) = d.since {
            item.position += (self.now - since) as f64 / 1000.0 * item.speed;
        }
        Some(item)
    }
    #[track_caller]
    pub fn position(&self, i: usize) -> f64 {
        self.place(i).unwrap().position
    }
    pub fn starts(&self, i: usize) -> Vec<(i64, PlayingItem)> {
        let start = |(at, effect): &(i64, PlayingEffect)| match effect {
            PlayingEffect::Start { item, .. } => Some((*at, item.clone())),
            _ => None,
        };
        self.devs[i].log.iter().filter_map(start).collect()
    }
    pub fn told(&self, i: usize) -> Vec<PlayingMessage> {
        let tell = |(_, effect): &(i64, PlayingEffect)| match effect {
            PlayingEffect::Tell { message } => Some(message.clone()),
            _ => None,
        };
        self.devs[i].log.iter().filter_map(tell).collect()
    }

    // The app

    fn report(&mut self, i: usize) {
        let event = PlayingEvent::Player {
            item: self.place(i),
            playing: self.plays(i),
        };
        self.devs[i].last_report = self.now;
        self.devs[i].reports_at = None;
        self.devs[i].events.push_back((self.now, event));
    }

    fn save(&mut self, i: usize) {
        if let Some(item) = self.place(i) {
            let (place, entry) = ((item.position, self.now), entry(&item));
            self.really(&entry, place.0);
            self.devs[i].library.insert(entry, place);
            self.devs[i].last_save = self.now;
        }
    }

    fn really(&mut self, episode: &str, place: f64) {
        let places = self.truth.entry(episode.into()).or_default();
        places.push((place, self.now));
    }

    fn carry_out(&mut self, i: usize, out: PlayingOutput) {
        let now = self.now;
        self.devs[i].queue.extend(out.requests);
        for effect in out.effects {
            if let PlayingEffect::Start { item, .. } = &effect {
                self.check_place(i, item);
                if self.devs[i].no_output {
                    let wrong = format!("{} d{i} starts without its headphones", self.now);
                    self.wrong.push(wrong);
                }
            }
            if let PlayingEffect::Rewind { playlist_id }
            | PlayingEffect::RewindDropped { playlist_id } = &effect
            {
                self.rewind_ended(i, playlist_id);
            }
            self.devs[i].log.push((now, effect.clone()));
            let place = self.place(i);
            let d = &mut self.devs[i];
            match effect {
                PlayingEffect::Prepare { id, .. } => {
                    let ready = now + d.prepare_ms;
                    d.events.push_back((ready, PlayingEvent::Prepared { id }));
                    continue;
                }
                PlayingEffect::Start { item, .. } => {
                    if d.since.is_some() {
                        self.save(i);
                    }
                    let d = &mut self.devs[i];
                    d.item = Some(item);
                    d.since = (!d.needs_click).then_some(now);
                    if d.needs_click {
                        // A browser refuses a moment later.
                        let failed = PlayingEvent::StartFailed { needs_click: true };
                        d.events.push_back((now + 5, failed));
                    }
                }
                PlayingEffect::PauseAndReport {} => {
                    d.item = place;
                    d.since = None;
                    let item = d.item.clone().unwrap();
                    d.events
                        .push_back((now + 5, PlayingEvent::Yielded { item }));
                }
                PlayingEffect::Do { button } => {
                    let pauses = button == PlayingButton::Pause {} && d.since.is_some();
                    d.reports_at = pauses.then_some(now + 30);
                    d.item = place;
                    d.since = d.since.map(|_| now);
                    match (button, &mut d.item) {
                        (PlayingButton::Pause {}, _) => d.since = None,
                        (PlayingButton::Seek { position }, Some(item)) => item.position = position,
                        (PlayingButton::Skip { seconds }, Some(item)) => {
                            item.position = (item.position + seconds).max(0.0);
                        }
                        _ => {}
                    }
                }
                PlayingEffect::Rewind { playlist_id } => {
                    let there =
                        |item: &PlayingItem| item.playlist_id.as_ref() == Some(&playlist_id);
                    for episode in ["e", "f", "g"] {
                        let mut item = item(episode, 0.0);
                        item.playlist_id = Some(playlist_id.clone());
                        d.library.insert(entry(&item), (0.0, now));
                        let places = self.truth.entry(entry(&item)).or_default();
                        places.push((0.0, now));
                    }
                    if let Some(item) = d.item.as_mut().filter(|item| there(item)) {
                        item.position = 0.0;
                        d.since = None;
                    } else {
                        d.item = place;
                        d.since = d.since.map(|_| now);
                    }
                    let hub_now = self.hub_now();
                    if self.devs[i].up && !self.devs[i].still {
                        self.hub.rewound(&playlist_id, hub_now);
                    }
                }
                PlayingEffect::Abandon { .. }
                | PlayingEffect::RewindDropped { .. }
                | PlayingEffect::Tell { .. } => continue,
            }
            if self.devs[i].since.is_none() {
                self.devs[i].silent_since = now;
            }
            self.save(i);
            if self.devs[i].reports_at.is_none() {
                self.report(i);
            }
        }
    }

    /// Everything that this Device knows of the place, or that was really heard, and nothing
    /// that is older than the newest of it.
    fn check_place(&mut self, i: usize, started: &PlayingItem) {
        let d = &self.devs[i];
        let episode = &entry(started);
        // What was really the newest when Play was pressed, or since: the other Device says where
        // it stopped, and somebody may have touched it again, but nothing here can know that yet.
        // The server may also have heard of it before this Device did.
        let since = d.knew_at - 2_000;
        let truth = self.truth.get(episode).map_or(&[][..], |places| {
            let first = places.partition_point(|(_, at)| *at < since);
            &places[first.saturating_sub(1)..]
        });
        // What changed just now may still be on its way.
        let newest = d.knew.get(episode).copied();
        let newest = newest.filter(|(_, at)| *at < d.knew_at - 2_000 || *at == d.knew_at);
        // Without a connection, what the other Device said last while it played counts, unless
        // something is known that is clearly newer.
        let said = d.hears.as_ref().and_then(|status| {
            let device = status.device.as_ref()?;
            let counts = !device.here
                && device.item.same_entry(started)
                && newest.is_none_or(|(_, at)| at < status.clock - BEGAN + 2_000);
            counts.then_some((device.item.position, 0))
        });
        let mut places = newest
            .iter()
            .chain(&said)
            .chain(truth)
            .map(|(place, _)| *place)
            .chain(self.chosen.iter().copied());
        // Picked while it plays here: then only that place counts.
        let picks = d.pressed_at == Some(self.now) && self.plays(i);
        let here = self
            .place(i)
            .filter(|here| picks && here.same_entry(started));
        let moved = here.is_some_and(|here| (started.position - here.position).abs() > 1.0);
        if moved && !self.chosen.contains(&started.position) {
            let wrong = format!("{} d{i} plays {episode}, and jumps", self.now);
            self.wrong.push(wrong);
            return;
        }
        // Never further back than what is saved every 15 seconds.
        if newest.is_some() && !places.any(|place| (started.position - place).abs() <= 20.0) {
            self.wrong.push(format!(
                "{} d{i} starts {episode} at {}, but it knew {newest:?}",
                self.now, started.position
            ));
        }
    }

    // Time

    pub fn run(&mut self, ms: i64) {
        let end = self.now + ms;
        while self.now < end {
            self.now += 5;
            for i in 0..self.devs.len() {
                self.app(i);
                self.connection(i);
                self.requests(i);
            }
            if self.now % 500 == 0 {
                self.sync();
                self.check_silence();
            }
        }
    }

    fn app(&mut self, i: usize) {
        let now = self.now;
        while let Some(due) = self.devs[i].events.iter().position(|(at, _)| *at <= now) {
            let (_, event) = self.devs[i].events.remove(due).unwrap();
            self.send(i, event);
        }
        let stopped = self.devs[i].reports_at.is_some_and(|at| at <= now);
        if stopped || self.plays(i) && now - self.devs[i].last_report >= 10_000 {
            self.report(i);
        }
        if self.plays(i) && now - self.devs[i].last_save >= SAVE {
            self.save(i);
        }
        if now % 100 == 0 {
            self.send(i, PlayingEvent::Tick {});
        }
    }

    fn connection(&mut self, i: usize) {
        let (now, hub_now) = (self.now, self.hub_now());
        let wants = self.devs[i].rules.wants_connection(now);
        if !wants {
            self.disconnect(i, true);
        }
        let d = &mut self.devs[i];
        let open = d.up && !d.still;
        if wants && open && d.connected_since.is_none() && now >= d.connect_at {
            d.connected_since = Some(now);
            d.heard = now;
            d.down
                .push_back((now + d.latency, PlayingNews::Connected {}));
            self.hub.connected(&d.who, hub_now);
        }
        if d.connected_since.is_some() {
            let beat = now - d.heard >= 15_000;
            if beat && open {
                d.heard = now;
                self.hub.heard(&d.who, hub_now);
            } else if now - d.heard >= 30_000 {
                self.disconnect(i, true);
                return;
            }
            let status = self.hub.status(&d.who, hub_now);
            let key = |s: &PlayingStatus| {
                (
                    s.revision,
                    s.device.as_ref().map(|d| (d.state, d.reachable)),
                )
            };
            if beat && open || d.told.as_ref().map(key) != Some(key(&status)) {
                d.told = Some(status.clone());
                d.down
                    .push_back((now + d.latency, PlayingNews::Received { status }));
            }
        }
        while !self.devs[i].still && self.devs[i].down.front().is_some_and(|(at, _)| *at <= now) {
            let (_, news) = self.devs[i].down.pop_front().unwrap();
            if let PlayingNews::Received { status } = &news {
                self.devs[i].hears = Some(status.clone());
            }
            let out = self.devs[i].rules.news(now, news);
            self.carry_out(i, out);
        }
    }

    fn take(&mut self, who: &Who, action: PlayingAction) -> Result<i64, Box<PlayingAnswer>> {
        let now = self.hub_now();
        match action {
            PlayingAction::Take {
                item,
                playing,
                continues,
                from,
                pressed_at,
                asked_at,
            } => {
                let taking = Taking {
                    item,
                    playing,
                    continues,
                    from,
                    pressed_at,
                    asked_at,
                };
                self.hub.take(who, &who.device_id, taking, now)
            }
            other => {
                let answer = self.hub.act(who, &who.device_id, other, now);
                Err(Box::new(answer.unwrap()))
            }
        }
    }

    /// One after another.
    fn requests(&mut self, i: usize) {
        let now = self.now;
        let who = self.devs[i].who.clone();
        let open = self.devs[i].up && !self.devs[i].still;
        if open {
            for ghost in std::mem::take(&mut self.devs[i].ghosts) {
                let _ = self.take(&who, ghost.action);
            }
        }
        let d = &mut self.devs[i];
        if d.flight.is_none()
            && let Some(request) = d.queue.pop_front()
        {
            d.flight = Some(Flight {
                sent: now,
                due: now + d.latency,
                request,
                stage: Stage::Going,
            });
        }
        let Some(mut flight) = d.flight.take() else {
            return;
        };
        let latency = d.latency;
        if let Stage::Going = flight.stage
            && open
            && now >= flight.due
        {
            flight.stage = match self.take(&who, flight.request.action.clone()) {
                Ok(number) => Stage::Waiting(number),
                Err(answer) => {
                    flight.due = now + latency;
                    Stage::Back(*answer)
                }
            };
        }
        if let Stage::Waiting(number) = flight.stage
            && let TakeResult::Answer(answer) = self.hub.taken(&who, number, self.hub_now())
        {
            flight.due = now + latency;
            flight.stage = Stage::Back(answer);
        }
        let news = match flight.stage {
            Stage::Back(answer) if open && now >= flight.due => PlayingNews::Answered {
                id: flight.request.id,
                answer,
            },
            _ if now - flight.sent > TIMEOUT => {
                if let Stage::Going = flight.stage {
                    self.devs[i].ghosts.push(flight.request.clone());
                }
                PlayingNews::Failed {
                    id: flight.request.id,
                    unavailable: false,
                }
            }
            _ => {
                self.devs[i].flight = Some(flight);
                return;
            }
        };
        // Play from afar comes out of what is left, as somebody there wants it.
        if let PlayingNews::Answered {
            answer: PlayingAnswer::Commands { commands, .. },
            ..
        } = &news
        {
            self.devs[i].no_output &= commands.is_empty();
        }
        let out = self.devs[i].rules.news(now, news);
        self.carry_out(i, out);
    }

    /// The Library goes both ways, and the latest listen wins.
    fn sync(&mut self) {
        let hub_now = self.hub_now();
        for i in 0..self.devs.len() {
            let d = &mut self.devs[i];
            if !d.up || d.still {
                continue;
            }
            let mut news: Vec<_> = d
                .library
                .iter()
                .filter(|(id, place)| self.library.get(*id).is_none_or(|p| p.1 < place.1))
                .map(|(id, place)| (id.clone(), *place))
                .collect();
            news.sort_by_key(|(_, (_, at))| *at);
            for (id, (position, at)) in news {
                self.library.insert(id.clone(), (position, at));
                let ago = self.now - at;
                let item = item(&id, position);
                let playlist = item.playlist_id.unwrap_or_default();
                let device = &d.who.device_id;
                self.hub
                    .reported(device, &item.episode_id, &playlist, position, ago, hub_now);
            }
            for (id, place) in &self.library {
                if d.library.get(id).is_none_or(|p| p.1 < place.1) {
                    d.library.insert(id.clone(), *place);
                    // A paused Device follows.
                    if d.since.is_none()
                        && let Some(loaded) = d.item.as_mut().filter(|l| entry(l) == *id)
                    {
                        loaded.position = place.0;
                        // And so does a Play that waits here.
                        if self.now - place.1 > 2_000 {
                            d.knew.insert(id.clone(), *place);
                            d.knew_at = self.now;
                        }
                        let event = PlayingEvent::Player {
                            item: d.item.clone(),
                            playing: false,
                        };
                        d.events.push_back((self.now, event));
                    }
                }
            }
        }
    }

    /// A Device that is paused and connected isn't shown as playing.
    fn check_silence(&mut self) {
        const SOON: i64 = 8_000;
        for d in self.devs.iter_mut().filter(|d| d.still) {
            d.stood_at = self.now;
        }
        let device = self.status().device;
        let Some(device) = device.filter(|d| d.state == PlayingState::Playing) else {
            return;
        };
        let Some(i) = self.devs.iter().position(|d| d.who.device_id == device.id) else {
            return;
        };
        let d = &self.devs[i];
        let quiet = d.since.is_none()
            && !self.view(i).moving
            && d.up
            && !d.still
            && self.now - d.ready_at.max(d.silent_since).max(d.stood_at) > SOON
            && d.connected_since.is_some_and(|at| self.now - at > SOON);
        if quiet && self.wrong.len() < 5 {
            let paused = self.now - d.silent_since;
            self.wrong
                .push(format!("{} d{i} is silent for {paused} ms", self.now));
        }
    }

    /// Sound, or a button that was carried out, long after anybody did anything.
    pub fn check_late(&mut self, seen: &mut [usize], person: i64) {
        for (i, seen) in seen.iter_mut().enumerate() {
            let d = &self.devs[i];
            for (at, effect) in d.log.iter().skip((*seen).min(d.log.len())) {
                // Audio that takes its time is shown as on its way.
                let acts = matches!(
                    effect,
                    PlayingEffect::Start { .. }
                        | PlayingEffect::Do { .. }
                        | PlayingEffect::Rewind { .. }
                );
                if acts && at - person.max(d.ready_at) > COMMAND_LIFE_MILLIS {
                    self.wrong
                        .push(format!("{at} d{i} {effect:?} after {} ms", at - person));
                }
            }
            *seen = d.log.len();
        }
    }
}
