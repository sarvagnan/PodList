//! In-process session bridge connecting the GPUI shell to the portable Rust core
//! (`podlist-core`). Works identically across macOS, Windows, and Linux with no
//! Swift or AppKit library linkage.

pub use podlist_core::session::{
    Command, Episode, Event, Library, PanelState, Player, RustSession, SessionBackend,
    SettingsSnapshot, StatsSnapshot, ToolsSnapshot, local_action_label,
};

use std::sync::{Arc, Mutex, OnceLock};

static BACKEND: OnceLock<Arc<dyn SessionBackend>> = OnceLock::new();
static EARLY_COMMANDS: Mutex<Vec<Command>> = Mutex::new(Vec::new());

pub fn open(cx: &mut gpui::App) -> async_channel::Receiver<Event> {
    let opened = RustSession::open();
    let backend: Arc<dyn SessionBackend> = Arc::new(opened.backend);
    if let Ok(mut queue) = EARLY_COMMANDS.lock() {
        for command in queue.drain(..) {
            backend.send(command);
        }
    }
    let _ = BACKEND.set(backend);
    let acknowledgement = opened.closed;
    cx.on_app_quit(move |_| {
        if acknowledgement.is_empty() {
            send("quit", "", "", 0.);
        }
        let done = acknowledgement.clone();
        async move {
            let _ = done.recv().await;
        }
    })
    .detach();
    send("start", "", "", 0.);
    opened.events
}

pub fn send(action: &str, id: &str, value: &str, number: f64) {
    let command = Command::new(action, id, value, number);
    if let Some(backend) = BACKEND.get() {
        backend.send(command);
    } else if let Ok(mut queue) = EARLY_COMMANDS.lock() {
        queue.push(command);
    }
}
