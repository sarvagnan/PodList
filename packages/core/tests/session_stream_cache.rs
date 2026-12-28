//! Streaming and prefetching through the session protocol: a seeded temporary
//! Library, the headless engine and an audio host on this machine only.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "support/commute.rs"]
mod commute;
#[path = "support/playback.rs"]
mod playback;
#[path = "support/silence.rs"]
mod silence;
#[path = "support/wait.rs"]
mod wait;

use commute::seed_queue;
use playback::{player, quit, send};
use podlist_core::domain::types::{DownloadMode, DownloadRule, Episode, Subscription};
use podlist_core::session::{Event, OpenedRustSession};
use podlist_core::storage::{DownloadFiles, FeedPollRecord, LocalDatabase};
use silence::wav;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use wait::until;

const PATIENCE: Duration = Duration::from_secs(60);

/// Serves `/<seconds>/<name>.wav`. Names with "slow" get 64 KB per second, and names
/// with "stall" no answer. "crawl" and "halt" are the same for a stream only, not for a
/// Download of the whole file.
struct Host {
    base: String,
    /// Path and first byte of every request.
    seen: Arc<Mutex<Vec<(String, usize)>>>,
    sent: Arc<Mutex<Vec<String>>>,
}

impl Host {
    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let host = Self {
            base: format!("http://{}", listener.local_addr().unwrap()),
            seen: Arc::default(),
            sent: Arc::default(),
        };
        let (seen, sent) = (host.seen.clone(), host.sent.clone());
        thread::spawn(move || {
            for stream in listener.incoming() {
                let (seen, sent) = (seen.clone(), sent.clone());
                thread::spawn(move || answer(stream.unwrap(), &seen, &sent));
            }
        });
        host
    }

    fn count(&self, name: &str) -> usize {
        let seen = self.seen.lock().unwrap();
        seen.iter().filter(|(path, _)| path.contains(name)).count()
    }

    /// Pieces of 8 KB that left for `name`.
    fn pieces(&self, name: &str) -> usize {
        let sent = self.sent.lock().unwrap();
        sent.iter().filter(|path| path.contains(name)).count()
    }

    fn starts(&self, name: &str) -> Vec<usize> {
        let seen = self.seen.lock().unwrap();
        let of = seen.iter().filter(|(path, _)| path.contains(name));
        of.map(|(_, start)| *start).collect()
    }
}

fn answer(mut stream: TcpStream, seen: &Mutex<Vec<(String, usize)>>, sent: &Mutex<Vec<String>>) {
    let mut lines = BufReader::new(stream.try_clone().unwrap());
    loop {
        let (mut path, mut range) = (String::new(), None);
        loop {
            let mut line = String::new();
            if lines.read_line(&mut line).unwrap_or(0) == 0 {
                return;
            }
            let line = line.trim_end();
            if line.is_empty() {
                break;
            }
            if path.is_empty() {
                path = line.split(' ').nth(1).unwrap().to_owned();
            } else if let Some(value) = line.to_ascii_lowercase().strip_prefix("range: bytes=") {
                let (from, to) = value.split_once('-').unwrap();
                range = Some((from.parse::<usize>().unwrap(), to.parse::<usize>().unwrap()));
            }
        }
        // A Download asks for the whole file.
        let (from, to) = range.unwrap_or((0, usize::MAX - 1));
        seen.lock().unwrap().push((path.clone(), from));
        if path.contains("stall") || range.is_some() && path.contains("halt") {
            let _ = lines.read_line(&mut String::new());
            return;
        }
        let body = wav(path.split('/').nth(1).unwrap().parse().unwrap());
        let to = (to + 1).min(body.len());
        let head = format!(
            "{}\r\nContent-Range: bytes {from}-{}/{}\r\nContent-Length: {}\r\nETag: \"{path}\"",
            range.map_or("200 OK", |_| "206 Partial Content"),
            to - 1,
            body.len(),
            to - from
        );
        if write!(stream, "HTTP/1.1 {head}\r\n\r\n").is_err() {
            return;
        }
        for piece in body[from..to].chunks(8 * 1024) {
            if path.contains("slow") || range.is_some() && path.contains("crawl") {
                thread::sleep(Duration::from_millis(125));
            }
            if stream.write_all(piece).is_err() {
                return;
            }
            sent.lock().unwrap().push(path.clone());
        }
    }
}

struct Track {
    id: &'static str,
    seconds: u32,
    position: f64,
    downloaded: bool,
}

fn track(id: &'static str, seconds: u32) -> Track {
    Track {
        id,
        seconds,
        position: 0.0,
        downloaded: false,
    }
}

struct Fixture {
    dir: PathBuf,
    host: Host,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Fixture {
    /// Playlist "q" holds `tracks`. Every one of them is on the host.
    fn new(tracks: &[Track]) -> Self {
        let dir = std::env::temp_dir().join(format!("podlist-streams-{}", uuid::Uuid::new_v4()));
        let host = Host::new();
        let base = dir.join("standalone");
        std::fs::create_dir_all(&base).unwrap();
        let mut db = LocalDatabase::open(base.join("library.sqlite")).unwrap();
        db.upsert_subscriptions(&[Subscription {
            id: "pod".into(),
            feed_url: format!("{}/feed", host.base),
            website_url: None,
            title: "Test Podcast".into(),
            author: None,
            description: None,
            artwork: None,
            subscribed_at: 0,
            unsubscribed_at: None,
            played_threshold: None,
            playback_settings: Default::default(),
        }])
        .unwrap();
        let episodes: Vec<Episode> = tracks
            .iter()
            .map(|t| episode(&host, t.id, t.id, t.seconds))
            .collect();
        db.upsert_episodes(&episodes).unwrap();
        // These count what a stream asks for. A chapter lookup would ask too.
        for e in &episodes {
            db.save_fetched_chapters(&e.id, &[], None, Some(i64::MAX), None, &e.audio_url)
                .unwrap();
        }
        seed_queue(&mut db, tracks.iter().map(|t| (t.id, t.position)));
        let files = DownloadFiles::new(base.join("downloads")).unwrap();
        for t in tracks.iter().filter(|t| t.downloaded) {
            files.write(t.id, &wav(t.seconds)).unwrap();
        }
        Self { dir, host }
    }

    /// On a connection that is reported as free to use.
    fn open(&self) -> OpenedRustSession {
        let opened = self.open_unreported();
        send(&opened, "networkCost", "", "unmetered", 0.0);
        opened
    }

    /// Before the shell knows what the connection costs.
    fn open_unreported(&self) -> OpenedRustSession {
        playback::open(&self.dir)
    }

    fn streams(&self) -> PathBuf {
        self.dir.join("standalone/streams")
    }
}

fn episode(host: &Host, id: &str, file: &str, seconds: u32) -> Episode {
    Episode {
        id: id.into(),
        subscription_id: "pod".into(),
        guid: id.into(),
        title: id.into(),
        description: String::new(),
        published: 0,
        duration: Some(f64::from(seconds)),
        audio_url: format!("{}/{seconds}/{file}.wav", host.base),
        website_url: None,
        artwork: None,
        chapters: Vec::new(),
        audio_updated_at: None,
    }
}

/// Several playback ticks.
fn ticks() {
    thread::sleep(Duration::from_millis(1200));
}

fn files_in(dir: &Path) -> usize {
    let runs = std::fs::read_dir(dir).into_iter().flatten().flatten();
    runs.map(|run| std::fs::read_dir(run.path()).into_iter().flatten().count())
        .sum()
}

#[test]
fn entry_downloads_follow_edits_and_protect_stars_and_manual_copies() {
    let fixture = Fixture::new(&[
        track("added", 1),
        track("manual", 1),
        track("played", 1),
        track("entry", 1),
    ]);
    let db = LocalDatabase::open(fixture.dir.join("standalone/library.sqlite")).unwrap();
    let files = DownloadFiles::new(fixture.dir.join("standalone/downloads")).unwrap();
    let s = fixture.open();
    send(&s, "remove", "added", "q", 0.0);
    send(&s, "played", "played", "", 1.0);
    send(&s, "download", "manual", "", 0.0);
    send(&s, "setDownloadRules", "onEntry", r#"["pod"]"#, 0.0);
    until("the Manual Download", || {
        db.get_download("manual").unwrap().is_some()
    });
    until("the existing Entry", || {
        db.get_download("entry").unwrap().is_some()
    });
    assert_eq!(fixture.host.count("/added.wav"), 0);
    send(&s, "add", "added", "q", 0.0);
    until("the new Entry's download", || {
        db.get_download("added").unwrap().is_some()
    });
    assert!(!db.get_download("added").unwrap().unwrap().manual);
    assert_eq!(fixture.host.count("/played.wav"), 0);
    send(&s, "star", "added", "", 1.0);
    send(&s, "setDownloadRule", "pod", "never", 0.0);
    until("the unstarred copy to be removed", || {
        db.get_download("entry").unwrap().is_none()
    });
    assert!(files.exists("added"));
    send(&s, "star", "added", "", 0.0);
    until("rule cleanup", || {
        db.get_download("added").unwrap().is_none()
    });
    assert!(!files.exists("added"));
    assert!(db.get_download("manual").unwrap().unwrap().manual);
    assert!(files.exists("manual"));
    assert_eq!(fixture.host.count("/manual.wav"), 1);
    quit(s);
}

#[test]
fn automatic_downloads_share_two_slots_and_honor_cancellation() {
    let fixture = Fixture::new(&[track("a-slow", 8), track("b-slow", 8), track("c-slow", 8)]);
    let db = LocalDatabase::open(fixture.dir.join("standalone/library.sqlite")).unwrap();
    let s = fixture.open();
    send(&s, "setDownloadRule", "pod", "onEntry", 0.0);
    let mut running = Vec::new();
    let mut queued = String::new();
    until("two transfers and one queued download", || {
        while let Ok(event) = s.events.try_recv() {
            if let Event::Library(l) = event {
                running.clear();
                queued.clear();
                for row in l.rows {
                    match row.download.as_str() {
                        "transferring" => running.push(row.id),
                        "queued" => queued = row.id,
                        _ => {}
                    }
                }
                if running.len() == 2 && !queued.is_empty() {
                    return true;
                }
            }
        }
        false
    });
    until("both transfers receiving audio", || {
        running.iter().all(|id| fixture.host.pieces(id) > 0)
    });
    send(&s, "removeDownload", &queued, "", 0.0);
    send(&s, "removeDownload", &running[0], "", 0.0);
    send(&s, "download", &running[1], "", 0.0);
    until("the manual transfer", || {
        db.get_download(&running[1]).unwrap().is_some()
    });
    assert!(db.get_download(&running[1]).unwrap().unwrap().manual);
    assert_eq!(fixture.host.count(&running[1]), 1);
    assert_eq!(fixture.host.count(&queued), 0);
    assert!(fixture.host.pieces(&running[0]) < fixture.host.pieces(&running[1]));
    assert_eq!(db.list_downloads().unwrap().len(), 1);
    quit(s);
}

#[test]
fn all_new_applies_this_devices_cap_on_catalogue_refresh() {
    let fixture = Fixture::new(&[track("entry", 1)]);
    let mut db = LocalDatabase::open(fixture.dir.join("standalone/library.sqlite")).unwrap();
    let mut state = db.load_state().unwrap();
    state.download_rules.push(DownloadRule {
        subscription_id: "pod".into(),
        device_id: "elsewhere".into(),
        mode: DownloadMode::AllNew,
        keep_at_most: None,
        since: Some(0),
    });
    db.save_state(&state).unwrap();
    db.save_feed_poll(&FeedPollRecord {
        subscription_id: "pod".into(),
        checked_at: Some(i64::MAX / 2),
        ..Default::default()
    })
    .unwrap();
    let s = fixture.open();
    send(&s, "setDownloadRule", "pod", "allNew", 1.0);
    until("the Entry outside the cap", || {
        db.get_download("entry").unwrap().is_some()
    });
    let since = db
        .load_state()
        .unwrap()
        .download_rules
        .into_iter()
        .find(|r| r.device_id != "elsewhere")
        .unwrap()
        .since
        .unwrap();
    let dated = |id, published| Episode {
        published,
        ..episode(&fixture.host, id, id, 1)
    };
    db.upsert_episodes(&[
        dated("old", since - 1),
        dated("fresh", since),
        dated("newest", since + 1),
    ])
    .unwrap();
    send(&s, "sync", "", "", 0.0);
    until("the latest Episode", || {
        db.get_download("newest").unwrap().is_some()
    });
    send(&s, "played", "newest", "", 1.0);
    until("the previous Episode and cleanup", || {
        db.get_download("fresh").unwrap().is_some() && db.get_download("newest").unwrap().is_none()
    });
    assert_eq!(fixture.host.count("/old.wav"), 0);
    assert_eq!(db.list_downloads().unwrap().len(), 2);
    send(&s, "removeDownload", "entry", "", 0.0);
    until("explicit removal", || {
        db.get_download("entry").unwrap().is_none()
    });
    // A new plan must repair a vanished file while respecting an explicit removal.
    let files = DownloadFiles::new(fixture.dir.join("standalone/downloads")).unwrap();
    files.remove("fresh").unwrap();
    send(&s, "sync", "", "", 0.0);
    until("replacement audio", || files.exists("fresh"));
    assert_eq!(fixture.host.count("/fresh.wav"), 2);
    assert_eq!(fixture.host.count("/entry.wav"), 1, "do not undo a removal");
    quit(s);
}

#[test]
fn failed_download_removal_keeps_the_record_and_reports_the_error() {
    let fixture = Fixture::new(&[track("kept", 1)]);
    let db = LocalDatabase::open(fixture.dir.join("standalone/library.sqlite")).unwrap();
    let files = DownloadFiles::new(fixture.dir.join("standalone/downloads")).unwrap();
    let path = files.path_for("kept");
    let s = fixture.open();
    // Fail at COMMIT, after the filesystem rename has already succeeded.
    db.connection()
        .execute_batch(
            "CREATE TABLE violation(id TEXT REFERENCES episode(id) DEFERRABLE INITIALLY DEFERRED);
         CREATE TRIGGER fail_save AFTER INSERT ON download
         BEGIN INSERT INTO violation VALUES ('absent'); END;",
        )
        .unwrap();
    let failed_save = || {
        send(&s, "download", "kept", "", 0.0);
        until("the save error", || {
            std::iter::from_fn(|| s.events.try_recv().ok()).any(
                |event| matches!(event, Event::Error { message } if message.contains("Download failed")),
            )
        });
    };
    failed_save();
    assert!(db.get_download("kept").unwrap().is_none());
    assert!(!path.exists());
    // An older Library can have audio without a row. A failed replacement
    // must leave the old file available for playback.
    files.write("kept", &wav(2)).unwrap();
    failed_save();
    assert_eq!(std::fs::read(&path).unwrap(), wav(2));
    assert!(db.get_download("kept").unwrap().is_none());
    db.connection()
        .execute_batch("DROP TRIGGER fail_save")
        .unwrap();
    send(&s, "download", "kept", "", 0.0);
    until("the Download", || {
        db.get_download("kept").unwrap().is_some()
    });
    assert_eq!(std::fs::read(&path).unwrap(), wav(1));
    let failed_removal = || {
        send(&s, "removeDownload", "kept", "", 0.0);
        until("the removal error", || {
            std::iter::from_fn(|| s.events.try_recv().ok()).any(
                |event| matches!(event, Event::Error { message } if message.contains("remove")),
            )
        });
        assert!(db.get_download("kept").unwrap().is_some());
    };
    db.connection()
        .execute_batch(
            "CREATE TRIGGER fail_delete AFTER DELETE ON download
             BEGIN INSERT INTO violation VALUES ('absent'); END;",
        )
        .unwrap();
    failed_removal();
    assert!(path.is_file());
    db.connection()
        .execute_batch("DROP TRIGGER fail_delete")
        .unwrap();
    // A directory in the way reliably fails remove_file, even when running as root.
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    failed_removal();
    std::fs::remove_dir(&path).unwrap();
    send(&s, "removeDownload", "kept", "", 0.0);
    until("the retry", || db.get_download("kept").unwrap().is_none());
    quit(s);
}

#[test]
fn the_next_entry_is_fetched_before_its_turn_and_only_once() {
    let fixture = Fixture::new(&[track("a", 20), track("b", 600)]);
    let host = &fixture.host;
    let s = fixture.open();
    send(&s, "play", "a", "q", 0.0);
    player(&s, "a to play", |p| p.id == "a" && p.playing);
    until("the prefetch", || host.count("/b.wav") >= 4);
    let playing = player(&s, "a tick", |p| p.playing);
    assert_eq!(playing.id, "a", "Fetched while a still plays");
    ticks();
    assert_eq!(host.starts("/b.wav"), [0, 1, 2, 3].map(|n| n * 512 * 1024));
    player(&s, "b to play", |p| p.id == "b" && p.playing);
    ticks();
    let starts = host.starts("/b.wav");
    assert!(
        starts[4..].iter().all(|start| *start >= 2 * 1024 * 1024),
        "{starts:?}"
    );
    assert!(files_in(&fixture.streams()) > 0);
    quit(s);
    assert!(!fixture.streams().exists(), "Deleted on quitting");
}

#[test]
fn nothing_is_fetched_early_or_when_sleep_comes_first() {
    let fixture = Fixture::new(&[track("a", 600), track("b", 30)]);
    let host = &fixture.host;
    let s = fixture.open();
    send(&s, "play", "a", "q", 0.0);
    player(&s, "a to play", |p| p.playing);
    ticks();
    assert_eq!(host.count("/b.wav"), 0, "Ten minutes to go");
    send(&s, "sleep", "", "", -1.0);
    send(&s, "seek", "", "", 500.0);
    player(&s, "the seek", |p| p.playing && p.position > 500.2);
    ticks();
    assert_eq!(host.count("/b.wav"), 0, "Sleep at the end of the Episode");
    send(&s, "sleep", "", "", 0.0);
    until("the prefetch", || host.count("/b.wav") > 0);
    quit(s);
}

#[test]
fn a_changed_queue_cancels_the_fetch_and_fetches_what_comes_next_now() {
    let fixture = Fixture::new(&[track("a", 60), track("slow", 600), track("c", 30)]);
    let host = &fixture.host;
    let s = fixture.open();
    send(&s, "play", "a", "q", 0.0);
    until("the prefetch", || host.pieces("/slow.wav") > 1);
    send(&s, "remove", "slow", "q", 0.0);
    until("the new next Entry", || host.count("/c.wav") > 0);
    ticks();
    let stopped = host.pieces("/slow.wav");
    assert!(stopped < 40, "{stopped}");
    ticks();
    assert_eq!(host.pieces("/slow.wav"), stopped);
    assert_eq!(host.count("/slow.wav"), 1);
    quit(s);
}

#[test]
fn a_changed_source_replaces_the_fetch() {
    let fixture = Fixture::new(&[track("a", 60), track("slow", 600)]);
    let host = &fixture.host;
    let s = fixture.open();
    send(&s, "play", "a", "q", 0.0);
    until("the prefetch", || host.pieces("/slow.wav") > 1);
    let mut db = LocalDatabase::open(fixture.dir.join("standalone/library.sqlite")).unwrap();
    db.upsert_episodes(&[episode(host, "slow", "moved", 30)])
        .unwrap();
    until("the new address", || host.count("/moved.wav") > 0);
    ticks();
    let stopped = host.pieces("/slow.wav");
    ticks();
    assert_eq!(host.pieces("/slow.wav"), stopped);
    quit(s);
}

/// Nothing more leaves for `name`, although a long fetch of it was under way.
fn assert_stopped(host: &Host, name: &str) {
    ticks();
    let stopped = (host.count(name), host.pieces(name));
    // The whole of it takes 32 seconds.
    assert!(stopped.1 < 200, "{stopped:?}");
    ticks();
    assert_eq!((host.count(name), host.pieces(name)), stopped);
}

#[test]
fn a_metered_connection_ends_the_fetch_but_not_playback_or_a_download() {
    let fixture = Fixture::new(&[
        track("now-slow", 120),
        track("slow", 600),
        track("kept-slow", 30),
    ]);
    let host = &fixture.host;
    let s = fixture.open();
    send(&s, "play", "now-slow", "q", 0.0);
    until("the prefetch", || host.pieces("/slow.wav") > 1);
    send(&s, "download", "kept-slow", "", 0.0);
    until("the Download", || host.pieces("/kept-slow.wav") > 1);
    let kept = fixture.dir.join("standalone/downloads");
    let kept = DownloadFiles::new(kept).unwrap();
    assert!(!kept.exists("kept-slow"), "Still on its way");

    send(&s, "networkCost", "", "metered", 0.0);
    assert_stopped(host, "/slow.wav");
    let playing = player(&s, "a tick", |p| p.playing);
    let loaded = host.pieces("/now-slow.wav");
    let later = player(&s, "playback", |p| p.position > playing.position + 1.0);
    assert_eq!((later.id.as_str(), later.playing), ("now-slow", true));
    until("more of the playing Episode", || {
        host.pieces("/now-slow.wav") > loaded
    });
    until("the whole Download", || kept.exists("kept-slow"));
    assert_eq!(host.count("/kept-slow.wav"), 1);

    let before = host.count("/slow.wav");
    send(&s, "networkCost", "", "unmetered", 0.0);
    until("the fetch to go on", || host.count("/slow.wav") > before);
    quit(s);
}

#[test]
fn turning_lookahead_off_ends_the_fetch_even_while_paused() {
    let fixture = Fixture::new(&[track("a", 60), track("slow", 600)]);
    let host = &fixture.host;
    let s = fixture.open();
    send(&s, "play", "a", "q", 0.0);
    until("the prefetch", || host.pieces("/slow.wav") > 1);
    send(&s, "toggle", "", "", 0.0);
    player(&s, "the pause", |p| !p.playing);
    // A pause alone lets it go on.
    let paused = host.pieces("/slow.wav");
    until("more of it", || host.pieces("/slow.wav") > paused + 2);
    send(&s, "lookahead", "", "", 0.0);
    assert_stopped(host, "/slow.wav");
    send(&s, "toggle", "", "", 0.0);
    player(&s, "a to go on", |p| p.id == "a" && p.playing);
    // The choice outlasts a new report of the same cost.
    send(&s, "networkCost", "", "unmetered", 0.0);
    assert_stopped(host, "/slow.wav");
    // Choosing the Episode is not lookahead.
    send(&s, "play", "slow", "q", 0.0);
    player(&s, "slow to play", |p| p.id == "slow" && p.playing);
    // Back on a, lookahead starts again once it is allowed.
    send(&s, "play", "a", "q", 0.0);
    player(&s, "a to play", |p| p.id == "a" && p.playing);
    ticks();
    let before = host.count("/slow.wav");
    send(&s, "lookahead", "", "", 1.0);
    until("the fetch", || host.count("/slow.wav") > before);
    quit(s);
}

#[test]
fn an_opt_out_holds_after_a_relaunch() {
    let fixture = Fixture::new(&[track("a", 60), track("slow", 600)]);
    let host = &fixture.host;
    for relaunched in [false, true] {
        // In the order in which the shell sends them.
        let s = fixture.open_unreported();
        send(&s, "lookahead", "", "", 0.0);
        send(&s, "networkCost", "", "unmetered", 0.0);
        if relaunched {
            send(&s, "toggle", "", "", 0.0);
        } else {
            send(&s, "play", "a", "q", 0.0);
        }
        player(&s, "a to play", |p| p.id == "a" && p.playing);
        for cost in ["metered", "unmetered"] {
            send(&s, "networkCost", "", cost, 0.0);
            ticks();
        }
        assert_eq!(host.count("/slow.wav"), 0, "relaunched: {relaunched}");
        player(&s, "playback", |p| p.id == "a" && p.playing);
        quit(s);
    }
}

#[test]
fn an_unknown_cost_counts_as_metered() {
    let fixture = Fixture::new(&[track("a", 60), track("slow", 600)]);
    let host = &fixture.host;
    let s = fixture.open_unreported();
    send(&s, "play", "a", "q", 0.0);
    player(&s, "a to play", |p| p.playing);
    ticks();
    assert_eq!(host.count("/slow.wav"), 0, "Nothing reported yet");
    send(&s, "networkCost", "", "unmetered", 0.0);
    until("the prefetch", || host.pieces("/slow.wav") > 1);
    send(&s, "networkCost", "", "unknown", 0.0);
    assert_stopped(host, "/slow.wav");
    player(&s, "playback", |p| p.id == "a" && p.playing);
    quit(s);
}

#[test]
fn leaving_the_library_ends_its_requests_and_deletes_its_audio() {
    let fixture = Fixture::new(&[track("a", 60), track("slow", 600)]);
    let host = &fixture.host;
    let s = fixture.open();
    send(&s, "play", "a", "q", 0.0);
    until("the prefetch", || host.pieces("/slow.wav") > 10);
    assert!(files_in(&fixture.streams()) > 0);
    send(&s, "disconnect", "", "", 0.0);
    until("the deletion", || !fixture.streams().exists());
    ticks();
    let stopped = (host.count(""), host.pieces(""));
    ticks();
    assert_eq!((host.count(""), host.pieces("")), stopped);
    assert!(!fixture.streams().exists());
    // Opened again, the Library starts from nothing.
    send(&s, "standalone", "", "", 0.0);
    let before = host.count("/a.wav");
    send(&s, "play", "a", "q", 0.0);
    until("a from its host", || host.count("/a.wav") > before);
    quit(s);
}

#[test]
fn a_finished_download_takes_over_from_the_stream_at_once() {
    let fixture = Fixture::new(&[track("crawl", 600)]);
    let host = &fixture.host;
    let kept = DownloadFiles::new(fixture.dir.join("standalone/downloads")).unwrap();
    for paused in [false, true] {
        let s = fixture.open();
        send(&s, "play", "crawl", "q", 0.0);
        let before = player(&s, "playback", |p| p.playing && p.position > 1.0);
        if paused {
            send(&s, "toggle", "", "", 0.0);
            player(&s, "the pause", |p| !p.playing);
        }
        send(&s, "download", "crawl", "", 0.0);
        until("the Download", || kept.exists("crawl"));
        let mut last = before.position;
        if !paused {
            player(&s, "a second more, without a break", |p| {
                assert!(p.playing && !p.buffering && p.error.is_empty(), "{p:?}");
                assert!(
                    (last - 0.01..last + 1.0).contains(&p.position),
                    "{last} {p:?}"
                );
                last = p.position;
                last > before.position + 1.5
            });
        }
        ticks();
        // The stream alone would take 150 seconds.
        let (requests, sent) = (host.count("/crawl.wav"), host.pieces("/crawl.wav"));
        ticks();
        assert_eq!(host.pieces("/crawl.wav"), sent);
        if paused {
            send(&s, "toggle", "", "", 0.0);
        }
        let on = player(&s, "it to go on", |p| p.playing && p.position > last + 0.5);
        assert!(on.position < last + 5.0, "{last} {on:?}");
        // The stream never got this far.
        send(&s, "seek", "", "", 500.0);
        player(&s, "a seek", |p| p.playing && p.position > 500.5);
        assert_eq!(host.count("/crawl.wav"), requests);
        send(&s, "removeDownload", "crawl", "", 0.0);
        until("the removal", || !kept.exists("crawl"));
        quit(s);
    }
}

#[test]
fn a_finished_download_opens_what_the_host_never_sent() {
    let fixture = Fixture::new(&[Track {
        position: 40.0,
        ..track("halt", 60)
    }]);
    let s = fixture.open();
    send(&s, "play", "halt", "q", 0.0);
    until("the request", || fixture.host.count("/halt.wav") == 1);
    let started = Instant::now();
    send(&s, "download", "halt", "", 0.0);
    let playing = player(&s, "playback", |p| {
        assert!(p.error.is_empty(), "{p:?}");
        p.playing && !p.buffering && p.position > 40.2
    });
    assert!(playing.position < 43.0, "{playing:?}");
    // Its request may last 30 seconds.
    assert!(started.elapsed() < Duration::from_secs(15));
    quit(s);
}

#[test]
fn downloads_make_no_requests() {
    let stored = |id, seconds| Track {
        downloaded: true,
        ..track(id, seconds)
    };
    let fixture = Fixture::new(&[stored("a", 2), stored("b", 60)]);
    let s = fixture.open();
    send(&s, "play", "a", "q", 0.0);
    player(&s, "b to play", |p| p.id == "b" && p.playing);
    ticks();
    quit(s);
    assert_eq!(fixture.host.count(""), 0);
    assert!(!fixture.streams().exists());
}

#[test]
fn a_host_that_never_answers_does_not_hold_up_the_next_choice() {
    let fixture = Fixture::new(&[track("stall", 60), track("b", 60)]);
    let s = fixture.open();
    send(&s, "play", "stall", "q", 0.0);
    until("the request", || fixture.host.count("/stall.wav") == 1);
    let started = Instant::now();
    send(&s, "play", "b", "q", 0.0);
    player(&s, "b to play", |p| p.id == "b" && p.playing);
    // Its request may last 30 seconds.
    assert!(started.elapsed() < Duration::from_secs(15));
    quit(s);
}

#[test]
fn a_resumed_next_entry_starts_at_its_position() {
    let fixture = Fixture::new(&[
        track("a", 60),
        Track {
            position: 300.0,
            ..track("b", 600)
        },
    ]);
    let s = fixture.open();
    send(&s, "play", "a", "q", 0.0);
    until("both parts", || fixture.host.count("/b.wav") >= 2);
    let starts = fixture.host.starts("/b.wav");
    assert_eq!(starts[0], 0);
    // 300 seconds is 4.8 MB in.
    assert!((4_500_000..4_800_000).contains(&starts[1]), "{starts:?}");
    send(&s, "play", "b", "q", 0.0);
    let b = player(&s, "b to play", |p| p.id == "b" && p.playing);
    assert!((298.0..305.0).contains(&b.position), "{}", b.position);
    quit(s);
}
