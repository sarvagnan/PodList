use podlist_core::session::Event;
use std::time::{Duration, Instant};

pub fn wait_for_event(
    rx: &async_channel::Receiver<Event>,
    mut pred: impl FnMut(&Event) -> bool,
) -> Event {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Ok(evt) = rx.try_recv()
            && pred(&evt)
        {
            return evt;
        }
        assert!(Instant::now() < deadline, "timed out waiting for event");
        std::thread::sleep(Duration::from_millis(10));
    }
}
