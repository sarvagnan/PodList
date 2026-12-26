//! HTTP transport (no redirects, protocol version header, scoped Bearer auth) plus
//! artwork PNG fetching and episode download helpers.

use super::address::{ServerAccess, ServerAddress};
use super::client::{SyncCompatibilityFailure, SyncError};
use crate::domain::id3_chapters::picture_in_audio;
use crate::domain::protocol::{PROTOCOL_VERSION, VERSION_HEADER};
use crate::storage::ArtworkCache;
use base64::prelude::*;
use std::io::{self, Cursor, Read};
use std::path::Path;
use std::time::Duration;
use ureq::http::{HeaderMap, Response, header};
use ureq::{Agent, Body};
use url::Url;

/// Long enough for a cold search of a very large Library.
const READ_TIMEOUT: Duration = Duration::from_secs(10);
const PLAYING_TIMEOUT: Duration = Duration::from_secs(8);
/// For each request of a sync.
const SYNC_TIMEOUT: Duration = Duration::from_secs(15);

/// `connectTimeout`, and `readTimeout` for a sync, in Android's `HttpTransport.kt`.
const ANDROID_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const ANDROID_SYNC_TIMEOUT: Duration = Duration::from_secs(30);

/// What the server may compress an answer with, best first. ureq unpacks gzip itself.
const ENCODINGS: &str = "zstd, gzip";
/// The most an answer may hold, before and after it is unpacked. ureq's own limit for the others.
const MOST: u64 = 10 * 1024 * 1024;
/// State comes in one answer, 149 bytes for each Episode that was played or starred. So this is
/// enough for three million of them.
const MOST_STATE: u64 = 512 * 1024 * 1024;
/// 8 MB, the largest window a server may use over HTTP (RFC 9659), so it can't ask for more memory.
const WINDOW_LOG: u32 = 23;

/// What a timeout limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Limit {
    /// The whole request.
    Request,
    /// Each wait for the server, as `HttpURLConnection` counts it. An answer may take any time
    /// as long as it keeps coming.
    Wait,
}

pub trait SyncTransport: Send + Sync {
    fn request(&self, method: &str, path: &str, body: Option<&str>) -> Result<String, SyncError>;

    /// Whether to give up. An import asks before it saves a page that it read ahead.
    fn stopped(&self) -> bool {
        false
    }
}

#[derive(Clone)]
pub struct HttpTransport {
    address: ServerAddress,
    access: ServerAccess,
    user_agent: String,
    limit: Limit,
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
            limit: Limit::Request,
            sync_agent: Self::agent(Limit::Request, SYNC_TIMEOUT),
            read_agent: Self::agent(Limit::Request, READ_TIMEOUT),
        }
    }

    /// Wait for the server as long as Android's own transport does, so that a slow page Kotlin
    /// would accept isn't refused here.
    pub fn with_android_timeouts(self) -> Self {
        self.waiting(ANDROID_SYNC_TIMEOUT)
    }

    fn waiting(mut self, sync_timeout: Duration) -> Self {
        self.limit = Limit::Wait;
        self.sync_agent = Self::agent(self.limit, sync_timeout);
        self.read_agent = Self::agent(self.limit, READ_TIMEOUT);
        self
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
            | "/api/devices" => SYNC_TIMEOUT,
            _ if method.eq_ignore_ascii_case("POST")
                && route.starts_with("/api/subscriptions/")
                && route.ends_with("/refresh") =>
            {
                Duration::from_secs(30)
            }
            // A takeover waits up to 3 seconds for the other Device.
            "/api/playing" => PLAYING_TIMEOUT,
            _ if route.starts_with("/api/reads/") => READ_TIMEOUT,
            // The first lookup of an Episode reads its audio at the publisher.
            _ if route.starts_with("/api/episodes/") && route.ends_with("/chapters") => {
                Duration::from_secs(40)
            }
            _ => Duration::from_secs(5),
        }
    }

    fn most_for(path: &str) -> u64 {
        match path.split('?').next() {
            Some("/api/sync/pull") => MOST_STATE,
            _ => MOST,
        }
    }

    fn agent(limit: Limit, timeout: Duration) -> Agent {
        let config = Agent::config_builder()
            .tls_config(crate::http::tls_config())
            .max_redirects(0)
            .http_status_as_error(false);
        match limit {
            Limit::Request => config.timeout_global(Some(timeout)),
            // ureq counts the TLS handshake as connecting. Java counts it as reading.
            Limit::Wait => config
                .timeout_connect(Some(ANDROID_CONNECT_TIMEOUT + timeout))
                .timeout_per_read(Some(timeout))
                .timeout_per_write(Some(timeout)),
        }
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
        let agent = if timeout == SYNC_TIMEOUT {
            self.sync_agent.clone()
        } else if timeout == READ_TIMEOUT {
            self.read_agent.clone()
        } else {
            Self::agent(self.limit, timeout)
        };
        let most = Self::most_for(path);
        let auth = self.access.bearer_header(self.address.origin());
        let version_str = PROTOCOL_VERSION.to_string();

        let response = match method.to_ascii_uppercase().as_str() {
            "GET" => {
                let mut req = agent
                    .get(url.as_str())
                    .header("User-Agent", &self.user_agent)
                    .header("Accept", "application/json")
                    .header(header::ACCEPT_ENCODING, ENCODINGS)
                    .header(VERSION_HEADER, &version_str);
                if let Some(bearer) = &auth {
                    req = req.header("Authorization", bearer);
                }
                // An answer that may be this large may also take long, as long as it keeps coming.
                if let Some(wait) = agent.config().timeouts().global
                    && most > MOST
                {
                    req = req
                        .config()
                        .timeout_global(None)
                        .timeout_connect(Some(wait))
                        .timeout_per_read(Some(wait))
                        .timeout_per_write(Some(wait))
                        .build();
                }
                req.call().map_err(|e| SyncError::Network(e.to_string()))?
            }
            "POST" => {
                let mut req = agent
                    .post(url.as_str())
                    .header("User-Agent", &self.user_agent)
                    .header("Accept", "application/json")
                    .header(header::ACCEPT_ENCODING, ENCODINGS)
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
                    .header(header::ACCEPT_ENCODING, ENCODINGS)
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
        let text = read_text(response, most).map_err(|e| SyncError::Network(e.to_string()))?;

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

/// The whole answer, unpacked. One that ends early, is damaged or is too large is an error.
fn read_text(response: Response<Body>, most: u64) -> io::Result<String> {
    let zstd = is_zstd(response.headers());
    let body = response.into_body().into_with_config().limit(most);
    if !zstd {
        return body.read_to_string().map_err(ureq::Error::into_io);
    }
    let sent = body.reader();
    let mut decoder = zstd::stream::read::Decoder::new(sent)?;
    decoder.window_log_max(WINDOW_LOG)?;
    let mut text = String::new();
    // To the end of the answer, so that the connection can be used again.
    decoder.take(most + 1).read_to_string(&mut text)?;
    if text.len() as u64 > most {
        return Err(ureq::Error::BodyExceedsLimit(most).into_io());
    }
    Ok(text)
}

fn is_zstd(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_ENCODING)
        .is_some_and(|v| v.as_bytes().trim_ascii().eq_ignore_ascii_case(b"zstd"))
}

fn is_same_origin(url: &Url, origin: &ServerAddress) -> bool {
    let o = origin.url();
    url.scheme() == o.scheme()
        && url.host_str() == o.host_str()
        && url.port_or_known_default() == o.port_or_known_default()
}

/// Fetch artwork (converting JPEG/WebP/GIF to PNG for GPUI), caching on disk.
/// Bearer credentials are attached ONLY when the URL shares the PodList server's origin.
/// `stored` is the download that a picture inside audio is read from.
pub fn fetch_artwork_png(
    raw_url: &str,
    server: Option<(&ServerAddress, &ServerAccess)>,
    cache: Option<&ArtworkCache>,
    stored: Option<&Path>,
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
    if let Some((audio, range)) = picture_in_audio(raw_url) {
        let picture = super::chapters::picture_bytes(audio, range, stored)?;
        return keep_as_png(raw_url, &picture, cache);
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
    keep_as_png(raw_url, &bytes, cache)
}

/// Re-encode to PNG (and resize oversized covers to max 512px) so GPUI gets consistent PNG bytes.
fn keep_as_png(raw_url: &str, bytes: &[u8], cache: Option<&ArtworkCache>) -> Option<Vec<u8>> {
    let img = if let Ok(img) = image::load_from_memory(bytes) {
        img
    } else {
        rasterize_simple_svg(bytes)?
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
    stored: Option<&Path>,
) -> String {
    fetch_artwork_png(raw_url, server, cache, stored)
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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;
    use crate::platform::MemorySecretsStore;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::thread::{self, JoinHandle};

    const PULL: &str = "/api/sync/pull?since=0";
    const CHANGES: &str = "/api/library/changes?since=0";

    /// Answers one request on 127.0.0.1, a byte at a time with `gap` before each.
    ///
    /// Join this only after an answer. On a busy machine a client can give up before it connects, and
    /// then this waits for it for good.
    fn server(gap: Duration) -> (HttpTransport, JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
            while !lines.next().unwrap().unwrap().is_empty() {}
            let head = "HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\n";
            stream.write_all(head.as_bytes()).unwrap();
            for byte in b"0123456789" {
                thread::sleep(gap);
                // The client may have given up.
                let _ = stream.write_all(&[*byte]);
            }
        });
        let address = ServerAddress::parse(&origin, true).unwrap();
        let access = ServerAccess::new(Arc::<MemorySecretsStore>::default());
        (HttpTransport::new(address, access), server)
    }

    #[test]
    fn android_accepts_a_slow_answer_that_keeps_coming() {
        let (transport, server) = server(Duration::from_millis(100));
        let transport = transport.waiting(Duration::from_millis(600));
        // A second in all, so longer than the limit for one wait.
        assert_eq!(transport.request("GET", PULL, None).unwrap(), "0123456789");
        server.join().unwrap();
    }

    #[test]
    fn android_gives_up_on_an_answer_that_stalls() {
        let (transport, _) = server(Duration::from_millis(400));
        let transport = transport.waiting(Duration::from_millis(100));
        let failure = transport.request("GET", PULL, None).unwrap_err();
        assert!(matches!(failure, SyncError::Network(_)), "{failure:?}");
    }

    #[test]
    fn a_desktop_waits_for_state_as_long_as_it_keeps_coming() {
        let limit = Duration::from_millis(500);
        let ask = |gap, path| {
            let (mut transport, _) = server(Duration::from_millis(gap));
            transport.sync_agent = HttpTransport::agent(Limit::Request, limit);
            transport.request("GET", path, None)
        };
        // A second in all.
        assert_eq!(ask(100, PULL).unwrap(), "0123456789");
        for (gap, path) in [(100, CHANGES), (700, PULL)] {
            let failure = ask(gap, path).unwrap_err();
            assert!(matches!(failure, SyncError::Network(_)), "{failure:?}");
        }
    }

    #[test]
    fn state_may_be_larger_than_other_answers() {
        let state = vec![b' '; MOST as usize + 1];
        for body in [answer(200, "", &state), answer(200, ZSTD, &packed(&state))] {
            let (transport, server) = answering(vec![body.clone()]);
            let read = transport.request("GET", PULL, None).unwrap();
            assert_eq!(read.len(), state.len());
            server.join().unwrap();
            assert!(ask(body).is_err(), "a page of the catalogue");
        }
    }

    #[test]
    fn only_android_waits_longer() {
        let address = ServerAddress::parse("https://podlist.example.test", false).unwrap();
        let access = ServerAccess::new(Arc::<MemorySecretsStore>::default());
        let desktop = HttpTransport::new(address, access);
        let config = desktop.sync_agent.config();
        assert_eq!(config.timeouts().global, Some(Duration::from_secs(15)));
        assert_eq!(config.timeout_per_read(), None);

        let android = desktop.with_android_timeouts();
        let config = android.sync_agent.config();
        assert_eq!(config.timeouts().global, None);
        assert_eq!(config.timeout_per_read(), Some(Duration::from_secs(30)));
        assert_eq!(config.max_redirects(), 0);
        assert!(!config.tls_config().disable_verification());
    }

    /// Answers each request on one connection with the next of `answers`, then hangs up. Gives the
    /// requests' own headers back.
    fn answering(answers: Vec<Vec<u8>>) -> (HttpTransport, JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut input = BufReader::new(stream.try_clone().unwrap());
            let mut asked = vec![];
            for answer in answers {
                let (mut head, mut length) = (String::new(), 0);
                loop {
                    let mut line = String::new();
                    input.read_line(&mut line).unwrap();
                    let line = line.trim_end().to_ascii_lowercase();
                    if let Some(n) = line.strip_prefix("content-length: ") {
                        length = n.parse().unwrap();
                    }
                    if line.is_empty() {
                        break;
                    }
                    head += &line;
                    head.push('\n');
                }
                input.read_exact(&mut vec![0; length]).unwrap();
                asked.push(head);
                // The client may have given up.
                let _ = stream.write_all(&answer);
            }
            asked
        });
        let address = ServerAddress::parse(&origin, true).unwrap();
        let access = ServerAccess::new(Arc::<MemorySecretsStore>::default());
        (HttpTransport::new(address, access), server)
    }

    fn answer(status: u16, headers: &str, body: &[u8]) -> Vec<u8> {
        let length = body.len();
        let head = format!("HTTP/1.1 {status} X\r\n{headers}Content-Length: {length}\r\n\r\n");
        [head.as_bytes(), body].concat()
    }

    fn chunked(headers: &str, body: &[u8], size: usize) -> Vec<u8> {
        let head = format!("HTTP/1.1 200 OK\r\n{headers}Transfer-Encoding: chunked\r\n\r\n");
        let mut out = head.into_bytes();
        for part in body.chunks(size) {
            out.extend(format!("{:x}\r\n", part.len()).bytes());
            out.extend(part);
            out.extend(b"\r\n");
        }
        out.extend(b"0\r\n\r\n");
        out
    }

    /// As the server makes it.
    fn packed(text: &[u8]) -> Vec<u8> {
        let mut zstd = zstd::bulk::Compressor::new(3).unwrap();
        zstd.include_checksum(true).unwrap();
        zstd.compress(text).unwrap()
    }

    fn ask(answer: Vec<u8>) -> Result<String, SyncError> {
        let (transport, server) = answering(vec![answer]);
        let text = transport.request("GET", CHANGES, None);
        server.join().unwrap();
        text
    }

    const ZSTD: &str = "Content-Encoding: zstd\r\n";

    #[test]
    fn answers_may_come_as_zstd_gzip_or_plain() {
        let long = "An answer long enough to need more than one read. 🎧 ".repeat(9_000);
        // `{"from":"gzip"}`
        let gzip = [
            0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xab, 0x56, 0x4a, 0x2b,
            0xca, 0xcf, 0x55, 0xb2, 0x52, 0x4a, 0xaf, 0xca, 0x2c, 0x50, 0xaa, 0x05, 0x00, 0xc7,
            0xa5, 0x41, 0x7f, 0x0f, 0x00, 0x00, 0x00,
        ];
        // All on one connection, so each was read to its end.
        let (transport, server) = answering(vec![
            answer(200, ZSTD, &packed(long.as_bytes())),
            chunked("content-encoding: ZSTD\r\n", &packed(long.as_bytes()), 700),
            answer(200, ZSTD, &[packed(b"two "), packed(b"frames")].concat()),
            answer(200, ZSTD, &packed(b"")),
            answer(200, "Content-Encoding: gzip\r\n", &gzip),
            answer(200, "", b"plain"),
        ]);
        for (method, body, expected) in [
            ("GET", None, long.as_str()),
            ("GET", None, &long),
            ("POST", Some("{}"), "two frames"),
            ("GET", None, ""),
            ("GET", None, r#"{"from":"gzip"}"#),
            ("DELETE", None, "plain"),
        ] {
            assert_eq!(transport.request(method, PULL, body).unwrap(), expected);
        }
        for head in server.join().unwrap() {
            assert!(head.contains("\naccept-encoding: zstd, gzip\n"), "{head}");
        }
    }

    #[test]
    fn a_refusal_may_come_as_zstd() {
        let refusal = br#"{"_tag":"UpdateRequired","minimumProtocolVersion":99}"#;
        let failure = ask(answer(426, ZSTD, &packed(refusal))).unwrap_err();
        assert!(
            matches!(&failure, SyncError::Compatibility(c) if c.minimum_protocol_version == Some(99)),
            "{failure:?}"
        );
    }

    #[test]
    fn a_short_or_damaged_zstd_answer_is_an_error() {
        let text = "Notes that repeat, and some that do not: 5f0c. ".repeat(20);
        let whole = packed(text.as_bytes());
        for cut in (1..whole.len()).step_by(3).chain([whole.len() - 1]) {
            // With the length it has, so only the decoder can tell.
            let failure = ask(answer(200, ZSTD, &whole[..cut])).unwrap_err();
            assert!(
                matches!(failure, SyncError::Network(_)),
                "{cut}: {failure:?}"
            );
        }
        for at in 0..whole.len() {
            let mut damaged = whole.clone();
            damaged[at] ^= 1;
            match ask(answer(200, ZSTD, &damaged)) {
                Err(failure) => assert!(matches!(failure, SyncError::Network(_)), "{failure:?}"),
                // A bit that no decoder has to look at.
                Ok(read) => assert_eq!(read, text, "{at}"),
            }
        }
        let trailing = [&whole[..], b"<html>"].concat();
        assert!(ask(answer(200, ZSTD, &trailing)).is_err());
        assert!(ask(answer(200, ZSTD, b"plain after all")).is_err());
        assert!(ask(answer(200, ZSTD, &packed(b"\xff\xfe"))).is_err());
        // The connection ends first.
        let mut short = answer(200, ZSTD, &whole);
        short.truncate(short.len() - 9);
        assert!(ask(short).is_err());
    }

    #[test]
    fn a_zstd_answer_may_not_unpack_to_more_than_any_other() {
        let most = vec![b' '; MOST as usize];
        assert_eq!(
            ask(answer(200, ZSTD, &packed(&most))).unwrap().len(),
            most.len()
        );
        let more = vec![b' '; MOST as usize + 1];
        let failure = ask(answer(200, ZSTD, &packed(&more))).unwrap_err();
        assert!(matches!(failure, SyncError::Network(_)), "{failure:?}");
        // Frames that hold nothing are counted as they arrive.
        let nothing = packed(b"").repeat(MOST as usize / packed(b"").len() + 1);
        assert!(ask(answer(200, ZSTD, &nothing)).is_err());

        // A window of 16 MB.
        let mut zstd = zstd::bulk::Compressor::new(1).unwrap();
        zstd.window_log(WINDOW_LOG + 1).unwrap();
        zstd.include_contentsize(false).unwrap();
        let wide = zstd.compress(&vec![b' '; 9 << 20]).unwrap();
        assert!(ask(answer(200, ZSTD, &wide)).is_err());
    }

    #[test]
    fn a_zstd_answer_that_stalls_times_out() {
        let whole = answer(200, ZSTD, &packed("Stalls. ".repeat(500).as_bytes()));
        for android in [true, false] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let origin = format!("http://{}", listener.local_addr().unwrap());
            let part = whole[..whole.len() - 8].to_vec();
            let (done, wait) = std::sync::mpsc::channel::<()>();
            // Not joined, as for `server`.
            thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
                while !lines.next().unwrap().unwrap().is_empty() {}
                stream.write_all(&part).unwrap();
                let _ = wait.recv();
            });
            let address = ServerAddress::parse(&origin, true).unwrap();
            let access = ServerAccess::new(Arc::<MemorySecretsStore>::default());
            let mut transport = HttpTransport::new(address, access);
            let limit = Duration::from_millis(300);
            if android {
                transport = transport.waiting(limit);
            } else {
                transport.sync_agent = HttpTransport::agent(Limit::Request, limit);
            }
            let failure = transport.request("GET", CHANGES, None).unwrap_err();
            let SyncError::Network(why) = failure else {
                panic!("{failure:?}");
            };
            assert!(why.contains("timeout"), "{why}");
            drop(done);
        }
    }
}
