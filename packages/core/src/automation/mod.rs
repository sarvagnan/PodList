//! Portable stateless MCP `2026-07-28` automation server and IPC bridge
//! (`MCPHandler.swift` + `AutomationActions.swift` + `podlist-mcp`).

use serde_json::{Map, Value, json};
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

pub const PROTOCOL_VERSION: &str = "2026-07-28";

/// Request forwarded from a local IPC listener into the live `RustSession`.
pub struct AutomationCall {
    pub tool: String,
    pub arguments: Value,
    /// Which listener accepted the call. Only [`Endpoint::Cli`] may run [`CLI_TOOLS`].
    pub endpoint: Endpoint,
    pub reply: async_channel::Sender<Result<Value, String>>,
}

/// The two independently opt-in local listeners. MCP serves the fixed 16-tool
/// catalog to any agent. The CLI listener serves that catalog plus a private
/// extended set for the `podlist` command and has its own socket and setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Endpoint {
    Mcp,
    Cli,
}

/// Tools served only on the CLI listener, never listed or accepted over MCP.
pub const CLI_TOOLS: [&str; 4] = ["redo", "seek", "set_speed", "undo"];

impl Endpoint {
    pub fn catalog(self) -> Vec<Value> {
        match self {
            Self::Mcp => tool_catalog(),
            Self::Cli => cli_tool_catalog(),
        }
    }

    fn file_stem(self) -> &'static str {
        match self {
            Self::Mcp => "podlist-mcp",
            Self::Cli => "podlist-cli",
        }
    }
}

/// The MCP catalog plus the CLI-only tools, sorted by name.
pub fn cli_tool_catalog() -> Vec<Value> {
    let tool = |name: &str, description: &str, properties: Value, required: &[&str]| -> Value {
        json!({
            "name": name,
            "description": description,
            "inputSchema": {
                "type": "object",
                "properties": properties,
                "required": required,
                "additionalProperties": false
            }
        })
    };
    let mut tools = tool_catalog();
    tools.extend([
        tool(
            "set_speed",
            "Set the playback speed.",
            json!({ "speed": { "type": "number", "minimum": 0.5, "maximum": 3.0 } }),
            &["speed"],
        ),
        tool(
            "seek",
            "Seek to a Position in seconds, or by a signed offset. Supply exactly one.",
            json!({
                "position": { "type": "number", "minimum": 0, "maximum": 1_000_000 },
                "offset": { "type": "number", "minimum": -1_000_000, "maximum": 1_000_000 }
            }),
            &[],
        ),
        tool("undo", "Undo the most recent edit.", json!({}), &[]),
        tool(
            "redo",
            "Redo the most recently undone edit.",
            json!({}),
            &[],
        ),
    ]);
    tools.sort_by(|a, b| {
        a.get("name")
            .and_then(Value::as_str)
            .cmp(&b.get("name").and_then(Value::as_str))
    });
    tools
}

/// Returns the fixed sorted catalog of all 16 PodList MCP tools.
pub fn tool_catalog() -> Vec<Value> {
    let text = json!({ "type": "string", "minLength": 1 });
    let ids = json!({ "type": "array", "items": text, "minItems": 1, "maxItems": 200 });
    let page_offset = json!({ "type": "integer", "minimum": 0, "maximum": 1_000_000 });
    let page_limit = json!({ "type": "integer", "minimum": 1, "maximum": 200 });

    let tool = |name: &str, description: &str, properties: Value, required: &[&str]| -> Value {
        json!({
            "name": name,
            "description": description,
            "inputSchema": {
                "type": "object",
                "properties": properties,
                "required": required,
                "additionalProperties": false
            }
        })
    };

    let mut tools = vec![
        tool("play", "Resume the Active Playlist.", json!({}), &[]),
        tool("pause", "Pause playback.", json!({}), &[]),
        tool("toggle", "Toggle playback.", json!({}), &[]),
        tool("skip_back", "Skip back 15 seconds.", json!({}), &[]),
        tool("skip_forward", "Skip forward 30 seconds.", json!({}), &[]),
        tool(
            "now_playing",
            "Episode, podcast, Position in seconds and Active Playlist.",
            json!({}),
            &[],
        ),
        tool(
            "play_episode",
            "Play an Episode now in the Active Playlist. Offers Undo.",
            json!({ "episode_id": text, "playlist_id": text }),
            &["episode_id"],
        ),
        tool(
            "play_in_playlist",
            "Play an existing Entry in a Playlist. Offers Undo.",
            json!({ "episode_id": text, "playlist_id": text }),
            &["episode_id", "playlist_id"],
        ),
        tool(
            "add_episodes",
            "Add or move Episodes to a Playlist, Active by default. Offers Undo.",
            json!({
                "episode_ids": ids,
                "playlist_id": text,
                "placement": { "type": "string", "enum": ["next", "last"] }
            }),
            &["episode_ids"],
        ),
        tool(
            "add_current",
            "Add the current Episode to a Playlist, Active by default. Offers Undo.",
            json!({ "playlist_id": text }),
            &[],
        ),
        tool(
            "list_views",
            "List Views with Episode counts.",
            json!({ "offset": page_offset, "limit": page_limit }),
            &[],
        ),
        tool(
            "list_playlists",
            "List Playlists with Entry counts and Active status.",
            json!({ "offset": page_offset, "limit": page_limit }),
            &[],
        ),
        tool(
            "list_episodes",
            "List a View’s Episodes or a Playlist’s ordered Entries. Supply exactly one id.",
            json!({
                "offset": page_offset,
                "limit": page_limit,
                "view_id": text,
                "playlist_id": text
            }),
            &[],
        ),
        tool(
            "search_episodes",
            "Search Library titles, podcasts and show notes using the app’s text matching.",
            json!({
                "offset": page_offset,
                "limit": page_limit,
                "text": text
            }),
            &["text"],
        ),
        tool(
            "set_starred",
            "Star or Unstar Episodes. Offers Undo.",
            json!({
                "episode_ids": ids,
                "starred": { "type": "boolean" }
            }),
            &["episode_ids", "starred"],
        ),
        tool(
            "set_played",
            "Mark Episodes Played or Unplayed. Offers Undo.",
            json!({
                "episode_ids": ids,
                "played": { "type": "boolean" }
            }),
            &["episode_ids", "played"],
        ),
    ];

    tools.sort_by(|a, b| {
        a.get("name")
            .and_then(Value::as_str)
            .cmp(&b.get("name").and_then(Value::as_str))
    });
    tools
}

/// Validate tool call arguments against the fixed MCP tool schema.
pub fn validate_tool_arguments(name: &str, arguments: &Value) -> Result<(), String> {
    validate_arguments(&tool_catalog(), name, arguments)
}

/// Validate tool call arguments against `tools`.
pub fn validate_arguments(tools: &[Value], name: &str, arguments: &Value) -> Result<(), String> {
    let Some(schema) = tools
        .iter()
        .find(|t| t.get("name").and_then(Value::as_str) == Some(name))
        .and_then(|t| t.get("inputSchema"))
    else {
        return Err(format!("Unknown action: {name}."));
    };
    let Some(properties) = schema.get("properties").and_then(Value::as_object) else {
        return Err(format!("Unknown action: {name}."));
    };
    let Some(args) = arguments.as_object() else {
        return Err("Arguments must be an object.".into());
    };

    if let Some(required) = schema.get("required").and_then(Value::as_array) {
        for key in required.iter().filter_map(Value::as_str) {
            if !args.contains_key(key) {
                return Err(format!("Missing argument: {key}."));
            }
        }
    }

    for (key, value) in args {
        let Some(rule) = properties.get(key) else {
            return Err(format!("Unknown argument: {key}."));
        };
        let valid = match rule.get("type").and_then(Value::as_str) {
            Some("string") => value.as_str().is_some_and(|s| {
                !s.trim().is_empty()
                    && s.len() <= 8192
                    && rule
                        .get("enum")
                        .and_then(Value::as_array)
                        .is_none_or(|allowed| allowed.iter().any(|v| v.as_str() == Some(s)))
            }),
            Some("boolean") => value.is_boolean(),
            Some("array") => value.as_array().is_some_and(|arr| {
                !arr.is_empty()
                    && arr.len() <= 200
                    && arr.iter().all(|item| {
                        item.as_str()
                            .is_some_and(|s| !s.is_empty() && s.len() <= 8192)
                    })
            }),
            Some(kind @ ("integer" | "number")) => value.as_f64().is_some_and(|n| {
                n.is_finite()
                    && (kind == "number" || n.fract() == 0.0)
                    && n >= rule.get("minimum").and_then(Value::as_f64).unwrap_or(0.0)
                    && n <= rule.get("maximum").and_then(Value::as_f64).unwrap_or(200.0)
            }),
            _ => false,
        };
        if !valid {
            return Err(format!("Invalid argument: {key}."));
        }
    }
    Ok(())
}

/// Handle a single stateless MCP `2026-07-28` JSON-RPC line.
/// Returns `None` for notifications (requests with no `id`).
pub fn handle_jsonrpc_line<F>(line: &str, call_tool: F) -> Option<String>
where
    F: FnMut(&str, Value) -> Result<Value, String>,
{
    handle_jsonrpc_line_for(Endpoint::Mcp, line, call_tool)
}

/// [`handle_jsonrpc_line`] serving the catalog of `endpoint`.
pub fn handle_jsonrpc_line_for<F>(
    endpoint: Endpoint,
    line: &str,
    mut call_tool: F,
) -> Option<String>
where
    F: FnMut(&str, Value) -> Result<Value, String>,
{
    let request: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(_) => return Some(encode_rpc_error(Value::Null, -32700, "Parse error", None)),
    };
    let Some(obj) = request.as_object() else {
        return Some(encode_rpc_error(
            Value::Null,
            -32600,
            "Invalid Request",
            None,
        ));
    };
    if obj.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Some(encode_rpc_error(
            Value::Null,
            -32600,
            "Invalid Request",
            None,
        ));
    }
    let Some(method) = obj.get("method").and_then(Value::as_str) else {
        return Some(encode_rpc_error(
            Value::Null,
            -32600,
            "Invalid Request",
            None,
        ));
    };
    let id = match obj.get("id") {
        None => return None, // Notification
        Some(id) if id.is_string() || id.is_number() => id.clone(),
        Some(_) => {
            return Some(encode_rpc_error(
                Value::Null,
                -32600,
                "Invalid Request",
                None,
            ));
        }
    };

    if method == "initialize" {
        let requested = obj
            .get("params")
            .and_then(|p| {
                p.pointer("/_meta/io.modelcontextprotocol~1protocolVersion")
                    .or_else(|| p.get("protocolVersion"))
            })
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        return Some(encode_unsupported(
            id,
            requested,
            "PodList requires MCP 2026-07-28; the initialize handshake is not supported",
        ));
    }

    let params = match obj.get("params") {
        None => Value::Object(Map::new()),
        Some(v) if v.is_object() => v.clone(),
        Some(_) => {
            return Some(encode_rpc_error(
                id,
                -32602,
                "Parameters must be an object",
                None,
            ));
        }
    };

    let Some(meta) = params.get("_meta").and_then(Value::as_object) else {
        return Some(encode_rpc_error(
            id,
            -32602,
            "Supply _meta.io.modelcontextprotocol/protocolVersion and clientCapabilities",
            None,
        ));
    };
    let Some(version) = meta
        .get("io.modelcontextprotocol/protocolVersion")
        .and_then(Value::as_str)
    else {
        return Some(encode_rpc_error(
            id,
            -32602,
            "Supply _meta.io.modelcontextprotocol/protocolVersion and clientCapabilities",
            None,
        ));
    };
    if version != PROTOCOL_VERSION {
        return Some(encode_unsupported(
            id,
            version,
            "Unsupported protocol version",
        ));
    }
    if meta
        .get("io.modelcontextprotocol/clientCapabilities")
        .and_then(Value::as_object)
        .is_none()
    {
        return Some(encode_rpc_error(
            id,
            -32602,
            "Supply _meta.io.modelcontextprotocol/clientCapabilities as an object",
            None,
        ));
    }
    if let Some(info) = meta.get("io.modelcontextprotocol/clientInfo")
        && (info.get("name").and_then(Value::as_str).is_none()
            || info.get("version").and_then(Value::as_str).is_none())
    {
        return Some(encode_rpc_error(
            id,
            -32602,
            "clientInfo must include name and version",
            None,
        ));
    }

    let tools = endpoint.catalog();

    match method {
        "server/discover" => Some(encode_result(
            id,
            json!({
                "supportedVersions": [PROTOCOL_VERSION],
                "capabilities": { "tools": { "listChanged": false } },
                "ttlMs": 300_000,
                "cacheScope": "private"
            }),
        )),
        "tools/list" => {
            if let Some(cursor) = params.get("cursor")
                && !cursor.is_string()
            {
                return Some(encode_rpc_error(
                    id,
                    -32602,
                    "Cursor must be a string",
                    None,
                ));
            }
            Some(encode_result(
                id,
                json!({
                    "tools": tools,
                    "ttlMs": 300_000,
                    "cacheScope": "private"
                }),
            ))
        }
        "tools/call" => {
            let Some(name) = params.get("name").and_then(Value::as_str) else {
                return Some(encode_rpc_error(id, -32602, "Supply a tool name", None));
            };
            if !tools
                .iter()
                .any(|t| t.get("name").and_then(Value::as_str) == Some(name))
            {
                return Some(encode_rpc_error(
                    id,
                    -32602,
                    &format!("Unknown tool: {name}"),
                    None,
                ));
            }
            let arguments = match params.get("arguments") {
                None => Value::Object(Map::new()),
                Some(v) if v.is_object() => v.clone(),
                Some(_) => {
                    return Some(encode_rpc_error(
                        id,
                        -32602,
                        "Arguments must be an object",
                        None,
                    ));
                }
            };
            if let Err(msg) = validate_arguments(&tools, name, &arguments) {
                return Some(encode_result(
                    id,
                    json!({
                        "content": [{ "type": "text", "text": msg }],
                        "isError": true
                    }),
                ));
            }
            match call_tool(name, arguments) {
                Ok(value) => {
                    let text = serde_json::to_string(&value).unwrap_or_else(|_| "{}".into());
                    Some(encode_result(
                        id,
                        json!({
                            "content": [{ "type": "text", "text": text }],
                            "structuredContent": value,
                            "isError": false
                        }),
                    ))
                }
                Err(message) => Some(encode_result(
                    id,
                    json!({
                        "content": [{ "type": "text", "text": message }],
                        "isError": true
                    }),
                )),
            }
        }
        _ => Some(encode_rpc_error(id, -32601, "Method not found", None)),
    }
}

fn encode_result(id: Value, value: Value) -> String {
    let mut fields = value.as_object().cloned().unwrap_or_default();
    fields.insert("resultType".into(), Value::String("complete".into()));
    fields.insert(
        "_meta".into(),
        json!({
            "io.modelcontextprotocol/serverInfo": {
                "name": "PodList",
                "version": "0.1.0"
            }
        }),
    );
    serde_json::to_string(&json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": Value::Object(fields)
    }))
    .unwrap_or_default()
}

fn encode_unsupported(id: Value, requested: &str, message: &str) -> String {
    encode_rpc_error(
        id,
        -32022,
        message,
        Some(json!({
            "supported": [PROTOCOL_VERSION],
            "requested": requested
        })),
    )
}

fn encode_rpc_error(id: Value, code: i64, message: &str, data: Option<Value>) -> String {
    let mut err = Map::new();
    err.insert("code".into(), json!(code));
    err.insert("message".into(), json!(message));
    if let Some(d) = data {
        err.insert("data".into(), d);
    }
    serde_json::to_string(&json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": Value::Object(err)
    }))
    .unwrap_or_default()
}

// ============================================================================
// Portable Local IPC Server & Client Bridge (`podlist-mcp`)
// ============================================================================

pub fn mcp_socket_path(data_dir: &Path) -> PathBuf {
    socket_path(data_dir, Endpoint::Mcp)
}

/// Unix domain socket of `endpoint` inside `data_dir`.
pub fn socket_path(data_dir: &Path, endpoint: Endpoint) -> PathBuf {
    let stem = endpoint.file_stem();
    let direct = data_dir.join(format!("{stem}.sock"));
    // macOS/BSD Unix domain socket paths are capped at ~104 bytes (`SUN_LEN`).
    if direct.as_os_str().len() <= 95 {
        return direct;
    }
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(data_dir.to_string_lossy().as_bytes());
    let hex = format!("{:x}", hasher.finalize());
    PathBuf::from(format!("/tmp/{stem}-{}.sock", &hex[..16]))
}

#[cfg_attr(unix, allow(dead_code))]
pub fn mcp_port_path(data_dir: &Path) -> PathBuf {
    port_path(data_dir, Endpoint::Mcp)
}

#[cfg_attr(unix, allow(dead_code))]
pub fn mcp_token_path(data_dir: &Path) -> PathBuf {
    token_path(data_dir, Endpoint::Mcp)
}

#[cfg_attr(unix, allow(dead_code))]
pub fn port_path(data_dir: &Path, endpoint: Endpoint) -> PathBuf {
    data_dir.join(format!("{}.port", endpoint.file_stem()))
}

#[cfg_attr(unix, allow(dead_code))]
pub fn token_path(data_dir: &Path, endpoint: Endpoint) -> PathBuf {
    data_dir.join(format!("{}.token", endpoint.file_stem()))
}

/// Running local IPC listener owned by `RustSession`.
pub struct McpListenerHandle {
    stop: Arc<AtomicBool>,
    data_dir: PathBuf,
    endpoint: Endpoint,
}

impl McpListenerHandle {
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        remove_endpoint_files(&self.data_dir, self.endpoint);
    }
}

impl Drop for McpListenerHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

fn remove_endpoint_files(data_dir: &Path, endpoint: Endpoint) {
    #[cfg(unix)]
    {
        let _ = fs::remove_file(socket_path(data_dir, endpoint));
    }
    #[cfg(not(unix))]
    {
        let _ = fs::remove_file(port_path(data_dir, endpoint));
        let _ = fs::remove_file(token_path(data_dir, endpoint));
    }
}

/// Start the local IPC listener for `podlist-mcp` inside `data_dir`.
pub fn start_mcp_listener(
    data_dir: PathBuf,
    calls: async_channel::Sender<AutomationCall>,
) -> io::Result<McpListenerHandle> {
    start_listener(Endpoint::Mcp, data_dir, calls)
}

/// Start the local IPC listener of `endpoint` inside `data_dir`.
pub fn start_listener(
    endpoint: Endpoint,
    data_dir: PathBuf,
    calls: async_channel::Sender<AutomationCall>,
) -> io::Result<McpListenerHandle> {
    fs::create_dir_all(&data_dir)?;
    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = stop.clone();
    let dir_clone = data_dir.clone();

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        use std::os::unix::net::UnixListener;

        let sock_path = socket_path(&data_dir, endpoint);
        let _ = fs::remove_file(&sock_path);
        let listener = UnixListener::bind(&sock_path)?;
        let _ = fs::set_permissions(&sock_path, fs::Permissions::from_mode(0o600));
        listener.set_nonblocking(true)?;

        thread::Builder::new()
            .name(format!("{}-listener", endpoint.file_stem()))
            .spawn(move || {
                while !stop_flag.load(Ordering::SeqCst) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let _ = stream.set_nonblocking(false);
                            let calls = calls.clone();
                            let _ = thread::Builder::new()
                                .name("podlist-mcp-conn".into())
                                .spawn(move || handle_stream(endpoint, stream, calls, None));
                        }
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                            thread::sleep(std::time::Duration::from_millis(25));
                        }
                        Err(_) => {
                            if stop_flag.load(Ordering::SeqCst) {
                                break;
                            }
                            thread::sleep(std::time::Duration::from_millis(50));
                        }
                    }
                }
                let _ = fs::remove_file(socket_path(&dir_clone, endpoint));
            })?;
    }

    #[cfg(not(unix))]
    {
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0")?;
        let port = listener.local_addr()?.port();
        let token = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        fs::write(port_path(&data_dir, endpoint), port.to_string())?;
        fs::write(token_path(&data_dir, endpoint), &token)?;
        listener.set_nonblocking(true)?;

        thread::Builder::new()
            .name(format!("{}-listener", endpoint.file_stem()))
            .spawn(move || {
                while !stop_flag.load(Ordering::SeqCst) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let _ = stream.set_nonblocking(false);
                            let calls = calls.clone();
                            let expected = token.clone();
                            let _ = thread::Builder::new()
                                .name("podlist-mcp-conn".into())
                                .spawn(move || {
                                    handle_stream(endpoint, stream, calls, Some(expected))
                                });
                        }
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                            thread::sleep(std::time::Duration::from_millis(25));
                        }
                        Err(_) => {
                            if stop_flag.load(Ordering::SeqCst) {
                                break;
                            }
                            thread::sleep(std::time::Duration::from_millis(50));
                        }
                    }
                }
                let _ = fs::remove_file(port_path(&dir_clone, endpoint));
                let _ = fs::remove_file(token_path(&dir_clone, endpoint));
            })?;
    }

    Ok(McpListenerHandle {
        stop,
        data_dir,
        endpoint,
    })
}

fn handle_stream<S>(
    endpoint: Endpoint,
    mut stream: S,
    calls: async_channel::Sender<AutomationCall>,
    auth: Option<String>,
) where
    S: io::Read + io::Write,
{
    let mut reader = BufReader::new(&mut stream);
    if let Some(expected) = auth {
        let mut line = String::new();
        if reader.read_line(&mut line).is_err() {
            return;
        }
        let provided = line.trim().strip_prefix("AUTH ").unwrap_or("");
        if provided != expected {
            return;
        }
    }

    let mut responses = Vec::new();
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if let Some(response) = handle_jsonrpc_line_for(endpoint, trimmed, |tool, args| {
                    let (reply_tx, reply_rx) = async_channel::bounded(1);
                    calls
                        .try_send(AutomationCall {
                            tool: tool.to_owned(),
                            arguments: args,
                            endpoint,
                            reply: reply_tx,
                        })
                        .map_err(|_| "PodList is not running.".to_owned())?;
                    reply_rx
                        .recv_blocking()
                        .unwrap_or_else(|_| Err("PodList closed before replying.".to_owned()))
                }) {
                    responses.push(response);
                }
            }
            Err(_) => break,
        }
        // Flush responses immediately for interactive stdio streaming.
        let inner = reader.get_mut();
        for resp in responses.drain(..) {
            if inner.write_all(resp.as_bytes()).is_err()
                || inner.write_all(b"\n").is_err()
                || inner.flush().is_err()
            {
                return;
            }
        }
    }
}

/// Failure of [`bridge_endpoint`].
#[derive(Debug)]
pub enum BridgeError {
    /// No listener accepted the connection. Nothing was sent, so a caller may
    /// start PodList and try again.
    Unavailable(io::Error),
    /// The connection failed after it opened. A request may have been applied.
    Io(io::Error),
}

impl std::fmt::Display for BridgeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable(e) | Self::Io(e) => e.fmt(f),
        }
    }
}

/// Bridge newline-delimited JSON-RPC from `input` to the running PodList IPC
/// endpoint under `data_dir`, writing responses to `output`.
pub fn bridge_stdio<R: io::Read, W: io::Write>(
    data_dir: &Path,
    input: R,
    output: W,
) -> io::Result<()> {
    bridge_endpoint(data_dir, Endpoint::Mcp, input, output).map_err(|e| match e {
        BridgeError::Unavailable(e) | BridgeError::Io(e) => e,
    })
}

/// [`bridge_stdio`] for the listener of `endpoint`.
pub fn bridge_endpoint<R: io::Read, W: io::Write>(
    data_dir: &Path,
    endpoint: Endpoint,
    input: R,
    mut output: W,
) -> Result<(), BridgeError> {
    #[cfg(unix)]
    {
        use std::os::unix::net::UnixStream;
        let mut conn = UnixStream::connect(socket_path(data_dir, endpoint))
            .map_err(BridgeError::Unavailable)?;
        bridge_connected(&mut conn, None, input, &mut output).map_err(BridgeError::Io)
    }
    #[cfg(not(unix))]
    {
        use std::net::TcpStream;
        let port: u16 = fs::read_to_string(port_path(data_dir, endpoint))
            .map_err(BridgeError::Unavailable)?
            .trim()
            .parse()
            .map_err(|_| {
                BridgeError::Unavailable(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "invalid MCP port",
                ))
            })?;
        let token =
            fs::read_to_string(token_path(data_dir, endpoint)).map_err(BridgeError::Unavailable)?;
        let mut conn = TcpStream::connect(("127.0.0.1", port)).map_err(BridgeError::Unavailable)?;
        bridge_connected(&mut conn, Some(token.trim()), input, &mut output).map_err(BridgeError::Io)
    }
}

fn bridge_connected<S, R, W>(
    conn: &mut S,
    auth: Option<&str>,
    input: R,
    output: &mut W,
) -> io::Result<()>
where
    S: io::Read + io::Write,
    R: io::Read,
    W: io::Write,
{
    if let Some(token) = auth {
        writeln!(conn, "AUTH {token}")?;
        conn.flush()?;
    }

    let mut in_reader = BufReader::new(input);
    let mut conn_reader = BufReader::new(conn);
    let mut line = String::new();
    let mut reply = String::new();

    loop {
        line.clear();
        if in_reader.read_line(&mut line)? == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Notifications (no `id`) expect no response line.
        let expects_reply = serde_json::from_str::<Value>(trimmed)
            .ok()
            .and_then(|v| v.as_object().map(|o| o.contains_key("id")))
            .unwrap_or(true);

        {
            let writer = conn_reader.get_mut();
            writer.write_all(trimmed.as_bytes())?;
            writer.write_all(b"\n")?;
            writer.flush()?;
        }

        if expects_reply {
            reply.clear();
            if conn_reader.read_line(&mut reply)? == 0 {
                break;
            }
            output.write_all(reply.as_bytes())?;
            output.flush()?;
        }
    }
    Ok(())
}
