//! In-process session bridge connecting the GPUI shell to the portable Rust core
//! (`podlist-core`). Works identically across macOS, Windows, and Linux with no
//! Swift or AppKit library linkage.

pub use podlist_core::session::{
    Chapter, Command, Episode, Event, Library, PanelState, Player, RustSession, SessionBackend,
    SettingsSnapshot, StatsSnapshot, ToolPlaylistRow, ToolPodcastRow, ToolViewRow, ToolsSnapshot,
    local_action_label,
};

use std::sync::{Mutex, OnceLock};

static BACKEND: OnceLock<RustSession> = OnceLock::new();
static EARLY_COMMANDS: Mutex<Vec<Command>> = Mutex::new(Vec::new());

pub fn open(window: &gpui::Window, cx: &mut gpui::App) -> async_channel::Receiver<Event> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    // GPUI's inherent window_handle() returns its own ID, not an OS window.
    let hwnd = if cfg!(windows) {
        HasWindowHandle::window_handle(window)
            .ok()
            .and_then(|handle| match handle.as_raw() {
                RawWindowHandle::Win32(win32) => Some(win32.hwnd),
                _ => None,
            })
    } else {
        None
    };
    let opened = RustSession::open_with_media_window(hwnd);
    // Load the selected Library before acting on early Finder or launcher events.
    let backend = BACKEND.get_or_init(|| opened.backend);
    send("start", "", "", 0.);
    let prefs = super::prefs::Prefs::load();
    if prefs.own_play != Default::default()
        && let Ok(own) = serde_json::to_string(&prefs.own_play)
    {
        send("ownPlayChoices", "", &own, 0.);
    }
    // The choice first: nothing is fetched ahead until a cost is reported.
    set_lookahead(prefs.lookahead);
    podlist_network_cost::watch(|cost| send("networkCost", "", cost.name(), 0.));
    if let Ok(mut queue) = EARLY_COMMANDS.lock() {
        for command in queue.drain(..) {
            backend.send(command);
        }
    }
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
    opened.events
}

// Desktop launchers pass one file or URL. Ignore internal switches and other
// argument lists, and decode local file URIs before handing them to the importer.
// The activation module applies it to launches and to forwarded requests.
#[cfg(any(test, not(target_os = "macos")))]
pub(crate) fn launch_target(
    mut args: impl Iterator<Item = String>,
) -> Option<(&'static str, String)> {
    let arg = args.next()?;
    if args.next().is_some() || arg.starts_with('-') {
        return None;
    }
    if arg.starts_with("podlist://") {
        return Some(("open", arg));
    }
    let path = if arg.starts_with("file:") {
        let url = url::Url::parse(&arg).ok()?;
        if url.host_str().is_some() {
            return None;
        }
        url.to_file_path()
            .ok()?
            .into_os_string()
            .into_string()
            .ok()?
    } else {
        arg
    };
    (std::path::Path::new(&path).is_absolute() && path.to_ascii_lowercase().ends_with(".opml"))
        .then_some(("file", path))
}

/// Allow or stop loading the start of the next Episode before its turn.
pub fn set_lookahead(on: bool) {
    send("lookahead", "", "", f64::from(on));
}

// Headless windows have no session. Keep their commands local to each test
// instead of accumulating them in the process-wide startup queue.
#[cfg(all(test, feature = "capture", debug_assertions))]
thread_local! {
    static COMMANDS: std::cell::RefCell<Vec<Command>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(all(test, feature = "capture", debug_assertions))]
pub(super) fn commands() -> Vec<Command> {
    COMMANDS.with(|commands| commands.take())
}

pub fn send(action: &str, id: &str, value: &str, number: f64) {
    // Render-only fixtures supply snapshots and notes directly. A response from
    // the empty session would replace them between layout and Metal readback.
    #[cfg(feature = "verify")]
    if super::verify::WIDTH.with(|w| w.get().is_some()) && action != "quit" {
        return;
    }
    let command = Command::new(action, id, value, number);
    if let Some(backend) = BACKEND.get() {
        backend.send(command);
    } else {
        #[cfg(all(test, feature = "capture", debug_assertions))]
        COMMANDS.with(|commands| commands.borrow_mut().push(command));
        #[cfg(not(all(test, feature = "capture", debug_assertions)))]
        if let Ok(mut queue) = EARLY_COMMANDS.lock() {
            queue.push(command);
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::launch_target;

    #[test]
    fn desktop_launch_handles_a_single_local_file_or_link() {
        let path = std::env::temp_dir().join("My feeds.OPML");
        let uri = url::Url::from_file_path(&path).unwrap().to_string();
        let path = path.into_os_string().into_string().unwrap();
        for arg in [uri, path.clone()] {
            assert_eq!(
                launch_target([arg].into_iter()),
                Some(("file", path.clone()))
            );
        }
        let link = "podlist://playlist/123".to_owned();
        assert_eq!(
            launch_target([link.clone()].into_iter()),
            Some(("open", link))
        );
        for invalid in [
            "https://example.org/test.opml",
            "file://server/a.opml",
            "relative.opml",
            "--test",
        ] {
            assert!(launch_target([invalid.to_owned()].into_iter()).is_none());
        }
        assert!(launch_target([path.clone(), path].into_iter()).is_none());
    }
}
