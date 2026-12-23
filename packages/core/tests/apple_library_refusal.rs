#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Which profiles `LocalDatabase::open` refuses because Swift or Kotlin owns them. The populated
//! Libraries that they really write are covered by `RustUpgradeTests.swift` and
//! `PortableHandoffTest.kt`.
use podlist_core::storage::schema::{self, UnconvertedAppleLibrary};
use podlist_core::storage::{LocalDatabase, StorageError};
use rusqlite::Connection;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

const JOURNAL: &str =
    "(scope TEXT NOT NULL, id INTEGER NOT NULL, name TEXT NOT NULL, PRIMARY KEY (scope, id))";

/// What `PortableHandoff.kt` records when it lends its Library to Rust.
const LENT: &str = r#"INSERT OR REPLACE INTO sync_meta VALUES ('nativeProfile', 'paired'),
    ('portableHandoff', '{"owner":"Rust","generation":1,"agreed":{"sequence":0}}');"#;
const RETURNED: &str = r#"DELETE FROM sync_meta WHERE key = 'nativeProfile';
    INSERT OR REPLACE INTO sync_meta VALUES
    ('portableHandoff', '{"owner":"Kotlin","generation":1,"agreed":{"sequence":0}}');"#;

struct Profile(PathBuf);

impl Profile {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "podlist-apple-refusal-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> PathBuf {
        self.0.join("library.sqlite")
    }

    fn connect(&self) -> Connection {
        let conn = Connection::open(self.path()).unwrap();
        conn.execute_batch("PRAGMA journal_mode = WAL").unwrap();
        conn
    }

    fn files(&self) -> Vec<Option<Vec<u8>>> {
        ["library.sqlite", "library.sqlite-wal"]
            .iter()
            .map(|f| fs::read(self.0.join(f)).ok())
            .collect()
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The shared schema with another client's journal, which records the same migrations.
fn native_library(conn: &Connection, journal: &str) {
    conn.execute_batch(&format!("CREATE TABLE {journal} {JOURNAL}"))
        .unwrap();
    for (scope, migrations) in [
        ("shared", schema::SHARED_MIGRATIONS),
        ("client", schema::CLIENT_MIGRATIONS),
    ] {
        for m in migrations {
            for sql in m.statements {
                conn.execute_batch(sql).unwrap();
            }
            conn.execute(
                &format!("INSERT INTO {journal} VALUES (?, ?, ?)"),
                rusqlite::params![scope, m.id, m.name],
            )
            .unwrap();
        }
    }
    conn.execute_batch(
        "INSERT INTO subscription(id,feed_url,title,subscribed_at) VALUES ('s','url','Pod',0);
         INSERT INTO episode(id,subscription_id,guid,title,description,published,audio_url)
         VALUES ('e','s','g','Title','notes',1,'');
         PRAGMA user_version = 7;",
    )
    .unwrap();
}

fn open_error(path: &Path) -> StorageError {
    match LocalDatabase::open(path) {
        Ok(_) => panic!("opened a Library that Swift owns"),
        Err(e) => e,
    }
}

fn assert_refused(error: &StorageError) {
    let StorageError::Sqlite(inner) = error else {
        panic!("{error}")
    };
    assert!(
        inner
            .source()
            .is_some_and(|e| e.is::<UnconvertedAppleLibrary>()),
        "{error}"
    );
    let text = error.to_string();
    assert!(
        text.contains("Nothing in it was changed") && text.contains("Keep using it in that app"),
        "{text}"
    );
}

fn journal_ids(db: &LocalDatabase, scope: &str) -> i64 {
    db.connection()
        .query_row(
            "SELECT count(*) FROM _podlist_migrations WHERE scope = ?",
            [scope],
            |r| r.get(0),
        )
        .unwrap()
}

fn assert_migrated(db: &LocalDatabase) {
    assert_eq!(
        journal_ids(db, "shared"),
        schema::SHARED_MIGRATIONS.len() as i64
    );
    assert_eq!(
        journal_ids(db, "portable"),
        schema::PORTABLE_MIGRATIONS.len() as i64
    );
}

#[test]
fn a_swift_library_is_refused_without_touching_its_files() {
    let profile = Profile::new("files");
    // Stay open, so the log still holds everything when Rust arrives.
    let swift = profile.connect();
    native_library(&swift, "apple_migration");
    let before = profile.files();
    assert!(before[1].as_ref().is_some_and(|wal| !wal.is_empty()));
    for _ in 0..2 {
        assert_refused(&open_error(&profile.path()));
        assert_eq!(profile.files(), before);
    }

    // As after a crash: the refused connection is the last to close.
    let crashed = Profile::new("crashed");
    for file in ["library.sqlite", "library.sqlite-wal"] {
        fs::copy(profile.0.join(file), crashed.0.join(file)).unwrap();
    }
    assert_refused(&open_error(&crashed.path()));
    assert_eq!(crashed.files(), before);
    let version: i64 = crashed
        .connect()
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 7);
}

#[test]
fn refusing_an_apple_backup_preserves_its_journal_mode() {
    let profile = Profile::new("rollback-journal");
    let conn = Connection::open(profile.path()).unwrap();
    conn.execute_batch("PRAGMA journal_mode = DELETE").unwrap();
    native_library(&conn, "apple_migration");
    drop(conn);

    let before = profile.files();
    assert_refused(&open_error(&profile.path()));
    assert!(profile.files() == before, "refusal changed the backup");
}

#[test]
fn every_way_of_migrating_refuses_a_swift_library() {
    let conn = || {
        let conn = Connection::open_in_memory().unwrap();
        native_library(&conn, "apple_migration");
        conn
    };
    for migrate in [schema::migrate_all, |c: &mut Connection| {
        schema::migrate_shared_up_to(c, 1)
    }] {
        let mut conn = conn();
        assert_refused(&migrate(&mut conn).unwrap_err().into());
        let journal: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE name = '_podlist_migrations'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(journal, 0);
    }
    assert_refused(&LocalDatabase::from_connection(conn()).err().unwrap());
}

/// Older Rust builds ran some or all of their migrations on Swift Libraries. The journal looks
/// like ours, but the cursors, sequences and queued edits are still in Swift's places.
#[test]
fn our_journal_alone_does_not_make_a_swift_library_ours() {
    for portable in [4, schema::PORTABLE_MIGRATIONS.len()] {
        let profile = Profile::new(&format!("journal-{portable}"));
        let conn = profile.connect();
        native_library(&conn, "apple_migration");
        conn.execute_batch(&format!(
            "CREATE TABLE _podlist_migrations {JOURNAL};
             INSERT INTO _podlist_migrations SELECT * FROM apple_migration;"
        ))
        .unwrap();
        for m in &schema::PORTABLE_MIGRATIONS[..portable] {
            conn.execute(
                "INSERT INTO _podlist_migrations VALUES ('portable', ?, ?)",
                rusqlite::params![m.id, m.name],
            )
            .unwrap();
        }
        let before = profile.files();
        assert_refused(&open_error(&profile.path()));
        assert_eq!(profile.files(), before);
    }
}

#[test]
fn a_recorded_conversion_is_accepted_and_reopens() {
    let profile = Profile::new("converted");
    let conn = profile.connect();
    native_library(&conn, "apple_migration");
    conn.execute_batch(&format!(
        "CREATE TABLE _podlist_migrations {JOURNAL};
         INSERT INTO _podlist_migrations SELECT * FROM apple_migration WHERE scope = 'shared';
         INSERT INTO _podlist_migrations VALUES ('conversion', 1, 'something_else');"
    ))
    .unwrap();
    assert_refused(&open_error(&profile.path()));
    conn.execute_batch(
        "UPDATE _podlist_migrations SET name = 'apple_library' WHERE scope = 'conversion'",
    )
    .unwrap();
    drop(conn);
    for _ in 0..2 {
        assert_migrated(&LocalDatabase::open(profile.path()).unwrap());
    }
}

/// Swift creates its journal before it fails on a table we already made.
#[test]
fn an_empty_swift_journal_belongs_to_whoever_made_the_library() {
    let ours = Profile::new("ours");
    drop(LocalDatabase::open(ours.path()).unwrap());
    ours.connect()
        .execute_batch(&format!("CREATE TABLE apple_migration {JOURNAL}"))
        .unwrap();
    assert_migrated(&LocalDatabase::open(ours.path()).unwrap());

    let swift = Profile::new("new-swift");
    let conn = swift.connect();
    conn.execute_batch(&format!("CREATE TABLE apple_migration {JOURNAL}"))
        .unwrap();
    assert_refused(&open_error(&swift.path()));
    conn.execute_batch(&format!("CREATE TABLE _podlist_migrations {JOURNAL}"))
        .unwrap();
    assert_refused(&open_error(&swift.path()));
}

#[test]
fn fresh_older_portable_and_android_libraries_still_open() {
    assert_migrated(&LocalDatabase::open_in_memory().unwrap());

    let fresh = Profile::new("fresh");
    assert_migrated(&LocalDatabase::open(fresh.path()).unwrap());
    assert_migrated(&LocalDatabase::open(fresh.path()).unwrap());

    // A profile from before portable migration 7.
    fresh
        .connect()
        .execute_batch(
            "DROP TRIGGER episode_total_insert; DROP TRIGGER episode_total_delete; DROP TRIGGER episode_total_move;
             DROP TABLE episode_totals; DELETE FROM _podlist_migrations WHERE scope = 'portable' AND id >= 7;",
        )
        .unwrap();
    assert_migrated(&LocalDatabase::open(fresh.path()).unwrap());

    // The shared schema from a client that kept no journal, and an Android Library
    // prepared the way PortableHandoff.kt does it.
    for (name, prepare) in [
        ("shared", "DROP TABLE android_migration".to_owned()),
        (
            "android",
            format!(
                "CREATE TABLE _podlist_migrations {JOURNAL};
                 INSERT INTO _podlist_migrations SELECT * FROM android_migration WHERE scope = 'shared';
                 {LENT}"
            ),
        ),
    ] {
        let profile = Profile::new(name);
        let conn = profile.connect();
        native_library(&conn, "android_migration");
        conn.execute_batch(&prepare).unwrap();
        drop(conn);
        let db = LocalDatabase::open(profile.path()).unwrap();
        assert_migrated(&db);
        let notes: String = db.connection().query_row("SELECT description FROM episode", [], |r| r.get(0)).unwrap();
        assert_eq!(notes, "notes");
    }
}

fn assert_android_refused(error: &StorageError, reason: &str) {
    let text = error.to_string();
    assert!(
        text.contains(reason) && text.contains("Nothing in this library was changed"),
        "{text}"
    );
}

#[test]
fn an_android_library_that_is_not_lent_is_refused_without_touching_its_files() {
    let cases = [
        ("unprepared", String::new(), "hasn't prepared"),
        ("returned", RETURNED.into(), "has taken it back"),
        (
            "profile-only",
            "INSERT INTO sync_meta VALUES ('nativeProfile', 'paired')".into(),
            "hasn't prepared",
        ),
        (
            "no-profile",
            format!("{LENT} DELETE FROM sync_meta WHERE key = 'nativeProfile'"),
            "lend it again",
        ),
        (
            "no-generation",
            format!(
                "{LENT} UPDATE sync_meta SET value = json_remove(value, '$.generation') WHERE key = 'portableHandoff'"
            ),
            "lend it again",
        ),
        (
            "unreadable",
            format!("{LENT} UPDATE sync_meta SET value = '{{' WHERE key = 'portableHandoff'"),
            "unreadable",
        ),
        (
            "future",
            format!("{LENT} UPDATE sync_meta SET value = 'paired-2' WHERE key = 'nativeProfile'"),
            "newer version",
        ),
        // An older Rust build got this far before it failed.
        (
            "older-rust",
            format!(
                "CREATE TABLE _podlist_migrations {JOURNAL};
                 INSERT INTO _podlist_migrations SELECT * FROM android_migration;"
            ),
            "hasn't prepared",
        ),
    ];
    for (name, sql, reason) in cases {
        for mode in ["wal", "delete"] {
            let source = Profile::new(&format!("android-{name}-{mode}"));
            let conn = Connection::open(source.path()).unwrap();
            conn.execute_batch(&format!("PRAGMA journal_mode = {mode}"))
                .unwrap();
            native_library(&conn, "android_migration");
            conn.execute_batch(&sql).unwrap();
            let open = source.files();
            assert_eq!(
                open[1].as_ref().is_some_and(|w| !w.is_empty()),
                mode == "wal"
            );

            // While Kotlin has it open, then as a copy whose log nobody else will keep.
            let copy = Profile::new(&format!("android-{name}-{mode}-copy"));
            for (file, bytes) in ["library.sqlite", "library.sqlite-wal"].iter().zip(&open) {
                if let Some(bytes) = bytes {
                    fs::write(copy.0.join(file), bytes).unwrap();
                }
            }
            for profile in [&source, &copy] {
                for _ in 0..2 {
                    assert_android_refused(&open_error(&profile.path()), reason);
                    assert!(profile.files() == open, "{name} {mode}");
                }
            }

            // Closed properly, there is no log at all.
            drop(conn);
            let closed = fs::read(source.path()).unwrap();
            assert_android_refused(&open_error(&source.path()), reason);
            assert!(fs::read(source.path()).unwrap() == closed, "{name} {mode}");
            let kept: String = source
                .connect()
                .query_row("SELECT description FROM episode", [], |r| r.get(0))
                .unwrap();
            assert_eq!(kept, "notes");
        }
    }
}

#[test]
fn every_way_of_migrating_refuses_an_android_library() {
    let conn = || {
        let conn = Connection::open_in_memory().unwrap();
        native_library(&conn, "android_migration");
        conn
    };
    for migrate in [schema::migrate_all, |c: &mut Connection| {
        schema::migrate_shared_up_to(c, 1)
    }] {
        let mut conn = conn();
        let error = migrate(&mut conn).unwrap_err().into();
        assert_android_refused(&error, "hasn't prepared");
        let journal = "SELECT count(*) FROM sqlite_schema WHERE name = '_podlist_migrations'";
        let made: i64 = conn.query_row(journal, [], |r| r.get(0)).unwrap();
        assert_eq!(made, 0);
    }
    let error = LocalDatabase::from_connection(conn()).err().unwrap();
    assert_android_refused(&error, "hasn't prepared");
}

#[test]
fn migrations_stop_when_kotlin_takes_the_library_back() {
    for (name, returned) in [
        ("returned", RETURNED.to_owned()),
        // The next loan is somebody else's to migrate.
        ("lent-again", LENT.replace(":1,", ":2,")),
    ] {
        let profile = Profile::new(&format!("mid-migration-{name}"));
        let conn = profile.connect();
        native_library(&conn, "android_migration");
        conn.execute_batch(&format!(
            "CREATE TABLE _podlist_migrations {JOURNAL};
             INSERT INTO _podlist_migrations SELECT * FROM android_migration;
             {LENT}
             CREATE TRIGGER take_back AFTER INSERT ON _podlist_migrations
             WHEN new.scope = 'portable' AND new.id = 2 BEGIN {returned} END;"
        ))
        .unwrap();
        let error = open_error(&profile.path());
        assert_android_refused(
            &error,
            if name == "returned" {
                "taken it back"
            } else {
                "changed hands"
            },
        );
        let last = "SELECT max(id) FROM _podlist_migrations WHERE scope = 'portable'";
        assert_eq!(conn.query_row(last, [], |r| r.get::<_, i64>(0)).unwrap(), 2);
        let search = "SELECT count(*) FROM sqlite_schema WHERE name = 'episode_search'";
        assert_eq!(
            conn.query_row(search, [], |r| r.get::<_, i64>(0)).unwrap(),
            0
        );
    }
}

/// Kotlin also creates its journal before it fails on a table we already made.
#[test]
fn an_empty_android_journal_belongs_to_whoever_made_the_library() {
    let ours = Profile::new("ours-android");
    drop(LocalDatabase::open(ours.path()).unwrap());
    ours.connect()
        .execute_batch(&format!("CREATE TABLE android_migration {JOURNAL}"))
        .unwrap();
    LocalDatabase::open(ours.path())
        .unwrap()
        .set_meta("ours", "still")
        .unwrap();

    let android = Profile::new("new-android");
    android
        .connect()
        .execute_batch(&format!("CREATE TABLE android_migration {JOURNAL}"))
        .unwrap();
    assert_android_refused(&open_error(&android.path()), "hasn't prepared");
}
