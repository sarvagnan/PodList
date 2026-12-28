#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The `podlist` command's own listener: separate from MCP, off by default,
//! with a private extended action set that MCP never lists or accepts.
#[path = "support/events.rs"]
mod events;

use events::wait_for_event;
use podlist_core::automation::{
    BridgeError, CLI_TOOLS, Endpoint, PROTOCOL_VERSION, bridge_endpoint, cli_tool_catalog,
    handle_jsonrpc_line, handle_jsonrpc_line_for, start_listener, tool_catalog,
};
use podlist_core::session::{
    Command, Event, PanelState, RustSession, SessionBackend, SessionConfig, local_source_label,
};
use serde_json::{Value, json};
use std::io::{self, Cursor, Write};
use std::path::Path;

fn names(tools: &[Value]) -> Vec<String> {
    tools
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_owned())
        .collect()
}

fn request(id: u64, method: &str, params: Value) -> String {
    let mut params = params;
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": PROTOCOL_VERSION,
        "io.modelcontextprotocol/clientCapabilities": {}
    });
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
}

fn call(name: &str, arguments: Value) -> String {
    request(
        1,
        "tools/call",
        json!({"name": name, "arguments": arguments}),
    )
}

#[test]
fn mcp_catalog_is_unchanged_and_cli_catalog_adds_private_tools() {
    let mcp = names(&tool_catalog());
    assert_eq!(mcp.len(), 16);
    assert!(CLI_TOOLS.iter().all(|t| !mcp.iter().any(|m| m == t)));
    let cli = names(&cli_tool_catalog());
    let mut expected: Vec<String> = mcp
        .iter()
        .cloned()
        .chain(CLI_TOOLS.map(String::from))
        .collect();
    expected.sort();
    assert_eq!(cli, expected);
    // The 16 shared schemas are identical on both listeners.
    for tool in tool_catalog() {
        assert!(cli_tool_catalog().contains(&tool), "{}", tool["name"]);
    }
}

#[test]
fn mcp_rejects_cli_only_tools_before_calling_the_app() {
    for tool in CLI_TOOLS {
        let reply = handle_jsonrpc_line(&call(tool, json!({})), |_, _| {
            panic!("MCP must not forward {tool}")
        })
        .unwrap();
        let reply: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(reply["error"]["code"], -32602, "{tool}");
    }
}

#[test]
fn cli_validates_speed_and_seek_arguments() {
    let run = |name: &str, args: Value| -> Value {
        let reply = handle_jsonrpc_line_for(Endpoint::Cli, &call(name, args), |tool, args| {
            Ok(json!({"tool": tool, "args": args}))
        })
        .unwrap();
        serde_json::from_str(&reply).unwrap()
    };
    for (name, args) in [
        ("set_speed", json!({"speed": 1.25})),
        ("set_speed", json!({"speed": 3})),
        ("seek", json!({"position": 90.5})),
        ("seek", json!({"offset": -15})),
        ("undo", json!({})),
        ("redo", json!({})),
    ] {
        let reply = run(name, args.clone());
        assert_eq!(reply["result"]["isError"], false, "{name} {args}");
        assert_eq!(reply["result"]["structuredContent"]["args"], args);
    }
    for (name, args) in [
        ("set_speed", json!({})),
        ("set_speed", json!({"speed": 0.25})),
        ("set_speed", json!({"speed": 3.5})),
        ("set_speed", json!({"speed": "1.5"})),
        ("seek", json!({"position": -1})),
        ("seek", json!({"offset": 2_000_000})),
        ("seek", json!({"when": 1})),
        ("undo", json!({"steps": 2})),
    ] {
        let reply = run(name, args.clone());
        assert_eq!(reply["result"]["isError"], true, "{name} {args}");
    }
    let list = handle_jsonrpc_line_for(
        Endpoint::Cli,
        &request(2, "tools/list", json!({})),
        |_, _| unreachable!(),
    )
    .unwrap();
    let list: Value = serde_json::from_str(&list).unwrap();
    assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 20);
}

fn bridge(dir: &Path, endpoint: Endpoint, line: String) -> Result<Value, BridgeError> {
    let mut output = Vec::new();
    bridge_endpoint(dir, endpoint, Cursor::new(line + "\n"), &mut output)?;
    Ok(serde_json::from_slice(&output).unwrap())
}

fn cli(dir: &Path, name: &str, args: Value) -> Value {
    bridge(dir, Endpoint::Cli, call(name, args)).expect("CLI listener answers")["result"].clone()
}

fn playlist_names(event: &Event) -> Option<Vec<String>> {
    let Event::Library(lib) = event else {
        return None;
    };
    Some(
        lib.items
            .iter()
            .filter(|i| i.scope == "playlist")
            .map(|i| i.name.clone())
            .collect(),
    )
}

#[test]
fn stopping_an_old_listener_cannot_remove_its_replacement() {
    let dir = std::env::temp_dir().join(format!("podlist-restart-{}", uuid::Uuid::new_v4()));
    let (calls, drained) = async_channel::unbounded();
    let old = start_listener(Endpoint::Mcp, dir.clone(), calls).unwrap();
    old.stop();
    let (calls, _rx) = async_channel::unbounded();
    let new = start_listener(Endpoint::Mcp, dir.clone(), calls).unwrap();
    // The old accept loop has exited and dropped its sender.
    assert!(drained.recv_blocking().is_err());
    drop(old);
    let tools = bridge(&dir, Endpoint::Mcp, request(1, "tools/list", json!({}))).unwrap();
    assert_eq!(tools["result"]["tools"].as_array().unwrap().len(), 16);
    drop(new);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn toggling_cli_revokes_existing_connections_even_after_restart() {
    let dir = std::env::temp_dir().join(format!("podlist-toggle-{}", uuid::Uuid::new_v4()));
    let opened = RustSession::open_with_config(SessionConfig {
        data_dir: Some(dir.clone()),
        muted: true,
        mcp_enabled: Some(true),
        cli_enabled: Some(true),
        use_memory_secrets: true,
    });
    for action in ["start", "standalone", "settings"] {
        opened.backend.send(Command::new(action, "", "", 0.0));
    }
    let settings = |enabled| {
        wait_for_event(
            &opened.events,
            |e| matches!(e, Event::Panel(PanelState::Settings(s)) if s.cli_enabled == enabled && s.mcp_enabled),
        );
    };
    settings(true);

    // The bridge flushes each reply before sending the next call on the same connection.
    struct Replies<F>(Vec<u8>, F);
    impl<F: FnMut(Value)> Write for Replies<F> {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            self.1(serde_json::from_slice(&self.0).unwrap());
            self.0.clear();
            Ok(())
        }
    }
    let mut count = 0;
    let mut replies = Replies(Vec::new(), |reply: Value| {
        count += 1;
        assert_eq!(reply["result"]["isError"], count != 1, "{reply}");
        if count <= 2 {
            let enable = count == 2;
            opened.backend.send(Command::new(
                "cliToggle",
                "",
                "",
                if enable { 1.0 } else { 0.0 },
            ));
            settings(enable);
        }
    });
    let input = format!("{}\n", call("list_playlists", json!({}))).repeat(3);
    bridge_endpoint(&dir, Endpoint::Cli, Cursor::new(input), &mut replies).unwrap();
    assert_eq!(count, 3);
    assert_eq!(cli(&dir, "list_playlists", json!({}))["isError"], false);
    let other = bridge(&dir, Endpoint::Mcp, call("list_playlists", json!({}))).unwrap();
    assert_eq!(other["result"]["isError"], false);
    opened.backend.send(Command::new("quit", "", "", 0.0));
    opened.closed.recv_blocking().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_listener_is_independent_of_mcp_and_shares_offline_undo() {
    let dir = std::env::temp_dir().join(format!(
        "podlist-cli-{}",
        &uuid::Uuid::new_v4().simple().to_string()[..8]
    ));
    let opened = RustSession::open_with_config(SessionConfig {
        data_dir: Some(dir.clone()),
        muted: true,
        mcp_enabled: Some(false),
        cli_enabled: Some(true),
        use_memory_secrets: true,
    });
    opened.backend.send(Command::new("start", "", "", 0.0));
    opened.backend.send(Command::new("standalone", "", "", 0.0));
    wait_for_event(
        &opened.events,
        |e| matches!(e, Event::Library(lib) if lib.source == local_source_label()),
    );

    // MCP stays off: nothing listens there, and the failure says nothing was sent.
    assert!(matches!(
        bridge(&dir, Endpoint::Mcp, call("list_playlists", json!({}))),
        Err(BridgeError::Unavailable(_))
    ));

    let tools = bridge(&dir, Endpoint::Cli, request(1, "tools/list", json!({}))).unwrap();
    assert_eq!(tools["result"]["tools"].as_array().unwrap().len(), 20);

    // Without a current Episode, seek fails instead of pretending.
    let seek = cli(&dir, "seek", json!({"offset": 30}));
    assert_eq!(seek["isError"], true);
    let speed = cli(&dir, "set_speed", json!({"speed": 1.5}));
    assert_eq!(speed["structuredContent"]["speed"], 1.5);

    // Undo and Redo share the app's history while offline.
    opened
        .backend
        .send(Command::new("create", "", "Commute", 0.0));
    wait_for_event(&opened.events, |e| {
        playlist_names(e).is_some_and(|n| n.iter().any(|n| n == "Commute"))
    });
    let undo = cli(&dir, "undo", json!({}));
    assert_eq!(undo["isError"], false, "{undo}");
    assert_eq!(undo["structuredContent"]["reversed"], "undo");
    let listed = cli(&dir, "list_playlists", json!({}));
    assert!(!listed.to_string().contains("Commute"), "{listed}");
    let redo = cli(&dir, "redo", json!({}));
    assert_eq!(redo["isError"], false, "{redo}");
    let listed = cli(&dir, "list_playlists", json!({}));
    assert!(listed.to_string().contains("Commute"), "{listed}");
    let nothing = cli(&dir, "redo", json!({}));
    assert_eq!(nothing["isError"], true);
    assert_eq!(nothing["content"][0]["text"], "Nothing to redo.");

    // Settings reports and turns off the CLI listener without touching MCP.
    opened.backend.send(Command::new("settings", "", "", 0.0));
    let panel = wait_for_event(&opened.events, |e| {
        matches!(e, Event::Panel(PanelState::Settings(_)))
    });
    if let Event::Panel(PanelState::Settings(s)) = panel {
        assert!(s.cli_enabled && !s.mcp_enabled);
        assert!(s.cli_command.contains("podlist"));
    }
    opened.backend.send(Command::new("cliToggle", "", "", 0.0));
    wait_for_event(
        &opened.events,
        |e| matches!(e, Event::Panel(PanelState::Settings(s)) if !s.cli_enabled),
    );
    assert!(matches!(
        bridge(&dir, Endpoint::Cli, call("now_playing", json!({}))),
        Err(BridgeError::Unavailable(_))
    ));

    opened.backend.send(Command::new("quit", "", "", 0.0));
    opened
        .closed
        .recv_blocking()
        .expect("session closes cleanly");
    let _ = std::fs::remove_dir_all(&dir);
}
