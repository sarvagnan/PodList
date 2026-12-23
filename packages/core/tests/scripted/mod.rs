//! A server without the network that follows a script: its catalogue and State change at chosen
//! points of a first sync, and the sync can be stopped, killed or cut off right after.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use podlist_core::domain::reducer::apply_operations;
use podlist_core::domain::types::{Operation, State};
use podlist_core::storage::LocalDatabase;
use podlist_core::sync::{ImportStep, SyncClient, SyncError, SyncTransport};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::thread::ThreadId;
use std::time::Duration;

pub const PAGE: usize = 500;

/// What the server has, with the rows its log is about. It answers as the real one does: a page has
/// its Episodes in the order of their ids, and Podcasts that none of its entries is about apart.
#[derive(Default, Clone)]
pub struct Catalogue {
    /// Podcasts and Episodes by sequence. A change moves its row to the end.
    pub log: BTreeMap<i64, String>,
    places: BTreeMap<String, i64>,
    next: i64,
    pub podcasts: BTreeMap<String, Value>,
    pub episodes: BTreeMap<String, Value>,
    pub state: State,
    pub operations: Vec<Operation>,
    /// Where each catalogue page that was asked for starts.
    pub asked: Vec<i64>,
}

impl Catalogue {
    fn entry(&mut self, id: &str) {
        self.next += 1;
        if let Some(old) = self.places.insert(id.into(), self.next) {
            self.log.remove(&old);
        }
        self.log.insert(self.next, id.into());
    }

    pub fn put_podcast(&mut self, podcast: Value) {
        let id = podcast["id"].as_str().unwrap().to_owned();
        self.entry(&id);
        self.podcasts.insert(id, podcast);
    }

    pub fn put_episode(&mut self, episode: Value) {
        let id = episode["id"].as_str().unwrap().to_owned();
        self.entry(&id);
        self.episodes.insert(id, episode);
        // The server's own key. A script that breaks it tests nothing.
        debug_assert!(self.podcasts.contains_key(self.podcast_of_last()));
    }

    fn podcast_of_last(&self) -> &str {
        let id = self.log.last_key_value().unwrap().1;
        self.episodes[id]["subscriptionId"].as_str().unwrap()
    }

    /// Changes some fields of an Episode or a Podcast.
    pub fn change(&mut self, id: &str, fields: Value) {
        let rows = match self.episodes.contains_key(id) {
            true => &mut self.episodes,
            false => &mut self.podcasts,
        };
        let row = rows.get_mut(id).unwrap().as_object_mut().unwrap();
        row.extend(fields.as_object().unwrap().clone());
        self.entry(id);
    }

    /// An edit from another Device.
    pub fn edit(&mut self, change: Value) {
        let n = self.operations.len();
        let operation = json!({ "id": format!("other-{n}"), "deviceId": "other", "sequence": n,
            "recordedAt": 1_800_000_000_000_i64 + n as i64, "change": change });
        self.accept(vec![serde_json::from_value(operation).unwrap()]);
    }

    fn accept(&mut self, operations: Vec<Operation>) {
        for operation in operations {
            if self.operations.iter().all(|known| known.id != operation.id) {
                let one = std::slice::from_ref(&operation);
                self.state = apply_operations(&self.state, one, None).state;
                self.operations.push(operation);
            }
        }
    }

    pub fn last(&self) -> i64 {
        self.log.last_key_value().map_or(0, |(seq, _)| *seq)
    }

    fn page(&mut self, since: i64) -> Value {
        self.asked.push(since);
        let page: Vec<_> = self.log.range(since + 1..).take(PAGE).collect();
        let cursor = page.last().map_or(since, |(seq, _)| **seq);
        let more = self.log.range(cursor + 1..).next().is_some();
        let mut ids: Vec<&String> = page.iter().map(|(_, id)| *id).collect();
        ids.sort_unstable();
        let mut podcasts = BTreeMap::new();
        let mut needed = BTreeMap::new();
        let mut episodes = Vec::new();
        for id in ids {
            match self.episodes.get(id) {
                Some(episode) => {
                    let podcast = episode["subscriptionId"].as_str().unwrap();
                    needed.insert(podcast, &self.podcasts[podcast]);
                    episodes.push(episode);
                }
                None => _ = podcasts.insert(id.as_str(), &self.podcasts[id]),
            }
        }
        needed.retain(|id, _| !podcasts.contains_key(id));
        json!({ "cursor": cursor, "more": more, "episodes": episodes,
            "subscriptions": podcasts.into_values().collect::<Vec<_>>(),
            "referencedSubscriptions": needed.into_values().collect::<Vec<_>>() })
    }

    fn pull(&self, since: usize) -> Value {
        // Cursor 1 is a State without edits.
        let later = since.checked_sub(1).and_then(|n| self.operations.get(n..));
        json!({ "cursor": self.operations.len() + 1, "snapshot": (since == 0).then_some(&self.state),
            "operations": later.unwrap_or_default() })
    }
}

/// Where in a sync something happens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum When {
    /// After the server made the first page that starts here or later, and before the Device has it.
    After(usize),
    /// Before the server makes it.
    Before(usize),
    /// After the last page is saved, while the indexes are being made.
    Building,
}

/// What becomes of the sync then.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum End {
    GoesOn,
    Stopped,
    /// The process, with what is on disk at that moment.
    Killed,
    /// No request is answered any more.
    Lost,
}

type Event<'a> = Box<dyn FnOnce(&Server, &Path) + Send + 'a>;

struct Step<'a> {
    when: When,
    event: Event<'a>,
    end: End,
}

#[derive(Default)]
pub struct Server(pub Mutex<Catalogue>);

impl Server {
    pub fn lock(&self) -> MutexGuard<'_, Catalogue> {
        self.0.lock().unwrap()
    }

    fn answer(&self, path: &str, body: Option<&str>) -> Value {
        let since = |route| path.strip_prefix(route).map(|n| n.parse().unwrap());
        if let Some(since) = since("/api/library/changes?since=") {
            return self.lock().page(since);
        }
        if let Some(since) = since("/api/sync/pull?since=") {
            return self.lock().pull(since as usize);
        }
        let body = || serde_json::from_str::<Value>(body.unwrap()).unwrap();
        match path {
            "/api/devices" => body(),
            "/api/health" => json!({ "status": "ok", "protocolVersion": 12 }),
            "/api/sync/push" => {
                let sent = serde_json::from_value(body()["operations"].take()).unwrap();
                let mut catalogue = self.lock();
                catalogue.accept(sent);
                json!({ "cursor": catalogue.operations.len() + 1, "accepted": 1 })
            }
            _ => panic!("{path}"),
        }
    }
}

impl SyncTransport for &Server {
    fn request(&self, _: &str, path: &str, body: Option<&str>) -> Result<String, SyncError> {
        Ok(self.answer(path, body).to_string())
    }
}

/// One sync that follows a script.
pub struct Scripted<'a> {
    pub server: &'a Server,
    library: PathBuf,
    steps: Mutex<Vec<Step<'a>>>,
    /// Where the Library is copied when the process is killed.
    copy: Mutex<Option<PathBuf>>,
    stopped: AtomicBool,
    lost: AtomicBool,
    /// Where pages end that said there is nothing after them. Some may have been asked for too far on.
    ends: Mutex<Vec<String>>,
    /// The one that imports. Others ask for pages.
    importer: ThreadId,
}

impl<'a> Scripted<'a> {
    pub fn new(server: &'a Server, library: &Path) -> Self {
        Self {
            server,
            library: library.to_owned(),
            steps: Mutex::default(),
            copy: Mutex::default(),
            stopped: AtomicBool::new(false),
            lost: AtomicBool::new(false),
            ends: Mutex::default(),
            importer: std::thread::current().id(),
        }
    }

    pub fn at(self, when: When, end: End, event: impl FnOnce(&Server, &Path) + Send + 'a) -> Self {
        let event = Box::new(event);
        self.steps.lock().unwrap().push(Step { when, event, end });
        self
    }

    fn run(&self, due: impl Fn(When) -> bool) {
        // Held meanwhile, so that no other request gets past what happens here.
        let mut steps = self.steps.lock().unwrap();
        while let Some(at) = steps.iter().position(|step| due(step.when)) {
            let step = steps.remove(at);
            (step.event)(self.server, &self.library);
            match step.end {
                End::GoesOn => {}
                End::Lost => self.lost.store(true, Ordering::SeqCst),
                End::Stopped => self.stopped.store(true, Ordering::SeqCst),
                End::Killed => {
                    *self.copy.lock().unwrap() = Some(copy_as_if_killed(&self.library));
                    self.stopped.store(true, Ordering::SeqCst);
                }
            }
        }
    }

    fn gone(&self) -> Result<(), SyncError> {
        if self.stopped.load(Ordering::SeqCst) {
            return Err(SyncError::InvalidResponse("Stopped".into()));
        }
        match self.lost.load(Ordering::SeqCst) {
            true => Err(SyncError::Network("Connection reset".into())),
            false => Ok(()),
        }
    }

    /// Everything in the script has happened. The Library to go on with.
    pub fn finish(self) -> PathBuf {
        let left: Vec<_> = self.steps.lock().unwrap().iter().map(|s| s.when).collect();
        assert!(left.is_empty(), "never happened: {left:?}");
        self.copy.into_inner().unwrap().unwrap_or(self.library)
    }
}

impl SyncTransport for &Scripted<'_> {
    fn request(&self, _: &str, path: &str, body: Option<&str>) -> Result<String, SyncError> {
        self.gone()?;
        let since = path.strip_prefix("/api/library/changes?since=");
        let since: Option<usize> = since.map(|n| n.parse().unwrap());
        if let Some(since) = since {
            // Let later requests overtake this one now and then.
            std::thread::sleep(Duration::from_micros((since as u64 * 7919) % 3_000));
            self.run(|when| matches!(when, When::Before(at) if since >= at));
            self.gone()?;
        }
        let answer = self.server.answer(path, body);
        if let Some(since) = since {
            self.run(|when| matches!(when, When::After(at) if since >= at));
            self.gone()?;
            if answer["more"] == false {
                self.ends.lock().unwrap().push(answer["cursor"].to_string());
            }
        }
        Ok(answer.to_string())
    }

    fn stopped(&self) -> bool {
        // The importing thread asks this while it waits for the indexes, the others for each page.
        if std::thread::current().id() == self.importer {
            let ends = self.ends.lock().unwrap().clone();
            if saved_cursor(&self.library).is_some_and(|saved| ends.contains(&saved)) {
                self.run(|when| when == When::Building);
            }
        }
        self.stopped.load(Ordering::SeqCst)
    }
}

fn saved_cursor(library: &Path) -> Option<String> {
    let library = rusqlite::Connection::open(library).ok()?;
    library.busy_timeout(Duration::from_secs(5)).ok()?;
    let cursor = "SELECT value FROM sync_meta WHERE key = 'libraryCursor'";
    library.query_row(cursor, [], |r| r.get(0)).ok()
}

fn copy_as_if_killed(library: &Path) -> PathBuf {
    let copy = library.with_file_name("killed.sqlite");
    let with = |path: &Path, end| PathBuf::from(format!("{}{end}", path.display()));
    // A snapshot keeps the log from starting again while the two files are copied. Whatever is
    // written to the database meanwhile is in the log as well.
    let reader = rusqlite::Connection::open(library).unwrap();
    reader.execute_batch("BEGIN").unwrap();
    let count = "SELECT count(*) FROM sync_meta";
    reader.query_row(count, [], |_| Ok(())).unwrap();
    for end in ["", "-wal"] {
        std::fs::copy(with(library, end), with(&copy, end)).unwrap();
    }
    copy
}

/// Through a connection that also browses and edits, or one of its own, which reads further ahead.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Through {
    Shared,
    Own,
}

pub const BOTH: [Through; 2] = [Through::Shared, Through::Own];

/// A first sync, or what is left of it. How many Episodes a phone was told of.
pub fn import(
    db: &Mutex<LocalDatabase>,
    server: impl SyncTransport,
    through: Through,
) -> Result<usize, SyncError> {
    if through == Through::Own {
        let mut db = db.lock().unwrap();
        SyncClient::new(server).import(&mut db, "Mac", &mut |_| {})?;
        return Ok(db.catalogue_size().unwrap());
    }
    let mut last = 0;
    SyncClient::new(server).import_with_db_mutex(db, "Phone", &mut |step, received| {
        assert!(received >= last);
        if step == ImportStep::Catalogue {
            last = received;
        }
    })?;
    Ok(last)
}

/// A directory for one Library, removed at the end.
pub struct Home(PathBuf);

impl Home {
    pub fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("podlist-scripted-{}-{n}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    pub fn library(&self) -> PathBuf {
        self.0.join("library.sqlite")
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
