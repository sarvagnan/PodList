//! A Device with the shared Rust client and a player without sound, for tests of the other apps
//! (`packages/server-rust/tests/playing-browser.mjs`). It does what "What an app has to do" in
//! docs/design/playing-across-devices.md says.
//!
//!     cargo run --release --example playing_peer -- http://127.0.0.1:PORT CODE NAME
//!
//! A line of JSON in is an event for the client, or one of `{"play": item}`, `{"hang": bool}` and
//! `{"cannotPlay": bool}`. A line out is `{"view"}`, `{"effect"}` or `{"player", "playing"}`.
use podlist_core::{
    domain::playing::{
        device::{PlayingEffect, PlayingEvent, PlayingView},
        wire::{PlayingButton, PlayingItem},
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
    io::BufRead,
    sync::{Arc, Mutex, OnceLock},
    thread,
    time::{Duration, Instant},
};

#[derive(Default)]
struct Player {
    item: Option<PlayingItem>,
    since: Option<Instant>,
    hangs: bool,
    cannot_play: bool,
}
impl Player {
    fn now(&self) -> Option<PlayingItem> {
        let mut item = self.item.clone()?;
        if let Some(since) = self.since {
            item.position += since.elapsed().as_secs_f64() * item.speed;
        }
        Some(item)
    }
    fn set(&mut self, item: Option<PlayingItem>, plays: bool) {
        self.item = item;
        self.since = plays.then(Instant::now);
    }
}

#[derive(Default)]
struct Peer {
    client: OnceLock<PlayingClient>,
    player: Mutex<Player>,
}
struct Host(Arc<Peer>);

fn say(line: Value) {
    println!("{line}");
}
impl Peer {
    fn send(&self, event: PlayingEvent) {
        self.client.get().unwrap().send(event);
    }
    fn report(&self) {
        let (item, playing) = {
            let player = self.player.lock().unwrap();
            (player.now(), player.since.is_some())
        };
        say(json!({"player": item, "playing": playing}));
        self.send(PlayingEvent::Player { item, playing });
    }
}
impl PlayingHost for Host {
    fn perform(&self, effect: PlayingEffect) {
        say(json!({"effect": effect}));
        let mut player = self.0.player.lock().unwrap();
        if player.hangs {
            return;
        }
        let answer = match effect {
            PlayingEffect::Prepare { id, .. } if player.cannot_play => {
                Some(PlayingEvent::PrepareFailed { id })
            }
            PlayingEffect::Prepare { id, .. } => Some(PlayingEvent::Prepared { id }),
            PlayingEffect::Start { item, .. } => {
                player.set(Some(item), true);
                None
            }
            PlayingEffect::PauseAndReport {} => {
                let item = player.now();
                player.set(item.clone(), false);
                item.map(|item| PlayingEvent::Yielded { item })
            }
            PlayingEffect::Do { button } => {
                let plays = player.since.is_some() && !matches!(button, PlayingButton::Pause {});
                let item = player.now().map(|mut item| {
                    match button {
                        PlayingButton::Seek { position } => item.position = position,
                        PlayingButton::Skip { seconds } => {
                            item.position = (item.position + seconds).max(0.0);
                        }
                        PlayingButton::SetSpeed { speed } => item.speed = speed,
                        PlayingButton::SetSleep { sleep } => item.sleep = sleep,
                        _ => {}
                    }
                    item
                });
                player.set(item, plays);
                None
            }
            _ => None,
        };
        drop(player);
        if let Some(event) = answer {
            self.0.send(event);
        }
        self.0.report();
    }
    fn show(&self, view: PlayingView) {
        say(json!({"view": view}));
    }
    fn sync_wanted(&self) {}
}

fn main() {
    let [address, code, name] = std::env::args()
        .skip(1)
        .collect::<Vec<_>>()
        .try_into()
        .expect("address, code and name");
    let address = ServerAddress::parse(&address, true).unwrap();
    let access = ServerAccess::new(Arc::new(MemorySecretsStore::default()));
    let transport = HttpTransport::new(address.clone(), access.clone());
    access
        .pair_with_transport(&address, &code, &name, |payload| {
            transport
                .request("POST", "/api/access", Some(payload))
                .map_err(|e| e.to_string())
        })
        .unwrap();
    let mut db = LocalDatabase::open_in_memory().unwrap();
    let mut sync = SyncClient::new(transport.clone());
    sync.sync(&mut db, &name).unwrap();
    let device = sync.ensure_device(&db, &name).unwrap().id;
    say(json!({"device": device}));
    let peer = Arc::new(Peer::default());
    let server = PlayingServer {
        address,
        access,
        transport: Arc::new(transport),
    };
    let client = PlayingClient::start(Some(server), device, Arc::new(Host(Arc::clone(&peer))));
    assert!(peer.client.set(client.unwrap()).is_ok());
    let beating = Arc::clone(&peer);
    thread::spawn(move || {
        loop {
            thread::sleep(Duration::from_secs(5));
            let player = beating.player.lock().unwrap();
            let plays = player.since.is_some() && !player.hangs;
            drop(player);
            if plays {
                beating.report();
            }
        }
    });
    for line in std::io::stdin().lock().lines() {
        let line: Value = serde_json::from_str(&line.unwrap()).unwrap();
        if let Some(item) = line.get("play") {
            let item: PlayingItem = serde_json::from_value(item.clone()).unwrap();
            peer.send(PlayingEvent::Press {
                button: PlayingButton::PlayEntry { item },
                can_ask: false,
                exact: true,
            });
        } else if let Some(hangs) = line.get("hang") {
            peer.player.lock().unwrap().hangs = hangs == true;
        } else if let Some(cannot) = line.get("cannotPlay") {
            peer.player.lock().unwrap().cannot_play = cannot == true;
        } else {
            peer.send(serde_json::from_value(line).unwrap());
        }
    }
}
