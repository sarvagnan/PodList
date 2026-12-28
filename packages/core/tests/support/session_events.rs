use super::PATIENCE;
use podlist_core::session::{Event, Library};
use std::time::{Duration, Instant};

pub fn wait_for(
    rx: &async_channel::Receiver<Event>,
    mut pred: impl FnMut(&Event) -> bool,
) -> Event {
    let deadline = Instant::now() + PATIENCE;
    loop {
        if let Ok(evt) = rx.try_recv()
            && pred(&evt)
        {
            return evt;
        }
        assert!(Instant::now() < deadline, "timed out waiting for event");
        std::thread::sleep(Duration::from_millis(5));
    }
}

pub fn library(
    rx: &async_channel::Receiver<Event>,
    mut pred: impl FnMut(&Library) -> bool,
) -> Library {
    match wait_for(rx, |e| matches!(e, Event::Library(l) if pred(l))) {
        Event::Library(l) => l,
        _ => unreachable!(),
    }
}
