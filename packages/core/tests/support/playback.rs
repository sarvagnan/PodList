use super::PATIENCE;
use podlist_core::session::{
    Command, Event, OpenedRustSession, Player, RustSession, SessionBackend, SessionConfig,
};
use std::path::Path;
use std::time::{Duration, Instant};

pub fn open(dir: &Path) -> OpenedRustSession {
    let opened = RustSession::open_with_config(SessionConfig {
        data_dir: Some(dir.to_owned()),
        muted: true,
        mcp_enabled: Some(false),
        cli_enabled: Some(false),
        use_memory_secrets: true,
    });
    send(&opened, "start", "", "", 0.0);
    send(&opened, "standalone", "", "", 0.0);
    opened
}

pub fn send(s: &OpenedRustSession, action: &str, id: &str, value: &str, number: f64) {
    s.backend.send(Command::new(action, id, value, number));
}

pub fn player(s: &OpenedRustSession, what: &str, mut pred: impl FnMut(&Player) -> bool) -> Player {
    let deadline = Instant::now() + PATIENCE;
    let mut last = None;
    loop {
        match s.events.try_recv() {
            Ok(Event::Player(p)) if pred(&p) => return p,
            Ok(Event::Player(p)) => last = Some(p),
            Ok(_) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(5)),
        }
        assert!(Instant::now() < deadline, "waiting for {what}: {last:?}");
    }
}

pub fn quit(s: OpenedRustSession) {
    send(&s, "quit", "", "", 0.0);
    s.closed.recv_blocking().unwrap();
}
