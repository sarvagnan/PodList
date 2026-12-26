//! The Playing Device over the network: [`PlayingRules`] with a clock, the live connection and
//! `POST /api/playing`.
//!
//! The host says what happens with [`PlayingClient::send`] and does what [`PlayingHost`] is
//! told. Nothing here blocks the host, and everything it is told comes from one thread, in
//! order.
//!
//! The live connection also says when the Library changed on the server
//! ([`PlayingHost::sync_wanted`]), so it is of use with a server from before version 13 too.

use super::address::{ServerAccess, ServerAddress};
use super::client::SyncError;
use super::socket;
use super::transport::SyncTransport;
use crate::domain::playing::device::{
    PlayingBar, PlayingEffect, PlayingEvent, PlayingNews, PlayingOther, PlayingOutput,
    PlayingRequestOut, PlayingRules, PlayingView,
};
use crate::domain::playing::wire::{PlayingAnswer, PlayingRequest, PlayingStatus};
use crate::domain::protocol::PROTOCOL_VERSION;
use serde::Deserialize;
use std::net::{Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tungstenite::Message;

/// The wait before connecting again. It doubles each time.
const FIRST_WAIT: i64 = 1_000;
const LONGEST_WAIT: i64 = 30_000;
/// A connection that lasted this long was a good one.
const GOOD: i64 = 30_000;
/// The server says something every 15 seconds, so this connection may be dead. Don't wait for
/// it to break when a person looks at the app or presses Play.
const QUIET: i64 = 20_000;
/// The same for one that is still being made, perhaps over a network that is gone.
const SLOW: i64 = 3_000;
/// Timers of the system stop while it sleeps, so look at the clock this often.
const LOOK: i64 = 5_000;

/// How long [`PlayingClient::stop`] waits for the last word to get out.
const LAST_WORD: Duration = Duration::from_secs(1);

/// The app. Called on a thread of the client, one call at a time and in order. Return at once.
pub trait PlayingHost: Send + Sync + 'static {
    /// Do this, in this order, each before the next.
    fn perform(&self, effect: PlayingEffect);
    /// What the playback bar shows from now on. Times are milliseconds since 1970.
    fn show(&self, view: PlayingView);
    /// Something changed on the server: sync now.
    fn sync_wanted(&self);
}

/// The server of the Library.
#[derive(Clone)]
pub struct PlayingServer {
    pub address: ServerAddress,
    pub access: ServerAccess,
    pub transport: Arc<dyn SyncTransport>,
}

enum Input {
    Event(PlayingEvent),
    /// From the connection with this number.
    Live(u64, Heard),
    News(Box<PlayingNews>),
    Then(Box<dyn FnOnce() + Send>),
    /// Stop, and wait this long for the last requests.
    Stop(Duration),
}

enum Heard {
    Open,
    Text(String),
    Alive,
    Closed,
}

pub struct PlayingClient {
    input: Sender<Input>,
    view: Arc<Mutex<PlayingView>>,
    stopped: Arc<AtomicBool>,
    worker: ThreadId,
    /// Closes when the worker has ended.
    ended: Mutex<Option<Receiver<()>>>,
}

impl PlayingClient {
    /// `server` is `None` for a Standalone Device: then every press just plays here.
    ///
    /// It connects only while the app is on screen or plays, so nothing happens before the
    /// first event.
    pub fn start(
        server: Option<PlayingServer>,
        device_id: String,
        host: Arc<dyn PlayingHost>,
    ) -> std::io::Result<Self> {
        let instance = uuid::Uuid::new_v4().to_string();
        let rules = PlayingRules::new(device_id.clone(), instance.clone());
        let shown = rules.view(0);
        let view = Arc::new(Mutex::new(shown.clone()));
        let (input, inputs) = mpsc::channel();
        let stopped = Arc::new(AtomicBool::new(false));
        let asking = match &server {
            Some(server) => Some(ask(
                Arc::clone(&server.transport),
                device_id.clone(),
                instance.clone(),
                input.clone(),
            )?),
            None => None,
        };
        let (requests, asked) = asking.unzip();
        let worker = Worker {
            rules,
            host,
            stopped: Arc::clone(&stopped),
            shown,
            view: Arc::clone(&view),
            clock: Clock::new(),
            input: input.clone(),
            requests,
            asked,
            server,
            path: format!(
                "protocol={PROTOCOL_VERSION}&deviceId={}&instance={instance}",
                url::form_urlencoded::byte_serialize(device_id.as_bytes()).collect::<String>()
            ),
            link: None,
            links: 0,
            cursors: None,
            backoff: FIRST_WAIT,
            connect_at: 0,
        };
        let (end, ended) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("podlist-playing".into())
            .spawn(move || {
                worker.run(&inputs);
                drop::<Sender<()>>(end);
            })?;
        Ok(Self {
            input,
            view,
            stopped,
            worker: worker.thread().id(),
            ended: Mutex::new(Some(ended)),
        })
    }

    /// Something happened in the app. Returns at once.
    pub fn send(&self, event: PlayingEvent) {
        let _ = self.input.send(Input::Event(event));
    }

    /// Runs `done` on the thread that calls the host, after everything that follows at once from
    /// what was sent before. For a caller that has to answer what became of a press.
    pub fn then(&self, done: impl FnOnce() + Send + 'static) {
        let _ = self.input.send(Input::Then(Box::new(done)));
    }

    /// The last view that was shown.
    pub fn view(&self) -> PlayingView {
        lock(&self.view).clone()
    }

    /// Disconnects. Events from before still count, but the host hears nothing more once this
    /// returns, and playback that is on its way here doesn't come. It is [`Self::finish`] with 1
    /// second at most.
    pub fn stop(&self) {
        self.finish(LAST_WORD);
    }

    /// For an app that quits: stops, but first waits up to `wait` until the server has heard what
    /// was said before, and that this Device paused if playback was here. Without anything to say
    /// it returns at once, and from within a call to the host it doesn't wait.
    pub fn finish(&self, wait: Duration) {
        if self.stopped.swap(true, Ordering::AcqRel) {
            return;
        }
        let _ = self.input.send(Input::Stop(wait));
        if thread::current().id() != self.worker
            && let Some(ended) = lock(&self.ended).take()
        {
            // It says nothing. It only ends.
            let _ = ended.recv_timeout(wait);
        }
    }
}

impl Drop for PlayingClient {
    fn drop(&mut self) {
        self.stop();
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Milliseconds that never go back and go on while the computer sleeps. The steady clock stops
/// then, and the other one can be set back.
struct Clock {
    steady: Instant,
    wall: SystemTime,
    now: i64,
}

impl Clock {
    fn new() -> Self {
        Self {
            steady: Instant::now(),
            wall: SystemTime::now(),
            now: 0,
        }
    }

    fn now(&mut self) -> i64 {
        let (steady, wall) = (Instant::now(), SystemTime::now());
        let by_wall = wall.duration_since(self.wall).unwrap_or_default();
        let passed = steady.duration_since(self.steady).max(by_wall);
        self.now += passed.as_millis() as i64;
        // Less than a millisecond waits for the next time.
        let rest = Duration::from_nanos(u64::from(passed.subsec_nanos() % 1_000_000));
        self.steady = steady.checked_sub(rest).unwrap_or(steady);
        self.wall = wall.checked_sub(rest).unwrap_or(wall);
        self.now
    }
}

struct Link {
    number: u64,
    /// The socket, once there is one.
    tcp: Arc<Mutex<Option<TcpStream>>>,
    ended: Arc<AtomicBool>,
    opened_at: Option<i64>,
    heard_at: i64,
}

impl Drop for Link {
    fn drop(&mut self) {
        self.ended.store(true, Ordering::Release);
        if let Some(tcp) = lock(&self.tcp).take() {
            let _ = tcp.shutdown(Shutdown::Both);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
struct Cursors {
    state: i64,
    library: i64,
    #[serde(default)]
    reset: bool,
}

struct Worker {
    rules: PlayingRules,
    host: Arc<dyn PlayingHost>,
    stopped: Arc<AtomicBool>,
    /// With the times of `clock`.
    shown: PlayingView,
    view: Arc<Mutex<PlayingView>>,
    clock: Clock,
    input: Sender<Input>,
    requests: Option<Sender<PlayingRequestOut>>,
    /// Closes when every request was sent, after `requests` did.
    asked: Option<Receiver<()>>,
    server: Option<PlayingServer>,
    path: String,
    link: Option<Link>,
    links: u64,
    cursors: Option<Cursors>,
    backoff: i64,
    connect_at: i64,
}

impl Worker {
    fn run(mut self, inputs: &Receiver<Input>) {
        loop {
            let at = self.clock.now();
            self.upkeep(at);
            let wait = [
                self.rules.wake_at(at),
                (self.link.is_none() && self.wanted(at)).then_some(self.connect_at),
            ]
            .into_iter()
            .flatten()
            .min()
            .map(|until| (until - at).clamp(1, LOOK) as u64);
            let input = match wait {
                Some(ms) => inputs.recv_timeout(Duration::from_millis(ms)),
                None => inputs.recv().map_err(RecvTimeoutError::from),
            };
            let at = self.clock.now();
            let output = match input {
                Ok(Input::Event(event)) => {
                    self.nudge(at, &event);
                    self.rules.event(at, event)
                }
                Ok(Input::News(news)) => self.rules.news(at, *news),
                Ok(Input::Live(number, heard)) => self.heard(at, number, heard),
                Ok(Input::Then(done)) => {
                    done();
                    continue;
                }
                Err(RecvTimeoutError::Timeout) => self.rules.event(at, PlayingEvent::Tick {}),
                Err(RecvTimeoutError::Disconnected) => return,
                Ok(Input::Stop(wait)) => {
                    let output = self.rules.news(at, PlayingNews::Leaving {});
                    self.carry_out(at, output);
                    self.requests = None;
                    if let Some(asked) = &self.asked {
                        let _ = asked.recv_timeout(wait);
                    }
                    return;
                }
            };
            self.carry_out(at, output);
        }
    }

    fn tell(&self, call: impl FnOnce(&dyn PlayingHost)) {
        if !self.stopped.load(Ordering::Acquire) {
            call(self.host.as_ref());
        }
    }

    fn carry_out(&mut self, at: i64, output: PlayingOutput) {
        for effect in output.effects {
            self.tell(|host| host.perform(effect));
        }
        for request in output.requests {
            let id = request.id;
            let sent = self.requests.as_ref().map(|r| r.send(request).is_ok());
            if sent != Some(true) {
                let news = PlayingNews::Failed {
                    id,
                    unavailable: true,
                };
                let _ = self.input.send(Input::News(Box::new(news)));
            }
        }
        let view = self.rules.view(at);
        if view != self.shown {
            self.shown = view.clone();
            let view = self.since_1970(at, view);
            lock(&self.view).clone_from(&view);
            self.tell(|host| host.show(view));
        }
    }

    fn since_1970(&self, at: i64, mut view: PlayingView) -> PlayingView {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as i64);
        let time = |ms: &mut i64| *ms += now - at;
        let other = |device: &mut PlayingOther| {
            time(&mut device.as_of);
            time(&mut device.heard_at);
        };
        match &mut view.bar {
            PlayingBar::Nothing {} => {}
            PlayingBar::PlayingOn { device, .. } | PlayingBar::Lost { device } => other(device),
            PlayingBar::RecentlyPlayed { at, .. } => time(at),
        }
        view
    }

    // The live connection

    fn wanted(&self, at: i64) -> bool {
        self.server.is_some() && self.rules.wants_connection(at)
    }

    fn upkeep(&mut self, at: i64) {
        match (self.wanted(at), &self.link) {
            (true, None) if at >= self.connect_at => self.connect(at),
            (false, Some(_)) => {
                self.close(at);
                self.connect_at = at;
            }
            _ => {}
        }
    }

    /// A person is here now, so don't wait any longer than needed.
    fn nudge(&mut self, at: i64, event: &PlayingEvent) {
        if !matches!(
            event,
            PlayingEvent::OnScreen { visible: true }
                | PlayingEvent::Press { .. }
                | PlayingEvent::WantsToResume { .. }
        ) {
            return;
        }
        if self
            .link
            .as_ref()
            .is_some_and(|l| at > l.heard_at + if l.opened_at.is_some() { QUIET } else { SLOW })
        {
            self.close(at);
        }
        if self.link.is_none() {
            self.backoff = FIRST_WAIT;
            self.connect_at = at;
        }
    }

    fn close(&mut self, at: i64) {
        if self.link.take().is_some_and(|l| l.opened_at.is_some()) {
            let output = self.rules.news(at, PlayingNews::Disconnected {});
            self.carry_out(at, output);
        }
    }

    fn connect(&mut self, at: i64) {
        let Some(server) = &self.server else {
            return;
        };
        self.links += 1;
        let link = Link {
            number: self.links,
            tcp: Arc::default(),
            ended: Arc::default(),
            opened_at: None,
            heard_at: at,
        };
        let last = self.cursors.unwrap_or(Cursors {
            state: 0,
            library: 0,
            reset: false,
        });
        let path = format!(
            "/api/live?state={}&library={}&{}",
            last.state, last.library, self.path
        );
        let listening = listen(server, path, &link, self.input.clone());
        self.link = Some(link);
        if listening.is_err() {
            self.link = None;
            self.wait(at);
        }
    }

    fn wait(&mut self, at: i64) {
        // Not all Devices at once after the server was away.
        let jitter = i64::from(uuid::Uuid::new_v4().as_bytes()[0]);
        self.connect_at = at + self.backoff / 2 + self.backoff * jitter / 512;
        self.backoff = (self.backoff * 2).min(LONGEST_WAIT);
    }

    fn heard(&mut self, at: i64, number: u64, heard: Heard) -> PlayingOutput {
        let Some(link) = self.link.as_mut().filter(|l| l.number == number) else {
            return PlayingOutput::default();
        };
        link.heard_at = at;
        match heard {
            Heard::Alive => PlayingOutput::default(),
            Heard::Open => {
                link.opened_at = Some(at);
                self.rules.news(at, PlayingNews::Connected {})
            }
            Heard::Closed => {
                let opened = link.opened_at;
                self.link = None;
                if opened.is_some_and(|opened| at > opened + GOOD) {
                    self.backoff = FIRST_WAIT;
                }
                self.wait(at);
                match opened {
                    Some(_) => self.rules.news(at, PlayingNews::Disconnected {}),
                    None => PlayingOutput::default(),
                }
            }
            Heard::Text(text) => self.message(at, &text),
        }
    }

    fn message(&mut self, at: i64, text: &str) -> PlayingOutput {
        #[derive(Deserialize)]
        struct Tag {
            #[serde(rename = "_tag")]
            tag: Option<String>,
        }
        let tag = serde_json::from_str::<Tag>(text).ok().and_then(|t| t.tag);
        match tag.as_deref() {
            Some("Playing") => match serde_json::from_str::<PlayingStatus>(text) {
                Ok(status) => return self.rules.news(at, PlayingNews::Received { status }),
                Err(_) => return PlayingOutput::default(),
            },
            // From a later version.
            Some(_) => return PlayingOutput::default(),
            None => {}
        }
        if let Ok(next) = serde_json::from_str::<Cursors>(text) {
            let known = Cursors {
                reset: false,
                ..next
            };
            if self.cursors.replace(known) != Some(known) || next.reset {
                self.tell(|host| host.sync_wanted());
            }
        }
        PlayingOutput::default()
    }
}

/// One connection, from dialling until it breaks or its [`Link`] is dropped.
fn listen(
    server: &PlayingServer,
    path: String,
    link: &Link,
    input: Sender<Input>,
) -> std::io::Result<()> {
    let (address, access) = (server.address.clone(), server.access.clone());
    let (number, tcp, ended) = (link.number, Arc::clone(&link.tcp), Arc::clone(&link.ended));
    thread::Builder::new()
        .name("podlist-live".into())
        .spawn(move || {
            let say = |heard| input.send(Input::Live(number, heard)).is_ok();
            let opened = |stream: TcpStream| {
                let mut tcp = lock(&tcp);
                // Dropped before there was anything to shut down.
                if ended.load(Ordering::Acquire) {
                    let _ = stream.shutdown(Shutdown::Both);
                } else {
                    *tcp = Some(stream);
                }
            };
            if let Ok(mut socket) = socket::connect(&address, &access, &path, opened) {
                let mut going = say(Heard::Open);
                while going && !ended.load(Ordering::Acquire) {
                    going = match socket.read() {
                        Ok(Message::Text(text)) => say(Heard::Text(text.to_string())),
                        // The library answers a ping by itself, with the next flush.
                        Ok(Message::Ping(_)) => socket.flush().is_ok() && say(Heard::Alive),
                        Ok(Message::Close(_)) | Err(_) => false,
                        Ok(_) => true,
                    };
                }
            }
            say(Heard::Closed);
        })?;
    Ok(())
}

/// Sends requests one after another, each when the one before was answered. The receiver closes
/// when the last one was.
fn ask(
    transport: Arc<dyn SyncTransport>,
    device_id: String,
    instance: String,
    input: Sender<Input>,
) -> std::io::Result<(Sender<PlayingRequestOut>, Receiver<()>)> {
    let (requests, queue) = mpsc::channel::<PlayingRequestOut>();
    let (end, asked) = mpsc::channel::<()>();
    thread::Builder::new()
        .name("podlist-playing-ask".into())
        .spawn(move || {
            for PlayingRequestOut { id, action } in queue {
                let request = PlayingRequest {
                    device_id: device_id.clone(),
                    instance: instance.clone(),
                    action,
                };
                let answer = serde_json::to_string(&request)
                    .map_err(|e| SyncError::InvalidResponse(e.to_string()))
                    .and_then(|body| transport.request("POST", "/api/playing", Some(&body)))
                    .and_then(|text| {
                        serde_json::from_str::<PlayingAnswer>(&text)
                            .map_err(|e| SyncError::InvalidResponse(e.to_string()))
                    });
                let news = match answer {
                    Ok(answer) => PlayingNews::Answered { id, answer },
                    Err(error) => PlayingNews::Failed {
                        id,
                        unavailable: matches!(error, SyncError::HttpStatus(404 | 501)),
                    },
                };
                // Also after `stop`: that this Device paused is still worth saying.
                let _ = input.send(Input::News(Box::new(news)));
            }
            drop(end);
        })?;
    Ok((requests, asked))
}
