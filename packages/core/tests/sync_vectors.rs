#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use podlist_core::domain::protocol::{Replica, ReplicaEvent};
use podlist_core::domain::types::{Change, Operation, PlaybackSettings, State, Subscription};
use podlist_core::platform::MemorySecretsStore;
use podlist_core::storage::LocalDatabase;
use podlist_core::sync::{
    AccessError, PairingLink, ServerAccess, ServerAddress, ServerSession, SyncClient,
    SyncCompatibilityFailure, SyncError, SyncTransport, export_opml, import_opml_bytes,
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::VecDeque;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

fn protocol_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../domain/protocol")
}

#[test]
fn server_address_validation_enforces_strict_https() {
    let valid = ServerAddress::parse("https://podlist.example.ts.net/", false).unwrap();
    assert_eq!(valid.origin(), "https://podlist.example.ts.net");
    assert_eq!(
        valid.websocket_url("/api/live").unwrap(),
        "wss://podlist.example.ts.net/api/live"
    );

    assert_eq!(
        ServerAddress::parse("http://podlist.example.ts.net", false),
        Err(AccessError::InvalidOrigin)
    );
    assert_eq!(
        ServerAddress::parse("https://user:pass@podlist.example.ts.net", false),
        Err(AccessError::InvalidOrigin)
    );
    assert_eq!(
        ServerAddress::parse("https://podlist.example.ts.net/path", false),
        Err(AccessError::InvalidOrigin)
    );
    assert_eq!(
        ServerAddress::parse("https://podlist.example.ts.net?q=1", false),
        Err(AccessError::InvalidOrigin)
    );
    assert_eq!(
        ServerAddress::parse("https://podlist.example.ts.net#frag", false),
        Err(AccessError::InvalidOrigin)
    );

    let local = ServerAddress::parse("http://127.0.0.1:8787", true).unwrap();
    assert_eq!(local.origin(), "http://127.0.0.1:8787");
    assert_eq!(
        local.websocket_url("/api/live").unwrap(),
        "ws://127.0.0.1:8787/api/live"
    );
    assert_eq!(
        ServerAddress::parse("http://127.0.0.1:8787", false),
        Err(AccessError::InvalidOrigin)
    );
}

#[test]
fn pairing_link_and_server_identity_verification() {
    let server_a = "11111111-1111-4111-8111-111111111111";
    let server_b = "22222222-2222-4222-8222-222222222222";
    let link_str =
        format!("https://podlist.example.ts.net/devices#pair=K7QM-2XFD&server={server_a}");
    let link = PairingLink::parse(&link_str).expect("valid pairing link");
    assert_eq!(link.origin, "https://podlist.example.ts.net");
    assert_eq!(link.code, "K7QM-2XFD");
    assert_eq!(link.server_id, server_a);

    let store = Arc::new(MemorySecretsStore::default());
    let access = ServerAccess::new(store);
    let addr = ServerAddress::parse("https://podlist.example.ts.net", false).unwrap();

    let session = access
        .pair_with_transport(&addr, &link_str, "Test Mac", |body| {
            let parsed: Value = serde_json::from_str(body).unwrap();
            assert_eq!(parsed["action"], "pair");
            assert_eq!(parsed["native"], true);
            assert_eq!(parsed["code"], "K7QM-2XFD");
            assert_eq!(parsed["serverId"], server_a);
            Ok(serde_json::to_string(&ServerSession {
                token: "tok-123".into(),
                server_id: server_a.into(),
            })
            .unwrap())
        })
        .unwrap();
    assert_eq!(session.token, "tok-123");
    assert_eq!(
        access.bearer_header(addr.origin()).as_deref(),
        Some("Bearer tok-123")
    );

    let rogue_link =
        format!("https://podlist.example.ts.net/devices#pair=ABCD-1234&server={server_b}");
    let err = access
        .pair_with_transport(&addr, &rogue_link, "Test Mac", |_| {
            panic!("should reject before network call")
        })
        .unwrap_err();
    assert_eq!(err, AccessError::ServerIdentityMismatch);

    access.clear(addr.origin()).unwrap();
    assert!(access.bearer_header(addr.origin()).is_none());
}

struct MockStep {
    expected_path: String,
    response: Result<String, SyncError>,
    during: Option<Operation>,
}

struct MockTransport {
    queue: Mutex<VecDeque<MockStep>>,
    db_path: Option<PathBuf>,
}

impl SyncTransport for MockTransport {
    fn request(&self, _method: &str, path: &str, _body: Option<&str>) -> Result<String, SyncError> {
        let step = self
            .queue
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| panic!("unexpected request to {path}"));
        assert_eq!(path, step.expected_path, "request path mismatch");
        if let (Some(op), Some(db_path)) = (step.during, &self.db_path) {
            let mut conn = LocalDatabase::open(db_path).unwrap();
            let replica = SyncClient::<MockTransport>::load_replica(&conn).unwrap();
            let next = replica.commit(ReplicaEvent::Edit {
                operation: Box::new(op.clone()),
                server_version: 12,
            });
            conn.append_outbox(&op).unwrap();
            conn.save_state(&next.local).unwrap();
        }
        step.response
    }
}

#[test]
fn sync_engine_vectors_match() {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct RawRequest {
        path: String,
        response: Option<Value>,
        failure: Option<Value>,
        during: Option<Operation>,
    }
    #[derive(Deserialize)]
    struct ExpectedReplica {
        confirmed: State,
        local: State,
        outbox: Vec<Operation>,
        user: i64,
        library: i64,
    }
    #[derive(Deserialize)]
    struct Step {
        action: String,
        operation: Option<Operation>,
        version: Option<i64>,
        refused: Option<bool>,
        requests: Option<Vec<RawRequest>>,
        failure: Option<Value>,
        expected: ExpectedReplica,
    }
    #[derive(Deserialize)]
    struct File {
        steps: Vec<Step>,
    }

    let raw = fs::read_to_string(protocol_dir().join("sync-engine.json")).unwrap();
    let file: File = serde_json::from_str(&raw).unwrap();

    let tmp_db = std::env::temp_dir().join("podlist-sync-engine-vector.sqlite");
    let _ = fs::remove_file(&tmp_db);
    let _ = fs::remove_file(tmp_db.with_extension("sqlite-wal"));
    let _ = fs::remove_file(tmp_db.with_extension("sqlite-shm"));

    let mut db = LocalDatabase::open(&tmp_db).unwrap();
    db.set_meta("registered", "true").unwrap();
    db.set_meta("serverProtocolVersion", "4").unwrap();
    db.save_state(&State::initial(PlaybackSettings::default()))
        .unwrap();
    db.set_meta(
        "confirmedState",
        &serde_json::to_string(&State::initial(PlaybackSettings::default())).unwrap(),
    )
    .unwrap();

    let transport = Arc::new(MockTransport {
        queue: Mutex::new(VecDeque::new()),
        db_path: Some(tmp_db.clone()),
    });

    struct SharedMock(Arc<MockTransport>);
    impl SyncTransport for SharedMock {
        fn request(&self, m: &str, p: &str, b: Option<&str>) -> Result<String, SyncError> {
            self.0.request(m, p, b)
        }
    }

    let mut client = SyncClient::new(SharedMock(transport.clone()));

    for (idx, step) in file.steps.into_iter().enumerate() {
        match step.action.as_str() {
            "edit" => {
                let op = step.operation.unwrap();
                let ver = step.version.unwrap();
                db.set_meta("serverProtocolVersion", &ver.to_string())
                    .unwrap();
                let replica = SyncClient::<SharedMock>::load_replica(&db).unwrap();
                let before_len = replica.outbox.len();
                let next = replica.commit(ReplicaEvent::Edit {
                    operation: Box::new(op.clone()),
                    server_version: ver,
                });
                let was_refused = next.outbox.len() == before_len;
                assert_eq!(
                    Some(was_refused),
                    step.refused,
                    "refused mismatch at step {idx}"
                );
                if !was_refused {
                    db.append_outbox(&op).unwrap();
                    db.save_state(&next.local).unwrap();
                }
            }
            "retry" | "sync" => {
                if step.action == "retry" {
                    client.retry();
                }
                let reqs = step.requests.unwrap_or_default();
                {
                    let mut q = transport.queue.lock().unwrap();
                    q.clear();
                    for r in reqs {
                        let response = if let Some(fail) = r.failure {
                            if fail.as_str() == Some("offline") {
                                Err(SyncError::Network("offline".into()))
                            } else if let Some(tag) = fail
                                .as_str()
                                .filter(|s| matches!(*s, "UpdateRequired" | "UnsupportedOperation"))
                            {
                                Err(SyncError::Compatibility(SyncCompatibilityFailure {
                                    tag: tag.to_string(),
                                    minimum_protocol_version: None,
                                    server_protocol_version: None,
                                }))
                            } else if let Ok(compat) =
                                serde_json::from_value::<SyncCompatibilityFailure>(fail.clone())
                            {
                                Err(SyncError::Compatibility(compat))
                            } else {
                                Err(SyncError::Network(fail.to_string()))
                            }
                        } else {
                            Ok(serde_json::to_string(&r.response.unwrap()).unwrap())
                        };
                        q.push_back(MockStep {
                            expected_path: r.path,
                            response,
                            during: r.during,
                        });
                    }
                }
                let res = client.sync(&mut db, "Test Device");
                if step.failure.is_some() {
                    assert!(res.is_err(), "expected failure at step {idx}");
                } else {
                    res.unwrap_or_else(|e| panic!("sync failed at step {idx}: {e}"));
                }
            }
            other => panic!("unknown sync-engine action '{other}'"),
        }

        let got: Replica = SyncClient::<SharedMock>::load_replica(&db).unwrap();
        assert_eq!(
            got.confirmed, step.expected.confirmed,
            "confirmed mismatch at step {idx}"
        );
        assert_eq!(
            got.local, step.expected.local,
            "local mismatch at step {idx}"
        );
        assert_eq!(
            got.outbox, step.expected.outbox,
            "outbox mismatch at step {idx}"
        );
        assert_eq!(
            got.user, step.expected.user,
            "user cursor mismatch at step {idx}"
        );
        assert_eq!(
            got.library, step.expected.library,
            "library cursor mismatch at step {idx}"
        );
    }

    drop(db);
    let _ = fs::remove_file(&tmp_db);
    let _ = fs::remove_file(tmp_db.with_extension("sqlite-wal"));
    let _ = fs::remove_file(tmp_db.with_extension("sqlite-shm"));
}

#[test]
fn standalone_opml_export_import_round_trip() {
    let mut db = LocalDatabase::open_in_memory().unwrap();
    db.upsert_subscriptions(&[Subscription {
        id: "sub-1".into(),
        feed_url: "https://example.test/feed.xml".into(),
        website_url: None,
        title: "Example & Show".into(),
        author: None,
        description: None,
        artwork: None,
        subscribed_at: 100,
        unsubscribed_at: None,
        played_threshold: None,
        playback_settings: Default::default(),
    }])
    .unwrap();
    let opml_xml = export_opml(&db).unwrap();
    let imported = import_opml_bytes(opml_xml.as_bytes()).unwrap();
    assert_eq!(imported.len(), 1);
    assert_eq!(imported[0].feed_url, "https://example.test/feed.xml");
    assert_eq!(imported[0].title, "Example & Show");

    SyncClient::<MockTransport>::record_edit(
        &mut db,
        "local-device",
        Change::SetStar {
            episode_id: "ep-1".into(),
            starred: true,
        },
        1234,
        true,
    )
    .unwrap();
    let state = db.load_state().unwrap();
    assert!(state.episode_states["ep-1"].starred);
    assert!(db.load_outbox().unwrap().is_empty());
}

#[test]
fn multi_client_storage_and_sync_parity() {
    use podlist_core::domain::id3_chapters::parse_json_chapters;
    use podlist_core::domain::types::{Chapter, Episode, EpisodeState, Played, PlayedSource};

    let tmp_db = std::env::temp_dir().join("podlist-multi-client-parity.sqlite");
    let _ = fs::remove_file(&tmp_db);
    let _ = fs::remove_file(tmp_db.with_extension("sqlite-wal"));
    let _ = fs::remove_file(tmp_db.with_extension("sqlite-shm"));

    let mut db = LocalDatabase::open(&tmp_db).unwrap();

    // 1. episode_state.played_source writes full Played JSON (Sql.ts/Apple/Android format)
    //    and reads both full Played JSON and legacy PlayedSource JSON.
    let mut state = State::initial(PlaybackSettings::default());
    state.episode_states.insert(
        "ep-full".into(),
        EpisodeState {
            episode_id: "ep-full".into(),
            played: Some(Played {
                at: 5_000,
                source: PlayedSource::User {},
            }),
            starred: false,
        },
    );
    db.save_state(&state).unwrap();
    let stored_raw: String = db
        .connection()
        .query_row(
            "SELECT played_source FROM episode_state WHERE episode_id = 'ep-full'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let parsed_full: Played = serde_json::from_str(&stored_raw).unwrap();
    assert_eq!(parsed_full.at, 5_000);
    assert_eq!(parsed_full.source, PlayedSource::User {});

    // Insert a legacy PlayedSource-only row and verify load_state still handles it seamlessly.
    db.connection()
        .execute(
            "INSERT INTO episode_state (episode_id, played_at, played_source, starred) VALUES ('ep-legacy', 6000, '{\"_tag\":\"User\"}', 0)",
            [],
        )
        .unwrap();
    let loaded = db.load_state().unwrap();
    assert_eq!(
        loaded.episode_states["ep-full"].played,
        Some(Played {
            at: 5_000,
            source: PlayedSource::User {}
        })
    );
    assert_eq!(
        loaded.episode_states["ep-legacy"].played,
        Some(Played {
            at: 6_000,
            source: PlayedSource::User {}
        })
    );

    // 2. upsert_episodes preserves cached chapters when incoming chapters are empty & audio unchanged,
    //    and resets chapters_fetched_at when audio_url changes.
    db.upsert_subscriptions(&[Subscription {
        id: "sub-1".into(),
        feed_url: "https://example.test/feed.xml".into(),
        website_url: None,
        title: "Show".into(),
        author: None,
        description: None,
        artwork: None,
        subscribed_at: 100,
        unsubscribed_at: None,
        played_threshold: None,
        playback_settings: Default::default(),
    }])
    .unwrap();
    let ep = Episode {
        id: "ep-ch".into(),
        subscription_id: "sub-1".into(),
        guid: "g1".into(),
        title: "Episode".into(),
        description: String::new(),
        published: 1000,
        duration: Some(300.0),
        audio_url: "https://example.test/a.mp3".into(),
        website_url: None,
        artwork: None,
        chapters: vec![Chapter {
            start: 0.0,
            title: "Intro".into(),
            artwork: None,
            url: None,
        }],
        audio_updated_at: Some(1000),
    };
    db.upsert_episodes(std::slice::from_ref(&ep)).unwrap();
    db.save_fetched_chapters(&ep.id, &ep.chapters, None, Some(9999), None, &ep.audio_url)
        .unwrap();

    // Catalogue update with empty chapters + same audio keeps local chapters & fetched_at.
    let mut ep_empty_chapters = ep.clone();
    ep_empty_chapters.chapters = Vec::new();
    db.upsert_episodes(&[ep_empty_chapters]).unwrap();
    let detail = db.episode_detail("ep-ch").unwrap().unwrap();
    assert_eq!(detail.episode.chapters.len(), 1);
    assert_eq!(detail.episode.chapters[0].title, "Intro");
    let fetched: Option<i64> = db
        .connection()
        .query_row(
            "SELECT chapters_fetched_at FROM episode WHERE id = 'ep-ch'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(fetched, Some(9999));

    // Audio replacement clears chapters & resets chapters_fetched_at.
    let mut ep_new_audio = ep;
    ep_new_audio.chapters = Vec::new();
    ep_new_audio.audio_url = "https://example.test/b.mp3".into();
    db.upsert_episodes(&[ep_new_audio]).unwrap();
    let detail2 = db.episode_detail("ep-ch").unwrap().unwrap();
    assert!(detail2.episode.chapters.is_empty());
    let fetched2: Option<i64> = db
        .connection()
        .query_row(
            "SELECT chapters_fetched_at FROM episode WHERE id = 'ep-ch'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(fetched2, None);

    // 3. Concurrent read-only WAL connection + podlist_fold scalar function + InterruptHandle.
    let ro = LocalDatabase::open_read_only(&tmp_db).unwrap();
    let _handle = ro.interrupt_handle();
    let folded: String = ro
        .connection()
        .query_row("SELECT podlist_fold('Café Résumé')", [], |r| r.get(0))
        .unwrap();
    assert_eq!(folded, "cafe resume");

    // 4. Android emulator 10.0.2.2 loopback + panel URL + Podcasting 2.0 JSON chapters.
    let emu_addr = ServerAddress::parse("http://10.0.2.2:8787", true).unwrap();
    assert_eq!(emu_addr.origin(), "http://10.0.2.2:8787");
    let access = ServerAccess::new(Arc::new(MemorySecretsStore::default()));
    let panel = access
        .panel_url_with_transport(&emu_addr, |_| Ok(r#"{"ticket":"abc+123"}"#.into()))
        .unwrap();
    assert_eq!(panel, "http://10.0.2.2:8787/devices#manage=abc%2B123");

    let json_ch = parse_json_chapters(
        r#"{"chapters":[{"startTime":30,"title":"Part 2"},{"startTime":0,"title":"Intro","img":"https://example.test/c.jpg"},{"startTime":10,"title":"Hidden","toc":false}]}"#,
    );
    assert_eq!(json_ch.len(), 2);
    assert_eq!(json_ch[0].title, "Intro");
    assert_eq!(json_ch[1].title, "Part 2");

    drop(ro);
    drop(db);
    let _ = fs::remove_file(&tmp_db);
    let _ = fs::remove_file(tmp_db.with_extension("sqlite-wal"));
    let _ = fs::remove_file(tmp_db.with_extension("sqlite-shm"));
}

#[test]
fn failed_edit_rolls_back_library_sequence_journal_and_outbox() {
    use podlist_core::sync::HttpTransport;
    for standalone in [false, true] {
        let mut db = LocalDatabase::open_in_memory().unwrap();
        let before = db.load_state().unwrap();
        db.connection()
            .execute_batch(
                "CREATE TRIGGER fail_write BEFORE INSERT ON episode_state
             BEGIN SELECT RAISE(ABORT, 'simulated disk failure'); END;",
            )
            .unwrap();
        let change = Change::MarkPlayed {
            episode_id: "id".into(),
            source: podlist_core::domain::types::PlayedSource::User {},
        };
        assert!(
            SyncClient::<HttpTransport>::record_edit(
                &mut db,
                "tester",
                change.clone(),
                1000,
                standalone
            )
            .is_err()
        );
        assert_eq!(db.load_state().unwrap(), before);
        assert!(db.load_outbox().unwrap().is_empty());
        for key in [
            "nextSequence",
            "confirmedState",
            "playlistLogBase",
            "playlistLogNext",
        ] {
            assert!(db.get_meta(key).unwrap().is_none());
        }
        db.connection()
            .execute_batch("DROP TRIGGER fail_write")
            .unwrap();
        let edit =
            SyncClient::<HttpTransport>::record_edit(&mut db, "tester", change, 1000, standalone)
                .unwrap()
                .unwrap();
        assert_eq!(edit.sequence, 0);
        assert_eq!(db.load_outbox().unwrap().len(), usize::from(!standalone));
        assert!(
            db.load_state().unwrap().episode_states["id"]
                .played
                .is_some()
        );
    }
}

#[test]
fn edits_from_two_connections_never_overwrite_each_other() {
    let dir = std::env::temp_dir().join(format!("podlist-atomic-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("library.sqlite");
    drop(LocalDatabase::open(&path).unwrap());
    // The session records an edit while the sync thread merges State. Each reads the
    // whole State before writing it back.
    let threads: Vec<_> = ["a", "b"]
        .into_iter()
        .map(|name| {
            let path = path.clone();
            std::thread::spawn(move || {
                let mut db = LocalDatabase::open(&path).unwrap();
                for i in 0..60 {
                    let change = Change::SetStar {
                        episode_id: format!("{name}-{i}"),
                        starred: true,
                    };
                    SyncClient::<podlist_core::sync::HttpTransport>::record_edit(
                        &mut db,
                        "device",
                        change,
                        1_000 + i,
                        false,
                    )
                    .unwrap();
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().unwrap();
    }
    let db = LocalDatabase::open(&path).unwrap();
    assert_eq!(db.load_state().unwrap().episode_states.len(), 120);
    let outbox = db.load_outbox().unwrap();
    let sequences: std::collections::HashSet<_> = outbox.iter().map(|o| o.sequence).collect();
    assert_eq!((outbox.len(), sequences.len()), (120, 120));
    let _ = std::fs::remove_dir_all(&dir);
}
