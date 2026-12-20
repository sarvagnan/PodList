//! Portable `podlist-mcp` stdio-to-IPC bridge binary for PodList GPUI.
//!
//! Bridges newline-delimited MCP 2026-07-28 JSON-RPC on stdin/stdout to the
//! running PodList desktop app's local IPC endpoint (Unix domain socket on
//! macOS/Linux, authenticated loopback TCP on Windows).

use podlist_core::automation::bridge_stdio;
use podlist_core::storage::default_data_dir;
use std::io;
use std::process;

fn main() {
    let data_dir = default_data_dir();
    if let Err(err) = bridge_stdio(&data_dir, io::stdin().lock(), io::stdout().lock()) {
        eprintln!(
            "podlist-mcp: could not connect to PodList ({err}). Open PodList and enable Automation in Settings."
        );
        process::exit(1);
    }
}
