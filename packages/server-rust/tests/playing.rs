//! One Device plays at a time: the clients of the shared library against this server, over real
//! sockets. The rules themselves are tested in podlist-core and by
//! packages/domain/protocol/playing-device.json.
use podlist_core::{
    domain::{
        playing::{
            device::{
                PlayingBar, PlayingChoice, PlayingEffect, PlayingEvent, PlayingMessage,
                PlayingView, ResumeReason,
            },
            wire::{PlayingButton, PlayingItem, PlayingSleep},
        },
        types::Change,
    },
    platform::MemorySecretsStore,
    storage::LocalDatabase,
    sync::{
        HttpTransport, PlayingClient, PlayingHost, ServerAccess, ServerAddress, SyncClient,
        SyncTransport, playing::PlayingServer,
    },
};
use serde_json::{Value, json};
use std::{
    io::{ErrorKind, Read, Write},
    net::{Shutdown, TcpListener, TcpStream},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Condvar, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU16, Ordering::SeqCst},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const SOON: Duration = Duration::from_secs(8);

// The server

/// Below the ports that outgoing connections get, so that no other test has it meanwhile.
fn free_port() -> u16 {
    static NEXT: AtomicU16 = AtomicU16::new(0);
    let first = 20_000 + (std::process::id() % 200) as u16 * 100;
    loop {
        let port = first + NEXT.fetch_add(1, SeqCst);
        // Not by listening: a server started by another test could inherit that and keep the port.
        if TcpStream::connect(("127.0.0.1", port)).is_err() {
            return port;
        }
    }
}

fn at_port(port: u16) -> ServerAddress {
    ServerAddress::parse(&format!("http://127.0.0.1:{port}"), true).unwrap()
}

struct Server {
    child: Child,
    port: u16,
    dir: tempfile::TempDir,
    admin: Mutex<Option<HttpTransport>>,
}
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Server {
    fn start() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let port = free_port();
        let child = Self::run(&dir.path().join("server.db"), port);
        let server = Self {
            child,
            port,
            dir,
            admin: Mutex::default(),
        };
        let file = server.dir.path().join("server.db.access.setup");
        let end = Instant::now() + SOON;
        let mut setup = String::new();
        // The server writes it in pieces, the end of the line last.
        while !setup.ends_with('\n') && Instant::now() < end {
            thread::sleep(Duration::from_millis(20));
            setup = std::fs::read_to_string(&file).unwrap_or_default();
        }
        assert!(setup.ends_with('\n'), "no setup code: {setup:?}");
        *server.admin.lock().unwrap() = Some(server.pair(&setup, "Admin"));
        server
    }
    fn run(file: &std::path::Path, port: u16) -> Child {
        let mut child = Command::new(env!("CARGO_BIN_EXE_podlist-server"))
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOST", "127.0.0.1")
            .env("PORT", port.to_string())
            .env("DATABASE_PATH", file)
            .env("PODLIST_LOG", "quiet")
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let end = Instant::now() + SOON;
        while TcpStream::connect(("127.0.0.1", port)).is_err() {
            assert!(child.try_wait().unwrap().is_none(), "the server ended");
            assert!(Instant::now() < end, "the server doesn't answer");
            thread::sleep(Duration::from_millis(20));
        }
        child
    }
    fn stop(&mut self) {
        self.child.kill().unwrap();
        self.child.wait().unwrap();
    }
    fn restart(&mut self) {
        self.child = Self::run(&self.dir.path().join("server.db"), self.port);
    }
    fn pair(&self, code: &str, name: &str) -> HttpTransport {
        let address = at_port(self.port);
        let access = ServerAccess::new(Arc::new(MemorySecretsStore::default()));
        let transport = HttpTransport::new(address.clone(), access.clone());
        access
            .pair_with_transport(&address, code, name, |payload| {
                transport
                    .request("POST", "/api/access", Some(payload))
                    .map_err(|e| e.to_string())
            })
            .unwrap();
        transport
    }
    fn access(&self, body: Value) -> Value {
        let admin = self.admin.lock().unwrap();
        let answer =
            admin
                .as_ref()
                .unwrap()
                .request("POST", "/api/access", Some(&body.to_string()));
        serde_json::from_str(&answer.unwrap()).unwrap()
    }
    fn join(&self, name: &str) -> HttpTransport {
        let invited = self.access(json!({"action": "invite"}));
        self.pair(invited["code"].as_str().unwrap(), name)
    }
    fn app(&self, name: &str) -> App {
        App::open(self.join(name), name)
    }
    /// An app whose way to the server goes over another port.
    fn app_over(&self, port: u16, name: &str) -> App {
        let paired = self.join(name);
        let session = paired.access().lookup(paired.address().origin()).unwrap();
        let address = at_port(port);
        paired.access().save(address.origin(), session).unwrap();
        App::open(HttpTransport::new(address, paired.access().clone()), name)
    }
}

/// A cable between one Device and the server, to pull out.
struct Wire {
    port: u16,
    cut: Arc<AtomicBool>,
    open: Arc<Mutex<Vec<TcpStream>>>,
}
impl Wire {
    fn to(server: u16) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let wire = Self {
            port: listener.local_addr().unwrap().port(),
            cut: Arc::default(),
            open: Arc::default(),
        };
        let (cut, open) = (Arc::clone(&wire.cut), Arc::clone(&wire.open));
        thread::spawn(move || {
            for near in listener.incoming() {
                let near = near.unwrap();
                if cut.load(SeqCst) {
                    continue;
                }
                let Ok(far) = TcpStream::connect(("127.0.0.1", server)) else {
                    continue;
                };
                for (mut from, mut to) in [
                    (near.try_clone().unwrap(), far.try_clone().unwrap()),
                    (far.try_clone().unwrap(), near.try_clone().unwrap()),
                ] {
                    thread::spawn(move || {
                        let _ = std::io::copy(&mut from, &mut to);
                        let _ = to.shutdown(Shutdown::Both);
                    });
                }
                open.lock().unwrap().extend([near, far]);
            }
        });
        wire
    }
    fn cut(&self) {
        self.cut.store(true, SeqCst);
        for stream in self.open.lock().unwrap().drain(..) {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }
    fn mend(&self) {
        self.cut.store(false, SeqCst);
    }
}

/// A network that can stand still: what is sent waits, and still arrives after its sender gave up.
struct Still {
    port: u16,
    still: Arc<AtomicBool>,
}
impl Still {
    fn to(server: u16) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let network = Self {
            port: listener.local_addr().unwrap().port(),
            still: Arc::default(),
        };
        let still = Arc::clone(&network.still);
        thread::spawn(move || {
            for near in listener.incoming() {
                let near = near.unwrap();
                let Ok(far) = TcpStream::connect(("127.0.0.1", server)) else {
                    continue;
                };
                let back = (far.try_clone().unwrap(), near.try_clone().unwrap());
                for (from, to) in [(near, far), back] {
                    let still = Arc::clone(&still);
                    thread::spawn(move || Self::carry(from, to, &still));
                }
            }
        });
        network
    }
    fn carry(mut from: TcpStream, mut to: TcpStream, still: &AtomicBool) {
        from.set_read_timeout(Some(Duration::from_millis(20)))
            .unwrap();
        let (mut waiting, mut buffer) = (Vec::new(), [0; 4096]);
        let mut open = true;
        while open || !waiting.is_empty() {
            match from.read(&mut buffer) {
                Ok(0) => {
                    open = false;
                    thread::sleep(Duration::from_millis(20));
                }
                Ok(n) => waiting.extend(&buffer[..n]),
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                Err(_) => break,
            }
            if !still.load(SeqCst) && !waiting.is_empty() {
                if to.write_all(&waiting).is_err() {
                    break;
                }
                waiting.clear();
            }
        }
        let _ = to.shutdown(Shutdown::Both);
    }
    fn stands(&self, still: bool) {
        self.still.store(still, SeqCst);
    }
}

// The apps

/// An app with a player that makes no sound, driven as "What an app has to do" says.
#[derive(Default)]
struct Shell {
    client: OnceLock<PlayingClient>,
    state: Mutex<Shown>,
    changed: Condvar,
    /// Doesn't do or answer anything, like an app that hangs.
    hangs: AtomicBool,
}
#[derive(Default)]
struct Shown {
    item: Option<PlayingItem>,
    since: Option<Instant>,
    /// When sound last started or stopped.
    turned: Option<Instant>,
    view: Option<PlayingView>,
    told: Vec<PlayingMessage>,
    done: Vec<PlayingButton>,
    starts: usize,
    syncs: usize,
}
impl Shown {
    fn now(&self) -> Option<PlayingItem> {
        let mut item = self.item.clone()?;
        if let Some(since) = self.since {
            item.position += since.elapsed().as_secs_f64() * item.speed;
        }
        Some(item)
    }
    fn play(&mut self, item: PlayingItem) {
        self.item = Some(item);
        self.since = Some(Instant::now());
        self.turned = self.since;
    }
    fn pause(&mut self) {
        self.item = self.now();
        self.turned = self.since.take().map(|_| Instant::now()).or(self.turned);
    }
}
impl Shell {
    fn client(&self) -> &PlayingClient {
        self.client.get().unwrap()
    }
    fn report(&self) {
        let (item, playing) = {
            let state = self.state.lock().unwrap();
            (state.now(), state.since.is_some())
        };
        self.client().send(PlayingEvent::Player { item, playing });
    }
}
struct Host(Arc<Shell>);
impl PlayingHost for Host {
    fn perform(&self, effect: PlayingEffect) {
        let shell = &self.0;
        if shell.hangs.load(SeqCst) {
            return;
        }
        let mut state = shell.state.lock().unwrap();
        let answer = match effect {
            PlayingEffect::Prepare { id, .. } => Some(PlayingEvent::Prepared { id }),
            PlayingEffect::Start { item, .. } => {
                state.play(item);
                state.starts += 1;
                None
            }
            PlayingEffect::PauseAndReport {} => {
                state.pause();
                let item = state.item.clone().unwrap();
                Some(PlayingEvent::Yielded { item })
            }
            PlayingEffect::Do { button } => {
                match &button {
                    PlayingButton::Pause {} => state.pause(),
                    PlayingButton::Seek { position } => {
                        if let Some(item) = &mut state.item {
                            item.position = *position;
                        }
                    }
                    _ => {}
                }
                state.done.push(button);
                None
            }
            PlayingEffect::Tell { message } => {
                state.told.push(message);
                None
            }
            PlayingEffect::Abandon { .. }
            | PlayingEffect::Rewind { .. }
            | PlayingEffect::RewindDropped { .. } => None,
        };
        drop(state);
        if let Some(event) = answer {
            shell.client().send(event);
        }
        shell.report();
        shell.changed.notify_all();
    }
    fn show(&self, view: PlayingView) {
        self.0.state.lock().unwrap().view = Some(view);
        self.0.changed.notify_all();
    }
    fn sync_wanted(&self) {
        self.0.state.lock().unwrap().syncs += 1;
        self.0.changed.notify_all();
    }
}

struct App {
    shell: Arc<Shell>,
    transport: HttpTransport,
    device_id: String,
}
impl App {
    /// Synced, but without a playing client.
    fn synced(transport: HttpTransport, name: &str) -> Self {
        let mut db = LocalDatabase::open_in_memory().unwrap();
        let mut sync = SyncClient::new(transport.clone());
        sync.sync(&mut db, name).unwrap();
        Self {
            shell: Arc::default(),
            device_id: sync.ensure_device(&db, name).unwrap().id,
            transport,
        }
    }
    fn open(transport: HttpTransport, name: &str) -> Self {
        let app = Self::synced(transport, name);
        let server = PlayingServer {
            address: app.transport.address().clone(),
            access: app.transport.access().clone(),
            transport: Arc::new(app.transport.clone()),
        };
        let host = Arc::new(Host(Arc::clone(&app.shell)));
        let client = PlayingClient::start(Some(server), app.device_id.clone(), host).unwrap();
        assert!(app.shell.client.set(client).is_ok());
        app.on_screen(true);
        app
    }
    fn send(&self, event: PlayingEvent) {
        self.shell.client().send(event);
    }
    /// As the ordinary sync does.
    fn report_position(&self, episode: &str, position: f64) {
        let at = since_1970();
        let push = json!({"operations": [{
            "id": format!("{}-{at}", self.device_id), "deviceId": self.device_id,
            "sequence": 1, "recordedAt": at,
            "change": Change::ReportPosition {
                playlist_id: "default".into(),
                episode_id: episode.into(),
                position,
                listened_at: at,
                listening: None,
            },
        }]});
        self.transport
            .request("POST", "/api/sync/push", Some(&push.to_string()))
            .unwrap();
    }
    fn on_screen(&self, visible: bool) {
        self.send(PlayingEvent::OnScreen { visible });
    }
    fn pick(&self, item: PlayingItem) {
        self.press(PlayingButton::PlayEntry { item }, true);
    }
    fn press(&self, button: PlayingButton, can_ask: bool) {
        self.send(PlayingEvent::Press {
            button,
            can_ask,
            exact: false,
        });
    }
    fn choose(&self, choice: PlayingChoice) {
        self.send(PlayingEvent::Choose { choice });
    }
    fn see<T>(&self, look: impl FnOnce(&Shown) -> T) -> T {
        look(&self.shell.state.lock().unwrap())
    }
    #[track_caller]
    fn until(&self, what: &str, ready: impl Fn(&Shown) -> bool) {
        self.within(SOON, what, ready);
    }
    #[track_caller]
    fn within(&self, time: Duration, what: &str, ready: impl Fn(&Shown) -> bool) {
        let state = self.shell.state.lock().unwrap();
        let (state, late) = self
            .shell
            .changed
            .wait_timeout_while(state, time, |s| !ready(s))
            .unwrap();
        assert!(!late.timed_out(), "never: {what}. Last: {:?}", state.view);
    }
    fn plays(&self) -> bool {
        self.see(|s| s.since.is_some())
    }
    #[track_caller]
    fn until_playing(&self) {
        self.until("plays", |s| s.since.is_some());
    }
    #[track_caller]
    fn until_silent(&self) {
        self.until("stops", |s| s.since.is_none());
    }
    #[track_caller]
    fn until_ready(&self) {
        self.until("connected", |s| {
            s.view.as_ref().is_some_and(|v| v.available)
        });
    }
    #[track_caller]
    fn until_on(&self, name: &str) {
        self.until(name, |s| on(s).is_some_and(|(n, _)| n == name));
    }
}
/// The name and Position of "Playing on …".
fn on(s: &Shown) -> Option<(&str, f64)> {
    match &s.view.as_ref()?.bar {
        PlayingBar::PlayingOn {
            device,
            playing: true,
            ..
        } => Some((&device.name, device.item.position)),
        _ => None,
    }
}
fn bar(s: &Shown) -> &PlayingBar {
    s.view.as_ref().map_or(&PlayingBar::Nothing {}, |v| &v.bar)
}
fn item(episode: &str, position: f64) -> PlayingItem {
    PlayingItem {
        episode_id: episode.into(),
        playlist_id: Some("default".into()),
        position,
        duration: Some(3600.0),
        speed: 1.0,
        sleep: None,
    }
}
fn since_1970() -> i64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.unwrap().as_millis() as i64
}
fn position(app: &App) -> f64 {
    app.see(|s| s.now().unwrap().position)
}

#[test]
fn playback_moves_with_its_exact_place_speed_and_timer() {
    let server = Server::start();
    let (mac, phone) = (server.app("Mac"), server.app("Phone"));
    phone.until_ready();
    mac.until_ready();
    mac.pick(PlayingItem {
        speed: 1.5,
        sleep: Some(PlayingSleep::EpisodeEnd {}),
        ..item("one", 100.0)
    });
    mac.until_playing();
    phone.until_on("Mac");

    // A press asks, and nothing changes until it is answered.
    phone.pick(item("one", 7.0));
    phone.until("asks", |s| {
        let view = s.view.as_ref().unwrap();
        view.question.as_ref().is_some_and(|q| q.same_episode)
    });
    assert!(mac.plays() && !phone.plays());
    phone.choose(PlayingChoice::MoveHere);
    phone.until_playing();
    mac.until_silent();
    let (stopped, there) = mac.see(|s| (s.turned.unwrap(), s.item.clone().unwrap()));
    let (started, here) = phone.see(|s| (s.turned.unwrap(), s.item.clone().unwrap()));
    assert!(stopped <= started, "both played for a moment");
    assert_eq!(here, there, "not the same place, speed and timer");
    assert!(there.position >= 100.0);
    mac.until_on("Phone");
    mac.see(|s| {
        let moved = PlayingMessage::Moved {
            name: "Phone".into(),
        };
        assert_eq!(s.told, [moved]);
    });
    // A press that can't ask takes playback without a question.
    mac.press(PlayingButton::Play {}, false);
    mac.until_playing();
    phone.until_silent();
    phone.until_on("Mac");
}

#[test]
fn what_follows_a_press_is_known_and_a_pause_is_heard_before_the_app_ends() {
    let server = Server::start();
    let (mac, phone) = (server.app("Mac"), server.app("Phone"));
    phone.until_ready();
    mac.until_ready();
    // The effects of a press come before what is asked for after it.
    let (say, said) = std::sync::mpsc::channel();
    let shell = Arc::clone(&mac.shell);
    mac.pick(item("one", 100.0));
    mac.shell.client().then(move || {
        let state = shell.state.lock().unwrap();
        say.send(state.starts).unwrap();
    });
    assert_eq!(said.recv_timeout(SOON), Ok(1));
    phone.until_on("Mac");

    mac.shell.state.lock().unwrap().pause();
    mac.shell.report();
    let began = Instant::now();
    mac.shell.client().finish(SOON);
    assert!(began.elapsed() < SOON / 2, "it waited for nothing");
    phone.until("paused there", |s| {
        !matches!(bar(s), PlayingBar::PlayingOn { .. })
    });
    // Once more, and without a server, there is nothing to wait for.
    mac.shell.client().finish(SOON);
    let alone = PlayingClient::start(None, "alone".into(), Arc::new(Host(Arc::default())));
    alone.unwrap().finish(SOON);
    assert!(began.elapsed() < SOON);
}

#[test]
fn the_buttons_of_another_device() {
    let server = Server::start();
    let (mac, phone) = (server.app("Mac"), server.app("Phone"));
    phone.until_ready();
    mac.until_ready();
    mac.pick(item("one", 100.0));
    phone.until_on("Mac");
    phone.choose(PlayingChoice::Control);
    phone.press(PlayingButton::Seek { position: 900.0 }, true);
    mac.until("seeks", |s| !s.done.is_empty());
    phone.until("sees it", |s| on(s).is_some_and(|(_, p)| p >= 900.0));
    phone.press(PlayingButton::Pause {}, true);
    mac.until_silent();
    phone.until("paused there", |s| {
        matches!(
            bar(s),
            PlayingBar::PlayingOn {
                playing: false,
                waiting: false,
                controlling: true,
                ..
            }
        )
    });
    phone.press(PlayingButton::Play {}, true);
    mac.until_playing();
    phone.until_on("Mac");
    assert_eq!(phone.see(|s| s.starts), 0);
    assert_eq!(phone.see(|s| s.told.len()), 0);
    // Another Episode over there.
    phone.pick(item("two", 0.0));
    phone.until("asks", |s| s.view.as_ref().unwrap().question.is_some());
    phone.choose(PlayingChoice::PlayThere);
    mac.until("the other one", |s| {
        s.item.as_ref().is_some_and(|i| i.episode_id == "two") && s.since.is_some()
    });
}

#[test]
fn a_device_that_does_not_answer_is_waited_for_3_seconds() {
    let server = Server::start();
    let (mac, phone) = (server.app("Mac"), server.app("Phone"));
    phone.until_ready();
    mac.until_ready();
    mac.pick(item("one", 100.0));
    phone.until_on("Mac");
    mac.shell.hangs.store(true, SeqCst);
    let began = Instant::now();
    phone.choose(PlayingChoice::MoveHere);
    phone.until_playing();
    let waited = began.elapsed();
    assert!((2.9..4.5).contains(&waited.as_secs_f64()), "{waited:?}");
    assert!((100.0..110.0).contains(&position(&phone)));
    // Its answer comes too late to change anything.
    mac.shell.hangs.store(false, SeqCst);
    let late = mac.see(|s| s.now().unwrap());
    mac.send(PlayingEvent::Yielded { item: late });
    thread::sleep(Duration::from_millis(500));
    assert!(phone.plays());
    assert_eq!(phone.see(|s| s.starts), 1);
}

#[test]
fn of_two_that_start_at_once_one_goes_on() {
    let server = Server::start();
    let (mac, phone, tablet) = (server.app("Mac"), server.app("Phone"), server.app("Tablet"));
    let apps = [&mac, &phone, &tablet];
    for app in apps {
        app.until_ready();
    }
    for round in 0..8 {
        thread::scope(|scope| {
            for app in apps {
                scope.spawn(|| {
                    app.press(
                        PlayingButton::PlayEntry {
                            item: item("one", 5.0),
                        },
                        false,
                    )
                });
            }
        });
        let end = Instant::now() + SOON;
        let mut settled = 0;
        while settled < 20 {
            assert!(Instant::now() < end, "round {round}: they don't agree");
            thread::sleep(Duration::from_millis(20));
            let playing: Vec<_> = apps.iter().filter(|a| a.plays()).collect();
            let agreed = playing.len() == 1
                && apps
                    .iter()
                    .filter(|a| !a.plays())
                    .all(|a| a.see(|s| on(s).is_some()));
            settled = if agreed { settled + 1 } else { 0 };
        }
    }
}

#[test]
fn after_both_played_apart_the_latest_press_wins() {
    let server = Server::start();
    let wire = Wire::to(server.port);
    let phone = server.app_over(wire.port, "Phone");
    let mac = server.app("Mac");
    phone.until_ready();
    mac.until_ready();

    // The phone plays on without a network, and the Mac starts later.
    phone.pick(item("one", 100.0));
    mac.until_on("Phone");
    wire.cut();
    mac.until("can't reach it", |s| {
        matches!(
            bar(s),
            PlayingBar::PlayingOn {
                can_control: false,
                ..
            }
        )
    });
    let began = Instant::now();
    mac.choose(PlayingChoice::MoveHere);
    mac.until_playing();
    assert!(
        began.elapsed() < Duration::from_secs(2),
        "waited for nobody"
    );
    assert!(phone.plays());
    wire.mend();
    phone.until_silent();
    phone.until_on("Mac");
    assert!(mac.plays());

    // The other way round: here the phone was started last.
    wire.cut();
    phone.within(Duration::from_secs(15), "offline", |s| {
        !s.view.as_ref().unwrap().available
    });
    phone.pick(item("two", 40.0));
    phone.until_playing();
    assert!(mac.plays());
    wire.mend();
    phone.on_screen(true);
    mac.until_silent();
    mac.until_on("Phone");
    assert!(phone.plays());
}

#[test]
fn a_command_from_a_network_that_stood_still_does_nothing() {
    let server = Server::start();
    let network = Still::to(server.port);
    let (phone, mac) = (server.app_over(network.port, "Phone"), server.app("Mac"));
    phone.until_ready();
    mac.until_ready();
    mac.pick(item("one", 100.0));
    phone.until_on("Mac");
    phone.choose(PlayingChoice::Control);
    phone.press(PlayingButton::Pause {}, true);
    mac.until_silent();
    phone.until("paused there", |s| {
        matches!(
            bar(s),
            PlayingBar::PlayingOn {
                playing: false,
                waiting: false,
                ..
            }
        )
    });
    network.stands(true);
    phone.press(PlayingButton::Play {}, true);
    thread::sleep(Duration::from_secs(1));
    // This one waits behind the other, until long after it was pressed.
    phone.press(PlayingButton::Play {}, true);
    phone.until("gives up", |s| {
        let no = |m: &&PlayingMessage| matches!(m, PlayingMessage::NoAnswer { .. });
        s.told.iter().filter(no).count() == 2
    });
    thread::sleep(Duration::from_secs(2));
    network.stands(false);
    let starts = mac.see(|s| s.starts);
    thread::sleep(Duration::from_secs(4));
    assert_eq!(mac.see(|s| s.starts), starts, "sound from an old command");
}

#[test]
fn a_takeover_from_a_network_that_stood_still_stops_nobody() {
    let server = Server::start();
    let network = Still::to(server.port);
    let (phone, mac) = (server.app_over(network.port, "Phone"), server.app("Mac"));
    phone.until_ready();
    mac.until_ready();
    network.stands(true);
    phone.pick(item("one", 100.0));
    phone.until_playing();
    thread::sleep(Duration::from_millis(500));
    phone.press(PlayingButton::Pause {}, true);
    phone.until_silent();
    thread::sleep(Duration::from_millis(500));
    // Within 5 seconds of the press, but this one is newer.
    mac.pick(item("two", 5.0));
    mac.until_playing();
    thread::sleep(Duration::from_millis(500));
    network.stands(false);
    phone.until_on("Mac");
    thread::sleep(Duration::from_secs(1));
    assert!(mac.plays(), "stopped by an older press");
    assert_eq!(mac.see(|s| s.told.clone()), []);

    // And one that was paused before anybody heard of it isn't shown as playing.
    mac.press(PlayingButton::Pause {}, true);
    phone.until("nothing plays", |s| on(s).is_none());
    network.stands(true);
    phone.pick(item("one", 100.0));
    phone.until_playing();
    phone.press(PlayingButton::Pause {}, true);
    phone.until_silent();
    thread::sleep(Duration::from_millis(500));
    network.stands(false);
    thread::sleep(Duration::from_secs(3));
    assert!(
        mac.see(|s| on(s).is_none()),
        "{:?}",
        mac.see(|s| bar(s).clone())
    );
}

#[test]
fn the_last_word_of_an_app_that_quits_is_that_it_paused() {
    let server = Server::start();
    let network = Still::to(server.port);
    let (phone, mac) = (server.app_over(network.port, "Phone"), server.app("Mac"));
    phone.until_ready();
    mac.until_ready();
    phone.pick(item("one", 100.0));
    phone.until_playing();
    mac.until_on("Phone");
    phone.shell.state.lock().unwrap().pause();
    phone.shell.report();
    let began = Instant::now();
    phone.shell.client().stop();
    assert!(began.elapsed() < Duration::from_millis(800));
    mac.until("paused there", |s| {
        matches!(bar(s), PlayingBar::RecentlyPlayed { .. })
    });

    // Without a network it doesn't hold up the app.
    let tablet = server.app_over(network.port, "Tablet");
    tablet.until_ready();
    tablet.pick(item("one", 100.0));
    mac.until_on("Tablet");
    network.stands(true);
    let began = Instant::now();
    tablet.shell.client().stop();
    assert!(began.elapsed() < Duration::from_millis(1_500));
    tablet.shell.changed.notify_all();
    network.stands(false);

    // An app may wait longer for a slow one.
    let laptop = server.app_over(network.port, "Laptop");
    laptop.until_ready();
    laptop.pick(item("two", 100.0));
    mac.until_on("Laptop");
    network.stands(true);
    let began = Instant::now();
    thread::scope(|scope| {
        scope.spawn(|| laptop.shell.client().finish(Duration::from_secs(4)));
        thread::sleep(Duration::from_millis(1_500));
        network.stands(false);
    });
    assert!(began.elapsed() < Duration::from_secs(3));
    mac.until(
        "paused there too",
        |s| matches!(bar(s), PlayingBar::RecentlyPlayed { name, .. } if name == "Laptop"),
    );
}

#[test]
fn what_was_heard_offline_is_the_newest_place_for_everybody() {
    let server = Server::start();
    let (phone, mac) = (server.app("Phone"), server.app("Mac"));
    phone.until_ready();
    mac.until_ready();
    phone.pick(item("one", 100.0));
    mac.until_on("Phone");
    phone.shell.state.lock().unwrap().pause();
    phone.shell.report();
    mac.until("paused there", |s| on(s).is_none());
    // It played on without a connection. All the server gets of that is its Library.
    thread::sleep(Duration::from_millis(50));
    phone.report_position("one", 1_600.0);
    mac.until(
        "the newer place",
        |s| matches!(bar(s), PlayingBar::RecentlyPlayed { position, .. } if *position == 1_600.0),
    );
    mac.pick(item("one", 100.0));
    mac.until_playing();
    assert!(position(&mac) >= 1_600.0);
}

#[test]
fn after_a_restart_of_the_server_the_devices_say_who_plays() {
    let mut server = Server::start();
    let (mac, phone) = (server.app("Mac"), server.app("Phone"));
    phone.until_ready();
    mac.until_ready();
    mac.pick(item("one", 100.0));
    phone.until_on("Mac");
    phone.choose(PlayingChoice::MoveHere);
    phone.until_playing();
    mac.until_on("Phone");
    server.stop();
    assert!(phone.plays());
    let restarted = since_1970();
    server.restart();
    mac.within(Duration::from_secs(20), "connected again", |s| {
        matches!(bar(s), PlayingBar::PlayingOn { device, can_control: true, .. }
            if device.name == "Phone" && device.heard_at >= restarted)
    });
    assert!(phone.plays() && !mac.plays());
    assert_eq!(phone.see(|s| s.starts), 1, "started twice");
    mac.choose(PlayingChoice::Control);
    mac.press(PlayingButton::Pause {}, true);
    phone.until_silent();
}

#[test]
fn a_revoked_device_is_forgotten_and_cut_off() {
    let server = Server::start();
    let (mac, phone) = (server.app("Mac"), server.app("Phone"));
    phone.until_ready();
    mac.until_ready();
    mac.pick(item("one", 100.0));
    phone.until_on("Mac");
    let status = server.access(json!({"action": "status"}));
    let devices = status["devices"].as_array().unwrap();
    let id = &devices.iter().find(|d| d["name"] == "Mac").unwrap()["id"];
    server.access(json!({"action": "revoke", "id": id}));
    phone.until("gone", |s| on(s).is_none());
    let request = json!({
        "_tag": "Take", "deviceId": mac.device_id, "instance": "x",
        "item": item("one", 1.0), "playing": true, "continues": false,
        "from": null, "pressedAt": since_1970(), "askedAt": since_1970(),
    });
    let refused = mac
        .transport
        .request("POST", "/api/playing", Some(&request.to_string()));
    assert!(refused.is_err());
    // It plays on by itself, but nobody hears of it.
    mac.within(Duration::from_secs(15), "alone", |s| {
        !s.view.as_ref().unwrap().available
    });
    assert!(mac.plays());
    phone.pick(item("one", 7.0));
    phone.until_playing();
}

#[test]
fn after_an_interruption_nothing_plays_that_has_moved() {
    let server = Server::start();
    let (mac, phone) = (server.app("Mac"), server.app("Phone"));
    phone.until_ready();
    mac.until_ready();
    phone.pick(item("one", 100.0));
    mac.until_on("Phone");
    let interrupted = |phone: &App| {
        phone.see(|_| ());
        phone.shell.state.lock().unwrap().pause();
        phone.shell.report();
    };
    // Still here: it goes on.
    interrupted(&phone);
    phone.send(PlayingEvent::WantsToResume {
        reason: ResumeReason::Interruption,
    });
    phone.until_playing();
    // Moved meanwhile: it doesn't.
    interrupted(&phone);
    mac.until("paused there", |s| on(s).is_none());
    mac.pick(item("one", 100.0));
    mac.until_playing();
    phone.until_on("Mac");
    let starts = phone.see(|s| s.starts);
    for reason in [ResumeReason::Interruption, ResumeReason::Wake] {
        phone.send(PlayingEvent::WantsToResume { reason });
    }
    thread::sleep(Duration::from_millis(3500));
    assert_eq!(phone.see(|s| s.starts), starts);
    assert!(mac.plays());
}

// Clients from before version 13, and strangers

/// A WebSocket by hand, to send what our own client never would.
struct Raw(TcpStream);
impl Raw {
    fn open(server: &Server, query: &str, headers: &str) -> Result<Self, u16> {
        let mut tcp = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
        tcp.set_read_timeout(Some(SOON)).unwrap();
        write!(
            tcp,
            "GET /api/live?{query} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nUpgrade: websocket\r\n\
             Connection: Upgrade\r\nSec-WebSocket-Version: 13\r\n\
             Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n{headers}\r\n",
            server.port
        )
        .unwrap();
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            let mut byte = [0];
            tcp.read_exact(&mut byte).unwrap();
            head.push(byte[0]);
        }
        let status = String::from_utf8(head).unwrap()[9..12].parse().unwrap();
        if status == 101 {
            Ok(Self(tcp))
        } else {
            Err(status)
        }
    }
    /// The kind and contents of the next frame.
    fn next(&mut self) -> std::io::Result<(u8, Vec<u8>)> {
        let mut head = [0; 2];
        self.0.read_exact(&mut head)?;
        let mut length = usize::from(head[1]);
        if length == 126 {
            let mut long = [0; 2];
            self.0.read_exact(&mut long)?;
            length = usize::from(u16::from_be_bytes(long));
        }
        let mut body = vec![0; length];
        self.0.read_exact(&mut body)?;
        Ok((head[0] & 15, body))
    }
    fn text(&mut self) -> Value {
        loop {
            let (kind, body) = self.next().unwrap();
            if kind == 1 {
                return serde_json::from_slice(&body).unwrap();
            }
        }
    }
}

#[test]
fn a_version_12_client_beside_version_13() {
    let server = Server::start();
    let phone = server.app("Phone");
    phone.until_ready();
    // The app it was before: it has no playing client, says 12, and connects like a browser.
    let old = App::synced(server.join("Old"), "Old");
    let token = old
        .transport
        .access()
        .bearer_header(old.transport.address().origin());
    let token = token.unwrap();
    let origin = format!("Origin: http://127.0.0.1:{}\r\n", server.port);
    let mut live = Raw::open(
        &server,
        &format!("state=0&library=0&deviceId={}", old.device_id),
        &format!("{origin}Authorization: {token}\r\n"),
    )
    .unwrap_or_else(|status| panic!("{status}"));
    let first = live.text();
    assert_eq!(first["reset"], false);
    assert!(first.get("_tag").is_none());

    // What it plays is known from its Positions only.
    let at = since_1970();
    let push = json!({"operations": [{
        "id": "old-1", "deviceId": old.device_id, "sequence": 1, "recordedAt": at,
        "change": Change::ReportPosition {
            playlist_id: "default".into(),
            episode_id: "one".into(),
            position: 321.0,
            listened_at: at,
            listening: None,
        },
    }]});
    let http = |version: &str, body: &str| {
        let mut tcp = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
        write!(
            tcp,
            "POST /api/sync/push HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: {token}\r\n\
             X-PodList-Protocol-Version: {version}\r\nContent-Type: application/json\r\n\
             Connection: close\r\nContent-Length: {}\r\n\r\n{body}",
            server.port,
            body.len()
        )
        .unwrap();
        let mut answer = String::new();
        tcp.read_to_string(&mut answer).unwrap();
        answer
    };
    let answer = http("12", &push.to_string());
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    phone.until("played on Old", |s| {
        matches!(bar(s), PlayingBar::RecentlyPlayed { name, position, .. }
            if name == "Old" && *position == 321.0)
    });
    phone.until("told to sync", |s| s.syncs > 0);
    // It still hears that the Library changed, and nothing it doesn't know.
    assert!(live.text()["state"].as_i64() > first["state"].as_i64());
    phone.pick(item("one", 300.0));
    phone.until_playing();
    live.0
        .set_read_timeout(Some(Duration::from_secs(1)))
        .unwrap();
    let quiet = live.next();
    assert!(quiet.is_err(), "{quiet:?}");
}

#[test]
fn who_may_open_the_live_connection() {
    let server = Server::start();
    let app = server.app("Phone");
    let token = app
        .transport
        .access()
        .bearer_header(app.transport.address().origin());
    let bearer = format!("Authorization: {}\r\n", token.as_ref().unwrap());
    let cookie = format!(
        "Cookie: podlist-local={}\r\n",
        token.as_ref().unwrap().trim_start_matches("Bearer ")
    );
    let ours = format!("Origin: http://127.0.0.1:{}\r\n", server.port);
    let theirs = "Origin: https://example.com\r\n";
    let query = "protocol=13&deviceId=raw&instance=1";
    let open = |headers: &str| Raw::open(&server, query, headers).map(|_| ());
    // An app: its token is enough, but a web page can't use it from elsewhere.
    assert_eq!(open(&bearer), Ok(()));
    assert_eq!(open(&format!("{bearer}{ours}")), Ok(()));
    assert_eq!(open(&format!("{bearer}{theirs}")), Err(403));
    // A browser sends its cookie along from any page, so there the origin counts.
    assert_eq!(open(&format!("{cookie}{ours}")), Ok(()));
    assert_eq!(open(&format!("{cookie}{theirs}")), Err(403));
    assert_eq!(open(&cookie), Err(403));
    assert_eq!(open(""), Err(401));
    assert_eq!(open("Authorization: Bearer nonsense\r\n"), Err(401));
    let long = format!("protocol=13&deviceId=raw&instance={}", "x".repeat(65));
    assert_eq!(Raw::open(&server, &long, &bearer).map(|_| ()), Err(400));

    // It is still for listening only.
    let mut live = Raw::open(&server, query, &bearer).unwrap_or_else(|s| panic!("{s}"));
    assert!(live.text()["state"].is_i64());
    assert_eq!(live.text()["_tag"], "Playing");
    live.0
        .write_all(&[0x81, 0x82, 0, 0, 0, 0, b'h', b'i'])
        .unwrap();
    let (kind, body) = live.next().unwrap();
    assert_eq!((kind, &body[..2]), (8, &1008_u16.to_be_bytes()[..]));

    // And 8 connections of one Device at a time.
    let mut open = Vec::new();
    let refused = (0..20).find_map(|_| match Raw::open(&server, query, &bearer) {
        Ok(live) => {
            open.push(live);
            None
        }
        Err(status) => Some(status),
    });
    assert_eq!(refused, Some(429));
    assert!(open.len() <= 8);
}
