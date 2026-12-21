use serde_json::{Value, json};
use std::{
    env,
    io::{self, Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::Duration,
};
use wait_timeout::ChildExt;

const MAX_LINE: usize = 1_048_576;
const NOT_RUNNING: &str =
    "Open PodList and enable the command-line tool in Settings > Automation, or pass --launch.";
/// `podlist-mcp --cli` exits with this status when no listener accepted the
/// connection, so nothing was sent.
const BRIDGE_UNAVAILABLE: i32 = 3;

pub enum Failure {
    /// Nothing reached PodList. Starting it and sending the request is safe.
    Unavailable(String),
    /// The request may have reached PodList. Never repeat it automatically.
    Failed(String),
}

impl Failure {
    pub fn message(&self) -> &str {
        match self {
            Self::Unavailable(m) | Self::Failed(m) => m,
        }
    }
}

fn failed(message: impl Into<String>) -> Failure {
    Failure::Failed(message.into())
}

fn bridge_path() -> io::Result<PathBuf> {
    if let Some(path) = env::var_os("PODLIST_MCP_BRIDGE") {
        let path = PathBuf::from(path);
        if !path.is_absolute() {
            return Err(io::Error::other(
                "PODLIST_MCP_BRIDGE must be an absolute path",
            ));
        }
        return Ok(path);
    }
    // The bundle owns the bridge. Never search PATH or the working directory.
    Ok(env::current_exe()?
        .canonicalize()?
        .with_file_name(format!("podlist-mcp{}", env::consts::EXE_SUFFIX)))
}

/// Send one `tools/call` to the CLI listener through `podlist-mcp --cli`.
pub fn call(tool: &str, args: Value) -> Result<Value, Failure> {
    let request = json!({
        "jsonrpc":"2.0", "id":1, "method":"tools/call",
        "params":{"name":tool,"arguments":args,"_meta":{
            "io.modelcontextprotocol/protocolVersion":"2026-07-28",
            "io.modelcontextprotocol/clientCapabilities":{},
            "io.modelcontextprotocol/clientInfo":{"name":"podlist-cli","version":env!("CARGO_PKG_VERSION")}
        }}
    }).to_string();
    if request.len() > MAX_LINE {
        return Err(failed("Request exceeds 1 MiB. Supply fewer Episodes."));
    }
    let path = bridge_path().map_err(|e| failed(e.to_string()))?;
    let mut child = Command::new(&path)
        .arg("--cli")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            failed(format!(
                "Cannot start {} ({e}). Check the installation or set PODLIST_MCP_BRIDGE.",
                path.display()
            ))
        })?;

    // Drain concurrently with waiting. A large reply can exceed the pipe buffer.
    let input = child.stdin.take();
    let output = child.stdout.take();
    let errors = child.stderr.take();
    let worker = thread::spawn(move || -> io::Result<Vec<u8>> {
        let mut stdin = input.ok_or_else(|| io::Error::other("Missing bridge stdin"))?;
        // A bridge that could not connect exits without reading. Its status says why.
        let _ = writeln!(stdin, "{request}");
        drop(stdin);
        let mut reply = Vec::new();
        output
            .ok_or_else(|| io::Error::other("Missing bridge stdout"))?
            .take((MAX_LINE + 2) as u64)
            .read_to_end(&mut reply)?;
        Ok(reply)
    });
    let diagnostics = thread::spawn(move || {
        let mut text = String::new();
        if let Some(errors) = errors {
            let _ = errors.take(4096).read_to_string(&mut text);
        }
        text.trim().to_owned()
    });
    let status = match child.wait_timeout(Duration::from_secs(30)) {
        Ok(Some(status)) => status,
        unfinished => {
            let _ = child.kill();
            let _ = child.wait();
            let reason = unfinished
                .err()
                .map_or_else(|| "Bridge timed out".into(), |e| e.to_string());
            return Err(failed(format!(
                "{reason}. Check PodList before retrying an edit."
            )));
        }
    };
    let reply = worker.join().map_err(|_| failed("Bridge I/O failed"))?;
    let diagnostics = diagnostics.join().unwrap_or_default();
    if status.code() == Some(BRIDGE_UNAVAILABLE) {
        return Err(Failure::Unavailable(format!(
            "PodList is not running or its command-line tool is off. {NOT_RUNNING}"
        )));
    }
    if !status.success() {
        let detail = if diagnostics.is_empty() {
            String::new()
        } else {
            format!(" ({diagnostics})")
        };
        return Err(failed(format!(
            "Bridge failed{detail}. Check PodList before retrying an edit."
        )));
    }
    let reply = reply.map_err(|e| failed(format!("Bridge I/O failed ({e}). {NOT_RUNNING}")))?;
    decode(&reply).map_err(Failure::Failed)
}

fn decode(bytes: &[u8]) -> Result<Value, String> {
    if bytes.is_empty() {
        return Err(format!("No response. {NOT_RUNNING}"));
    }
    if bytes.len() > MAX_LINE + 1 {
        return Err("Response exceeds 1 MiB. Try a smaller page.".into());
    }
    let mut reply: Value =
        serde_json::from_slice(bytes).map_err(|e| format!("Invalid bridge reply ({e})"))?;
    if reply["jsonrpc"] != "2.0" || reply["id"] != 1 {
        return Err("Unexpected JSON-RPC reply or request ID.".into());
    }
    if let Some(error) = reply.get("error") {
        return Err(error["message"]
            .as_str()
            .unwrap_or("Unknown protocol error")
            .into());
    }
    let result = &reply["result"];
    if result["isError"] == true {
        return Err(result["content"][0]["text"]
            .as_str()
            .unwrap_or("Action failed")
            .into());
    }
    if result["resultType"] != "complete" || !result["structuredContent"].is_object() {
        return Err("Incomplete PodList response.".into());
    }
    Ok(reply["result"]["structuredContent"].take())
}
