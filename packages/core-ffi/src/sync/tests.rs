#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! A held request stands for a slow one: whatever a test does before it lets go happened
//! while the other side was still working.
use super::*;
use crate::CoreSecretsStore;
use podlist_core::storage::LocalDatabase;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Instant;

struct NoSecrets;
impl CoreSecretsStore for NoSecrets {
    fn read(&self, _: String) -> Result<Option<String>, CoreFfiError> {
        Ok(None)
    }
    fn write(&self, _: String, _: String) -> Result<(), CoreFfiError> {
        panic!("a sync wrote a credential")
    }
    fn delete(&self, _: String) -> Result<(), CoreFfiError> {
        panic!("a sync deleted a credential")
    }
}

/// A Library in a directory of its own, removed at the end.
struct Home(PathBuf);

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Home {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        Self(std::env::temp_dir().join(format!("podlist-ffi-sync-{}-{n}", std::process::id())))
    }
    fn open(&self) -> Arc<CoreLibrary> {
        let path = self.0.join("podlist.sqlite");
        CoreLibrary::open(path.to_str().unwrap().into(), Box::new(NoSecrets)).unwrap()
    }
}

/// Lets a test wait until `path` was asked for, and keep it waiting.
#[derive(Default)]
struct Gate {
    state: Mutex<(Vec<String>, Option<String>)>,
    moved: Condvar,
}

impl Gate {
    fn hold(&self, path: &str) {
        self.state.lock().unwrap().1 = Some(path.into());
    }
    fn release(&self) {
        self.state.lock().unwrap().1 = None;
        self.moved.notify_all();
    }
    fn pass(&self, path: &str) {
        let mut state = self.state.lock().unwrap();
        state.0.push(path.into());
        self.moved.notify_all();
        let held = |s: &mut (Vec<String>, Option<String>)| s.1.as_deref() == Some(path);
        // Not for ever, or a test that fails before it lets go would hang.
        let limit = Duration::from_secs(15);
        drop(self.moved.wait_timeout_while(state, limit, held).unwrap());
    }
    fn wait_for(&self, path: &str) {
        let state = self.state.lock().unwrap();
        let limit = Duration::from_secs(10);
        let missing = |s: &mut (Vec<String>, Option<String>)| !s.0.iter().any(|p| p == path);
        let (_state, late) = self
            .moved
            .wait_timeout_while(state, limit, missing)
            .unwrap();
        assert!(!late.timed_out(), "{path} was never asked for");
    }
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.state.lock().unwrap().0)
    }
}

const PAGES: usize = 3;
const PER_PAGE: usize = 100;

fn changes(page: usize) -> String {
    format!("/api/library/changes?since={}", page * PER_PAGE)
}

#[derive(Default)]
struct Server {
    gate: Gate,
    pushed: Mutex<Vec<Value>>,
    status: Mutex<Option<u16>>,
}

impl SyncTransport for Server {
    fn request(&self, _: &str, path: &str, body: Option<&str>) -> Result<String, SyncError> {
        self.gate.pass(path);
        if let Some(status) = *self.status.lock().unwrap() {
            return Err(SyncError::HttpStatus(status));
        }
        let body: Value = body.map_or(Value::Null, |b| serde_json::from_str(b).unwrap());
        let (route, query) = path.split_once('?').unwrap_or((path, ""));
        Ok(match route {
            "/api/health" => json!({ "status": "ok", "protocolVersion": 12 }),
            "/api/devices" => body,
            "/api/sync/push" => {
                let sent = body["operations"].as_array().unwrap().clone();
                self.pushed.lock().unwrap().extend(sent);
                json!({ "cursor": 1, "accepted": 1 })
            }
            "/api/sync/pull" => json!({ "cursor": 1, "snapshot": null, "operations": [] }),
            "/api/library/changes" => {
                let start: usize = query.strip_prefix("since=").unwrap().parse().unwrap();
                let end = (PAGES * PER_PAGE).min(start + PER_PAGE);
                let episodes: Vec<Value> = (start..end)
                    .map(|i| {
                        json!({ "id": format!("ep-{i}"), "subscriptionId": "pod",
                        "guid": i.to_string(), "title": format!("Episode {i}"),
                        "description": "notes", "published": 1_000_000 - i, "duration": null,
                        "audioUrl": "https://example.test/a.mp3", "websiteUrl": null,
                        "artwork": null, "chapters": [], "audioUpdatedAt": null })
                    })
                    .collect();
                json!({ "cursor": end, "more": end < PAGES * PER_PAGE, "episodes": episodes,
                    "subscriptions": [{ "id": "pod", "feedUrl": "https://example.test/feed",
                        "websiteUrl": null, "title": "Podcast", "author": null,
                        "description": null, "artwork": null, "subscribedAt": 1,
                        "unsubscribedAt": null, "playedThreshold": null,
                        "playbackSettings": {} }] })
            }
            _ => return Err(SyncError::HttpStatus(404)),
        }
        .to_string())
    }
}

#[derive(Default)]
struct Steps(Mutex<Vec<(CoreSyncStep, u64, u64)>>);

impl CoreSyncListener for Steps {
    fn progressed(&self, p: CoreSyncProgress) {
        let mut seen = self.0.lock().unwrap();
        seen.push((p.step, p.received, p.episodes));
    }
}

struct Quiet;
impl crate::CoreSearchIndexListener for Quiet {
    fn progressed(&self, _: crate::CoreSearchIndexProgress) {}
}

fn sync(
    library: &CoreLibrary,
    server: &Arc<Server>,
    cancel: &Arc<CoreCancelToken>,
) -> (CoreSyncEnd, Vec<(CoreSyncStep, u64, u64)>) {
    let steps = Steps::default();
    let transport: Arc<dyn SyncTransport> = server.clone();
    let end = library.sync_over(
        transport,
        "Phone",
        DeviceKind::Android,
        cancel.clone(),
        &steps,
    );
    (end, steps.0.into_inner().unwrap())
}

fn star(library: &CoreLibrary, id: &str, standalone: bool) {
    let change = json!({ "_tag": "SetStar", "episodeId": id, "starred": true });
    library
        .record_edit_json("phone".into(), change.to_string(), 5, standalone)
        .unwrap();
}

fn found(library: &CoreLibrary, text: &str) -> i64 {
    let view = json!({ "filter": { "text": text }, "sort": "publishedDesc", "limit": null });
    library.query_view_count(view.to_string(), 0, true).unwrap()
}

#[test]
fn a_cancelled_import_goes_on_from_its_last_page_after_a_restart() {
    let (home, server) = (Home::new(), Arc::new(Server::default()));
    let library = home.open();
    let cancel = CoreCancelToken::new();
    server.gate.hold(&changes(2));
    thread::scope(|s| {
        let run = s.spawn(|| sync(&library, &server, &cancel));
        server.gate.wait_for(&changes(2));
        // Two pages are here and the third is on its way. Nothing waits for it.
        assert_eq!(found(&library, "episode 150"), 1, "found while importing");
        star(&library, "ep-150", false);
        let progress = library.search_index_progress().unwrap();
        assert_eq!((progress.episodes, progress.waiting), (200, 200));
        assert!(!progress.catalogue_complete);

        let asked = Instant::now();
        cancel.cancel();
        let (end, steps) = run.join().unwrap();
        assert!(asked.elapsed() < Duration::from_secs(2));
        assert_eq!(end, CoreSyncEnd::Cancelled);
        let (state, page) = (CoreSyncStep::State, CoreSyncStep::Catalogue);
        assert_eq!(steps, [(state, 0, 0), (page, 100, 100), (page, 200, 200)]);
    });
    drop(library);
    // The answer nobody waits for any more changes nothing.
    server.gate.release();
    server.gate.take();
    let library = home.open();
    let stopped = library.search_index_progress().unwrap();
    assert_eq!((stopped.episodes, stopped.waiting), (200, 200));
    assert!(!stopped.catalogue_complete);

    let (end, steps) = sync(&library, &server, &CoreCancelToken::new());
    assert_eq!(end, CoreSyncEnd::Complete);
    assert_eq!(steps.last(), Some(&(CoreSyncStep::Catalogue, 100, 300)));
    let asked = server.gate.take();
    let pages: Vec<_> = asked.iter().filter(|p| p.contains("/library/")).collect();
    assert_eq!(pages, [&changes(2)], "pages it had were read again");
    let pushed = server.pushed.lock().unwrap();
    assert_eq!(pushed.len(), 1, "the edit made meanwhile: {pushed:?}");
    drop(pushed);

    let listener = || Box::new(Quiet);
    let done = library.index_search(CoreCancelToken::new(), listener());
    let done = done.unwrap();
    assert_eq!((done.episodes, done.waiting), (300, 0));
    assert!(done.catalogue_complete);
    assert_eq!(found(&library, "episode 299"), 1);
}

/// Full pages, which are read ahead. Holds every request from `held` on.
struct Large {
    held: Option<usize>,
    asked: Mutex<Vec<usize>>,
    moved: Condvar,
}

impl Large {
    const PAGES: usize = 6;
    const EACH: usize = 500;

    fn new(held: Option<usize>) -> Arc<Self> {
        let (asked, moved) = (Mutex::default(), Condvar::new());
        Arc::new(Self { held, asked, moved })
    }
}

impl SyncTransport for Large {
    fn request(&self, _: &str, path: &str, body: Option<&str>) -> Result<String, SyncError> {
        let Some(since) = path.strip_prefix("/api/library/changes?since=") else {
            return Server::default().request("", path, body);
        };
        let start: usize = since.parse().unwrap();
        let mut asked = self.asked.lock().unwrap();
        asked.push(start / Self::EACH);
        self.moved.notify_all();
        if self.held.is_some_and(|held| start / Self::EACH >= held) {
            // Longer than a test may take to stop, though not for ever.
            let long = Duration::from_secs(5);
            drop(self.moved.wait_timeout_while(asked, long, |_| true));
        } else {
            drop(asked);
        }
        let end = (Self::PAGES * Self::EACH).min(start + Self::EACH);
        // One entry of the last page is the Podcast.
        let podcast = json!([{ "id": "pod", "feedUrl": "https://example.test/feed",
            "websiteUrl": null, "title": "Podcast", "author": null, "description": null,
            "artwork": null, "subscribedAt": 1, "unsubscribedAt": null, "playedThreshold": null,
            "playbackSettings": {} }]);
        let first = start == 0;
        let episodes: Vec<Value> = (start + usize::from(first)..end)
            .map(|i| {
                json!({ "id": format!("ep-{i}"), "subscriptionId": "pod", "guid": i.to_string(),
                    "title": format!("Episode {i}"), "description": "notes", "published": i,
                    "duration": null, "audioUrl": "https://example.test/a.mp3",
                    "websiteUrl": null, "artwork": null, "chapters": [], "audioUpdatedAt": null })
            })
            .collect();
        Ok(
            json!({ "cursor": end, "more": end < Self::PAGES * Self::EACH,
            "subscriptions": if first { podcast } else { json!([]) }, "episodes": episodes })
            .to_string(),
        )
    }
}

struct StopAt(u64, Arc<CoreCancelToken>);
impl CoreSyncListener for StopAt {
    fn progressed(&self, p: CoreSyncProgress) {
        if p.received == self.0 {
            // Time for the pages after this one to arrive.
            thread::sleep(Duration::from_millis(200));
            self.1.cancel();
        }
    }
}

#[test]
fn a_cancelled_import_does_not_save_the_pages_it_read_ahead() {
    let (home, server) = (Home::new(), Large::new(None));
    let library = home.open();
    let cancel = CoreCancelToken::new();
    // The rest is here already, so nothing more would be asked for.
    let received = (Large::PAGES as u64 - 2) * 500 - 1;
    let stop = StopAt(received, cancel.clone());
    let end = library.sync_over(server.clone(), "Phone", DeviceKind::Android, cancel, &stop);
    assert_eq!(end, CoreSyncEnd::Cancelled);
    assert_eq!(
        server.asked.lock().unwrap().iter().max(),
        Some(&5),
        "read ahead"
    );
    let progress = library.search_index_progress().unwrap();
    assert_eq!(progress.episodes, received);
    assert!(!progress.catalogue_complete);

    let (end, steps) = (CoreCancelToken::new(), Steps::default());
    let end = library.sync_over(server.clone(), "Phone", DeviceKind::Android, end, &steps);
    assert_eq!(end, CoreSyncEnd::Complete);
    assert_eq!(library.search_index_progress().unwrap().episodes, 2_999);
}

/// The indexes of a first import are made after its last page.
#[test]
fn an_import_cancelled_after_its_last_page_is_not_complete_until_its_indexes_are_made() {
    let (home, server) = (Home::new(), Large::new(None));
    let library = home.open();
    let cancel = CoreCancelToken::new();
    let stop = StopAt(2_999, cancel.clone());
    let end = library.sync_over(server.clone(), "Phone", DeviceKind::Android, cancel, &stop);
    assert_eq!(end, CoreSyncEnd::Cancelled);
    let progress = library.search_index_progress().unwrap();
    assert_eq!(progress.episodes, 2_999);
    assert!(!progress.catalogue_complete);
    drop(library);

    let library = home.open();
    star(&library, "ep-1500", false);
    server.asked.lock().unwrap().clear();
    let (end, steps) = (CoreCancelToken::new(), Steps::default());
    let end = library.sync_over(server.clone(), "Phone", DeviceKind::Android, end, &steps);
    assert_eq!(end, CoreSyncEnd::Complete);
    assert_eq!(*server.asked.lock().unwrap(), [6], "asked for pages it had");
    let done = library.index_search(CoreCancelToken::new(), Box::new(Quiet));
    let done = done.unwrap();
    assert_eq!((done.episodes, done.waiting), (2_999, 0));
    assert!(done.catalogue_complete);
    assert_eq!(found(&library, "episode 1500"), 1);
}

#[test]
fn cancelling_waits_for_none_of_the_pages_on_their_way() {
    let (home, server) = (Home::new(), Large::new(Some(3)));
    let library = home.open();
    let cancel = CoreCancelToken::new();
    thread::scope(|s| {
        let run = s.spawn(|| {
            let steps = Steps::default();
            library.sync_over(
                server.clone(),
                "Phone",
                DeviceKind::Android,
                cancel.clone(),
                &steps,
            )
        });
        let asked = server.asked.lock().unwrap();
        let limit = Duration::from_secs(10);
        let both = |asked: &mut Vec<usize>| !(asked.contains(&3) && asked.contains(&4));
        let (asked, late) = server.moved.wait_timeout_while(asked, limit, both).unwrap();
        assert!(!late.timed_out(), "two at a time: {asked:?}");
        drop(asked);
        let clock = Instant::now();
        cancel.cancel();
        assert_eq!(run.join().unwrap(), CoreSyncEnd::Cancelled);
        assert!(
            clock.elapsed() < Duration::from_secs(2),
            "{:?}",
            clock.elapsed()
        );
    });
}

#[test]
fn an_edit_made_during_an_import_is_sent_between_pages() {
    let (home, server) = (Home::new(), Arc::new(Server::default()));
    let library = home.open();
    server.gate.hold(&changes(1));
    thread::scope(|s| {
        let run = s.spawn(|| sync(&library, &server, &CoreCancelToken::new()));
        server.gate.wait_for(&changes(1));
        star(&library, "ep-1", false);
        server.gate.release();
        assert_eq!(run.join().unwrap().0, CoreSyncEnd::Complete);
    });
    let asked = server.gate.take();
    let at = |path: &str| asked.iter().position(|p| p == path).unwrap();
    assert!(at("/api/sync/push") < at(&changes(2)), "{asked:?}");
}

#[test]
fn a_cancelled_push_stays_queued() {
    let (home, server) = (Home::new(), Arc::new(Server::default()));
    let library = home.open();
    star(&library, "ep-1", false);
    let cancel = CoreCancelToken::new();
    server.gate.hold("/api/sync/push");
    thread::scope(|s| {
        let run = s.spawn(|| sync(&library, &server, &cancel));
        server.gate.wait_for("/api/sync/push");
        cancel.cancel();
        assert_eq!(run.join().unwrap(), (CoreSyncEnd::Cancelled, vec![]));
    });
    let queued = library.db.lock().unwrap().load_outbox().unwrap();
    assert_eq!(queued.len(), 1);
    server.gate.release();
    let (end, _) = sync(&library, &server, &CoreCancelToken::new());
    assert_eq!(end, CoreSyncEnd::Complete);
    // Under the same id, which is how the server knows it.
    for sent in server.pushed.lock().unwrap().iter() {
        assert_eq!(sent["id"], json!(queued[0].id));
    }
    assert!(library.db.lock().unwrap().load_outbox().unwrap().is_empty());
}

#[test]
fn a_sync_waiting_for_another_can_be_cancelled_and_a_failure_is_told_apart() {
    let (home, server) = (Home::new(), Arc::new(Server::default()));
    let library = home.open();
    let turn = library.sync_lock.lock().unwrap();
    let cancel = CoreCancelToken::new();
    thread::scope(|s| {
        let run = s.spawn(|| sync(&library, &server, &cancel));
        thread::sleep(Duration::from_millis(30));
        assert!(!run.is_finished());
        cancel.cancel();
        assert_eq!(run.join().unwrap(), (CoreSyncEnd::Cancelled, vec![]));
    });
    drop(turn);
    assert_eq!(server.gate.take(), Vec::<String>::new());

    *server.status.lock().unwrap() = Some(503);
    let failure = CoreReadFailure::Refused { status: 503 };
    let (end, _) = sync(&library, &server, &CoreCancelToken::new());
    assert_eq!(end, CoreSyncEnd::Failed { failure });
}

/// A publisher on 127.0.0.1. `/<name>` is a feed of that name with one Episode, except that
/// `/same` never changes and `/broken` never works.
fn publisher() -> (String, Arc<Gate>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let gate = Arc::new(Gate::default());
    let shared = gate.clone();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let (mut stream, gate) = (stream.unwrap(), shared.clone());
            thread::spawn(move || {
                let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
                let first = lines.next().unwrap().unwrap();
                while !lines.next().unwrap().unwrap().is_empty() {}
                let path = first.split(' ').nth(1).unwrap();
                gate.pass(path);
                let name = &path[1..];
                let body = format!(
                    "<rss version=\"2.0\"><channel><title>New {name}</title><item><guid>{name}-1</guid>\
                     <title>First</title><enclosure url=\"https://example.test/{name}.mp3\" \
                     type=\"audio/mpeg\"/></item></channel></rss>"
                );
                let (status, body) = match name {
                    "same" => ("304 Not Modified", String::new()),
                    "broken" => ("503 Service Unavailable", String::new()),
                    _ => ("200 OK", body),
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nETag: {name}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            });
        }
    });
    (origin, gate)
}

fn subscriptions(library: &CoreLibrary) -> Vec<Value> {
    let json = library.list_subscriptions_json(true).unwrap();
    serde_json::from_str(&json).unwrap()
}

fn unsubscribe(db: &mut LocalDatabase, at: i64) {
    let mut subs = db.list_subscriptions(true).unwrap();
    subs[0].unsubscribed_at = Some(at);
    db.upsert_subscriptions(&subs).unwrap();
}

#[test]
fn a_slow_feed_holds_up_neither_edits_nor_indexing() {
    let (home, (origin, gate)) = (Home::new(), publisher());
    let library = home.open();
    let subscribe = |name: &str| library.subscribe_standalone_feed_json(format!("{origin}/{name}"));
    subscribe("a").unwrap();
    // Text that waits, as an import leaves it.
    let db = library.db.lock().unwrap();
    let sql = "INSERT INTO sync_meta(key,value) VALUES ('deferSearch','1');
        INSERT INTO episode (id, subscription_id, guid, title, title_folded, description,
            description_folded, published, audio_url)
            SELECT 'waiting', id, 'w', 'Waiting', 'waiting', '', '', 1, 'https://a.test'
            FROM subscription;
        DELETE FROM sync_meta WHERE key='deferSearch';
        UPDATE feed_poll SET checked_at = 1;";
    db.connection().execute_batch(sql).unwrap();
    drop(db);

    gate.hold("/b");
    thread::scope(|s| {
        let adding = s.spawn(|| subscribe("b"));
        gate.wait_for("/b");
        star(&library, "waiting", true);
        let listener = Box::new(Quiet);
        let indexed = library.index_search(CoreCancelToken::new(), listener);
        assert_eq!(indexed.unwrap().waiting, 0);
        // Another feed is read meanwhile too.
        gate.take();
        assert_eq!(library.refresh_due_standalone_feeds().unwrap(), 1);
        assert_eq!(gate.take(), ["/a"]);
        assert!(!adding.is_finished());
        gate.release();
        adding.join().unwrap().unwrap();
    });
    let state: Value = serde_json::from_str(&library.load_state_json().unwrap()).unwrap();
    assert_eq!(state["episodeStates"]["waiting"]["starred"], json!(true));
    assert_eq!(subscriptions(&library).len(), 2);
}

#[test]
fn a_late_feed_keeps_what_changed_and_never_brings_a_podcast_back() {
    let (home, (origin, gate)) = (Home::new(), publisher());
    let library = home.open();
    let url = format!("{origin}/a");
    library.subscribe_standalone_feed_json(url.clone()).unwrap();
    let sql = |sql: &str| {
        let db = library.db.lock().unwrap();
        db.connection().execute_batch(sql).unwrap();
    };
    let stale = "UPDATE feed_poll SET checked_at = 1; UPDATE subscription SET title = 'Old'";
    let refresh_while = |change: &dyn Fn()| {
        sql(stale);
        gate.take();
        gate.hold("/a");
        let refreshed = thread::scope(|s| {
            let run = s.spawn(|| library.refresh_due_standalone_feeds());
            gate.wait_for("/a");
            change();
            gate.release();
            run.join().unwrap().unwrap()
        });
        (refreshed, subscriptions(&library).remove(0))
    };

    let (refreshed, sub) = refresh_while(&|| sql("UPDATE subscription SET played_threshold = 42"));
    assert_eq!((refreshed, &sub["title"]), (1, &json!("New a")));
    assert_eq!(sub["playedThreshold"], json!(42.0));

    let (refreshed, sub) = refresh_while(&|| unsubscribe(&mut library.db.lock().unwrap(), 7));
    assert_eq!((refreshed, &sub["title"]), (0, &json!("Old")));
    assert_eq!(sub["unsubscribedAt"], json!(7));
    let checked = library
        .db
        .lock()
        .unwrap()
        .get_feed_poll(sub["id"].as_str().unwrap());
    assert_eq!(checked.unwrap().unwrap().checked_at, Some(1));

    // Subscribing again brings it back, but not if it was unsubscribed after that.
    gate.take();
    gate.hold("/a");
    thread::scope(|s| {
        let run = s.spawn(|| library.subscribe_standalone_feed_json(url.clone()));
        gate.wait_for("/a");
        unsubscribe(&mut library.db.lock().unwrap(), 8);
        gate.release();
        let error = run.join().unwrap().unwrap_err().to_string();
        assert!(error.contains("unsubscribed"), "{error}");
    });
    assert_eq!(subscriptions(&library)[0]["unsubscribedAt"], json!(8));
    library.subscribe_standalone_feed_json(url.clone()).unwrap();
    let sub = subscriptions(&library).remove(0);
    assert_eq!(
        (&sub["unsubscribedAt"], &sub["title"]),
        (&Value::Null, &json!("New a"))
    );
}

#[test]
fn adding_one_feed_twice_at_once_adds_one_podcast() {
    let (home, (origin, gate)) = (Home::new(), publisher());
    let library = home.open();
    gate.hold("/a");
    let ids = thread::scope(|s| {
        let add = || library.subscribe_standalone_feed_json(format!("{origin}/a"));
        let runs = [s.spawn(add), s.spawn(add)];
        while gate.state.lock().unwrap().0.len() < 2 {
            thread::sleep(Duration::from_millis(1));
        }
        gate.release();
        runs.map(|r| {
            serde_json::from_str::<Value>(&r.join().unwrap().unwrap()).unwrap()["id"].clone()
        })
    });
    assert_eq!(ids[0], ids[1]);
    assert_eq!(subscriptions(&library).len(), 1);
    assert_eq!(library.search_index_progress().unwrap().episodes, 1);
}

#[test]
fn one_feed_is_checked_on_request() {
    use crate::CoreFeedRefresh::*;
    let (home, (origin, gate)) = (Home::new(), publisher());
    let library = home.open();
    let subscribed = library
        .subscribe_standalone_feed_json(format!("{origin}/a"))
        .unwrap();
    let subscribed: Value = serde_json::from_str(&subscribed).unwrap();
    let id = subscribed["id"].as_str().unwrap();
    let refresh = |force| library.refresh_standalone_feed(id.into(), force).unwrap();
    let checked = || {
        let poll = library.db.lock().unwrap().get_feed_poll(id).unwrap();
        poll.map(|p| (p.checked_at.unwrap(), p.failures)).unwrap()
    };
    let sql = |sql: &str| {
        let db = library.db.lock().unwrap();
        db.connection().execute_batch(sql).unwrap();
    };
    let point_at = |name: &str| {
        sql(&format!(
            "UPDATE subscription SET feed_url = '{origin}/{name}'"
        ))
    };
    gate.take();

    let (checked_at, _) = checked();
    assert_eq!(refresh(false), NotDue { checked_at });
    assert_eq!(gate.take(), [""; 0]);
    assert_eq!(refresh(true), Updated { added: 0 });
    sql("DELETE FROM episode");
    assert_eq!(refresh(true), Updated { added: 1 });
    point_at("same");
    assert_eq!(refresh(true), NotModified);
    point_at("broken");
    assert!(matches!(refresh(true), Failed { message } if message.contains("503")));
    assert_eq!(checked().1, 1);
    assert_eq!(gate.take(), ["/a", "/a", "/same", "/broken"]);

    let unknown = library.refresh_standalone_feed("nobody".into(), true);
    assert_eq!(unknown.unwrap(), NotSubscribed);
    library.unsubscribe_standalone_feed(id.into()).unwrap();
    assert_eq!(refresh(true), NotSubscribed);
    assert_eq!(gate.take(), [""; 0]);
}

#[test]
fn a_feed_read_by_two_jobs_at_once_is_saved_once() {
    let (home, (origin, gate)) = (Home::new(), publisher());
    let library = home.open();
    let subscribed = library
        .subscribe_standalone_feed_json(format!("{origin}/a"))
        .unwrap();
    let subscribed: Value = serde_json::from_str(&subscribed).unwrap();
    let refresh = || {
        let id = subscribed["id"].as_str().unwrap().into();
        library.refresh_standalone_feed(id, true).unwrap()
    };
    gate.take();
    gate.hold("/a");
    let mut answers = thread::scope(|s| {
        let runs = [s.spawn(refresh), s.spawn(refresh)];
        while gate.state.lock().unwrap().0.len() < 2 {
            thread::sleep(Duration::from_millis(1));
        }
        gate.release();
        runs.map(|r| r.join().unwrap())
    });
    answers.sort_by_key(|a| matches!(a, crate::CoreFeedRefresh::NotDue { .. }));
    assert_eq!(answers[0], crate::CoreFeedRefresh::Updated { added: 0 });
    assert!(matches!(answers[1], crate::CoreFeedRefresh::NotDue { .. }));
}

#[test]
fn unsubscribing_during_a_slow_fetch_stays_in_effect() {
    let (home, (origin, gate)) = (Home::new(), publisher());
    let library = home.open();
    let url = format!("{origin}/a");
    let subscribed = library.subscribe_standalone_feed_json(url.clone()).unwrap();
    let subscribed: Value = serde_json::from_str(&subscribed).unwrap();
    let id = subscribed["id"].as_str().unwrap();
    let other = library
        .subscribe_standalone_feed_json(format!("{origin}/b"))
        .unwrap();
    let sql = "UPDATE subscription SET played_threshold = 42, title = 'Old ' || title";
    let db = library.db.lock().unwrap();
    db.connection().execute_batch(sql).unwrap();
    drop(db);
    let find = || subscriptions(&library).into_iter().find(|s| s["id"] == id);
    // Returns only once `/a` was asked for, so the Library changes while that is unanswered.
    let unsubscribe_while = |work: &(dyn Fn() -> String + Sync)| {
        gate.take();
        gate.hold("/a");
        thread::scope(|s| {
            let run = s.spawn(work);
            gate.wait_for("/a");
            library.unsubscribe_standalone_feed(id.into()).unwrap();
            assert!(!run.is_finished());
            let left = find().unwrap();
            assert!(left["unsubscribedAt"].is_i64());
            gate.release();
            let answer = run.join().unwrap();
            assert_eq!(find().unwrap(), left, "{answer}");
            answer
        })
    };

    let poll = || library.db.lock().unwrap().get_feed_poll(id).unwrap();
    let before = poll();
    let refreshed = unsubscribe_while(&|| {
        let refreshed = library.refresh_standalone_feed(id.into(), true);
        format!("{:?}", refreshed.unwrap())
    });
    assert_eq!(refreshed, "NotSubscribed");
    assert_eq!(poll(), before);
    assert_eq!(find().unwrap()["title"], json!("Old New a"));
    assert_eq!(find().unwrap()["playedThreshold"], json!(42.0));

    // It was already unsubscribed when this began, and unsubscribing again is still later.
    let subscribed = unsubscribe_while(&|| {
        let subscribed = library.subscribe_standalone_feed_json(url.clone());
        subscribed.unwrap_err().to_string()
    });
    assert!(subscribed.contains("unsubscribed"), "{subscribed}");

    // Nothing else changed, and an unknown id changes nothing at all.
    let all = subscriptions(&library);
    let other: Value = serde_json::from_str(&other).unwrap();
    let other = all.iter().find(|s| s["id"] == other["id"]).unwrap();
    assert_eq!(other["unsubscribedAt"], Value::Null);
    let unknown = library.unsubscribe_standalone_feed("nobody".into());
    assert!(unknown.unwrap_err().to_string().contains("isn’t in"));
    assert_eq!(subscriptions(&library), all);

    // Kept in the file, and it can be subscribed to again.
    drop(library);
    let library = home.open();
    assert_eq!(subscriptions(&library), all);
    library.subscribe_standalone_feed_json(url.clone()).unwrap();
    let back = subscriptions(&library);
    let back = back.iter().find(|s| s["id"] == id).unwrap();
    assert_eq!(back["unsubscribedAt"], Value::Null);
    assert_eq!(back["playedThreshold"], json!(42.0));
}
