//! Stopping the playing client. All the rest is tested against the real server, by
//! packages/server-rust/tests/playing.rs.
#![cfg(feature = "sync")]
#![allow(clippy::unwrap_used)]

use podlist_core::domain::playing::device::{PlayingEffect, PlayingEvent, PlayingView};
use podlist_core::domain::playing::wire::{PlayingButton, PlayingItem};
use podlist_core::sync::{PlayingClient, PlayingHost};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

#[derive(Default)]
struct Host {
    calls: Mutex<Vec<String>>,
    /// Held up in the first call: says so, then waits for this.
    gate: Mutex<Option<(Sender<()>, Receiver<()>)>>,
    /// Stops the client from within a call.
    stops: OnceLock<PlayingClient>,
}
impl Host {
    fn called(&self, what: String) {
        self.calls.lock().unwrap().push(what);
        if let Some((entered, go)) = self.gate.lock().unwrap().take() {
            entered.send(()).unwrap();
            go.recv().unwrap();
        }
        if let Some(client) = self.stops.get() {
            client.stop();
        }
    }
}
impl PlayingHost for Host {
    fn perform(&self, effect: PlayingEffect) {
        self.called(format!("{effect:?}"));
    }
    fn show(&self, view: PlayingView) {
        self.called(format!("{view:?}"));
    }
    fn sync_wanted(&self) {
        self.called("sync".into());
    }
}

fn press(button: PlayingButton) -> PlayingEvent {
    PlayingEvent::Press {
        button,
        can_ask: true,
        exact: false,
    }
}
fn play() -> PlayingEvent {
    press(PlayingButton::PlayEntry {
        item: PlayingItem {
            episode_id: "e".into(),
            playlist_id: None,
            position: 0.0,
            duration: None,
            speed: 1.0,
            sleep: None,
        },
    })
}

#[test]
fn the_host_hears_nothing_after_stop() {
    let ((entered, inside), (go, wait)) = (channel(), channel());
    let host = Arc::new(Host::default());
    *host.gate.lock().unwrap() = Some((entered, wait));
    let client = PlayingClient::start(None, "d".into(), host.clone()).unwrap();
    client.send(play());
    inside.recv().unwrap();
    client.send(press(PlayingButton::Pause {}));
    // A call is under way and takes long, so this can't wait for its end.
    let began = Instant::now();
    client.finish(Duration::from_millis(200));
    assert!(began.elapsed() >= Duration::from_millis(200));
    client.stop();
    assert!(began.elapsed() < Duration::from_millis(900));
    go.send(()).unwrap();
    client.send(play());
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(host.calls.lock().unwrap().len(), 1);
}

#[test]
fn stop_returns_at_once_when_there_is_nothing_to_say() {
    let host = Arc::new(Host::default());
    let client = PlayingClient::start(None, "d".into(), host.clone()).unwrap();
    client.send(play());
    let began = Instant::now();
    client.stop();
    assert!(began.elapsed() < Duration::from_millis(500));
    let calls = host.calls.lock().unwrap().len();
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(host.calls.lock().unwrap().len(), calls);
}

#[test]
fn it_can_be_stopped_from_within_a_call() {
    let ((entered, inside), (go, wait)) = (channel(), channel());
    let host = Arc::new(Host::default());
    *host.gate.lock().unwrap() = Some((entered, wait));
    let client = PlayingClient::start(None, "d".into(), host.clone()).unwrap();
    client.send(play());
    client.send(press(PlayingButton::Pause {}));
    inside.recv().unwrap();
    assert!(host.stops.set(client).is_ok());
    let began = Instant::now();
    go.send(()).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    assert!(began.elapsed() < Duration::from_millis(500));
    assert_eq!(host.calls.lock().unwrap().len(), 1);
}
