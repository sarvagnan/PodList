#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use super::*;
use crate::{
    CoreCancelToken, CoreSearchIndexListener, CoreSearchIndexProgress, CoreSecretsStore,
    CoreSyncEnd, CoreSyncListener, CoreSyncProgress, CoreSyncStep,
};
use podlist_core::domain::reducer::apply_operations;
use podlist_core::domain::types::{
    DeviceKind, Episode, EpisodeState, Operation, Played, PlayedSource,
};
use podlist_core::sync::{SyncClient, SyncTransport};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Condvar;
use std::thread;
use std::time::{Duration, Instant};

struct NoSecrets;
impl CoreSecretsStore for NoSecrets {
    fn read(&self, _: String) -> Result<Option<String>, CoreFfiError> {
        Ok(None)
    }
    fn write(&self, _: String, _: String) -> Result<(), CoreFfiError> {
        panic!("browsing wrote a credential")
    }
    fn delete(&self, _: String) -> Result<(), CoreFfiError> {
        panic!("browsing deleted a credential")
    }
}

#[derive(Default)]
struct Remote {
    state: State,
    operations: Vec<Operation>,
    /// Episodes, and a number that changes with them.
    episodes: usize,
    library: usize,
    /// Episodes that came later than the rest, from [`LATER`] on.
    later: usize,
    /// The Podcast of some of the Episodes was unsubscribed.
    unsubscribed: bool,
    /// The body of every list read.
    reads: Vec<Value>,
    fail: Option<fn() -> SyncError>,
    /// List reads for this text wait until it's cleared.
    held: Option<String>,
}

/// A protocol 12 server without the network.
#[derive(Clone, Default)]
struct Server(Arc<(Mutex<Remote>, Condvar)>);

const LATER: usize = 50_000;

fn id(i: usize) -> String {
    format!("ep-{i:05}")
}

/// Newest first, with those that came later above the rest.
fn published(i: usize) -> usize {
    match i.checked_sub(LATER) {
        Some(later) => 1_000_001 + later,
        None => 1_000_000 - i,
    }
}

fn podcast_of(i: usize) -> &'static str {
    if (1_600..1_800).contains(&i) {
        "other"
    } else {
        "pod"
    }
}

impl Remote {
    /// The Episodes of every list, in its order.
    fn all(&self) -> Vec<usize> {
        let later = (LATER..LATER + self.later).rev();
        let all = later.chain(0..self.episodes);
        all.filter(|&i| !self.unsubscribed || podcast_of(i) == "pod")
            .collect()
    }
}

impl Server {
    fn with(episodes: usize) -> Self {
        let server = Self::default();
        server.edit(|r| (r.episodes, r.library) = (episodes, episodes));
        server
    }
    fn edit<T>(&self, change: impl FnOnce(&mut Remote) -> T) -> T {
        let out = change(&mut self.0.0.lock().unwrap());
        self.0.1.notify_all();
        out
    }
    fn reads(&self) -> usize {
        self.edit(|r| r.reads.len())
    }
    fn wait_for_reads(&self, count: usize) {
        let start = Instant::now();
        while self.reads() < count {
            assert!(start.elapsed() < Duration::from_secs(10), "no read came");
            thread::sleep(Duration::from_millis(1));
        }
    }
    fn knows(&self, i: usize, played: bool, starred: bool) {
        let played = played.then_some(Played {
            at: 1,
            source: PlayedSource::User {},
        });
        self.edit(|r| {
            r.state.episode_states.insert(
                id(i),
                EpisodeState {
                    episode_id: id(i),
                    played,
                    starred,
                },
            )
        });
    }
}

fn row(state: &State, i: usize) -> Value {
    let facts = state.episode_states.get(&id(i));
    json!({ "id": id(i), "subscriptionId": podcast_of(i), "title": format!("Episode {i}"),
        "podcast": "Podcast", "published": published(i), "duration": null, "artworkUrl": null,
        "played": facts.is_some_and(|f| f.played.is_some()),
        "starred": facts.is_some_and(|f| f.starred) })
}

fn episode(i: usize) -> Episode {
    serde_json::from_value(
        json!({ "id": id(i), "subscriptionId": podcast_of(i), "guid": id(i),
        "title": format!("Episode {i}"), "description": "notes", "published": published(i),
        "duration": null, "audioUrl": "https://example.test/a.mp3", "websiteUrl": null,
        "artwork": null, "chapters": [], "audioUpdatedAt": null }),
    )
    .unwrap()
}

impl SyncTransport for Server {
    fn request(&self, _: &str, path: &str, body: Option<&str>) -> Result<String, SyncError> {
        let mut r = self.0.0.lock().unwrap();
        let (route, query) = path.split_once('?').unwrap_or((path, ""));
        let body: Value = body.map_or(Value::Null, |b| serde_json::from_str(b).unwrap());
        if route.starts_with("/api/reads/") {
            r.reads.push(body.clone());
            let text = body["filter"]["text"].as_str().map(str::to_owned);
            r = self
                .0
                .1
                .wait_while(r, |r| r.held.is_some() && r.held == text)
                .unwrap();
            if let Some(fail) = r.fail {
                return Err(fail());
            }
        }
        let answer = match route {
            "/api/health" => json!({ "status": "ok", "protocolVersion": 12 }),
            "/api/devices" => body,
            "/api/sync/push" => {
                let sent: Vec<Operation> =
                    serde_json::from_value(body["operations"].clone()).unwrap();
                r.state = apply_operations(&r.state, &sent, None).state;
                r.operations.extend(sent);
                json!({ "cursor": r.operations.len() + 1, "accepted": 1 })
            }
            "/api/sync/pull" => json!({ "cursor": r.operations.len() + 1,
                "snapshot": r.state, "operations": [] }),
            "/api/library/changes" => {
                let start: usize = query.strip_prefix("since=").unwrap().parse().unwrap();
                // The Episodes from the beginning, later ones, and then an Unsubscribe.
                let log = r.episodes + r.later + usize::from(r.unsubscribed);
                let end = log.min(start + 500);
                let episodes = (start..end).filter_map(|n| match n.checked_sub(r.episodes) {
                    None => Some(n),
                    Some(later) => (later < r.later).then_some(LATER + later),
                });
                let podcast = |id: &str, unsubscribed: bool| {
                    json!({ "id": id, "feedUrl": format!("https://example.test/{id}"),
                        "websiteUrl": null, "title": "Podcast", "author": null,
                        "description": null, "artwork": null, "subscribedAt": 1,
                        "unsubscribedAt": unsubscribed.then_some(9), "playedThreshold": null,
                        "playbackSettings": {} })
                };
                json!({ "cursor": end, "more": end < log,
                    "subscriptions": [podcast("pod", false), podcast("other", r.unsubscribed)],
                    "episodes": episodes.map(episode).collect::<Vec<_>>() })
            }
            "/api/reads/filter" => {
                let offset = body["offset"].as_u64().unwrap() as usize;
                let all = r.all();
                let end = all
                    .len()
                    .min(offset + body["pageSize"].as_u64().unwrap() as usize);
                let items = all.get(offset..end).unwrap_or_default();
                json!({ "items": items.iter().map(|&i| row(&r.state, i)).collect::<Vec<_>>(),
                    "total": all.len(), "offset": offset, "continuation": null,
                    "cursors": { "state": r.operations.len() + 1, "library": r.library } })
            }
            "/api/reads/episodes" => {
                let ids: Vec<String> = serde_json::from_value(body["ids"].clone()).unwrap();
                let known = r.all().into_iter().filter(|i| ids.contains(&id(*i)));
                Value::Array(known.map(|i| row(&r.state, i)).collect())
            }
            _ => return Err(SyncError::HttpStatus(404)),
        };
        Ok(answer.to_string())
    }
}

/// A Library in a directory of its own, removed at the end.
struct Phone {
    library: Arc<CoreLibrary>,
    browser: Arc<CoreLibraryBrowser>,
    server: Server,
    directory: PathBuf,
}

impl Drop for Phone {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

fn server_config() -> CoreBrowserServer {
    CoreBrowserServer {
        origin: "https://podlist.test".into(),
        user_agent: "test".into(),
        allow_insecure_localhost: false,
    }
}

impl Phone {
    fn new(episodes: usize) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let directory = std::env::temp_dir().join(format!(
            "podlist-ffi-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let path = directory.join("podlist.sqlite");
        let library = CoreLibrary::open(path.to_str().unwrap().into(), Box::new(NoSecrets));
        let (library, server) = (library.unwrap(), Server::with(episodes));
        let reads = ServerReads::new(Arc::new(server.clone()));
        let browser = CoreLibraryBrowser::new(&library, Some(server_config()), Some(reads));
        Self {
            library,
            browser,
            server,
            directory,
        }
    }

    fn sync(&self) {
        SyncClient::new(self.server.clone())
            .sync_with_db_mutex(&self.library.db, "Phone")
            .unwrap();
        self.library.changed();
    }

    fn open(&self, list: CoreEpisodeList) -> CoreListUpdate {
        self.browser
            .open(list, 0, CoreListSource::Automatic)
            .unwrap()
    }

    fn answer(&self, request: &Arc<CoreListRequest>) -> CoreListUpdate {
        let answer = self.browser.load(Arc::clone(request)).unwrap();
        self.browser.apply(answer, 0).unwrap()
    }

    /// As a host would: send every request until there are none.
    fn settle(&self, first: CoreListUpdate) -> Settled {
        let mut out = Settled {
            replaced: first.change == CoreListChange::Replaced,
            list: first.list,
            blocks: first.blocks,
            failure: first.failure,
        };
        let mut requests = first.requests;
        while let Some(request) = requests.pop() {
            let next = self.answer(&request);
            out.replaced |= next.change == CoreListChange::Replaced;
            out.list = next.list;
            out.blocks.extend(next.blocks);
            out.failure = next.failure.or(out.failure);
            requests.extend(next.requests);
        }
        out
    }

    fn block(&self, row: u64) -> Vec<CoreEpisodeRow> {
        let mut settled = self.settle(self.browser.want(row).unwrap());
        assert_eq!(settled.blocks.len(), 1);
        settled.blocks.remove(0).rows
    }

    fn change(&self, change: Value) {
        self.library
            .record_edit_json("phone".into(), change.to_string(), 5, false)
            .unwrap();
    }

    fn star(&self, i: usize, starred: bool) {
        self.change(json!({ "_tag": "SetStar", "episodeId": id(i), "starred": starred }));
    }

    fn play(&self, i: usize) {
        self.change(json!({ "_tag": "MarkPlayed", "episodeId": id(i),
            "source": { "_tag": "User" } }));
    }
}

struct Settled {
    replaced: bool,
    list: CoreListState,
    blocks: Vec<CoreEpisodeBlock>,
    failure: Option<CoreReadFailure>,
}

fn search(query: &str) -> CoreEpisodeList {
    CoreEpisodeList::Search {
        query: query.into(),
    }
}

fn unplayed() -> CoreEpisodeList {
    CoreEpisodeList::View {
        view_json: json!({ "id": "unplayed", "name": "Unplayed",
            "filter": { "played": "unplayed" }, "sort": "publishedDesc", "limit": null })
        .to_string(),
        now: 0,
        search: None,
    }
}

fn range(start: u64, end: u64) -> Vec<CoreRowRange> {
    vec![CoreRowRange { start, end }]
}

#[test]
fn a_first_import_pages_the_server_then_hands_over_in_place() {
    let phone = Phone::new(1_000);
    let shown = phone.settle(phone.open(search("")));
    assert_eq!(shown.list.stage, CoreListStage::Server);
    assert_eq!((shown.list.total, shown.list.importing), (1_000, true));
    assert_eq!(shown.blocks[0].rows[0].id, id(0));
    phone.star(645, true);
    let far = phone.block(645);
    assert_eq!((far[5].id.as_str(), far[5].starred), (&*id(645), true));
    assert_eq!(phone.server.reads(), 2, "one read for each page");

    // Unfinished: still the server's, however often the host asks.
    let checked = phone.settle(phone.browser.refresh().unwrap());
    assert_eq!(checked.list.stage, CoreListStage::Server);
    assert!(!checked.replaced);

    let waiting = phone.browser.want(900).unwrap();
    assert_eq!(waiting.requests.len(), 1);
    phone.sync();
    let done = phone.settle(phone.browser.refresh().unwrap());
    assert_eq!(done.list.stage, CoreListStage::Complete);
    assert!(!done.replaced, "the rows moved");
    assert_eq!(done.list.generation, shown.list.generation);
    assert_eq!(done.blocks[0].offset, 896, "a block that was owed");
    assert!(phone.block(645)[5].starred);
    // The page asked for before the handover is late now.
    assert!(waiting.requests[0].is_cancelled());
    let late = phone.answer(&waiting.requests[0]);
    assert_eq!(late.change, CoreListChange::Stale);
}

/// Browses from inside the import, between two of its pages.
struct Between<'a>(&'a Phone, Mutex<usize>);

impl CoreSyncListener for Between<'_> {
    fn progressed(&self, progress: CoreSyncProgress) {
        if progress.step != CoreSyncStep::Catalogue || progress.episodes == 1_000 {
            return;
        }
        *self.1.lock().unwrap() += 1;
        let phone = self.0;
        let here = phone
            .browser
            .open(search("episode 499"), 0, CoreListSource::Device);
        assert_eq!(phone.settle(here.unwrap()).list.total, 1);
        let all = phone.settle(phone.open(search("")));
        assert_eq!(all.list.stage, CoreListStage::Server);
        assert_eq!((all.list.total, all.list.importing), (1_000, true));
        assert_eq!(phone.block(700)[0].id, id(640), "not here yet");
    }
}

#[test]
fn a_list_opened_between_pages_stays_in_place_when_the_import_ends() {
    let phone = Phone::new(1_000);
    let between = Between(&phone, Mutex::default());
    let end = phone.library.sync_over(
        Arc::new(phone.server.clone()),
        "Phone",
        DeviceKind::Android,
        CoreCancelToken::new(),
        &between,
    );
    assert_eq!(
        (end, *between.1.lock().unwrap()),
        (CoreSyncEnd::Complete, 1)
    );
    let shown = phone.browser.list().unwrap();
    let done = phone.settle(phone.browser.refresh().unwrap());
    assert_eq!(done.list.stage, CoreListStage::Complete);
    assert!(!done.replaced, "the rows moved");
    assert_eq!(done.list.generation, shown.generation);
    assert_eq!(
        phone.library.search_index_progress().unwrap().waiting,
        1_000
    );
}

/// Each page of the import comes with new Episodes at the top, and one with an Unsubscribe.
struct Changing<'a>(&'a Phone, Mutex<usize>);

impl CoreSyncListener for Changing<'_> {
    fn progressed(&self, progress: CoreSyncProgress) {
        let phone = self.0;
        if progress.step != CoreSyncStep::Catalogue {
            return;
        }
        let mut pages = self.1.lock().unwrap();
        *pages += 1;
        // The last page is the one after that, so that these are part of the same sync.
        if *pages > 2 {
            return;
        }
        phone.server.edit(|r| {
            r.later += 3;
            r.unsubscribed = *pages == 2;
            r.library += 4;
        });
        // Scrolled on in the list from before.
        let further = *pages as u64 * 600;
        phone.settle(phone.browser.want(further).unwrap());
        let all: Vec<_> = phone.server.edit(|r| r.all()).into_iter().map(id).collect();
        let list = phone.browser.list().unwrap();
        assert_eq!((list.total, list.importing), (all.len() as u64, true));
        assert_eq!(phone.block(0)[0].id, all[0]);
    }
}

#[test]
fn a_list_follows_a_server_that_changes_during_the_import() {
    let phone = Phone::new(2_000);
    phone.settle(phone.open(search("")));
    let changing = Changing(&phone, Mutex::default());
    let end = phone.library.sync_over(
        Arc::new(phone.server.clone()),
        "Phone",
        DeviceKind::Android,
        CoreCancelToken::new(),
        &changing,
    );
    assert_eq!(end, CoreSyncEnd::Complete);
    let done = phone.settle(phone.browser.refresh().unwrap());
    assert_eq!(done.list.stage, CoreListStage::Complete);
    let expected = phone.server.edit(|r| r.all());
    assert_eq!((done.list.total, expected.len()), (1_806, 1_806));
    let shown: Vec<_> = (0..done.list.total)
        .step_by(64)
        .flat_map(|row| phone.block(row))
        .map(|row| row.id)
        .collect();
    assert_eq!(shown, expected.into_iter().map(id).collect::<Vec<_>>());
}

#[test]
fn typing_ahead_of_a_slow_server_shows_only_the_last_search() {
    let phone = Phone::new(100);
    phone.server.edit(|r| r.held = Some("p".into()));
    let first = phone.open(search("p")).requests.remove(0);
    thread::scope(|s| {
        let slow = s.spawn(|| phone.browser.load(first.clone()).unwrap());
        phone.server.wait_for_reads(1);
        // The server still works on "p". Neither edits nor the next search wait for it.
        phone.star(3, true);
        let second = phone.open(search("po"));
        // The first caller is free although its answer never came.
        let abandoned = slow.join().unwrap();
        let shown = phone.settle(second);
        assert_eq!(shown.list.total, 100);
        assert!(shown.blocks[0].rows[3].starred);
        let late = phone.browser.apply(abandoned, 0).unwrap();
        assert_eq!(late.change, CoreListChange::Stale);
        assert_eq!(late.list, shown.list);
        phone.server.edit(|r| r.held = None);
    });
}

#[test]
fn answers_in_the_wrong_order_change_nothing_and_count_once() {
    let phone = Phone::new(1_000);
    let old = phone.open(search("a")).requests.remove(0);
    let old = phone.browser.load(old).unwrap();
    let new = phone.open(search("ab")).requests.remove(0);
    let new = phone.browser.load(new).unwrap();
    let shown = phone.browser.apply(new.clone(), 0).unwrap();
    assert_eq!(shown.change, CoreListChange::Replaced);
    for late in [old, new] {
        let update = phone.browser.apply(late, 0).unwrap();
        assert_eq!(update.change, CoreListChange::Stale);
        assert_eq!(update.list, shown.list);
        assert!(update.blocks.is_empty() && update.requests.is_empty());
    }

    // Pages of one list fit in any order.
    let near = phone.browser.want(200).unwrap().requests.remove(0);
    let far = phone.browser.want(800).unwrap().requests.remove(0);
    assert!(phone.browser.want(210).unwrap().requests.is_empty());
    let (near, far) = (
        phone.browser.load(near).unwrap(),
        phone.browser.load(far).unwrap(),
    );
    assert_eq!(phone.browser.apply(far, 0).unwrap().blocks[0].offset, 768);
    assert_eq!(phone.browser.apply(near, 0).unwrap().blocks[0].offset, 192);
}

#[test]
fn a_page_of_a_changed_list_is_not_mixed_into_the_old_rows() {
    let phone = Phone::new(1_000);
    let shown = phone.settle(phone.open(search("")));
    let ask = phone.browser.want(500).unwrap().requests.remove(0);
    phone
        .server
        .edit(|r| (r.episodes, r.library) = (999, 1_001));
    let moved = phone.answer(&ask);
    assert_eq!(moved.change, CoreListChange::Kept);
    assert!(moved.blocks.is_empty());
    assert_eq!(moved.requests.len(), 1);
    let read = phone.browser.select(shown.list.generation, range(600, 610));
    let Ok(CoreSelection::Read { request }) = read else {
        panic!("rows that aren't here were resolved")
    };
    let unsafe_edit = phone.answer(&request);
    assert_eq!(unsafe_edit.selection, None);
    let next = phone.settle(unsafe_edit);
    assert!(next.replaced);
    assert_eq!(next.list.total, 999);
    assert!(matches!(
        phone.browser.select(shown.list.generation, range(0, 1)),
        Ok(CoreSelection::Changed)
    ));
}

#[test]
fn a_selection_reads_the_rows_it_lacks() {
    let phone = Phone::new(1_000);
    let generation = phone.settle(phone.open(search(""))).list.generation;
    let Ok(CoreSelection::Ready { episode_ids }) = phone.browser.select(generation, range(3, 5))
    else {
        panic!("rows in hand need no read")
    };
    assert_eq!(episode_ids, [id(3), id(4)]);
    let Ok(CoreSelection::Read { request }) = phone.browser.select(generation, range(190, 700))
    else {
        panic!("rows elsewhere need a read")
    };
    let ids = phone.answer(&request).selection.unwrap();
    assert_eq!(ids, (190..700).map(id).collect::<Vec<_>>());
    assert!(matches!(
        phone.browser.select(generation, range(5, 1_001)),
        Ok(CoreSelection::Changed)
    ));
}

#[test]
fn failures_keep_the_list_and_can_be_retried() {
    let phone = Phone::new(1_000);
    phone
        .server
        .edit(|r| r.fail = Some(|| SyncError::Network("down".into())));
    let failed = phone.settle(phone.open(search("")));
    assert!(matches!(
        failed.failure,
        Some(CoreReadFailure::Offline { .. })
    ));
    assert_eq!(failed.list.stage, CoreListStage::Empty);
    assert!(!failed.list.waiting);
    phone.server.edit(|r| r.fail = None);
    let shown = phone.settle(phone.browser.refresh().unwrap());
    assert_eq!(shown.list.stage, CoreListStage::Server);

    phone
        .server
        .edit(|r| r.fail = Some(|| SyncError::Unauthorized));
    let failed = phone.settle(phone.browser.want(500).unwrap());
    assert_eq!(failed.failure, Some(CoreReadFailure::PairingRequired));
    assert_eq!(failed.list, shown.list);
    let failed = phone.settle(phone.browser.refresh().unwrap());
    assert_eq!(failed.failure, Some(CoreReadFailure::PairingRequired));
    assert_eq!(failed.list, shown.list);
    phone
        .server
        .edit(|r| r.fail = Some(|| SyncError::HttpStatus(503)));
    let failed = phone.settle(phone.browser.want(500).unwrap());
    assert_eq!(
        failed.failure,
        Some(CoreReadFailure::Refused { status: 503 })
    );
    phone.server.edit(|r| r.fail = None);
    assert_eq!(phone.block(500)[0].id, id(448));

    // This Device's part of the Library, if the host asks for it.
    let part = phone
        .browser
        .open(search(""), 0, CoreListSource::Device)
        .unwrap();
    let part = phone.settle(part);
    assert_eq!(part.list.stage, CoreListStage::Complete);
    assert_eq!((part.list.total, part.list.importing), (0, true));
}

#[test]
fn an_edit_shows_on_rows_read_before_it_and_only_its_own_fact() {
    let phone = Phone::new(1_000);
    for i in [0, 1, 640] {
        phone.server.knows(i, true, i == 1);
    }
    phone.settle(phone.open(search("")));
    let ask = phone.browser.want(640).unwrap().requests.remove(0);
    let late = phone.browser.load(ask).unwrap();
    phone.star(640, true);
    phone.star(1, false);
    let rows = &phone.browser.apply(late, 0).unwrap().blocks[0].rows;
    assert_eq!((rows[0].played, rows[0].starred), (true, true));
    let facts = |i: usize| {
        let row = &phone.block(0)[i];
        (row.played, row.starred)
    };
    assert_eq!((facts(0), facts(1)), ((true, false), (true, false)));

    // From the first merge this Device decides, also about changes made elsewhere since.
    phone.sync();
    phone.server.knows(1, false, true);
    assert_eq!((facts(0), facts(1)), ((true, false), (true, false)));
    phone.star(0, true);
    assert_eq!(facts(0), (true, true));
}

#[test]
fn an_order_read_before_an_edit_is_read_again() {
    let phone = Phone::new(300);
    phone.sync();
    let shown = phone.settle(phone.open(unplayed()));
    assert_eq!(shown.list.total, 300);
    phone.star(9, true);
    let ask = phone.browser.refresh().unwrap().requests.remove(0);
    let before = phone.browser.load(ask).unwrap();
    phone.play(3);
    let update = phone.browser.apply(before, 0).unwrap();
    assert_eq!(update.change, CoreListChange::Kept);
    let done = phone.settle(update);
    assert!(done.replaced);
    assert_eq!(done.list.total, 299);
    assert_eq!(done.blocks[0].rows[3].id, id(4));
    assert!(phone.browser.refresh().unwrap().requests.is_empty());
}

#[test]
fn neither_side_waits_for_the_others_lock() {
    let phone = Phone::new(500);
    phone.sync();
    // As a page of an import does while it is saved.
    let writing = phone.library.db.lock().unwrap();
    let shown = phone.settle(phone.open(search("")));
    assert_eq!(shown.list.total, 500);
    assert_eq!(phone.block(300).len(), 64);
    assert_eq!(phone.library.search_index_progress().unwrap().episodes, 500);
    drop(writing);

    phone.server.edit(|r| r.held = Some("x".into()));
    let ask = phone
        .browser
        .open(search("x"), 0, CoreListSource::Server)
        .unwrap()
        .requests
        .remove(0);
    thread::scope(|s| {
        let load = s.spawn(|| phone.browser.load(ask.clone()).unwrap());
        phone.server.wait_for_reads(1);
        assert!(phone.library.db.try_lock().is_ok());
        assert!(phone.browser.inner.try_lock().is_ok());
        let start = Instant::now();
        ask.cancel();
        let answer = load.join().unwrap();
        assert!(start.elapsed() < Duration::from_secs(2));
        let update = phone.browser.apply(answer, 0).unwrap();
        assert_eq!(update.change, CoreListChange::Stale);
        assert!(!update.list.waiting);
        phone.server.edit(|r| r.held = None);
    });
}

#[test]
fn scrolling_past_or_dropping_a_page_lets_it_be_asked_for_again() {
    let phone = Phone::new(1_000);
    phone.settle(phone.open(search("")));
    let ask = phone.browser.want(400).unwrap().requests.remove(0);
    assert!(phone.browser.want(470).unwrap().requests.is_empty());
    phone.browser.unwant(400);
    assert!(!ask.is_cancelled(), "row 470 needs the same page");
    phone.browser.unwant(470);
    assert!(ask.is_cancelled());
    let reads = phone.server.reads();
    assert_eq!(phone.answer(&ask).change, CoreListChange::Stale);
    assert_eq!(phone.server.reads(), reads, "a cancelled page was read");

    // A host that cancels and never comes back with the answer isn't waited for.
    phone.browser.refresh().unwrap().requests[0].cancel();
    assert!(!phone.browser.list().unwrap().waiting);
    assert_eq!(phone.browser.refresh().unwrap().requests.len(), 1);
    drop(phone.browser.want(400).unwrap());
    assert_eq!(phone.block(400)[0].id, id(384));
    phone.browser.want(800).unwrap();
    phone.browser.cancel_all();
    assert_eq!(phone.block(800)[0].id, id(768));
}

/// Filled directly: importing this many through the server would only be slower.
fn large(pending: bool) -> Phone {
    let phone = Phone::new(10);
    phone.sync();
    let sql = format!(
        "INSERT INTO sync_meta(key,value) SELECT 'deferSearch','1' WHERE {pending};
         WITH RECURSIVE n(i) AS (SELECT 10 UNION ALL SELECT i+1 FROM n WHERE i < 21999)
         INSERT INTO episode (id, subscription_id, guid, title, title_folded, description,
             description_folded, published, audio_url)
         SELECT printf('ep-%05d', i), 'pod', i, 'Episode '||i, 'episode '||i, '',
             CASE WHEN i % 4000 = 3999 THEN 'marmalade' ELSE '' END, 1000000 - i, 'https://a.test'
         FROM n;
         DELETE FROM sync_meta WHERE key='deferSearch';"
    );
    let db = phone.library.db.lock().unwrap();
    db.connection().execute_batch(&sql).unwrap();
    drop(db);
    phone.library.changed();
    phone
}

#[test]
fn a_large_library_shows_its_first_rows_before_its_order() {
    let phone = large(false);
    let top = phone.open(search("")).requests.remove(0);
    assert!(!top.uses_network());
    let mut preview = phone.answer(&top);
    assert_eq!(preview.list.stage, CoreListStage::Preview);
    assert_eq!((preview.list.total, preview.blocks.len()), (22_000, 1));
    let scrolled = phone.block(9_000);
    assert_eq!(scrolled[0].id, id(8_960));
    assert!(matches!(
        phone
            .browser
            .select(preview.list.generation, range(500, 600)),
        Ok(CoreSelection::NotReady)
    ));
    let done = phone.answer(&preview.requests.remove(0));
    assert_eq!(done.list.stage, CoreListStage::Complete);
    assert_eq!(done.change, CoreListChange::Kept);
    assert_eq!(done.list.generation, preview.list.generation);

    // The matches so far, then all of them, in the same places.
    let top = phone.open(search("episode")).requests.remove(0);
    let mut some = phone.answer(&top);
    assert!(some.list.search_preview && some.list.waiting);
    assert_eq!(some.list.total, PAGE_SIZE as u64);
    let all = phone.answer(&some.requests.remove(0));
    assert_eq!(all.change, CoreListChange::Kept);
    assert_eq!((all.list.total, all.list.search_preview), (22_000, false));
    assert_eq!(phone.server.reads(), 0);
}

#[test]
fn the_server_helps_only_while_this_device_is_still_searching() {
    let phone = large(true);
    // The server's Library is this one, and nothing here waits to be sent.
    let library = phone
        .library
        .get_meta("libraryCursor".into())
        .unwrap()
        .unwrap();
    phone
        .server
        .edit(|r| (r.episodes, r.library) = (5, library.parse().unwrap()));
    let top = phone.open(search("zzzz")).requests.remove(0);
    let update = phone.answer(&top);
    assert_eq!(update.requests.len(), 2, "its own search, and the server's");
    let assist = update.requests.iter().find(|r| r.uses_network()).unwrap();
    let order = update.requests.iter().find(|r| !r.uses_network()).unwrap();
    let helped = phone.answer(assist);
    assert_eq!(helped.change, CoreListChange::Replaced);
    assert_eq!((helped.list.total, helped.list.search_preview), (5, true));
    // This Device's own answer decides.
    let done = phone.answer(order);
    assert_eq!(done.change, CoreListChange::Replaced);
    assert_eq!(
        (done.list.stage, done.list.total),
        (CoreListStage::Complete, 0)
    );

    // An edit waiting to be sent rules the server out.
    phone.star(1, true);
    let top = phone.open(search("zzzy")).requests.remove(0);
    let update = phone.answer(&top);
    assert!(update.requests.iter().all(|r| !r.uses_network()));
}

struct Steps {
    seen: Mutex<Vec<u64>>,
    stop_after: usize,
    cancel: Arc<CoreCancelToken>,
    library: Weak<CoreLibrary>,
}

impl CoreSearchIndexListener for Arc<Steps> {
    fn progressed(&self, progress: CoreSearchIndexProgress) {
        let library = self.library.upgrade().unwrap();
        assert!(library.db.try_lock().is_ok(), "called with a lock held");
        let mut seen = self.seen.lock().unwrap();
        seen.push(progress.waiting);
        if seen.len() == self.stop_after {
            self.cancel.cancel();
        }
    }
}

#[test]
fn indexing_reports_progress_stops_and_resumes() {
    let phone = Phone::new(500);
    phone
        .library
        .set_meta("deferSearch".into(), "1".into())
        .unwrap();
    phone.sync();
    phone.library.delete_meta("deferSearch".into()).unwrap();
    let start = phone.library.search_index_progress().unwrap();
    assert_eq!((start.episodes, start.waiting), (500, 500));
    assert!(start.catalogue_complete);
    let run = |stop_after| {
        let steps = Arc::new(Steps {
            seen: Mutex::default(),
            stop_after,
            cancel: CoreCancelToken::new(),
            library: Arc::downgrade(&phone.library),
        });
        let end = phone
            .library
            .index_search(steps.cancel.clone(), Box::new(steps.clone()))
            .unwrap();
        (end.waiting, steps.seen.lock().unwrap().clone())
    };
    assert_eq!(run(2), (372, vec![436, 372]));
    let find = || phone.settle(phone.open(search("episode 499"))).list.total;
    assert_eq!(find(), 1, "found before it was indexed");
    let (left, seen) = run(0);
    assert_eq!((left, seen.len(), seen.last()), (0, 6, Some(&0)));
    assert_eq!(find(), 1);
    assert_eq!(run(0), (0, vec![]));
}

#[test]
fn a_playlist_shows_before_its_episodes_are_here() {
    let phone = Phone::new(300);
    for i in [7, 2] {
        phone.change(json!({ "_tag": "AddEntry", "playlistId": "default",
            "episodeId": id(i), "placement": "last" }));
    }
    phone.change(json!({ "_tag": "AddEntry", "playlistId": "default",
        "episodeId": "gone", "placement": "last" }));
    phone.star(2, true);
    let list = CoreEpisodeList::Playlist {
        playlist_id: "default".into(),
        search: None,
    };
    let shown = phone.settle(phone.open(list));
    assert_eq!(shown.list.stage, CoreListStage::Entries);
    let rows = &shown.blocks[0].rows;
    let titles: Vec<_> = rows.iter().map(|r| r.title.as_str()).collect();
    assert_eq!(titles, ["Episode 7", "Episode 2", ""]);
    assert!(rows[1].starred && rows[0].entry_position.is_some());
    let picked = phone.browser.select(shown.list.generation, range(1, 2));
    assert!(matches!(picked, Ok(CoreSelection::Ready { episode_ids }) if episode_ids == [id(2)]));
}

#[test]
fn a_retained_podcast_lists_what_is_here_without_the_server() {
    let phone = Phone::new(300);
    let list = |retained| {
        let subscription_id = "pod".to_owned();
        if retained {
            CoreEpisodeList::RetainedPodcast { subscription_id }
        } else {
            CoreEpisodeList::Podcast {
                subscription_id,
                search: String::new(),
            }
        }
    };
    // Whatever the source: during the first import too, with nothing here yet.
    for source in [
        CoreListSource::Automatic,
        CoreListSource::Server,
        CoreListSource::Device,
    ] {
        let opened = phone.browser.open(list(true), 0, source).unwrap();
        assert!(opened.requests.iter().all(|r| !r.uses_network()));
        let shown = phone.settle(opened);
        assert_eq!(
            (shown.list.stage, shown.list.total, shown.list.importing),
            (CoreListStage::Complete, 0, true)
        );
    }

    phone.sync();
    phone.star(7, true);
    phone
        .library
        .unsubscribe_standalone_feed("pod".into())
        .unwrap();
    let shown = phone.settle(phone.open(list(false)));
    assert_eq!(shown.list.total, 1, "Unsubscribe took the rest out");
    let shown = phone.settle(phone.open(list(true)));
    assert_eq!(
        (shown.list.stage, shown.list.total),
        (CoreListStage::Complete, 300)
    );
    let rows = &shown.blocks[0].rows;
    assert!(
        rows.iter()
            .map(|r| &r.id)
            .eq(&(0..64).map(id).collect::<Vec<_>>())
    );
    assert!(rows[7].starred && !rows[6].starred);
    let picked = phone.browser.select(shown.list.generation, range(298, 300));
    assert!(
        matches!(picked, Ok(CoreSelection::Ready { episode_ids }) if episode_ids == [id(298), id(299)])
    );
    assert_eq!(phone.server.reads(), 0);
}

/// What a car does: it never sends the requests that ask the server.
#[test]
fn entries_that_are_not_here_have_ids_without_the_server() {
    let phone = Phone::new(300);
    for i in [7, 2] {
        phone.change(json!({ "_tag": "AddEntry", "playlistId": "default",
            "episodeId": id(i), "placement": "last" }));
    }
    let list = CoreEpisodeList::Playlist {
        playlist_id: "default".into(),
        search: None,
    };
    let opened = phone.browser.open(list, 0, CoreListSource::Device).unwrap();
    assert!(!opened.requests[0].uses_network());
    let shown = phone.answer(&opened.requests[0]);
    assert_eq!(shown.list.stage, CoreListStage::Entries);
    assert!(shown.requests.iter().all(|r| r.uses_network()));
    let picked = phone.browser.select(shown.list.generation, range(0, 2));
    assert!(
        matches!(picked, Ok(CoreSelection::Ready { episode_ids }) if episode_ids == [id(7), id(2)])
    );
    assert_eq!(phone.server.reads(), 0);
}

/// Everything at once, as a list of `total` rows gives it.
fn start(phone: &Phone, list: CoreEpisodeList, limit: u64) -> Option<CoreListStart> {
    let token = CoreCancelToken::new();
    phone.library.list_start(list, limit, token).unwrap()
}

#[test]
fn a_list_starts_as_its_complete_order_does() {
    let phone = large(false);
    for list in [search(""), unplayed(), search("marmalade")] {
        let shown = phone.settle(phone.open(list.clone()));
        let all = CoreRowRange {
            start: 0,
            end: shown.list.total,
        };
        let Ok(CoreSelection::Ready { episode_ids }) =
            phone.browser.select(shown.list.generation, vec![all])
        else {
            panic!("no order")
        };
        for limit in [0, 3, 200] {
            let start = start(&phone, list.clone(), limit).unwrap();
            assert_eq!(start.total, shown.list.total);
            assert_eq!(
                start.episode_ids,
                episode_ids[..episode_ids.len().min(limit as usize)]
            );
        }
        // The browser still has its list.
        let kept = phone.browser.list().unwrap();
        assert_eq!(kept.generation, shown.list.generation);
    }
    // Too many matches, and lists that aren't a View.
    assert!(start(&phone, search("episode"), 200).is_none());
    let history = CoreEpisodeList::History {
        playlist_id: "default".into(),
    };
    assert!(start(&phone, history, 200).is_none());
    let stopped = CoreCancelToken::new();
    stopped.cancel();
    assert!(
        phone
            .library
            .list_start(search(""), 1, stopped)
            .unwrap()
            .is_none()
    );
}

#[test]
fn long_reads_share_a_connection_that_sees_every_commit_and_holds_no_lock() {
    let phone = large(false);
    let total = || start(&phone, unplayed(), 10).unwrap().total;
    assert_eq!(phone.library.readers.count(), 0);
    let before = total();
    for n in 1..4 {
        phone.play(n as usize);
        assert_eq!(total(), before - n);
        // The log could not begin again while a reader is in it.
        let (busy, left): (i64, i64) = {
            let db = phone.library.db.lock().unwrap();
            let sql = "PRAGMA wal_checkpoint(TRUNCATE)";
            db.connection()
                .query_row(sql, [], |r| Ok((r.get(0)?, r.get(1)?)))
                .unwrap()
        };
        assert_eq!((busy, left), (0, 0));
    }
    assert_eq!(phone.library.readers.count(), 1);

    // Reads at the same time don't wait for each other, and only one connection stays.
    thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| assert_eq!(total(), before - 3));
        }
    });
    assert_eq!(phone.library.readers.count(), 1);

    // A read that fails takes its connection with it.
    let failed = phone.library.long_read(&Cancel::default(), |db| {
        db.connection().execute_batch("SELECT * FROM nothing")?;
        Ok(())
    });
    assert!(failed.unwrap().unwrap().is_err());
    assert_eq!(phone.library.readers.count(), 0);
}

#[test]
fn stopping_a_read_never_stops_the_next_one() {
    let phone = large(false);
    let endless =
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n) SELECT count(*) FROM n";
    for turn in 0..40 {
        let cancel = Cancel::default();
        thread::scope(|s| {
            let read = s.spawn(|| {
                phone.library.long_read(&cancel, |db| {
                    Ok(db
                        .connection()
                        .query_row(endless, [], |r| r.get::<_, i64>(0))?)
                })
            });
            // Also before its first statement, which an interrupt alone would miss.
            thread::sleep(Duration::from_millis(turn % 4));
            cancel.stop();
            assert!(read.join().unwrap().unwrap().is_none());
        });
        // Late, and more than once.
        let after = phone.library.long_read(&Cancel::default(), |db| {
            cancel.stop();
            db.catalogue_size()
        });
        assert_eq!(after.unwrap().unwrap().unwrap(), 22_000);
        assert_eq!(phone.library.readers.count(), 1);
    }
}

#[test]
fn a_library_has_one_browser_and_closing_it_ends_both() {
    let secrets = || Box::new(NoSecrets);
    let library = CoreLibrary::open_in_memory(secrets()).unwrap();
    let first = library.clone().browser(None).unwrap();
    assert!(Arc::ptr_eq(&first, &library.clone().browser(None).unwrap()));
    assert!(first.open(search(""), 0, CoreListSource::Server).is_err());
    let ask = first
        .open(search(""), 0, CoreListSource::Automatic)
        .unwrap()
        .requests
        .remove(0);
    let insecure = CoreBrowserServer {
        origin: "http://podlist.test".into(),
        ..server_config()
    };
    assert!(library.clone().browser(Some(insecure)).is_err());
    assert!(
        !ask.is_cancelled(),
        "a mistyped address ended the open list"
    );

    let second = library.clone().browser(Some(server_config())).unwrap();
    assert!(ask.is_cancelled());
    assert!(first.refresh().is_err());
    // Its numbers mean something else here.
    let foreign = second.load(ask).unwrap();
    assert_eq!(
        second.apply(foreign, 0).unwrap().change,
        CoreListChange::Stale
    );
    drop(library);
    assert!(second.refresh().is_err());
}
