#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use podlist_core::playback::audio_dsp_available;
use podlist_core::session::{
    Command, Event, Library, Player, RustSession, SessionBackend, SessionConfig,
};

#[test]
fn command_wire_format_matches_swift_bridge() {
    let cmd = Command::new("play", "ep-1", "default", 42.5);
    let json = serde_json::to_value(&cmd).expect("serialize command");
    assert_eq!(
        json,
        serde_json::json!({
            "action": "play",
            "id": "ep-1",
            "value": "default",
            "number": 42.5,
        })
    );
    let round_trip: Command = serde_json::from_value(json).expect("deserialize command");
    assert_eq!(round_trip, cmd);
}

#[test]
fn event_wire_format_parses_swift_payloads() {
    assert_eq!(
        serde_json::from_str::<Event>(r#"{"kind":"closed"}"#).unwrap(),
        Event::Closed
    );
    assert_eq!(
        serde_json::from_str::<Event>(r#"{"kind":"selectall"}"#).unwrap(),
        Event::SelectAll
    );
    assert_eq!(
        serde_json::from_str::<Event>(r#"{"kind":"sidebar"}"#).unwrap(),
        Event::Sidebar
    );
    assert_eq!(
        serde_json::from_str::<Event>(r#"{"kind":"inspector"}"#).unwrap(),
        Event::Inspector
    );
    assert_eq!(
        serde_json::from_str::<Event>(
            r#"{"kind":"artwork","url":"https://example.com/a.jpg","png":"AA=="}"#
        )
        .unwrap(),
        Event::Artwork {
            url: "https://example.com/a.jpg".into(),
            png: "AA==".into(),
        }
    );
    assert_eq!(
        serde_json::from_str::<Event>(r#"{"kind":"notes","id":"ep-1","notes":"Hello"}"#).unwrap(),
        Event::Notes {
            id: "ep-1".into(),
            notes: "Hello".into(),
        }
    );
    assert_eq!(
        serde_json::from_str::<Event>(r#"{"kind":"error","message":"Oops"}"#).unwrap(),
        Event::Error {
            message: "Oops".into(),
        }
    );

    let rows: Event = serde_json::from_str(
        r#"{"kind":"rows","generation":3,"offset":64,"rows":[{"id":"ep-65","title":"Ep 65","starred":true}]}"#,
    )
    .unwrap();
    match rows {
        Event::Rows {
            generation,
            offset,
            rows,
            error,
        } => {
            assert_eq!(generation, 3);
            assert_eq!(offset, 64);
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].id, "ep-65");
            assert!(rows[0].starred);
            assert!(error.is_empty());
        }
        other => panic!("unexpected event: {other:?}"),
    }

    let library: Event = serde_json::from_str(
        r#"{"kind":"library","revision":7,"generation":2,"block":64,"scope":"all","title":"All Episodes","total":500}"#,
    )
    .unwrap();
    assert_eq!(
        library,
        Event::Library(Library {
            revision: 7,
            generation: 2,
            block: 64,
            scope: "all".into(),
            title: "All Episodes".into(),
            total: 500,
            ..Default::default()
        })
    );

    let player: Event = serde_json::from_str(
        r#"{"kind":"player","id":"ep-1","playing":true,"speed":1.5,"chapters":1,"chapter_list":[{"title":"Intro","start":0.0}]}"#,
    )
    .unwrap();
    match player {
        Event::Player(p) => {
            assert_eq!(p.id, "ep-1");
            assert!(p.playing);
            assert_eq!(p.speed, 1.5);
            assert_eq!(p.chapters, 1);
            assert_eq!(p.chapter_list.len(), 1);
            assert_eq!(p.chapter_list[0].title, "Intro");
        }
        other => panic!("unexpected event: {other:?}"),
    }
}

#[test]
fn rust_session_lifecycle_and_quit_ack() {
    let dir = std::env::temp_dir().join(format!("podlist-core-proto-{}", uuid::Uuid::new_v4()));
    let opened = RustSession::open_with_config(SessionConfig {
        data_dir: Some(dir.clone()),
        muted: true,
        mcp_enabled: Some(false),
        cli_enabled: None,
        use_memory_secrets: true,
    });
    opened.backend.send(Command::new("start", "", "", 0.0));

    assert_eq!(
        opened.events.recv_blocking().unwrap(),
        Event::Library(Library {
            block: 64,
            scope: "all".into(),
            title: "All Episodes".into(),
            ..Default::default()
        })
    );
    assert_eq!(
        opened.events.recv_blocking().unwrap(),
        Event::Player(Player {
            speed: 1.0,
            all_speed: 1.0,
            ..Default::default()
        })
    );

    opened.backend.send(Command::new("sidebar", "", "", 0.0));
    assert_eq!(opened.events.recv_blocking().unwrap(), Event::Sidebar);

    opened.backend.send(Command::new("inspector", "", "", 0.0));
    assert_eq!(opened.events.recv_blocking().unwrap(), Event::Inspector);

    opened.backend.send(Command::new("selectAll", "", "", 0.0));
    assert_eq!(opened.events.recv_blocking().unwrap(), Event::SelectAll);

    opened
        .backend
        .send(Command::new("nonexistentAction", "", "", 0.0));
    match opened.events.recv_blocking().unwrap() {
        Event::Error { message } => assert!(message.contains("nonexistentAction")),
        other => panic!("expected error for unknown action, got {other:?}"),
    }

    opened.backend.send(Command::new("quit", "", "", 0.0));
    assert_eq!(opened.events.recv_blocking().unwrap(), Event::Closed);
    opened.closed.recv_blocking().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn core_links_podlist_audio_safely() {
    assert!(audio_dsp_available());
}
