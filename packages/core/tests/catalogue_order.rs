//! Syncs of one Library that overlap: a catalogue page asked for before another sync saved a
//! newer one may not take the Podcasts, Episodes or the cursor back. Scripted answers.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use podlist_core::storage::LocalDatabase;
use podlist_core::sync::{SyncClient, SyncError, SyncTransport};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::channel;

type Meanwhile = Box<dyn FnOnce() + Send>;

/// Answers to `/api/library/changes?since=`, in order. Something may run after the server
/// has made its answer and before the client gets it.
#[derive(Default)]
struct Script(Mutex<VecDeque<(i64, Option<Meanwhile>, Value)>>);

impl Script {
    fn then(self, since: i64, page: Value) -> Self {
        self.0.lock().unwrap().push_back((since, None, page));
        self
    }

    fn then_after(self, since: i64, run: impl FnOnce() + Send + 'static, page: Value) -> Self {
        let step = (since, Some(Box::new(run) as Meanwhile), page);
        self.0.lock().unwrap().push_back(step);
        self
    }
}

impl SyncTransport for Script {
    fn request(&self, _method: &str, path: &str, _body: Option<&str>) -> Result<String, SyncError> {
        let next = self.0.lock().unwrap().pop_front();
        let (since, meanwhile, page) = next.unwrap_or_else(|| panic!("unexpected {path}"));
        assert_eq!(path, format!("/api/library/changes?since={since}"));
        if let Some(meanwhile) = meanwhile {
            meanwhile();
        }
        Ok(page.to_string())
    }
}

fn podcast(title: &str) -> Value {
    json!({ "id": "pod", "feedUrl": "https://example.test/feed", "title": title,
        "subscribedAt": 0 })
}

fn episode(title: &str) -> Value {
    json!({ "id": "ep", "subscriptionId": "pod", "guid": "ep", "title": title,
        "description": "", "published": 1, "audioUrl": "https://example.test/a.mp3",
        "chapters": [] })
}

fn page(cursor: i64, title: &str) -> Value {
    json!({ "cursor": cursor, "more": false, "subscriptions": [podcast(title)],
        "episodes": [episode(title)] })
}

fn nothing(cursor: i64) -> Value {
    json!({ "cursor": cursor, "more": false, "subscriptions": [], "episodes": [] })
}

/// How a client holds its Library: the desktop owns a connection, the others share one.
#[derive(Clone, Copy, Debug)]
enum Holds {
    Own,
    Shared,
}

#[derive(Clone)]
struct Library(PathBuf);

impl Library {
    /// Synced up to cursor 10.
    fn new() -> Self {
        let name = format!("podlist-order-{}.sqlite", uuid::Uuid::new_v4());
        let library = Self(std::env::temp_dir().join(name));
        library.open().set_meta("libraryCursor", "10").unwrap();
        library
    }

    fn open(&self) -> LocalDatabase {
        LocalDatabase::open(&self.0).unwrap()
    }

    /// Syncs on a connection of its own. Every scripted answer must be asked for.
    fn sync(&self, holds: Holds, script: Script) {
        let client = SyncClient::new(script);
        match holds {
            Holds::Own => client.sync_library(&mut self.open()),
            Holds::Shared => client.sync_library_with_db_mutex(&Mutex::new(self.open())),
        }
        .unwrap();
        assert!(client.transport().0.lock().unwrap().is_empty(), "{holds:?}");
    }

    fn check(&self, holds: Holds, cursor: i64, title: &str) {
        let db = self.open();
        let saved = db.get_meta("libraryCursor").unwrap();
        assert_eq!(saved, Some(cursor.to_string()), "{holds:?}");
        assert_eq!(db.list_subscriptions(true).unwrap()[0].title, title);
        let episode = db.episode_detail("ep").unwrap().unwrap().episode;
        assert_eq!(episode.title, title, "{holds:?}");
    }
}

impl Library {
    fn remove(self) {
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", self.0.display()));
        }
    }
}

#[test]
fn a_page_older_than_the_saved_one_is_read_again() {
    for holds in [Holds::Own, Holds::Shared] {
        let library = Library::new();
        let other = library.clone();
        let newer = move || other.sync(holds, Script::default().then(10, page(12, "New")));
        let script = Script::default()
            .then_after(10, newer, page(11, "Old"))
            .then(12, nothing(12));
        library.sync(holds, script);
        library.check(holds, 12, "New");
        library.remove();
    }
}

#[test]
fn an_older_page_cannot_hide_behind_a_sync_that_already_read_the_cursor() {
    for holds in [Holds::Own, Holds::Shared] {
        let library = Library::new();
        let (asked, was_asked) = channel();
        let (release, held) = channel::<()>();
        let slow = library.clone();
        let slow = std::thread::spawn(move || {
            let wait = move || {
                asked.send(()).unwrap();
                held.recv().unwrap();
            };
            let script = Script::default()
                .then_after(10, wait, page(11, "Old"))
                .then(12, nothing(12));
            slow.sync(holds, script);
        });
        was_asked.recv().unwrap();
        library.sync(holds, Script::default().then(10, page(12, "New")));
        // This sync starts from cursor 12 and saves it again after the older page arrives.
        let finish = move || {
            release.send(()).unwrap();
            slow.join().unwrap();
        };
        let last = Script::default().then_after(12, finish, nothing(12));
        library.sync(holds, last);
        library.check(holds, 12, "New");
        library.remove();
    }
}

#[test]
fn episodes_waiting_for_their_podcast_are_not_mistaken_for_another_sync() {
    let early = || {
        json!({ "cursor": 11, "more": true, "subscriptions": [],
            "episodes": [episode("New")] })
    };
    let late = || {
        json!({ "cursor": 12, "more": false, "subscriptions": [podcast("New")],
            "episodes": [] })
    };
    for holds in [Holds::Own, Holds::Shared] {
        // The cursor isn't saved while they wait, and is saved with them.
        let library = Library::new();
        let script = Script::default().then(10, early()).then(11, late());
        library.sync(holds, script);
        library.check(holds, 12, "New");
        library.remove();

        // Another sync saves both meanwhile, so nothing is waiting any more.
        let library = Library::new();
        let other = library.clone();
        let newer = move || other.sync(holds, Script::default().then(10, page(13, "Newer")));
        let script = Script::default()
            .then(10, early())
            .then_after(11, newer, late())
            .then(13, nothing(13));
        library.sync(holds, script);
        library.check(holds, 13, "Newer");
        library.remove();
    }
}
