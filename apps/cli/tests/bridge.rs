// Re-execute this test binary as a fake bridge, including on Windows without a shell.
use serde_json::{Value, json};
use std::{
    env, fs, io,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output},
    thread,
    time::Duration,
};

fn mock_bridge(reply: &str) {
    assert_eq!(env::args().nth(1).as_deref(), Some("--cli"));
    let mut request = String::new();
    io::stdin().read_line(&mut request).unwrap();
    assert!(request.ends_with('\n'));
    let request: Value = serde_json::from_str(&request).unwrap();
    assert_eq!(request["jsonrpc"], "2.0");
    assert_eq!(request["id"], 1);
    assert_eq!(request["method"], "tools/call");
    let params = &request["params"];
    assert_eq!(params["name"], "search_episodes");
    assert_eq!(
        params["arguments"],
        json!({"text":"one\ntwo","offset":0,"limit":1})
    );
    assert_eq!(
        params["_meta"]["io.modelcontextprotocol/protocolVersion"],
        "2026-07-28"
    );
    assert_eq!(
        params["_meta"]["io.modelcontextprotocol/clientCapabilities"],
        json!({})
    );
    println!("{reply}");
}

fn run(reply: &str, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_podlist-cli"))
        .args(args)
        .env("PODLIST_MCP_BRIDGE", env::current_exe().unwrap())
        .env("PODLIST_TEST_REPLY", reply)
        .output()
        .unwrap()
}

fn complete(value: Value) -> String {
    json!({"jsonrpc":"2.0","id":1,"result":{
        "isError":false,"structuredContent":value,"content":[{"type":"text","text":value.to_string()}],
        "resultType":"complete"
    }})
    .to_string()
}

/// A bridge that reports Unavailable (status 3) until the fake app has started,
/// then logs each tool it receives. With `fail`, it logs and exits 1 instead.
fn stateful_bridge(state: &Path) {
    assert_eq!(env::args().nth(1).as_deref(), Some("--cli"));
    if !state.join("started").exists() {
        eprintln!("podlist-mcp: could not connect");
        std::process::exit(3);
    }
    let mut request = String::new();
    io::stdin().read_line(&mut request).unwrap();
    let request: Value = serde_json::from_str(&request).unwrap();
    let tool = request["params"]["name"].as_str().unwrap().to_owned();
    let mut log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(state.join("log"))
        .unwrap();
    writeln!(log, "{tool}").unwrap();
    if state.join("fail").exists() {
        std::process::exit(1);
    }
    println!("{}", complete(json!({"episode_ids":["e"],"undo":"Star"})));
}

/// The fake app opens its listener a little after it starts.
fn fake_app(state: &Path) {
    fs::write(state.join("launches"), "x").unwrap();
    thread::sleep(Duration::from_millis(400));
    fs::write(state.join("started"), "").unwrap();
}

fn run_stateful(state: &Path, args: &[&str]) -> Output {
    let exe = env::current_exe().unwrap();
    Command::new(env!("CARGO_BIN_EXE_podlist-cli"))
        .args(args)
        .env("PODLIST_MCP_BRIDGE", &exe)
        .env("PODLIST_APP", &exe)
        .env("PODLIST_TEST_STATE", state)
        .output()
        .unwrap()
}

fn log(state: &Path) -> Vec<String> {
    fs::read_to_string(state.join("log"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

fn launch_checks() {
    let state = env::temp_dir().join(format!("podlist-cli-launch-{}", std::process::id()));
    let _ = fs::remove_dir_all(&state);
    fs::create_dir_all(&state).unwrap();
    let star = ["episode", "star", "e"];

    // Without --launch nothing starts and nothing is sent.
    let out = run_stateful(&state, &star);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("--launch"), "{stderr}");
    assert!(
        !stderr.contains("podlist-mcp:"),
        "bridge noise leaked: {stderr}"
    );
    assert!(!state.join("launches").exists() && log(&state).is_empty());

    // --launch starts the app, probes read-only, then sends the edit exactly once.
    let out = run_stateful(&state, &["--launch", "episode", "star", "e"]);
    assert!(out.status.success(), "{out:?}");
    assert!(
        String::from_utf8(out.stdout)
            .unwrap()
            .contains("Updated 1 Episode")
    );
    let calls = log(&state);
    assert_eq!(calls.last().map(String::as_str), Some("set_starred"));
    assert_eq!(
        calls.iter().filter(|t| *t == "set_starred").count(),
        1,
        "{calls:?}"
    );
    assert!(
        calls[..calls.len() - 1].iter().all(|t| t == "now_playing"),
        "{calls:?}"
    );
    assert!(!calls.is_empty() && calls.len() >= 2, "{calls:?}");

    // Once reachable, a failed edit is reported and never retried or relaunched.
    fs::remove_file(state.join("log")).unwrap();
    fs::remove_file(state.join("launches")).unwrap();
    fs::write(state.join("fail"), "").unwrap();
    let out = run_stateful(&state, &["--launch", "episode", "star", "e"]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("before retrying an edit"), "{stderr}");
    assert_eq!(log(&state), ["set_starred"]);
    assert!(!state.join("launches").exists());
    fs::remove_dir_all(&state).unwrap();
}

fn completion_checks() {
    for (shell, marker) in [
        ("zsh", "#compdef podlist"),
        ("bash", "_podlist()"),
        ("fish", "complete -c podlist "),
        ("powershell", "Register-ArgumentCompleter"),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_podlist-cli"))
            .args(["completions", shell])
            .env(
                "PODLIST_MCP_BRIDGE",
                PathBuf::from("/nonexistent/podlist-mcp"),
            )
            .output()
            .unwrap();
        assert!(out.status.success(), "{shell} {out:?}");
        let script = String::from_utf8(out.stdout).unwrap();
        assert!(script.contains(marker), "{shell}");
        assert!(
            script.contains("speed") && script.contains("launch"),
            "{shell}"
        );
    }
}

fn main() {
    if let Some(state) = env::var_os("PODLIST_TEST_STATE") {
        let state = PathBuf::from(state);
        if env::args().nth(1).as_deref() == Some("--cli") {
            return stateful_bridge(&state);
        }
        return fake_app(&state);
    }
    if let Ok(reply) = env::var("PODLIST_TEST_REPLY") {
        return mock_bridge(&reply);
    }
    let page = json!({"episodes":[{"id":"e", "title":"A\u{001b}[31m title", "podcast":"Show", "starred":false,"played":false,"position":null}],"total":2,"has_more":true,"offset":0});
    let reply = json!({"jsonrpc":"2.0","id":1,"result":{
        "isError":false,"structuredContent":page,"content":[{"type":"text","text":page.to_string()}],
        "resultType":"complete","_meta":{"io.modelcontextprotocol/serverInfo":{"name":"PodList","version":"0.1.0"}}
    }}).to_string();
    let args = ["search", "one\ntwo", "--limit", "1", "--json"];
    let json = run(&reply, &args);
    assert!(json.status.success(), "{json:?}");
    assert_eq!(serde_json::from_slice::<Value>(&json.stdout).unwrap(), page);
    let text = run(&reply, &args[..4]);
    assert!(text.status.success(), "{text:?}");
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(text.contains("title — Show") && text.contains("--offset 1"));
    assert!(!text.contains('\u{001b}'));

    for (reply,message) in [
        (json!({"jsonrpc":"2.0","id":1,"result":{"resultType":"complete","isError":true,"content":[{"type":"text","text":"Open a Library"}]}}).to_string(),"Open a Library"),
        (json!({"jsonrpc":"2.0","id":1,"error":{"code":-32022,"message":"Unsupported version"}}).to_string(),"Unsupported version"),
        (json!({"jsonrpc":"2.0","id":2}).to_string(),"request ID"),
        ("malformed".into(),"Invalid bridge reply"),
    ] {
        let error = run(&reply, &args);
        assert_eq!(error.status.code(),Some(1));
        assert!(error.stdout.is_empty());
        assert!(String::from_utf8(error.stderr).unwrap().contains(message));
    }
    assert_eq!(run("", &["episodes"]).status.code(), Some(2));
    launch_checks();
    completion_checks();
    println!("Bridge request, results, failures, --launch and completions passed");
}
