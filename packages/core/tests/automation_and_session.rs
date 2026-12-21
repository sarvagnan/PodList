#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use podlist_core::automation::{PROTOCOL_VERSION, bridge_stdio, handle_jsonrpc_line, tool_catalog};
use podlist_core::domain::types::ResolvedAudioSettings;
use podlist_core::playback::{AudioDecoder, AudioInput};
use podlist_core::session::{
    Command, Event, PanelState, RustSession, SessionBackend, SessionConfig, local_source_label,
};
use serde_json::{Value, json};
use std::io::Cursor;
use std::time::{Duration, Instant};

fn wait_for_event(
    rx: &async_channel::Receiver<Event>,
    mut pred: impl FnMut(&Event) -> bool,
) -> Event {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Ok(evt) = rx.try_recv()
            && pred(&evt)
        {
            return evt;
        }
        assert!(Instant::now() < deadline, "timed out waiting for event");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn mcp_handler_enforces_2026_07_28_and_lists_16_tools() {
    assert_eq!(tool_catalog().len(), 16);

    // Initialize handshake is rejected with -32022.
    let init_req = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": { "protocolVersion": "2024-11-05" }
    })
    .to_string();
    let init_resp: Value =
        serde_json::from_str(&handle_jsonrpc_line(&init_req, |_, _| Ok(json!({}))).unwrap())
            .unwrap();
    assert_eq!(init_resp["error"]["code"], -32022);

    // Notifications produce no response.
    let notif = json!({
        "jsonrpc": "2.0",
        "method": "notifications/initialized"
    })
    .to_string();
    assert!(handle_jsonrpc_line(&notif, |_, _| Ok(json!({}))).is_none());

    // tools/list returns all 16 tools with _meta serverInfo.
    let list_req = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/list",
        "params": {
            "_meta": {
                "io.modelcontextprotocol/protocolVersion": PROTOCOL_VERSION,
                "io.modelcontextprotocol/clientCapabilities": {}
            }
        }
    })
    .to_string();
    let list_resp: Value =
        serde_json::from_str(&handle_jsonrpc_line(&list_req, |_, _| Ok(json!({}))).unwrap())
            .unwrap();
    assert_eq!(list_resp["result"]["tools"].as_array().unwrap().len(), 16);
    assert_eq!(
        list_resp["result"]["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "PodList"
    );
}

#[test]
fn rust_session_standalone_panels_and_live_mcp_ipc_roundtrip() {
    let dir = std::env::temp_dir().join(format!("podlist-core-mcp-test-{}", uuid::Uuid::new_v4()));
    let opened = RustSession::open_with_config(SessionConfig {
        data_dir: Some(dir.clone()),
        muted: true,
        mcp_enabled: Some(true),
        cli_enabled: None,
        use_memory_secrets: true,
    });

    opened.backend.send(Command::new("start", "", "", 0.0));
    let initial = wait_for_event(&opened.events, |e| matches!(e, Event::Library(_)));
    if let Event::Library(lib) = initial {
        assert!(!lib.busy);
        assert!(lib.source.is_empty());
    }

    opened.backend.send(Command::new("standalone", "", "", 0.0));
    let standalone = wait_for_event(
        &opened.events,
        |e| matches!(e, Event::Library(lib) if lib.source == local_source_label()),
    );
    if let Event::Library(lib) = standalone {
        assert!(lib.items.iter().any(|i| i.scope == "playlist"));
    }

    opened
        .backend
        .send(Command::new("create", "", "On my Mac", 0.0));
    wait_for_event(
        &opened.events,
        |e| matches!(e, Event::Library(lib) if lib.title == "On my Mac"),
    );

    // Bridge stdio JSON-RPC to the live RustSession over the portable IPC socket/port.
    let meta = json!({
        "io.modelcontextprotocol/protocolVersion": PROTOCOL_VERSION,
        "io.modelcontextprotocol/clientCapabilities": {}
    });
    let reqs = format!(
        "{}\n{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/list",
            "params": { "_meta": meta }
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": { "_meta": meta, "name": "list_playlists", "arguments": {} }
        })
    );
    let mut output = Vec::new();
    bridge_stdio(&dir, Cursor::new(reqs.as_bytes()), &mut output).expect("MCP IPC bridge works");
    let lines: Vec<Value> = String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["result"]["tools"].as_array().unwrap().len(), 16);
    assert!(
        lines[1]["result"]["structuredContent"]
            .to_string()
            .contains("On my Mac")
    );

    // Exercise secondary native panels.
    for action in ["settings", "guide", "subscribe", "stats", "tools"] {
        opened.backend.send(Command::new(action, "views", "", 0.0));
        wait_for_event(
            &opened.events,
            |e| matches!(e, Event::Panel(p) if !matches!(p, PanelState::None)),
        );
    }

    // Undo removes the created playlist.
    opened.backend.send(Command::new("undo", "", "", 0.0));
    wait_for_event(
        &opened.events,
        |e| matches!(e, Event::Library(lib) if !lib.items.iter().any(|i| i.name == "On my Mac")),
    );

    opened.backend.send(Command::new("quit", "", "", 0.0));
    opened
        .closed
        .recv_blocking()
        .expect("session closes cleanly");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn symphonia_decodes_and_seeks_demo_silent_mp3() {
    // Exact MPEG-2 Layer III silent frame used by `packages/web/ui-flows/demo.mjs`.
    let mut frame = [0u8; 36];
    frame[0..4].copy_from_slice(&[0xff, 0xf3, 0x18, 0xc0]);
    let count = (120.0_f64 / 0.036_f64).ceil() as usize;
    let mut mp3 = Vec::with_capacity(count * 36);
    for _ in 0..count {
        mp3.extend_from_slice(&frame);
    }

    let mut dec = AudioDecoder::open(
        AudioInput::Memory {
            bytes: mp3,
            hint: Some("mp3".into()),
        },
        48_000,
        1.0,
        &ResolvedAudioSettings::default(),
    )
    .expect("demo silent mp3 opens cleanly");

    let mut pcm = Vec::new();
    assert!(dec.decode_next_into(&mut pcm).unwrap());
    assert!(!pcm.is_empty());

    let pos = dec.seek(17.0).expect("seek to 17s succeeds");
    assert!(
        (16.0..=18.5).contains(&pos),
        "expected seek position near 17s, got {pos}"
    );
}
