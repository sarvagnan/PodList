// The Swift session and GPUI both run on AppKit's main thread. Each side owns
// its bytes until the call returns and copies any data needed asynchronously.
use serde::Deserialize;
use std::ffi::{CStr, CString, c_char};
use std::sync::OnceLock;

#[link(name = "PodListGPUI")]
unsafe extern "C" {
    fn podlist_open(receive: extern "C" fn(*const c_char));
    fn podlist_send(message: *const c_char);
}

static EVENTS: OnceLock<async_channel::Sender<String>> = OnceLock::new();
static CLOSED: OnceLock<async_channel::Sender<()>> = OnceLock::new();

extern "C" fn receive(ptr: *const c_char) {
    // SAFETY: Swift passes a non-null UTF-8 string inside withCString.
    let text = unsafe { CStr::from_ptr(ptr) }.to_string_lossy();
    if text == r#"{"kind":"closed"}"#
        && let Some(done) = CLOSED.get()
    {
        let _ = done.try_send(());
    }
    if let Some(events) = EVENTS.get() {
        let _ = events.try_send(text.into_owned());
    }
}

pub fn open(cx: &mut gpui::App) -> async_channel::Receiver<String> {
    let (tx, rx) = async_channel::unbounded();
    let (finish, acknowledgement) = async_channel::bounded(1);
    EVENTS.set(tx).unwrap();
    CLOSED.set(finish).unwrap();
    // SAFETY: GPUI launch runs on the main thread. The callback is static.
    unsafe { podlist_open(receive) }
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
    rx
}

pub fn send(action: &str, id: &str, value: &str, number: f64) {
    let data = serde_json::json!({"action": action, "id": id, "value": value, "number": number});
    let text = CString::new(data.to_string()).unwrap();
    // SAFETY: Called from the main-thread UI. Swift decodes before returning.
    unsafe { podlist_send(text.as_ptr()) }
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Item {
    pub scope: String,
    pub key: String,
    pub name: String,
    pub count: usize,
    pub active: bool,
}
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Episode {
    pub id: String,
    pub title: String,
    pub podcast: String,
    pub date: String,
    pub duration: f64,
    pub position: f64,
    pub played: bool,
    pub starred: bool,
    pub cursor: bool,
    pub art: String,
    pub download: String,
    pub url: String,
}
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Library {
    pub revision: i64,
    pub generation: u64,
    pub block: usize,
    pub selection: usize,
    pub items: Vec<Item>,
    pub rows: Vec<Episode>,
    pub scope: String,
    pub key: String,
    pub title: String,
    pub source: String,
    pub query: String,
    pub error: String,
    pub busy: bool,
    pub offset: usize,
    pub total: usize,
}
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Chapter {
    pub title: String,
    pub start: f64,
}
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Player {
    pub chapter_list: Vec<Chapter>,
    pub id: String,
    pub key: String,
    pub title: String,
    pub podcast: String,
    pub speed: f64,
    pub playing: bool,
    pub buffering: bool,
    pub duration: f64,
    pub position: f64,
    pub art: String,
    pub sleep: bool,
    pub chapters: usize,
    pub error: String,
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Event {
    Closed,
    SelectAll,
    Sidebar,
    Inspector,
    Artwork {
        url: String,
        png: String,
    },
    Library(Library),
    Rows {
        generation: u64,
        offset: usize,
        rows: Vec<Episode>,
        #[serde(default)]
        error: String,
    },
    Player(Player),
    Notes {
        id: String,
        notes: String,
    },
    Error {
        message: String,
    },
}
