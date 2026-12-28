use podlist_core::automation::{Endpoint, PROTOCOL_VERSION, bridge_endpoint};
use serde_json::{Value, json};
use std::path::Path;

pub fn call(dir: &Path, tool: &str, arguments: &Value) -> Value {
    let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
        "name": tool, "arguments": arguments, "_meta": {
            "io.modelcontextprotocol/protocolVersion": PROTOCOL_VERSION,
            "io.modelcontextprotocol/clientCapabilities": {} } } });
    let (input, mut output) = (format!("{line}\n"), Vec::new());
    bridge_endpoint(dir, Endpoint::Cli, input.as_bytes(), &mut output).unwrap();
    serde_json::from_slice(&output).unwrap()
}
