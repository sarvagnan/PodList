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

fn is_valid_id(value: &str) -> bool {
    !value.is_empty()
        && value != "."
        && value != ".."
        && !value.contains('/')
        && !value.contains('\\')
        && !value.chars().any(|c| (c as u32) < 32)
}

fn is_valid_feed_address(value: &str) -> bool {
    let trimmed = value.trim();
    if trimmed != value || trimmed.chars().any(char::is_whitespace) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        return false;
    }
    let Ok(parsed) = Url::parse(trimmed) else {
        return false;
    };
    parsed.host_str().is_some_and(|h| !h.is_empty())
        && parsed.username().is_empty()
        && parsed.password().is_none()
}

impl PodListLink {
    pub fn parse(raw: &str) -> Option<Self> {
        if raw.len() > 16_384 {
            return None;
        }
        let rest = raw.strip_prefix("podlist://").or_else(|| {
            let prefix = raw.get(..10)?;
            prefix
                .eq_ignore_ascii_case("podlist://")
                .then(|| &raw[10..])
        })?;
        let (kind_raw, segment) = rest.split_once('/')?;
        if segment.is_empty()
            || segment.contains('/')
            || segment.contains('?')
            || segment.contains('#')
        {
            return None;
        }
        let kind = kind_raw.to_ascii_lowercase();
        let decoded = percent_decode(segment)?;
        match kind.as_str() {
            "episode" if is_valid_id(&decoded) => Some(Self::Episode(decoded)),
            "view" if is_valid_id(&decoded) => Some(Self::View(decoded)),
            "playlist" if is_valid_id(&decoded) => Some(Self::Playlist(decoded)),
            "podcast" if is_valid_feed_address(&decoded) => Some(Self::Podcast(decoded)),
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
