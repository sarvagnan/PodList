use super::*;
use axum::{
    Extension,
    body::Body,
    extract::{Path, Query},
    http::Method,
};
use futures_util::StreamExt;
use library::{HTTP, bytes};
use podlist_core::domain::{id3_chapters::*, types::Chapter};
use rusqlite::{OptionalExtension, params};
use sha2::{Digest, Sha256};
use tokio_util::sync::CancellationToken;

static AUDIO: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .no_gzip()
        .no_brotli()
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(60))
        .build()
        .unwrap()
});

pub async fn audio(
    State(app): State<Shared>,
    Path(id): Path<String>,
    Extension(cancel): Extension<CancellationToken>,
    method: Method,
    h: HeaderMap,
) -> Result<Response> {
    let Some(url) = query(app, move |s| {
        Ok(s.db
            .query_row("SELECT audio_url FROM episode WHERE id=?", [id], |r| {
                r.get::<_, String>(0)
            })
            .optional()?)
    })
    .await?
    else {
        return Ok((StatusCode::NOT_FOUND, "No such Episode").into_response());
    };
    let mut request = AUDIO
        .request(method, url)
        .header("accept-encoding", "identity");
    for key in ["range", "if-range", "if-none-match", "if-modified-since"] {
        if let Some(v) = h.get(key) {
            request = request.header(key, v);
        }
    }
    let result = tokio::select! {r=request.send()=>r,_=cancel.cancelled()=>return Ok(StatusCode::UNAUTHORIZED.into_response())};
    let Ok(r) = result else {
        return Ok((StatusCode::BAD_GATEWAY, "Upstream unreachable").into_response());
    };
    let mut res = Response::builder().status(r.status());
    for key in [
        "content-type",
        "content-length",
        "content-range",
        "accept-ranges",
        "etag",
        "last-modified",
        "cache-control",
    ] {
        if let Some(v) = r.headers().get(key) {
            res = res.header(key, v);
        }
    }
    res.header("x-content-type-options", "nosniff")
        .header("content-security-policy", "default-src 'none'; sandbox")
        .body(Body::from_stream(
            r.bytes_stream().take_until(cancel.cancelled_owned()),
        ))
        .map_err(internal)
}
/// The tag at the start of the audio, whole. One request: it is read up to the tag's own end, and
/// then dropped. None if it couldn't be read, or ended before the tag did.
async fn tag(url: &str) -> Option<Vec<u8>> {
    let mut r = HTTP
        .get(url)
        .header("accept-encoding", "identity")
        .header("range", format!("bytes=0-{}", MAX_TAG_BYTES - 1))
        .send()
        .await
        .ok()?;
    if !r.status().is_success() {
        return None;
    }
    let mut out = Vec::new();
    let mut end = None;
    loop {
        if end.is_none() && out.len() >= 10 {
            let n = id3_tag_byte_length(&out).unwrap_or(0);
            if n > MAX_TAG_BYTES {
                return None;
            }
            end = Some(n);
        }
        if end.is_some_and(|n| out.len() >= n) {
            return Some(out);
        }
        match r.chunk().await.ok()? {
            Some(chunk) => out.extend_from_slice(&chunk),
            // Audio shorter than a tag's header has none.
            None => return end.is_none().then_some(out),
        }
    }
}
/// What a lookup found, and whether it is final. Without `cover` the audio is read only for chapters.
struct Lookup {
    chapters: Vec<Chapter>,
    artwork: Option<String>,
    complete: bool,
}
async fn resolve(audio: &str, source: Option<&str>, cover: bool) -> Option<Lookup> {
    let mut chapters = Vec::new();
    if let Some(url) = source
        && let Ok(r) = HTTP.get(url).send().await
        && let Some(data) = bytes(r, 2 * 1024 * 1024).await
    {
        chapters = parse_json_chapters(&String::from_utf8_lossy(&data));
    }
    let named = !chapters.is_empty();
    if named && !cover {
        return Some(Lookup {
            chapters,
            artwork: None,
            complete: true,
        });
    }
    let data = tag(audio).await;
    let read = data.as_deref().and_then(|d| read_tag(d, audio));
    let Some(read) = read else {
        return named.then_some(Lookup {
            chapters,
            artwork: None,
            complete: false,
        });
    };
    if !named {
        chapters = read.chapters;
    }
    let artwork = read.artwork.map(|a| a.url);
    // They were read already, so the publisher isn't asked for each of them again.
    let shown = chapters
        .iter()
        .filter_map(|c| c.artwork.as_ref().map(|a| &a.url));
    for url in shown.chain(&artwork) {
        if let Some((_, range)) = picture_in_audio(url)
            && let Some(picture) = data.as_deref().and_then(|d| d.get(range))
        {
            let _ = tokio::fs::create_dir_all(artwork_folder()).await;
            save(&artwork_file(url, "orig"), picture).await;
        }
    }
    Some(Lookup {
        chapters,
        artwork,
        complete: true,
    })
}
pub async fn chapters(State(app): State<Shared>, Path(id): Path<String>) -> Result<Response> {
    let _lock = library::lock(&format!("chapter:{id}")).await;
    let key = id.clone();
    let (url, updated, stored, source, fetched, art) = query(app.clone(), move |s| {
        let sql = "SELECT audio_url,audio_updated_at,chapters,chapters_url,
                 chapters_fetched_at,artwork_url FROM episode WHERE id=?";
        s.db.query_row(sql, [key], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<i64>>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<i64>>(4)?,
                r.get::<_, Option<String>>(5)?,
            ))
        })
        .optional()?
        .ok_or(Fault(StatusCode::NOT_FOUND, "EpisodeNotFound"))
    })
    .await?;
    if lookup_counts(fetched) {
        return Ok(Json(serde_json::from_str::<Value>(&stored)?).into_response());
    }
    let cover = art
        .as_deref()
        .is_none_or(|url| picture_in_audio(url).is_some());
    // An empty list would say that there are none.
    let Some(found) = resolve(&url, source.as_deref(), cover).await else {
        return Err(Fault(StatusCode::BAD_GATEWAY, "ChaptersUnavailable"));
    };
    query(app, move |s| {
        let same = "id=?2 AND audio_url=?3 AND chapters_url IS ?4 AND audio_updated_at IS ?5";
        let saved = s.db.execute(
            &format!("UPDATE episode SET chapters=?1,chapters_fetched_at=?6 WHERE {same}"),
            params![
                serde_json::to_string(&found.chapters)?,
                id,
                url,
                source,
                updated,
                found.complete.then(|| lookup_time(now_ms()))
            ],
        )?;
        // A feed refresh can replace the recording while the lookup is in flight.
        if saved == 0 {
            return Err(Fault(StatusCode::BAD_GATEWAY, "ChaptersUnavailable"));
        }
        // Every Device gets the cover with its next sync.
        if cover && found.complete {
            s.db.execute(
                &format!(
                    "UPDATE episode SET artwork_url=?1 WHERE {same} AND artwork_url IS NOT ?1
                     AND (artwork_url IS NULL OR artwork_url=?6)"
                ),
                params![found.artwork, id, url, source, updated, art],
            )?;
        }
        Ok(Json(found.chapters).into_response())
    })
    .await
}

fn accepts_avif(h: &HeaderMap) -> bool {
    header(h, "accept").split(',').any(|item| {
        let mut fields = item.split(';');
        fields
            .next()
            .unwrap_or_default()
            .trim()
            .eq_ignore_ascii_case("image/avif")
            && fields.all(|p| match p.split_once('=') {
                Some((k, v)) if k.trim().eq_ignore_ascii_case("q") => {
                    v.trim().parse::<f64>().is_ok_and(|q| q > 0.)
                }
                _ => true,
            })
    })
}
fn image_result(data: Vec<u8>, format: &str) -> Response {
    (
        [
            ("content-type", format!("image/{format}")),
            ("vary", "Accept".into()),
        ],
        data,
    )
        .into_response()
}
fn resize(data: &[u8], size: u32, avif: bool) -> Option<Vec<u8>> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(data))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(10000);
    limits.max_image_height = Some(10000);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let image =
        reader
            .decode()
            .ok()?
            .resize_to_fill(size, size, image::imageops::FilterType::Lanczos3);
    let mut out = std::io::Cursor::new(Vec::new());
    if avif {
        let encoder = image::codecs::avif::AvifEncoder::new_with_speed_quality(&mut out, 7, 55)
            .with_num_threads(Some(2));
        image.write_with_encoder(encoder).ok()?;
    } else {
        image.write_to(&mut out, image::ImageFormat::WebP).ok()?;
    }
    Some(out.into_inner())
}
fn artwork_folder() -> std::path::PathBuf {
    env("ARTWORK_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(
                env("DATABASE_PATH").unwrap_or_else(|| "data/podlist.db".into()),
            )
            .with_file_name("artwork")
        })
}
fn artwork_file(url: &str, suffix: &str) -> std::path::PathBuf {
    let hash = format!("{:x}", Sha256::digest(url.as_bytes()));
    artwork_folder().join(format!("{}-{suffix}", &hash[..32]))
}
static IMAGES: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
async fn save(file: &std::path::Path, bytes: &[u8]) {
    let temp = file.with_extension(format!("{}.part", uuid::Uuid::new_v4()));
    if tokio::fs::write(&temp, bytes).await.is_ok() {
        let _ = tokio::fs::rename(&temp, file).await;
    }
    let _ = tokio::fs::remove_file(temp).await;
}

fn canonical(url: &str) -> String {
    if let Ok(parsed) = reqwest::Url::parse(url) {
        format!(
            "{}{}{}{}",
            parsed.host_str().unwrap_or_default(),
            parsed.port().map(|p| format!(":{p}")).unwrap_or_default(),
            parsed.path().trim_end_matches('/'),
            parsed.query().unwrap_or_default()
        )
    } else {
        url.trim().trim_end_matches('/').to_lowercase()
    }
}

async fn fallback(title: &str, url: &str) -> Option<String> {
    if title.trim().is_empty() {
        return None;
    }
    let rows = library::apple(title.trim(), "10").await?;
    rows.into_iter()
        .filter(|r| {
            r.artwork_url
                .as_deref()
                .and_then(|a| reqwest::Url::parse(a).ok())
                .is_some_and(|u| {
                    matches!(u.scheme(), "https" | "http")
                        && u.host_str()
                            .is_some_and(|h| h == "mzstatic.com" || h.ends_with(".mzstatic.com"))
                })
        })
        .filter_map(|r| {
            let exact = canonical(&r.feed_url) == canonical(url);
            (exact || r.title.trim().to_lowercase() == title.trim().to_lowercase())
                .then_some((exact, r.artwork_url))
        })
        .max_by_key(|pair| pair.0)?
        .1
}

const IMAGE_LIMIT: usize = 25 * 1024 * 1024;
async fn download(url: &str) -> std::result::Result<Option<Vec<u8>>, reqwest::Error> {
    let response = HTTP
        .get(url)
        .header("accept", "image/webp,image/png,image/jpeg,image/gif")
        .send()
        .await?;
    Ok(bytes(response, IMAGE_LIMIT).await)
}

async fn encode(data: Vec<u8>, size: u32, avif: bool) -> Option<(Vec<u8>, Vec<u8>)> {
    tokio::task::spawn_blocking(move || {
        let out = resize(&data, size, avif)?;
        Some((data, out))
    })
    .await
    .ok()?
}

pub async fn artwork(
    h: HeaderMap,
    State(app): State<Shared>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response> {
    let Some(url) = q
        .get("url")
        .filter(|s| s.starts_with("http://") || s.starts_with("https://"))
    else {
        return Ok((StatusCode::BAD_REQUEST, "Missing image url").into_response());
    };
    let requested = q
        .get("size")
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(512.);
    let size = [64, 96, 128, 192, 256, 384, 512]
        .into_iter()
        .find(|n| *n as f64 >= requested)
        .unwrap_or(512);
    let avif = accepts_avif(&h);
    let format = if avif { "avif" } else { "webp" };
    let path = |suffix: &str| artwork_file(url, suffix);
    let file = path(&format!("{size}.{format}"));
    let orig = path("orig");
    let failed = path("failed-v2");
    let _lock = library::lock(url).await;
    if let Ok(data) = tokio::fs::read(&file).await {
        return Ok(image_result(data, format));
    }
    let failure = || Fault(StatusCode::BAD_GATEWAY, "ArtworkUnavailable");
    if tokio::fs::metadata(&failed)
        .await
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|d| d.as_secs() < 86400)
    {
        return Err(failure());
    }
    let u = url.clone();
    // A Device that read a download itself asks for pictures that no row names.
    let picture = picture_in_audio(url);
    let audio = picture.as_ref().map(|(audio, _)| audio.to_string());
    let (known, sub) = query(app, move |s| {
        let sql = "SELECT EXISTS(SELECT 1 FROM episode WHERE artwork_url=?1
             UNION ALL SELECT 1 FROM episode WHERE chapters<>'[]' AND instr(chapters,?2)>0
             UNION ALL SELECT 1 FROM episode WHERE audio_url=?3)";
        let sub =
            s.db.query_row(
                "SELECT title,feed_url FROM subscription WHERE artwork_url=? LIMIT 1",
                [&u],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()?;
        let known = sub.is_some()
            || s.db
                .query_row(sql, params![u, serde_json::to_string(&u)?, audio], |r| {
                    r.get::<_, bool>(0)
                })?;
        Ok((known, sub))
    })
    .await?;
    if !known {
        return Ok((StatusCode::NOT_FOUND, "Not a catalogue image").into_response());
    }
    let _permit = IMAGES.acquire().await.map_err(internal)?;
    let _ = tokio::fs::create_dir_all(artwork_folder()).await;
    let cached = tokio::fs::read(&orig).await.ok();
    let mut encoded = if let Some(data) = cached {
        encode(data, size, avif).await
    } else {
        None
    };
    if encoded.is_none() {
        let data = if let Some((audio, range)) = picture {
            // The same request as a lookup's: the audio's host may not know ranges.
            tag(audio)
                .await
                .and_then(|tag| tag.get(range).map(<[u8]>::to_vec))
        } else {
            download(url).await.map_err(|_| failure())?
        };
        if let Some(data) = data {
            encoded = encode(data, size, avif).await;
        }
        if encoded.is_none()
            && let Some((title, feed)) = sub
            && let Some(alt) = fallback(&title, &feed).await
            && alt != *url
            && let Ok(Some(data)) = download(&alt).await
        {
            encoded = encode(data, size, avif).await;
        }
        if let Some((raw, _)) = &encoded {
            save(&orig, raw).await;
        } else {
            save(&failed, &[]).await;
        }
    }
    let (_, out) = encoded.ok_or_else(failure)?;
    save(&file, &out).await;
    Ok(image_result(out, format))
}
