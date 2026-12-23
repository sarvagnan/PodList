use super::*;
use axum::{
    body::{Body, to_bytes},
    extract::Request,
    http::header as h,
    middleware::Next,
};
use sha2::{Digest, Sha256};
use std::fs;
use tower::ServiceExt;
use tower_http::services::{ServeDir, ServeFile};
pub async fn log(req: Request, next: Next) -> Response {
    let start = std::time::Instant::now();
    let method = req.method().clone();
    let route = req
        .extensions()
        .get::<axum::extract::MatchedPath>()
        .map(|p| p.as_str().to_owned())
        .unwrap_or_else(|| "web".into());
    let mut r = next.run(req).await;
    if r.status() != StatusCode::SWITCHING_PROTOCOLS {
        r.headers_mut()
            .insert(h::ACCEPT_ENCODING, "gzip, deflate".parse().unwrap());
    }
    if env("PODLIST_LOG").as_deref() != Some("quiet") || r.status().is_server_error() {
        eprintln!(
            "{}",
            json!({
                "method": method.as_str(),
                "route": route,
                "status": r.status().as_u16(),
                "ms": start.elapsed().as_millis()
            })
        );
    }
    r
}
pub fn compress(
    status: StatusCode,
    _: axum::http::Version,
    h: &HeaderMap,
    _: &axum::http::Extensions,
) -> bool {
    let mime = header(h, "content-type");
    status == StatusCode::OK
        && !h.contains_key(h::CONTENT_RANGE)
        && !header(h, "cache-control").contains("no-transform")
        && (mime.starts_with("text/")
            || mime.starts_with("application/json")
            || mime.contains("javascript")
            || mime.contains("svg"))
        && header(h, "content-length").parse::<usize>().unwrap_or(512) >= 512
}
pub const VARY: &str = "Accept-Encoding, X-PodList-Protocol-Version";
/// Whether an `If-None-Match` header names this weak validator.
pub fn matches(header: &str, tag: &str) -> bool {
    header
        .split(',')
        .map(str::trim)
        .any(|x| x == "*" || x.trim_start_matches("W/") == &tag[2..])
}
pub async fn conditional(req: Request, next: Next) -> Response {
    let path = req.uri().path();
    let eligible = req.method() == "GET"
        && path != "/api/health"
        && path != "/api/live"
        && !path.ends_with("/audio");
    let known = header(req.headers(), "if-none-match").to_owned();
    let mut r = next.run(req).await;
    if r.status() == StatusCode::UNPROCESSABLE_ENTITY
        && header(r.headers(), "content-type").starts_with("text/plain")
    {
        return bad().into_response();
    }
    if !eligible
        || r.status() != StatusCode::OK
        || r.extensions().get::<encode::Finished>().is_some()
    {
        return r;
    }
    let body = std::mem::take(r.body_mut());
    let Ok(bytes) = to_bytes(body, usize::MAX).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let tag = format!("W/\"{:x}\"", Sha256::digest(&bytes));
    r.headers_mut().insert(h::ETAG, tag.parse().unwrap());
    r.headers_mut().append(h::VARY, VARY.parse().unwrap());
    if matches(&known, &tag) {
        *r.status_mut() = StatusCode::NOT_MODIFIED;
        r.headers_mut().remove(h::CONTENT_LENGTH);
    } else {
        *r.body_mut() = Body::from(bytes);
    }
    r
}
pub async fn serve(req: Request) -> Response {
    let Some(root) = env("WEB_ROOT") else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if req.uri().path().starts_with("/api/") || !matches!(req.method().as_str(), "HEAD" | "GET") {
        return StatusCode::NOT_FOUND.into_response();
    }
    let assets = req.uri().path().starts_with("/assets/");
    let file = ServeDir::new(&root)
        .precompressed_br()
        .precompressed_gzip()
        .fallback(ServeFile::new(Path::new(&root).join("index.html")));
    let mut r = file.oneshot(req).await.unwrap().into_response();
    r.headers_mut().insert(
        h::CACHE_CONTROL,
        if assets {
            "public, max-age=31536000, immutable"
        } else {
            "no-cache"
        }
        .parse()
        .unwrap(),
    );
    r
}
pub async fn backups(path: String, dir: String, keep: usize) {
    loop {
        let file = path.clone();
        let folder = dir.clone();
        if !matches!(
            tokio::task::spawn_blocking(move || backup(&file, &folder, keep)).await,
            Ok(Ok(()))
        ) {
            eprintln!("Library backup failed")
        }
        tokio::time::sleep(Duration::from_secs(86400)).await;
    }
}
fn backup(path: &str, dir: &str, keep: usize) -> Result<()> {
    fs::create_dir_all(dir).map_err(internal)?;
    let dir = Path::new(dir);
    // Use the Node service's sortable UTC backup names, including milliseconds.
    let stamp: String = Connection::open_in_memory()?.query_row(
        "SELECT replace(strftime('%Y-%m-%dT%H-%M-%fZ','now'),'.','-')",
        [],
        |r| r.get(0),
    )?;
    let dest = dir.join(format!("podlist-{stamp}.db"));
    maintenance::copy(
        path,
        dest.to_str()
            .ok_or_else(|| internal("invalid backup path"))?,
    )?;
    let mut files = fs::read_dir(dir)
        .map_err(internal)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name().and_then(|s| s.to_str()).is_some_and(|s| {
                let template = b"podlist-0000-00-00T00-00-00-000Z.db";
                s.len() == template.len()
                    && s.bytes().zip(template).all(|(b, t)| {
                        if *t == b'0' {
                            b.is_ascii_digit()
                        } else {
                            b == *t
                        }
                    })
            })
        })
        .collect::<Vec<_>>();
    files.sort();
    for p in files.iter().rev().skip(keep) {
        fs::remove_file(p).map_err(internal)?;
    }
    eprintln!("Library backup complete");
    Ok(())
}
