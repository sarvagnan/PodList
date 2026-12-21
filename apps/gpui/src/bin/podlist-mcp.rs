//! Portable `podlist-mcp` stdio-to-IPC bridge binary for PodList GPUI.
//!
//! Bridges newline-delimited MCP 2026-07-28 JSON-RPC on stdin/stdout to the
//! running PodList desktop app's local IPC endpoint (Unix domain socket on
//! macOS/Linux, authenticated loopback TCP on Windows).
//!
//! `podlist-mcp --cli` connects to the `podlist` command's own listener instead.
//! It exits with status 3 when no listener accepts the connection, so the
//! command knows nothing was sent and may start PodList.

use podlist_core::automation::{BridgeError, Endpoint, bridge_endpoint};
use podlist_core::storage::default_data_dir;
use std::io;
use std::process;

/// Nothing was sent: PodList is not running or the listener is off.
const UNAVAILABLE: i32 = 3;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let endpoint = match args.as_slice() {
        [] => Endpoint::Mcp,
        [flag] if flag == "--cli" => Endpoint::Cli,
        _ => {
            eprintln!("Usage: podlist-mcp [--cli]");
            process::exit(2);
        }
    };
    let data_dir = default_data_dir();
    let Err(err) = bridge_endpoint(&data_dir, endpoint, io::stdin().lock(), io::stdout().lock())
    else {
        return;
    };
    let setting = match endpoint {
        Endpoint::Mcp => "Automation",
        Endpoint::Cli => "the command-line tool",
    };
    eprintln!(
        "podlist-mcp: could not connect to PodList ({err}). Open PodList and enable {setting} in Settings."
    );
    let unavailable = matches!(err, BridgeError::Unavailable(_));
    process::exit(if unavailable && endpoint == Endpoint::Cli {
        UNAVAILABLE
    } else {
        1
    });
}
