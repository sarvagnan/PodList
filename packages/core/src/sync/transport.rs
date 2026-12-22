//! HTTP transport (no redirects, protocol 12 header, scoped Bearer auth) plus
//! artwork PNG fetching and episode download helpers.

use super::address::{ServerAccess, ServerAddress};
use super::client::{SyncCompatibilityFailure, SyncError};
use crate::domain::protocol::{PROTOCOL_VERSION, VERSION_HEADER};
use crate::storage::ArtworkCache;
use base64::prelude::*;
use std::io::Cursor;
use std::time::Duration;
use ureq::Agent;
use url::Url;

/// Long enough for a cold search of a very large Library.
const READ_TIMEOUT: Duration = Duration::from_secs(10);

pub trait SyncTransport: Send + Sync {
    fn request(&self, method: &str, path: &str, body: Option<&str>) -> Result<String, SyncError>;
}

#[derive(Clone)]
pub struct HttpTransport {
    address: ServerAddress,
    access: ServerAccess,
    user_agent: String,
    sync_agent: Agent,
    /// Interactive list and Episode reads, on their own reused connection.
    read_agent: Agent,
}

impl HttpTransport {
    pub fn new(address: ServerAddress, access: ServerAccess) -> Self {
        Self {
            address,
            access,
            user_agent: "PodList Desktop".into(),
            sync_agent: Self::agent(Duration::from_secs(15)),
            read_agent: Self::agent(READ_TIMEOUT),
        }
    }

    pub fn with_user_agent(mut self, user_agent: impl Into<String>) -> Self {
        self.user_agent = user_agent.into();
        self
    }

    pub fn address(&self) -> &ServerAddress {
        &self.address
    }

    pub fn access(&self) -> &ServerAccess {
        &self.access
    }

    fn timeout_for(method: &str, path: &str) -> Duration {
        let route = path.split('?').next().unwrap_or(path);
        match route {
            "/api/library/refresh" => Duration::from_secs(600),
            "/api/subscriptions/import" | "/api/subscriptions/bring-over" => {
                Duration::from_secs(120)
            }
            "/api/directory/search"
            | "/api/subscriptions"
            | "/api/podcasts/read"
            | "/api/podcasts/episodes" => Duration::from_secs(30),
            "/api/access"
            | "/api/sync/pull"
            | "/api/sync/push"
            | "/api/library/changes"
            | "/api/devices" => Duration::from_secs(15),
            _ if method.eq_ignore_ascii_case("POST")
                && route.starts_with("/api/subscriptions/")
                && route.ends_with("/refresh") =>
            {
                Duration::from_secs(30)
            }
            _ if route.starts_with("/api/reads/") => READ_TIMEOUT,
            _ => Duration::from_secs(5),
        }
    }

    fn agent(timeout: Duration) -> Agent {
        Agent::config_builder()
            .tls_config(crate::http::tls_config())
            .max_redirects(0)
            .timeout_global(Some(timeout))
            .http_status_as_error(false)
            .build()
            .into()
    }
}

impl SyncTransport for HttpTransport {
    fn request(&self, method: &str, path: &str, body: Option<&str>) -> Result<String, SyncError> {
        let url = self
            .address
            .api_url(path)
            .map_err(|e| SyncError::InvalidResponse(e.to_string()))?;
        // Keep the same connection across catalogue pages. Authorization is
        // still looked up per request and redirects stay disabled.
        let timeout = Self::timeout_for(method, path);
        let agent = if timeout == Duration::from_secs(15) {
            self.sync_agent.clone()
        } else if timeout == READ_TIMEOUT {
            self.read_agent.clone()
        } else {
            Self::agent(timeout)
        };
        let auth = self.access.bearer_header(self.address.origin());
        let version_str = PROTOCOL_VERSION.to_string();

        let response = match method.to_ascii_uppercase().as_str() {
            "GET" => {
                let mut req = agent
                    .get(url.as_str())
                    .header("User-Agent", &self.user_agent)
                    .header("Accept", "application/json")
                    .header(VERSION_HEADER, &version_str);
                if let Some(bearer) = &auth {
                    req = req.header("Authorization", bearer);
                }
                req.call().map_err(|e| SyncError::Network(e.to_string()))?
            }
            "POST" => {
                let mut req = agent
                    .post(url.as_str())
                    .header("User-Agent", &self.user_agent)
                    .header("Accept", "application/json")
                    .header("Content-Type", "application/json; charset=utf-8")
                    .header(VERSION_HEADER, &version_str);
                if let Some(bearer) = &auth {
                    req = req.header("Authorization", bearer);
                }
                req.send(body.unwrap_or(""))
                    .map_err(|e| SyncError::Network(e.to_string()))?
            }
            "DELETE" => {
                let mut req = agent
                    .delete(url.as_str())
                    .header("User-Agent", &self.user_agent)
                    .header("Accept", "application/json")
                    .header(VERSION_HEADER, &version_str);
                if let Some(bearer) = &auth {
                    req = req.header("Authorization", bearer);
                }
                req.call().map_err(|e| SyncError::Network(e.to_string()))?
            }
            other => {
                return Err(SyncError::InvalidResponse(format!(
                    "Unsupported HTTP method {other}"
                )));
            }
        };

        let status = response.status().as_u16();
        let pairing_required = response
            .headers()
            .get("X-PodList-Pairing")
            .and_then(|v| v.to_str().ok())
            == Some("required");
        let text = response
            .into_body()
            .read_to_string()
            .map_err(|e| SyncError::Network(e.to_string()))?;

        if pairing_required || status == 401 {
            return Err(SyncError::Unauthorized);
        }
        if matches!(status, 422 | 426)
            && let Ok(compat) = serde_json::from_str::<SyncCompatibilityFailure>(&text)
            && compat.is_compatibility_error()
        {
            return Err(SyncError::Compatibility(compat));
        }
        if !(200..300).contains(&status) {
            return Err(SyncError::HttpStatus(status));
        }
        Ok(text)
    }
}

fn is_same_origin(url: &Url, origin: &ServerAddress) -> bool {
    let o = origin.url();
    url.scheme() == o.scheme()
        && url.host_str() == o.host_str()
        && url.port_or_known_default() == o.port_or_known_default()
}

/// Fetch artwork (converting JPEG/WebP/GIF to PNG for GPUI), caching on disk.
/// Bearer credentials are attached ONLY when the URL shares the PodList server's origin.
pub fn fetch_artwork_png(
    raw_url: &str,
    server: Option<(&ServerAddress, &ServerAccess)>,
    cache: Option<&ArtworkCache>,
) -> Option<Vec<u8>> {
    let parsed = Url::parse(raw_url).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    if let Some(cache) = cache
        && let Some(cached) = cache.read(raw_url)
    {
        return Some(cached);
    }

    let agent: Agent = Agent::config_builder()
        .tls_config(crate::http::tls_config())
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .into();
    let mut req = agent
        .get(parsed.as_str())
        .header("User-Agent", "PodList Desktop");
    if let Some((addr, access)) = server
        && is_same_origin(&parsed, addr)
        && let Some(bearer) = access.bearer_header(addr.origin())
    {
        req = req.header("Authorization", &bearer);
    }
    let response = req.call().ok()?;
    let bytes = response
        .into_body()
        .with_config()
        .limit(8 * 1024 * 1024)
        .read_to_vec()
        .ok()?;

    // Re-encode to PNG (and resize oversized covers to max 512px) so GPUI gets consistent PNG bytes.
    let img = if let Ok(img) = image::load_from_memory(&bytes) {
        img
    } else {
        rasterize_simple_svg(&bytes)?
    };
    let resized = if img.width() > 512 || img.height() > 512 {
        img.thumbnail(512, 512)
    } else {
        img
    };
    let mut png = Vec::new();
    resized
        .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .ok()?;
    if let Some(cache) = cache {
        let _ = cache.write(raw_url, &png);
    }
    Some(png)
}

fn rasterize_simple_svg(bytes: &[u8]) -> Option<image::DynamicImage> {
    let text = std::str::from_utf8(bytes).ok()?;
    let trimmed = text.trim_start();
    if !trimmed.starts_with("<svg") && !trimmed.contains("<svg") {
        return None;
    }
    let mut color = [0x2b_u8, 0x50_u8, 0xc8_u8, 0xff_u8];
    if let Some(idx) = text.find("fill=\"#") {
        let hex = &text[idx + 7..];
        if hex.len() >= 6
            && let (Ok(r), Ok(g), Ok(b)) = (
                u8::from_str_radix(&hex[0..2], 16),
                u8::from_str_radix(&hex[2..4], 16),
                u8::from_str_radix(&hex[4..6], 16),
            )
        {
            color = [r, g, b, 0xff];
        }
    }
    let img = image::RgbaImage::from_pixel(128, 128, image::Rgba(color));
    Some(image::DynamicImage::ImageRgba8(img))
}

/// Fetch artwork and encode as base64 PNG for `Event::Artwork`.
pub fn fetch_artwork_base64(
    raw_url: &str,
    server: Option<(&ServerAddress, &ServerAccess)>,
    cache: Option<&ArtworkCache>,
) -> String {
    fetch_artwork_png(raw_url, server, cache)
        .map(|bytes| BASE64_STANDARD.encode(bytes))
        .unwrap_or_default()
}

/// Download raw episode audio bytes (scoping Bearer auth strictly to the PodList server origin).
pub fn fetch_episode_audio(
    raw_url: &str,
    server: Option<(&ServerAddress, &ServerAccess)>,
) -> Result<Vec<u8>, SyncError> {
    let parsed =
        Url::parse(raw_url).map_err(|_| SyncError::InvalidResponse("Invalid audio URL".into()))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(SyncError::InvalidResponse(
            "Audio URL must be HTTP or HTTPS".into(),
        ));
    }
    let agent: Agent = Agent::config_builder()
        .tls_config(crate::http::tls_config())
        .timeout_global(Some(Duration::from_secs(120)))
        .build()
        .into();
    let mut req = agent
        .get(parsed.as_str())
        .header("User-Agent", "PodList Desktop");
    if let Some((addr, access)) = server
        && is_same_origin(&parsed, addr)
        && let Some(bearer) = access.bearer_header(addr.origin())
    {
        req = req.header("Authorization", &bearer);
    }
    let response = req.call().map_err(|e| SyncError::Network(e.to_string()))?;
    response
        .into_body()
        .with_config()
        .limit(512 * 1024 * 1024)
        .read_to_vec()
        .map_err(|e| SyncError::Network(e.to_string()))
}
