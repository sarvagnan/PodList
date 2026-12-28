//! Exercise the real client transports without OS secrets, desktop or mobile dependencies.
use podlist_core::{
    domain::{protocol::PROTOCOL_VERSION, types::Change},
    platform::MemorySecretsStore,
    storage::LocalDatabase,
    sync::{
        HttpTransport, ServerAccess, ServerAddress, SyncClient, SyncTransport, spawn_live_updates,
    },
};
use std::{
    net::TcpListener,
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

struct Service(Child);
impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// With a proxy, the client uses its HTTPS origin and the server listens on its port.
fn scenario(node: bool, proxy: Option<(String, u16)>) {
    // Only this integration binary combines reqwest's ring with the native
    // client's aws-lc-rs. Match the native app for tungstenite's TLS default.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("server.db");
    let port = proxy.as_ref().map_or_else(
        || {
            TcpListener::bind(("127.0.0.1", 0))
                .unwrap()
                .local_addr()
                .unwrap()
                .port()
        },
        |p| p.1,
    );
    let url = proxy
        .as_ref()
        .map_or_else(|| format!("http://127.0.0.1:{port}"), |p| p.0.clone());
    let address = ServerAddress::parse(&url, true).unwrap();
    let mut cmd = if node {
        let mut cmd = Command::new("node");
        cmd.arg("../server/src/main.ts");
        cmd
    } else {
        Command::new(env!("CARGO_BIN_EXE_podlist-server"))
    };
    let mut server = Service(
        cmd.env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOST", "127.0.0.1")
            .env("PORT", port.to_string())
            .env("DATABASE_PATH", &file)
            .env("PODLIST_LOG", "quiet")
            .envs(proxy.as_ref().map(|p| ("PODLIST_ORIGIN", p.0.clone())))
            .stdout(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let pair = |input: &str| {
        let access = ServerAccess::new(Arc::new(MemorySecretsStore::default()));
        let transport = HttpTransport::new(address.clone(), access.clone());
        access
            .pair_with_transport(&address, input, "Native", |payload| {
                transport
                    .request("POST", "/api/access", Some(payload))
                    .map_err(|e| e.to_string())
            })
            .unwrap();
        SyncClient::new(transport)
    };
    let setup = dir.path().join("server.db.access.setup");
    let mut ready = false;
    for _ in 0..300 {
        assert!(server.0.try_wait().unwrap().is_none());
        if setup.exists() && std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
            ready = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(ready);
    let mut first = pair(&std::fs::read_to_string(setup).unwrap());
    let grant = first
        .transport()
        .request("POST", "/api/access", Some(r#"{"action":"invite"}"#))
        .unwrap();
    let mut second = pair(
        serde_json::from_str::<serde_json::Value>(&grant).unwrap()["link"]
            .as_str()
            .unwrap(),
    );
    let mut a = LocalDatabase::open_in_memory().unwrap();
    let mut b = LocalDatabase::open_in_memory().unwrap();
    assert_eq!(first.health(&a).unwrap().protocol_version, PROTOCOL_VERSION);
    first.sync(&mut a, "A").unwrap();
    second.sync(&mut b, "B").unwrap();
    let (tx, rx) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let handle = spawn_live_updates(
        address,
        second.transport().access().clone(),
        stop.clone(),
        move || {
            let _ = tx.send(());
        },
    )
    .unwrap();
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let device = first.ensure_device(&a, "A").unwrap();
    SyncClient::<HttpTransport>::record_edit(
        &mut a,
        &device.id,
        Change::SetStar {
            episode_id: "e1".into(),
            starred: true,
        },
        1800000000000,
        false,
    )
    .unwrap();
    first.sync(&mut a, "A").unwrap();
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
    second.sync(&mut b, "B").unwrap();
    assert!(b.load_state().unwrap().episode_states["e1"].starred);
    assert!(a.load_outbox().unwrap().is_empty());
    stop.store(true, Ordering::Release);
    drop(server);
    handle.join().unwrap();
}

#[test]
fn rust_native_round_trip() {
    scenario(false, None)
}
/// Set PODLIST_QUAL_ORIGIN to an HTTPS proxy origin and PODLIST_QUAL_PORT to the
/// loopback port it forwards to. The proxy certificate must be trusted by this OS.
#[test]
#[ignore = "requires an HTTPS proxy with a system-trusted certificate"]
fn rust_native_through_https_proxy() {
    let origin = std::env::var("PODLIST_QUAL_ORIGIN").unwrap();
    let port = std::env::var("PODLIST_QUAL_PORT").unwrap();
    assert!(origin.starts_with("https://"));
    let port = port.parse().unwrap();
    scenario(false, Some((origin.clone(), port)));
    scenario(true, Some((origin, port)));
}
#[test]
#[ignore = "requires Node 26 and the pnpm workspace"]
fn node_native_round_trip() {
    scenario(true, None)
}
