#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Libraries that Kotlin or Swift prepared for Rust. `PortableHandoffTest.kt` covers the ones
//! that Kotlin itself writes, and brings them over to a server afterwards.
#![cfg(feature = "sync")]
use podlist_core::domain::types::{Change, Episode, Operation, Subscription};
use podlist_core::storage::{DownloadRecord, FeedPollRecord, LocalDatabase};
use podlist_core::sync::standalone::{
    bring_episode_with_db_mutex, refresh_due_feeds, refresh_due_feeds_with_db_mutex,
    refresh_feed_with_db_mutex, refresh_subscription, subscribe_feed, subscribe_feed_with_db_mutex,
    unsubscribe_feed,
};
use podlist_core::sync::{Edit, SyncClient, SyncError, SyncTransport};
use rusqlite::Connection;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const DEVICE: &str = "Installation-1";
type Client = SyncClient<NoServer>;
type Contents = BTreeMap<String, Vec<String>>;

struct NoServer;

impl SyncTransport for NoServer {
    fn request(&self, method: &str, path: &str, _: Option<&str>) -> Result<String, SyncError> {
        panic!("a refused sync asked for {method} {path}")
    }
}

struct Profile(PathBuf);

impl Drop for Profile {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Profile {
    /// A populated Library of ours, with the table both native clients keep their history in.
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("podlist-native-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let profile = Self(dir);
        let mut db = profile.open();
        let subscriptions: Vec<Subscription> = ["science", "history"]
            .iter()
            .map(|id| {
                serde_json::from_value(json!({
                    "id": id, "feedUrl": format!("https://example.test/{id}"), "title": id, "author": null,
                    "description": null, "artwork": null, "subscribedAt": 1, "unsubscribedAt": null,
                    "playedThreshold": null, "playbackSettings": {}
                }))
                .unwrap()
            })
            .collect();
        db.upsert_subscriptions(&subscriptions).unwrap();
        // Published in the reverse of their ids, to show which of the two orders an edit follows.
        let episodes: Vec<Episode> = (0..8)
            .map(|i| {
                serde_json::from_value(json!({
                    "id": format!("e{i}"), "subscriptionId": if i < 5 { "science" } else { "history" },
                    "guid": format!("g{i}"), "title": format!("Episode {i}"), "description": "",
                    "published": 100 - i, "duration": 60.0, "audioUrl": "https://example.test/a.mp3",
                    "artwork": null, "chapters": [], "audioUpdatedAt": null
                }))
                .unwrap()
            })
            .collect();
        db.upsert_episodes(&episodes).unwrap();
        db.set_meta("deviceId", DEVICE).unwrap();
        drop(db);
        profile.sql(
            "CREATE TABLE local_operation (seq INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT NOT NULL UNIQUE, operation TEXT NOT NULL)",
        );
        profile
    }

    /// As if Swift's conversion had run on a Library with earlier edits: its own journal, the row
    /// that says it was converted, and history written by `ProtocolJSON`.
    fn converted_apple(name: &str) -> Self {
        let profile = Self::new(name);
        let journal = "(scope TEXT NOT NULL, id INTEGER NOT NULL, name TEXT NOT NULL, PRIMARY KEY (scope, id))";
        profile.sql(&format!(
            "CREATE TABLE apple_migration {journal};
             INSERT INTO apple_migration VALUES ('shared', 1, 'library_and_state'), ('device', 1, 'device_feeds');
             INSERT INTO _podlist_migrations VALUES ('conversion', 1, 'apple_library');"
        ));
        for (sequence, change) in [
            json!({"_tag":"CreatePlaylist","clearOnPlayed":false,"name":"Morning","playlistId":"morning"}),
            json!({"_tag":"AddEntry","episodeId":"e1","placement":"last","playlistId":"morning"}),
        ]
        .into_iter()
        .enumerate()
        {
            let id = format!("0B5C0E7A-0000-4000-8000-00000000000{sequence}");
            let raw = json!({"change":change,"deviceId":DEVICE,"id":id,"recordedAt":10 + sequence,"sequence":sequence});
            let change: Change = serde_json::from_value(raw["change"].clone()).unwrap();
            // Build the State those edits left behind, then replace how they were recorded.
            Client::record_edit(&mut profile.open(), DEVICE, change, 10 + sequence as i64, true).unwrap();
            profile
                .connect()
                .execute(
                    "INSERT INTO local_operation (id, operation) VALUES (?, ?)",
                    [id, raw.to_string()],
                )
                .unwrap();
        }
        profile.sql(
            "DROP TABLE standalone_playlist_log;
             DELETE FROM sync_meta WHERE key IN ('playlistLogBase', 'playlistLogNext', 'confirmedState');",
        );
        profile.claim("standalone");
        profile
    }

    fn standalone(name: &str) -> Self {
        let profile = Self::new(name);
        profile.claim("standalone");
        profile
    }

    /// Kotlin's own Library, before it has been lent.
    fn android(name: &str) -> Self {
        let profile = Self::new(name);
        profile.sql(
            "CREATE TABLE android_migration (scope TEXT NOT NULL, id INTEGER NOT NULL, name TEXT NOT NULL, PRIMARY KEY (scope, id));
             INSERT INTO android_migration VALUES ('shared', 1, 'library_and_state');",
        );
        profile
    }

    /// The keys `PortableHandoff.kt` writes, in one transaction as it does.
    fn lend(&self, kind: &str, generation: i64) {
        self.sql(&lending(kind, generation));
    }
    fn take_back(&self, generation: i64) {
        self.sql(&returning(generation));
    }

    fn claim(&self, kind: &str) {
        self.sql(&format!(
            "INSERT OR REPLACE INTO sync_meta VALUES ('nativeProfile', '{kind}')"
        ));
    }

    fn path(&self) -> PathBuf {
        self.0.join("library.sqlite")
    }
    fn open(&self) -> LocalDatabase {
        LocalDatabase::open(self.path()).unwrap()
    }
    fn connect(&self) -> Connection {
        Connection::open(self.path()).unwrap()
    }
    fn sql(&self, sql: &str) {
        self.connect().execute_batch(sql).unwrap();
    }

    fn edit(&self, change: Value, at: i64) -> Operation {
        edit(&mut self.open(), change, at).unwrap()
    }

    fn history(&self) -> Vec<Operation> {
        let conn = self.connect();
        let mut stmt = conn
            .prepare("SELECT id, operation FROM local_operation ORDER BY seq")
            .unwrap();
        stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .unwrap()
            .map(|row| {
                let (id, raw) = row.unwrap();
                let op: Operation = serde_json::from_str(&raw).unwrap();
                assert_eq!(id, op.id);
                op
            })
            .collect()
    }

    fn contents(&self) -> Contents {
        let conn = self.connect();
        let mut names = conn
            .prepare(
                "SELECT name FROM sqlite_schema WHERE type = 'table'
                 AND (name NOT LIKE '%_search%' OR name = 'episode_search_pending')",
            )
            .unwrap();
        let names: Vec<String> = names
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        names
            .into_iter()
            .map(|name| {
                let mut stmt = conn.prepare(&format!("SELECT * FROM {name}")).unwrap();
                let columns = stmt.column_count();
                let rows = stmt
                    .query_map([], |r| {
                        (0..columns)
                            .map(|i| r.get_ref(i).map(|v| format!("{v:?}")))
                            .collect::<rusqlite::Result<Vec<_>>>()
                            .map(|v| v.join("|"))
                    })
                    .unwrap()
                    .map(Result::unwrap)
                    .collect();
                (name, rows)
            })
            .collect()
    }
}

fn record(owner: &str, generation: i64) -> String {
    let record = json!({"owner": owner, "generation": generation, "agreed": {"sequence": 0}});
    format!("INSERT OR REPLACE INTO sync_meta VALUES ('portableHandoff', '{record}');")
}

fn lending(kind: &str, generation: i64) -> String {
    format!(
        "BEGIN IMMEDIATE; INSERT OR REPLACE INTO sync_meta VALUES ('nativeProfile', '{kind}'); {} COMMIT;",
        record("Rust", generation)
    )
}

fn returning(generation: i64) -> String {
    format!(
        "BEGIN IMMEDIATE; DELETE FROM sync_meta WHERE key = 'nativeProfile'; {} COMMIT;",
        record("Kotlin", generation)
    )
}

fn edit(db: &mut LocalDatabase, change: Value, at: i64) -> Result<Operation, String> {
    let change = serde_json::from_value(change).unwrap();
    Client::record_edit(db, DEVICE, change, at, true)
        .map(Option::unwrap)
        .map_err(|e| e.to_string())
}

fn star(id: &str) -> Value {
    json!({"_tag": "SetStar", "episodeId": id, "starred": true})
}

fn synchronous(db: &LocalDatabase) -> i64 {
    db.connection()
        .query_row("PRAGMA synchronous", [], |r| r.get(0))
        .unwrap()
}

const NORMAL: i64 = 1;
const FULL: i64 = 2;

#[test]
fn only_native_profiles_are_written_with_full_durability() {
    let ours = Profile::new("ours");
    assert_eq!(synchronous(&ours.open()), NORMAL);
    assert_eq!(
        synchronous(&LocalDatabase::open_in_memory().unwrap()),
        NORMAL
    );
    for kind in ["standalone", "paired"] {
        ours.claim(kind);
        for _ in 0..2 {
            let db = ours.open();
            assert_eq!(synchronous(&db), FULL, "{kind}");
            let mode: String = db
                .connection()
                .query_row("PRAGMA journal_mode", [], |r| r.get(0))
                .unwrap();
            assert_eq!(mode, "wal");
        }
        let db = LocalDatabase::from_connection(ours.connect()).unwrap();
        assert_eq!(synchronous(&db), FULL, "{kind}");
    }
    ours.sql("DELETE FROM sync_meta WHERE key = 'nativeProfile'");
    assert_eq!(synchronous(&ours.open()), NORMAL);
}

#[test]
fn other_libraries_keep_their_own_log() {
    // Having the table isn't enough: older Rust builds edited Libraries like this one.
    let ours = Profile::new("own-log");
    ours.edit(star("e1"), 5);
    ours.edit(
        json!({"_tag": "SetActivePlaylist", "playlistId": "default"}),
        6,
    );
    assert_eq!(ours.history(), []);
    let contents = ours.contents();
    assert_eq!(contents["standalone_playlist_log"].len(), 1);
    let db = ours.open();
    assert_eq!(
        db.get_meta("playlistLogNext").unwrap().as_deref(),
        Some("2")
    );
    // Every edit is confirmed, so the State is that State and isn't stored twice.
    assert_eq!(db.get_meta("confirmedState").unwrap(), None);
}

#[test]
fn a_converted_apple_library_continues_its_history() {
    let profile = Profile::converted_apple("apple");
    let older = profile.history();
    assert_eq!(older.len(), 2);
    let raw = profile.contents()["local_operation"].clone();

    let report = json!({"_tag": "ReportPosition", "playlistId": "morning", "episodeId": "e1", "position": 12.5,
        "listenedAt": 20, "listening": [{"day": "2026-09-21", "subscriptionId": "science", "seconds": 12.5}]});
    let mut expected = older.clone();
    // Each edit is its own launch.
    for (i, change) in [
        report,
        star("e2"),
        json!({"_tag": "Rewind", "playlistId": "morning", "to": 15}),
    ]
    .into_iter()
    .enumerate()
    {
        expected.push(profile.edit(change, 20 + i as i64));
    }
    assert_eq!(profile.history(), expected);
    assert_eq!(
        expected.iter().map(|op| op.sequence).collect::<Vec<_>>(),
        [0, 1, 2, 3, 4]
    );
    let after = profile.contents();
    assert_eq!(after["local_operation"][..2], raw[..]);
    assert_eq!(after["outbox"], Vec::<String>::new());
    assert!(!after.contains_key("standalone_playlist_log"));
    let db = profile.open();
    for key in ["playlistLogBase", "playlistLogNext", "confirmedState"] {
        assert_eq!(db.get_meta(key).unwrap(), None, "{key}");
    }
    assert_eq!(db.get_meta("nextSequence").unwrap().as_deref(), Some("5"));
    let state = db.load_state().unwrap();
    assert_eq!(state.listening_log.unwrap()["2026-09-21"]["science"], 12.5);
}

#[test]
fn marking_a_podcast_played_records_each_episode_it_marked() {
    let profile = Profile::standalone("mark-all");
    profile.edit(
        json!({"_tag": "MarkPlayed", "episodeId": "e3", "source": {"_tag": "User"}}),
        5,
    );
    let bulk = profile.edit(
        json!({"_tag": "MarkSubscriptionPlayed", "subscriptionId": "science"}),
        6,
    );
    let after = profile.edit(star("e1"), 7);

    let history = profile.history();
    assert_eq!(history[1], bulk);
    let marked: Vec<_> = history[2..history.len() - 1]
        .iter()
        .map(|op| {
            assert_eq!(
                (op.sequence, op.recorded_at, op.device_id.as_str()),
                (1, 6, DEVICE)
            );
            let Change::MarkPlayed { episode_id, .. } = &op.change else {
                panic!("{op:?}")
            };
            assert_eq!(op.id, format!("{}:{episode_id}", bulk.id));
            episode_id.clone()
        })
        .collect();
    assert_eq!(marked, ["e4", "e2", "e1", "e0"]);
    assert_eq!((history.last(), after.sequence), (Some(&after), 2));

    let states = profile.open().load_state().unwrap().episode_states;
    let played: Vec<_> = states
        .values()
        .filter(|s| s.played.is_some())
        .map(|s| s.episode_id.as_str())
        .collect();
    assert_eq!(played, ["e0", "e1", "e2", "e3", "e4"]);
    assert_eq!(states["e3"].played.as_ref().unwrap().at, 5);
}

#[test]
fn podcast_settings_change_with_their_edit() {
    let profile = Profile::standalone("overrides");
    profile.edit(
        json!({"_tag": "SetSubscriptionOverrides", "subscriptionId": "science",
            "playbackSettings": {"speed": 1.5}, "playedThreshold": 30.0}),
        5,
    );
    let subscriptions = profile.open().list_subscriptions(true).unwrap();
    let find = |id: &str| subscriptions.iter().find(|s| s.id == id).unwrap();
    assert_eq!(find("science").playback_settings.speed, Some(1.5));
    assert_eq!(find("science").played_threshold, Some(30.0));
    assert_eq!(find("history").playback_settings.speed, None);
    assert_eq!(profile.history().len(), 1);
}

#[test]
fn a_failed_edit_leaves_no_trace_and_its_sequence_is_reused() {
    let profile = Profile::converted_apple("failed");
    let bulk = json!({"_tag": "MarkSubscriptionPlayed", "subscriptionId": "science"});
    let overrides = json!({"_tag": "SetSubscriptionOverrides", "subscriptionId": "science",
        "playbackSettings": {"speed": 1.5}, "playedThreshold": 30.0});
    let trash_days = json!({"_tag": "SetTrashDays", "days": 7});
    let before = profile.contents();
    for (trigger, change) in [
        (
            "BEFORE INSERT ON local_operation WHEN new.id LIKE '%:e1'",
            &bulk,
        ),
        ("BEFORE INSERT ON episode_state", &bulk),
        ("BEFORE UPDATE ON subscription", &overrides),
        ("BEFORE INSERT ON setting", &trash_days),
        (
            "BEFORE INSERT ON sync_meta WHEN new.key = 'nextSequence'",
            &overrides,
        ),
    ] {
        profile.sql(&format!(
            "CREATE TRIGGER broken {trigger} BEGIN SELECT RAISE(ABORT, 'disk trouble'); END"
        ));
        let mut db = profile.open();
        let error = edit(&mut db, change.clone(), 30).unwrap_err();
        assert!(error.contains("disk trouble"), "{error}");
        assert_eq!(profile.contents(), before, "{trigger}");
        db.connection()
            .execute_batch("DROP TRIGGER broken")
            .unwrap();
    }
    assert_eq!(profile.edit(bulk, 31).sequence, 2);
    assert_eq!(profile.edit(overrides, 32).sequence, 3);
    assert_eq!(profile.history().len(), 2 + 1 + 5 + 1);
}

#[test]
fn a_committed_edit_survives_a_crash() {
    let profile = Profile::converted_apple("crash");
    let mut db = profile.open();
    let last = edit(&mut db, star("e2"), 30).unwrap();
    let copy = Profile(profile.0.with_extension("copy"));
    fs::create_dir_all(&copy.0).unwrap();
    for file in ["library.sqlite", "library.sqlite-wal"] {
        fs::copy(profile.0.join(file), copy.0.join(file)).unwrap();
    }
    assert_eq!(copy.history().last(), Some(&last));
    assert_eq!(copy.edit(star("e3"), 31).sequence, 3);
    assert_eq!(copy.history().len(), 4);
}

#[test]
fn edits_that_would_break_the_history_are_refused_unchanged() {
    let refused: &[(&str, &str)] = &[
        (
            "INSERT OR REPLACE INTO sync_meta VALUES ('nextSequence', 'ten')",
            "isn't a number",
        ),
        (
            "INSERT OR REPLACE INTO sync_meta VALUES ('nextSequence', '1')",
            "already uses",
        ),
        (
            "DELETE FROM sync_meta WHERE key = 'nextSequence'",
            "already uses",
        ),
        (
            "INSERT INTO local_operation (id, operation) VALUES ('odd', '{}')",
            "already uses",
        ),
        (
            "INSERT INTO sync_meta VALUES ('playlistLogNext', '2')",
            "can't be brought over",
        ),
        (
            "UPDATE sync_meta SET value = 'someone-else' WHERE key = 'deviceId'",
            "this device",
        ),
        (
            "UPDATE sync_meta SET value = 'paired' WHERE key = 'nativeProfile'",
            "standalone or paired",
        ),
        ("DROP TABLE local_operation", "local_operation"),
    ];
    for (i, (sql, reason)) in refused.iter().enumerate() {
        let profile = Profile::converted_apple(&format!("refused-{i}"));
        profile.sql(sql);
        let before = profile.contents();
        let error = edit(&mut profile.open(), star("e1"), 30).unwrap_err();
        assert!(error.contains(reason), "{sql}: {error}");
        assert_eq!(profile.contents(), before, "{sql}");
    }

    let profile = Profile::converted_apple("refused-paired-edit");
    let before = profile.contents();
    let change: Change = serde_json::from_value(star("e1")).unwrap();
    let error = Client::record_edit(&mut profile.open(), DEVICE, change, 30, false).unwrap_err();
    assert!(
        error.to_string().contains("standalone or paired"),
        "{error}"
    );
    let mut client = SyncClient::new(NoServer);
    let mut db = profile.open();
    let error = client.sync(&mut db, "Phone").unwrap_err().to_string();
    assert!(error.contains("can't sync"), "{error}");
    let db = std::sync::Mutex::new(db);
    let error = client
        .sync_with_db_mutex(&db, "Phone")
        .unwrap_err()
        .to_string();
    assert!(error.contains("can't sync"), "{error}");
    assert_eq!(profile.contents(), before);

    // A contract from the future isn't one to guess at.
    profile.claim("standalone-2");
    let before = profile.contents();
    let error = LocalDatabase::open(profile.path())
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("newer version"), "{error}");
    assert_eq!(profile.contents(), before);
}

#[test]
fn an_open_connection_stops_when_the_library_changes_hands() {
    let profile = Profile::converted_apple("hands");
    let mut lent = profile.open();
    profile.sql("DELETE FROM sync_meta WHERE key = 'nativeProfile'");
    let mut ours = profile.open();
    let before = profile.contents();
    let error = edit(&mut lent, star("e1"), 30).unwrap_err();
    assert!(error.contains("changed hands"), "{error}");
    let state = lent.load_state().unwrap();
    assert!(lent.save_state(&state).is_err());
    assert_eq!(profile.contents(), before);

    // The reverse: it opened with NORMAL and can't change that now.
    profile.claim("standalone");
    let before = profile.contents();
    assert!(
        edit(&mut ours, star("e1"), 30)
            .unwrap_err()
            .contains("changed hands")
    );
    assert_eq!(profile.contents(), before);
}

#[test]
fn a_paired_native_library_still_queues_for_its_server() {
    let profile = Profile::new("paired");
    profile.claim("paired");
    let change: Change = serde_json::from_value(star("e1")).unwrap();
    let op = Client::record_edit(&mut profile.open(), DEVICE, change, 5, false)
        .unwrap()
        .unwrap();
    assert_eq!(profile.open().load_outbox().unwrap(), [op]);
    assert_eq!(profile.history(), []);
}

type Attempt = fn(&mut LocalDatabase) -> Result<(), String>;

/// Every public way to change a Library.
fn writes() -> Vec<(&'static str, Attempt)> {
    macro_rules! attempt {
        ($name:literal, |$db:ident| $write:expr) => {
            ($name, |$db| $write.map(drop).map_err(|e| e.to_string()))
        };
    }
    vec![
        attempt!("edit", |db| edit(db, star("e1"), 30)),
        attempt!("record_reversible", |db| {
            let change: Change = serde_json::from_value(star("e1")).unwrap();
            Client::record_reversible(db, DEVICE, vec![change.into()], 30, true)
        }),
        attempt!("undo_reversible", |db| {
            let change: Change = serde_json::from_value(star("e1")).unwrap();
            let edit = Edit::from(change);
            Client::undo_reversible(db, DEVICE, vec![edit], 30, true)
        }),
        attempt!("save_state", |db| {
            let state = db.load_state().unwrap();
            db.save_state(&state)
        }),
        attempt!("set_meta", |db| db.set_meta("libraryCursor", "99")),
        attempt!("delete_meta", |db| db.delete_meta("deviceId")),
        attempt!("set_meta_batch", |db| db
            .set_meta_batch(&[("userCursor".into(), "99".into())])),
        attempt!("delete_meta_keys", |db| db
            .delete_meta_keys(&["userCursor".into()])),
        attempt!("append_outbox", |db| {
            let op = json!({"id": "late", "deviceId": DEVICE, "sequence": 0, "recordedAt": 1, "change": star("e1")});
            db.append_outbox(&serde_json::from_value(op).unwrap())
        }),
        attempt!("remove_outbox_ids", |db| db
            .remove_outbox_ids(&["queued".into()])),
        attempt!("upsert_subscriptions", |db| {
            let mut subs = db.list_subscriptions(true).unwrap();
            subs[0].title = "Late".into();
            db.upsert_subscriptions(&subs)
        }),
        attempt!("unsubscribe_feed", |db| unsubscribe_feed(db, "science")),
        attempt!("upsert_episodes", |db| {
            let mut episode = db.episode_detail("e1").unwrap().unwrap().episode;
            episode.title = "Late".into();
            db.upsert_episodes(&[episode])
        }),
        attempt!("save_fetched_chapters", |db| db.save_fetched_chapters(
            "e1",
            &[],
            None,
            Some(98),
            None,
            "https://example.test/a.mp3",
        )),
        attempt!("index_pending_episodes", |db| db.index_pending_episodes(9)),
        attempt!("record_download", |db| db.record_download(
            &DownloadRecord {
                episode_id: "e2".into(),
                manual: true,
                bytes: 1,
                saved_at: 1,
            }
        )),
        attempt!("mark_download_manual", |db| db.mark_download_manual("e1")),
        attempt!("delete_download", |db| db.delete_download("e1")),
        attempt!("save_feed_poll", |db| db.save_feed_poll(&FeedPollRecord {
            subscription_id: "science".into(),
            checked_at: Some(99),
            ..Default::default()
        })),
    ]
}

#[test]
fn nothing_is_written_after_kotlin_takes_the_library_back() {
    let profile = Profile::android("late-writes");
    profile.sql(
        "INSERT INTO outbox (id, operation) VALUES ('queued', '{}');
         INSERT INTO download VALUES ('e1', 0, 1, 1);
         INSERT INTO episode_search_pending SELECT rowid FROM episode WHERE id = 'e7';",
    );
    profile.lend("standalone", 1);
    let mut first = profile.open();
    let refused = |db: &mut LocalDatabase, when: &str| {
        let before = profile.contents();
        for (name, write) in writes() {
            let error = write(db).unwrap_err();
            assert!(error.contains("changed hands"), "{name} {when}: {error}");
            assert!(profile.contents() == before, "{name} {when}");
        }
    };

    profile.take_back(1);
    refused(&mut first, "after the return");
    assert!(first.load_state().is_ok());
    let before = profile.contents();
    let reopened = LocalDatabase::open(profile.path()).err().unwrap();
    assert!(reopened.to_string().contains("taken it back"), "{reopened}");
    assert!(profile.contents() == before);

    // The same kind of loan as before, and still not this connection's.
    profile.lend("standalone", 2);
    refused(&mut first, "in the next loan");
    let mut second = profile.open();
    for (name, write) in writes() {
        let before = profile.contents();
        write(&mut second).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(
            name == "save_state" || profile.contents() != before,
            "{name}"
        );
    }
    refused(&mut first, "beside the new owner");
    drop(second);
    drop(profile.open());
}

/// Checking first and then waiting for the lock would let this one through.
#[test]
fn a_write_that_waited_for_the_return_is_refused() {
    let profile = Profile::android("waiting");
    profile.lend("standalone", 1);
    for (name, write) in writes() {
        let mut lent = profile.open();
        let kotlin = profile.connect();
        kotlin.execute_batch("BEGIN IMMEDIATE").unwrap();
        let waiting = thread::spawn(move || write(&mut lent));
        thread::sleep(Duration::from_millis(30));
        assert!(!waiting.is_finished(), "{name} didn't wait");
        kotlin.execute_batch(&record("Kotlin", 1)).unwrap();
        kotlin.execute_batch("COMMIT").unwrap();
        let before = profile.contents();
        let error = waiting.join().unwrap().unwrap_err();
        assert!(error.contains("changed hands"), "{name}: {error}");
        assert!(profile.contents() == before, "{name}");
        profile.lend("standalone", 1);
    }
}

#[test]
fn a_busy_writer_stops_at_the_return() {
    let profile = Profile::android("busy");
    for generation in 1..=5 {
        profile.lend("standalone", generation);
        let mut lent = profile.open();
        let started = Arc::new(AtomicBool::new(false));
        let signal = Arc::clone(&started);
        let writer = thread::spawn(move || {
            loop {
                if let Err(error) = edit(&mut lent, star("e1"), 30) {
                    return error;
                }
                signal.store(true, Ordering::Release);
                // SQLite's lock isn't fair, and Kotlin needs a turn.
                thread::sleep(Duration::from_millis(1));
            }
        });
        while !started.load(Ordering::Acquire) {
            thread::yield_now();
        }
        let kotlin = profile.connect();
        kotlin.busy_timeout(Duration::from_secs(5)).unwrap();
        kotlin.execute_batch(&returning(generation)).unwrap();
        let before = profile.contents();
        let error = writer.join().unwrap();
        assert!(error.contains("changed hands"), "{error}");
        assert!(profile.contents() == before);
    }
}

/// Answers as a server would, but runs `SQL` on the Library while the `at`th request waits.
struct Interrupted<'a> {
    profile: &'a Profile,
    at: usize,
    sql: String,
    asked: Mutex<Vec<String>>,
    after: Mutex<Option<Contents>>,
}

impl SyncTransport for &Interrupted<'_> {
    fn request(&self, method: &str, path: &str, _: Option<&str>) -> Result<String, SyncError> {
        let mut asked = self.asked.lock().unwrap();
        if asked.len() == self.at {
            self.profile.sql(&self.sql);
            *self.after.lock().unwrap() = Some(self.profile.contents());
        }
        asked.push(format!("{method} {path}"));
        let episode = |id: &str| {
            json!({"id": id, "subscriptionId": "science", "guid": id, "title": "Late",
            "description": "", "published": 1, "duration": null, "audioUrl": "https://example.test/a.mp3",
            "artwork": null, "chapters": [], "audioUpdatedAt": null})
        };
        let page = |cursor: i64, id: &str| {
            json!({"cursor": cursor, "subscriptions": [],
            "episodes": [episode(id)], "more": cursor < 6})
        };
        Ok(match path {
            "/api/health" => json!({"status": "ok", "protocolVersion": 12}),
            "/api/devices" => json!({"id": DEVICE, "name": "Phone", "kind": "android", "registeredAt": 1}),
            "/api/sync/push" => json!({"cursor": 9, "accepted": 1}),
            "/api/sync/pull?since=0" => json!({"cursor": 9, "snapshot": null, "operations": [
                {"id": "remote", "deviceId": "other", "sequence": 0, "recordedAt": 40, "change": star("e5")}]}),
            "/api/library/changes?since=0" => page(5, "late-1"),
            "/api/library/changes?since=5" => page(6, "late-2"),
            _ => panic!("{path}"),
        }
        .to_string())
    }
}

#[test]
fn a_late_sync_result_is_dropped() {
    let setup = |name: &str| {
        let profile = Profile::android(name);
        profile.lend("paired", 1);
        let change =
            json!({"_tag": "SetAudioSettings", "subscriptionId": "science", "settings": {}});
        let mut db = profile.open();
        db.set_meta("serverProtocolVersion", "12").unwrap();
        // One edit needs a health check first, and the other doesn't.
        for change in [star("e1"), change] {
            let change = serde_json::from_value(change).unwrap();
            Client::record_edit(&mut db, DEVICE, change, 5, false).unwrap();
        }
        (profile, db)
    };
    let again = format!("{} {}", returning(1), lending("paired", 2));
    let mut most = 0;
    for how in ["own connection", "shared", "in pages"] {
        for sql in [returning(1), again.clone()] {
            for at in 0.. {
                let (profile, mut db) = setup("late-sync");
                let server = Interrupted {
                    profile: &profile,
                    at,
                    sql: sql.clone(),
                    asked: Mutex::default(),
                    after: Mutex::default(),
                };
                let mut client = SyncClient::new(&server);
                let result = match how {
                    "shared" => client.sync_with_db_mutex(&Mutex::new(db), "Phone"),
                    "in pages" => {
                        client.import_with_db_mutex(&Mutex::new(db), "Phone", &mut |_, _| ())
                    }
                    _ => client.sync(&mut db, "Phone"),
                };
                let asked = server.asked.lock().unwrap();
                let Some(after) = server.after.lock().unwrap().take() else {
                    result.unwrap();
                    assert_eq!(asked.len(), at);
                    most = at;
                    break;
                };
                let error = result.unwrap_err().to_string();
                assert!(error.contains("changed hands"), "{asked:?}: {error}");
                assert!(profile.contents() == after, "{asked:?}");
                // A push may still be read back before the pull is refused, but nothing new starts.
                assert!(asked.len() <= at + 2, "{asked:?}");
            }
        }
    }
    assert_eq!(most, 6, "register, health, push, pull and two pages");
}

/// A publisher that runs `sql` on the Library before each answer, and counts its visitors.
fn publisher(
    profile: &Profile,
    status: &'static str,
    sql: String,
) -> (String, Arc<Mutex<Vec<Contents>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let visits = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&visits);
    let profile = std::mem::ManuallyDrop::new(Profile(profile.0.clone()));
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let lines = BufReader::new(stream.try_clone().unwrap()).lines();
            for line in lines {
                if line.unwrap().is_empty() {
                    break;
                }
            }
            profile.sql(&sql);
            seen.lock().unwrap().push(profile.contents());
            let body = if status == "200 OK" {
                "<rss version=\"2.0\"><channel><title>Late</title><item><guid>late</guid><title>Late</title>\
                 <enclosure url=\"https://example.test/l.mp3\" type=\"audio/mpeg\"/></item></channel></rss>"
            } else {
                ""
            };
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nETag: late\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });
    (origin, visits)
}

/// As `CoreLibrary` holds it.
fn shared(db: &mut LocalDatabase) -> Mutex<LocalDatabase> {
    let other = LocalDatabase::open_in_memory().unwrap();
    Mutex::new(std::mem::replace(db, other))
}

#[test]
fn a_late_feed_result_is_dropped() {
    let again = format!("{} {}", returning(1), lending("standalone", 2));
    for status in ["200 OK", "304 Not Modified", "503 Service Unavailable"] {
        for (i, sql) in [returning(1), again.clone()].into_iter().enumerate() {
            let check = |how: &str, run: &dyn Fn(&mut LocalDatabase, &str) -> Option<String>| {
                let profile = Profile::android(&format!("late-feed-{how}-{i}-{}", &status[..3]));
                let (origin, visits) = publisher(&profile, status, sql.clone());
                // More feeds than are asked at once.
                profile.sql(&format!(
                    "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 6)
                     INSERT INTO subscription (id, feed_url, title, subscribed_at)
                     SELECT 'more-' || i, 'more-' || i, 'More', 1 FROM n;
                     UPDATE subscription SET feed_url = '{origin}/' || id;
                     INSERT INTO feed_poll VALUES ('science', 1, 0, 'old', NULL);"
                ));
                profile.lend("standalone", 1);
                let mut db = profile.open();
                let error = run(&mut db, &origin).unwrap();
                let visits = visits.lock().unwrap();
                // Due feeds are asked five at a time. Those already asked still answer, but
                // none starts after that, and no answer is saved.
                let most = if how.starts_with("due") { 5 } else { 1 };
                assert!(
                    (1..=most).contains(&visits.len()),
                    "{} visits for {how} {status}: {error}",
                    visits.len()
                );
                let contents = profile.contents();
                assert!(visits.iter().all(|v| *v == contents), "{how} {status}");
                error
            };
            for (how, run) in [
                (
                    "due",
                    (|db, _| refresh_due_feeds(db).err().map(|e| e.to_string()))
                        as fn(&mut LocalDatabase, &str) -> _,
                ),
                ("due-shared", |db, _| {
                    refresh_due_feeds_with_db_mutex(&shared(db))
                        .err()
                        .map(|e| e.to_string())
                }),
                ("one", |db, _| {
                    let sub = db.list_subscriptions(true).unwrap().remove(0);
                    refresh_subscription(db, &sub, true, 0)
                        .err()
                        .map(|e| e.to_string())
                }),
                ("one-shared", |db, _| {
                    refresh_feed_with_db_mutex(&shared(db), "science", true)
                        .err()
                        .map(|e| e.to_string())
                }),
            ] {
                let error = check(how, &run);
                assert!(error.contains("changed hands"), "{how} {status}: {error}");
            }
            // Only a feed that answers can be subscribed to, and nothing is saved otherwise.
            for (how, subscribe) in [
                (
                    "new",
                    (|db, url| subscribe_feed(db, url).map(drop))
                        as fn(&mut LocalDatabase, &str) -> _,
                ),
                ("new-shared", |db, url| {
                    subscribe_feed_with_db_mutex(&shared(db), url).map(drop)
                }),
                ("one-episode", |db, url| {
                    bring_episode_with_db_mutex(&shared(db), url, "late").map(drop)
                }),
            ] {
                let error = check(how, &|db, origin| {
                    subscribe(db, &format!("{origin}/new"))
                        .err()
                        .map(|e| e.to_string())
                });
                assert_eq!(
                    error.contains("changed hands"),
                    status == "200 OK",
                    "{how}: {error}"
                );
            }
        }
    }
}
