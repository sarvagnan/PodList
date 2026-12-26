//! The desktop app without its window: a session with a player that makes no sound, for tests of
//! the other apps (`packages/server-rust/tests/playing-browser.mjs`).
//!
//!     cargo run --release --example session_peer -- DATA_DIR
//!
//! A line of JSON in is a `Command` with only the fields it needs, like
//! `{"action": "skip", "number": 30}`, or a call of the `podlist` command's listener, like
//! `{"tool": "seek", "arguments": {"offset": 30}}`. A line out is an `Event`, or `{"answer"}`.
//! The list and the artwork are left out.
#![forbid(unsafe_code)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[cfg(not(feature = "desktop"))]
fn main() {
    eprintln!("build with --features desktop");
    std::process::exit(2);
}

#[cfg(feature = "desktop")]
fn main() {
    use podlist_core::automation::{Endpoint, PROTOCOL_VERSION, bridge_endpoint};
    use podlist_core::session::{Command, Event, RustSession, SessionBackend, SessionConfig};
    use serde_json::{Value, json};
    use std::io::BufRead;

    let data_dir = std::path::PathBuf::from(std::env::args().nth(1).expect("a data directory"));
    let opened = RustSession::open_with_config(SessionConfig {
        data_dir: Some(data_dir.clone()),
        muted: true,
        mcp_enabled: Some(false),
        cli_enabled: Some(true),
        use_memory_secrets: true,
    });
    let send = |line: &Value| {
        let text = |name: &str| line[name].as_str().unwrap_or_default().to_owned();
        let number = line["number"].as_f64().unwrap_or_default();
        let command = Command::new(text("action"), text("id"), text("value"), number);
        opened.backend.send(command);
    };
    send(&json!({"action": "start"}));
    let events = opened.events.clone();
    std::thread::spawn(move || {
        while let Ok(event) = events.recv_blocking() {
            if !matches!(event, Event::Rows { .. } | Event::Artwork { .. }) {
                println!("{}", serde_json::to_string(&event).unwrap());
            }
        }
    });
    for line in std::io::stdin().lock().lines() {
        let line: Value = serde_json::from_str(&line.unwrap()).unwrap();
        if let Some(tool) = line["tool"].as_str() {
            let mut call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call"});
            call["params"] = json!({"name": tool, "arguments": line["arguments"], "_meta": {
                "io.modelcontextprotocol/protocolVersion": PROTOCOL_VERSION,
                "io.modelcontextprotocol/clientCapabilities": {}
            }});
            let mut answer = Vec::new();
            let call = std::io::Cursor::new(format!("{call}\n"));
            bridge_endpoint(&data_dir, Endpoint::Cli, call, &mut answer).unwrap();
            let answer: Value = serde_json::from_slice(&answer).unwrap();
            println!("{}", json!({ "answer": answer["result"] }));
        } else {
            send(&line);
        }
    }
    send(&json!({"action": "quit"}));
    let _ = opened.closed.recv_blocking();
}
