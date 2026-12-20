//! Safe publisher web links (`WebLinks.swift`) and `podlist://` deep links.

use url::Url;

pub fn web_url(value: Option<&str>) -> Option<Url> {
    let trimmed = value?.trim();
    let parsed = Url::parse(trimmed).ok()?;
    let scheme = parsed.scheme();
    if (scheme == "http" || scheme == "https") && parsed.host_str().is_some_and(|h| !h.is_empty()) {
        Some(parsed)
    } else {
        None
    }
}

pub fn episode_web_url(page: Option<&str>, enclosure: Option<&str>) -> Option<Url> {
    web_url(page).or_else(|| web_url(enclosure))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PodListLink {
    Episode(String),
    View(String),
    Playlist(String),
    Podcast(String),
}

impl PodListLink {
    pub fn parse(raw: &str) -> Option<Self> {
        let parsed = Url::parse(raw.trim()).ok()?;
        if parsed.scheme() != "podlist" {
            return None;
        }
        let host = parsed.host_str()?;
        let path = parsed.path().trim_start_matches('/');
        if path.is_empty() {
            return None;
        }
        let decoded = percent_decode(path)?;
        match host {
            "episode" => Some(Self::Episode(decoded)),
            "view" => Some(Self::View(decoded)),
            "playlist" => Some(Self::Playlist(decoded)),
            "podcast" => Some(Self::Podcast(decoded)),
            _ => None,
        }
    }

    pub fn to_url_string(&self) -> String {
        let (kind, value) = match self {
            Self::Episode(id) => ("episode", id.as_str()),
            Self::View(id) => ("view", id.as_str()),
            Self::Playlist(id) => ("playlist", id.as_str()),
            Self::Podcast(feed) => ("podcast", feed.as_str()),
        };
        format!("podlist://{kind}/{}", percent_encode(value))
    }
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_val(bytes[i + 1])?;
            let lo = hex_val(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}
