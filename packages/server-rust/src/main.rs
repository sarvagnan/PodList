//! Standalone PodList HTTP server. Every route goes through the pairing boundary.
mod access;
mod catalogue;
mod db;
mod duration;
mod encode;
mod leaves;
mod library;
mod live;
mod maintenance;
mod media;
mod playing;
mod reads;
mod sync;
mod web;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use podlist_core::domain::{
    protocol::{PROTOCOL_VERSION, VERSION_HEADER, reader_version},
    reducer,
    types::State as Library,
};
use rusqlite::Connection;
use serde::Serialize;
use serde_json::json;
use std::{
    error::Error,
    path::Path,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

struct Server {
    db: Connection,
    state: Library,
    data_version: i64,
    paging_key: [u8; 32],
    announcements: live::Announcements,
    /// Last offset read: list identity, state and library cursors, and its total.
    page_total: Option<(String, i64, i64, i64)>,
}
type Shared = Arc<Mutex<Server>>;
type Result<T> = std::result::Result<T, Fault>;

#[derive(Debug)]
struct Fault(StatusCode, &'static str);

impl IntoResponse for Fault {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"_tag":self.1}))).into_response()
    }
}

fn internal(error: impl std::fmt::Display) -> Fault {
    eprintln!("Server error: {error}");
    Fault(StatusCode::INTERNAL_SERVER_ERROR, "InternalError")
}
impl From<rusqlite::Error> for Fault {
    fn from(err: rusqlite::Error) -> Self {
        internal(err)
    }
}
impl From<serde_json::Error> for Fault {
    fn from(err: serde_json::Error) -> Self {
        internal(err)
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

#[derive(Serialize, Clone, Copy)]
struct Cursors {
    state: i64,
    library: i64,
}
fn cursors(db: &Connection) -> Result<Cursors> {
    Ok(db.query_row(
        "SELECT coalesce((SELECT max(seq) FROM operation_log),0),
        coalesce((SELECT max(seq) FROM catalogue_change),0)",
        [],
        |r| {
            Ok(Cursors {
                state: r.get(0)?,
                library: r.get(1)?,
            })
        },
    )?)
}

// One serialized SQLite connection, like the Node server. Don't block Tokio workers.
// Catalogue pages and reads by position have connections of their own.
async fn run(
    app: Shared,
    job: impl FnOnce(&mut Server) -> Result<Response> + Send + 'static,
) -> Result<Response> {
    query(app, job).await
}

use axum::routing::delete;
use serde_json::Value;
use std::{collections::HashMap, net::SocketAddr, sync::LazyLock, time::Duration};

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|s| !s.is_empty())
}
fn header<'a>(headers: &'a HeaderMap, key: &str) -> &'a str {
    headers
        .get(key)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
}
fn version(headers: &HeaderMap) -> i64 {
    let Some(raw) = headers.get(VERSION_HEADER) else {
        return reader_version(None);
    };
    let Ok(value) = raw.to_str() else { return 0 };
    let n = value.trim().parse::<f64>().unwrap_or_default();
    if n.fract() != 0. || !(1.0..=9007199254740991.0).contains(&n) {
        return 0;
    }
    n as i64
}
fn bad() -> Fault {
    Fault(StatusCode::BAD_REQUEST, "BadRequest")
}
static SCHEMAS: LazyLock<HashMap<String, jsonschema::Validator>> = LazyLock::new(|| {
    let schemas: HashMap<String, Value> =
        serde_json::from_str(include_str!("../schemas.json")).unwrap();
    schemas
        .into_iter()
        .map(|(k, v)| (k, jsonschema::validator_for(&v).unwrap()))
        .collect()
});
fn decode<T: serde::de::DeserializeOwned>(name: &str, v: Value) -> Result<T> {
    if !SCHEMAS[name].is_valid(&v) {
        return Err(bad());
    }
    serde_json::from_value(v).map_err(|_| bad())
}
async fn query<T: Send + 'static>(
    app: Shared,
    job: impl FnOnce(&mut Server) -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(move || {
        let mut s = app.lock().map_err(internal)?;
        let previous = s.db.total_changes();
        let result = job(&mut s);
        if previous != s.db.total_changes() {
            live::notify();
        }
        result
    })
    .await
    .map_err(internal)?
}
async fn health() -> Json<Value> {
    let mut body = json!({"status":"ok","protocolVersion":PROTOCOL_VERSION});
    if let Some(r) = env("PODLIST_RELEASE") {
        body["release"] = r.into();
    }
    Json(body)
}
async fn revision(State(app): State<Shared>) -> Result<Response> {
    run(app, |s| {
        Ok(Json(s.announcements.visible(cursors(&s.db)?)).into_response())
    })
    .await
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.1)
    }
}
impl Error for Fault {}

#[tokio::main(worker_threads = 2)]
async fn main() -> std::result::Result<(), Box<dyn Error>> {
    if std::env::args_os().len() != 1 {
        return Ok(maintenance::command(
            &std::env::args().skip(1).collect::<Vec<_>>(),
        )?);
    }
    let path = env("DATABASE_PATH").unwrap_or_else(|| "data/podlist.db".into());
    let dir = Path::new(&path).parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir)?;
    let _writer = db::writer_lock(&path)
        .map_err(|_| format!("Another PodList Rust server is using {path}"))?;
    let host = env("HOST").unwrap_or_else(|| "127.0.0.1".into());
    let port = env("PORT")
        .unwrap_or_else(|| "8787".into())
        .parse::<u16>()?;
    let listener = tokio::net::TcpListener::bind((host.as_str(), port)).await?;

    let mut db = db::open(&path)?;
    let mut state = Library::default();
    let mut data_version = -1;
    let startup = db.transaction()?;
    db::refresh(&startup, &mut state, &mut data_version)?;
    startup.commit()?;
    let gate = access::Access::open(&path, &host, listener.local_addr()?.port())?;
    let mut paging_key = [0; 32];
    getrandom::fill(&mut paging_key).map_err(internal)?;
    LazyLock::force(&SCHEMAS);
    let server = Arc::new(Mutex::new(Server {
        db,
        state,
        data_version,
        paging_key,
        announcements: Default::default(),
        page_total: None,
    }));
    let reads = Router::new()
        .route("/api/reads/filter", post(reads::filter))
        .route("/api/reads/search", post(reads::search))
        .route("/api/reads/views/{id}", get(reads::view))
        .route("/api/reads/views/counts", get(reads::counts))
        .route("/api/reads/episodes", post(reads::summaries))
        .route("/api/reads/episodes/{id}", get(reads::episode))
        .route("/api/reads/subscriptions", get(reads::subscriptions))
        .route("/api/reads/subscriptions/{id}", get(reads::subscription))
        .route("/api/reads/stats/{kind}", get(reads::stats))
        .layer(DefaultBodyLimit::max(65536));
    let api = Router::new()
        .route("/api/health", get(health))
        .route(
            "/api/openapi.json",
            get(|| async {
                (
                    [("content-type", "application/json")],
                    include_str!("../openapi.json"),
                )
            }),
        )
        .route("/api/live/cursors", get(revision))
        .route("/api/live", get(live::socket))
        .route(
            "/api/library/changes",
            get(catalogue::changes).with_state(catalogue::Pages::new(&path)),
        )
        .route("/api/devices", post(sync::register))
        .route("/api/sync/pull", get(sync::pull))
        .route("/api/sync/push", post(sync::push))
        .route(
            "/api/subscriptions",
            get(library::list).post(library::subscribe),
        )
        .route("/api/subscriptions/{id}", delete(library::unsubscribe))
        .route("/api/subscriptions/{id}/refresh", post(library::refresh))
        .route("/api/library/refresh", post(library::refresh_all))
        .route("/api/subscriptions/bring-over", post(library::bring))
        .route("/api/subscriptions/import", post(library::import))
        .route("/api/subscriptions/export", get(library::export))
        .route("/api/podcasts/read", post(library::read))
        .route("/api/podcasts/episodes", post(library::episode))
        .route("/api/directory/search", get(library::directory))
        .route("/api/episodes/{id}/audio", get(media::audio))
        .route("/api/episodes/{id}/chapters", get(media::chapters))
        .route("/api/artwork", get(media::artwork))
        .layer(DefaultBodyLimit::max(16 * 1024 * 1024))
        .merge(reads)
        .route(
            "/api/playing",
            post(playing::act).layer(DefaultBodyLimit::max(playing::BODY_BYTES)),
        )
        .fallback(web::serve)
        .layer(axum::middleware::from_fn(web::conditional))
        .layer(tower_http::compression::CompressionLayer::new().compress_when(web::compress))
        .layer(tower_http::decompression::RequestDecompressionLayer::new())
        .layer(axum::middleware::from_fn_with_state(gate, access::check))
        .layer(tower_http::limit::RequestBodyLimitLayer::new(
            16 * 1024 * 1024,
        ))
        .layer(tower::limit::ConcurrencyLimitLayer::new(64))
        .layer(axum::middleware::from_fn(web::log))
        .with_state(server.clone());
    if let Some(folder) = env("BACKUP_DIR") {
        let keep = env("BACKUP_KEEP")
            .unwrap_or_else(|| "14".into())
            .parse::<usize>()?;
        if keep == 0 {
            return Err("BACKUP_KEEP must be positive".into());
        }
        tokio::spawn(web::backups(path, folder, keep));
    }
    if env("PODLIST_DURATION_PROBES").as_deref() != Some("0") {
        tokio::spawn(duration::background(server.clone()));
    }
    tokio::spawn(library::background(server));
    eprintln!("PodList listening on {}", listener.local_addr()?);
    axum::serve(
        listener,
        api.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async {
        let mut term =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).unwrap();
        tokio::select! {_=tokio::signal::ctrl_c()=>{},_=term.recv()=>{}}
        tokio::spawn(async {
            tokio::time::sleep(Duration::from_secs(10)).await;
            std::process::exit(0)
        });
    })
    .await?;
    Ok(())
}
fn omit(v: &mut Value, key: &str) {
    if let Some(m) = v.as_object_mut() {
        m.remove(key);
    }
}
