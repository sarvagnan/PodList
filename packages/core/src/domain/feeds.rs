//! RSS feed parser, polling/backoff policy, and Apple directory normalizer
//! matching `FeedParser.ts`, `FeedPolling.ts`, `DirectoryResults.ts`, and `FeedXML.swift`.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use url::Url;

pub const FEED_SIZE_LIMIT: usize = 32 * 1024 * 1024;
pub const POLL_INTERVAL_MILLIS: i64 = 30 * 60_000;
const DAY_MILLIS: i64 = 24 * 60 * 60_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedEpisode {
    pub guid: String,
    pub title: String,
    pub description: String,
    pub published: i64,
    pub duration: Option<f64>,
    pub audio_url: String,
    pub link: Option<String>,
    pub artwork_url: Option<String>,
    pub chapters_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedFeed {
    pub title: String,
    pub author: Option<String>,
    pub description: Option<String>,
    pub artwork_url: Option<String>,
    pub episodes: Vec<ParsedEpisode>,
    pub link: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedParseError(pub String);

impl fmt::Display for FeedParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for FeedParseError {}

pub fn parse_duration(raw: Option<&str>) -> Option<f64> {
    let raw = raw?;
    let parts: Vec<&str> = raw.split(':').collect();
    if parts.is_empty() || parts.len() > 3 {
        return None;
    }
    let mut total = 0.0_f64;
    for part in parts {
        let trimmed = part.trim();
        let value = if trimmed.is_empty() {
            0.0
        } else {
            trimmed.parse::<f64>().ok()?
        };
        if !value.is_finite() || value < 0.0 {
            return None;
        }
        total = total * 60.0 + value;
    }
    total.is_finite().then_some(total)
}

pub fn parse_date(raw: Option<&str>) -> i64 {
    let Some(raw) = raw else {
        return 0;
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() || !trimmed.bytes().any(|b| b.is_ascii_digit()) {
        return 0;
    }
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 10
        && bytes[0..4].iter().all(u8::is_ascii_digit)
        && bytes[4] == b'-'
        && let Some(ms) = parse_iso8601(bytes)
    {
        return ms;
    }
    parse_rfc2822(bytes).unwrap_or(0)
}

fn parse_fixed_digits(bytes: &[u8], at: usize, count: usize) -> Option<i32> {
    let slice = bytes.get(at..at + count)?;
    let mut value = 0i32;
    for &b in slice {
        if !b.is_ascii_digit() {
            return None;
        }
        value = value * 10 + (b - b'0') as i32;
    }
    Some(value)
}

fn is_leap_year(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0)
}

fn days_in_month(y: i32, m: i32) -> i32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(y) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

fn days_from_civil(year: i32, month: i32, day: i32) -> i64 {
    let y = i64::from(if month <= 2 { year - 1 } else { year });
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = i64::from(month);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn parse_iso8601(bytes: &[u8]) -> Option<i64> {
    let year = parse_fixed_digits(bytes, 0, 4)?;
    if *bytes.get(4)? != b'-' {
        return None;
    }
    let month = parse_fixed_digits(bytes, 5, 2)?;
    if *bytes.get(7)? != b'-' {
        return None;
    }
    let day = parse_fixed_digits(bytes, 8, 2)?;
    if !(1..=12).contains(&month) || !(1..=days_in_month(year, month)).contains(&day) {
        return None;
    }
    let days = days_from_civil(year, month, day);
    if bytes.len() == 10 {
        return Some(days * 86_400_000);
    }
    if bytes.len() < 20 {
        return None;
    }
    if !matches!(bytes[10], b'T' | b't' | b' ') {
        return None;
    }
    let hour = parse_fixed_digits(bytes, 11, 2)?;
    if bytes[13] != b':' {
        return None;
    }
    let minute = parse_fixed_digits(bytes, 14, 2)?;
    if bytes[16] != b':' {
        return None;
    }
    let second = parse_fixed_digits(bytes, 17, 2)?;
    if hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let mut i = 19usize;
    let mut frac_millis = 0i64;
    if i < bytes.len() && matches!(bytes[i], b'.' | b',') {
        i += 1;
        let frac_start = i;
        let mut digits = 0;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            if digits < 3 {
                frac_millis = frac_millis * 10 + i64::from(bytes[i] - b'0');
                digits += 1;
            }
            i += 1;
        }
        if i == frac_start {
            return None;
        }
        while digits < 3 {
            frac_millis *= 10;
            digits += 1;
        }
    }
    let tz_offset_secs = parse_tz_offset(bytes.get(i..)?)?;
    let epoch_secs = days * 86_400 + i64::from(hour * 3600 + minute * 60 + second) - tz_offset_secs;
    Some(epoch_secs * 1000 + frac_millis)
}

fn parse_tz_offset(tz: &[u8]) -> Option<i64> {
    if tz.is_empty() {
        return None;
    }
    match tz[0] {
        b'Z' | b'z' if tz.len() == 1 => Some(0),
        b'+' | b'-' => {
            let sign = if tz[0] == b'+' { 1i64 } else { -1i64 };
            if tz.len() == 6 && tz[3] == b':' {
                let h = parse_fixed_digits(tz, 1, 2)?;
                let m = parse_fixed_digits(tz, 4, 2)?;
                if h <= 23 && m <= 59 {
                    return Some(sign * i64::from(h * 3600 + m * 60));
                }
            } else if tz.len() == 5 {
                let h = parse_fixed_digits(tz, 1, 2)?;
                let m = parse_fixed_digits(tz, 3, 2)?;
                if h <= 23 && m <= 59 {
                    return Some(sign * i64::from(h * 3600 + m * 60));
                }
            }
            None
        }
        _ => {
            let upper: String = tz
                .iter()
                .map(|&b| (b as char).to_ascii_uppercase())
                .collect();
            match upper.as_str() {
                "UT" | "GMT" | "UTC" => Some(0),
                "EDT" => Some(-4 * 3600),
                "EST" | "CDT" => Some(-5 * 3600),
                "CST" | "MDT" => Some(-6 * 3600),
                "MST" | "PDT" => Some(-7 * 3600),
                "PST" => Some(-8 * 3600),
                _ => None,
            }
        }
    }
}

fn parse_month3(bytes: &[u8]) -> Option<i32> {
    if bytes.len() < 3 {
        return None;
    }
    let m = [
        bytes[0].to_ascii_uppercase(),
        bytes[1].to_ascii_uppercase(),
        bytes[2].to_ascii_uppercase(),
    ];
    match &m {
        b"JAN" => Some(1),
        b"FEB" => Some(2),
        b"MAR" => Some(3),
        b"APR" => Some(4),
        b"MAY" => Some(5),
        b"JUN" => Some(6),
        b"JUL" => Some(7),
        b"AUG" => Some(8),
        b"SEP" => Some(9),
        b"OCT" => Some(10),
        b"NOV" => Some(11),
        b"DEC" => Some(12),
        _ => None,
    }
}

fn parse_rfc2822(bytes: &[u8]) -> Option<i64> {
    let mut i = 0usize;
    let skip_ws = |idx: &mut usize| {
        while *idx < bytes.len() && bytes[*idx].is_ascii_whitespace() {
            *idx += 1;
        }
    };

    if bytes.len() >= 4
        && bytes[0].is_ascii_alphabetic()
        && bytes[1].is_ascii_alphabetic()
        && bytes[2].is_ascii_alphabetic()
        && bytes[3] == b','
    {
        i = 4;
        skip_ws(&mut i);
    }

    if i >= bytes.len() || !bytes[i].is_ascii_digit() {
        return None;
    }
    let mut day = (bytes[i] - b'0') as i32;
    i += 1;
    if i < bytes.len() && bytes[i].is_ascii_digit() {
        day = day * 10 + (bytes[i] - b'0') as i32;
        i += 1;
    }
    if i >= bytes.len() || !bytes[i].is_ascii_whitespace() {
        return None;
    }
    skip_ws(&mut i);

    let month = parse_month3(bytes.get(i..)?)?;
    i += 3;
    if i >= bytes.len() || !bytes[i].is_ascii_whitespace() {
        return None;
    }
    skip_ws(&mut i);

    let year_start = i;
    let mut year = 0i32;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        year = year * 10 + (bytes[i] - b'0') as i32;
        i += 1;
        if i - year_start > 4 {
            return None;
        }
    }
    match i - year_start {
        2 => year = if year >= 50 { 1900 + year } else { 2000 + year },
        4 => {}
        _ => return None,
    }
    if !(1..=days_in_month(year, month)).contains(&day) {
        return None;
    }
    if i >= bytes.len() || !bytes[i].is_ascii_whitespace() {
        return None;
    }
    skip_ws(&mut i);

    if i >= bytes.len() || !bytes[i].is_ascii_digit() {
        return None;
    }
    let mut hour = (bytes[i] - b'0') as i32;
    i += 1;
    if i < bytes.len() && bytes[i].is_ascii_digit() {
        hour = hour * 10 + (bytes[i] - b'0') as i32;
        i += 1;
    }
    if bytes.get(i) != Some(&b':') {
        return None;
    }
    i += 1;
    let minute = parse_fixed_digits(bytes, i, 2)?;
    i += 2;
    let mut second = 0i32;
    if bytes.get(i) == Some(&b':') {
        i += 1;
        second = parse_fixed_digits(bytes, i, 2)?;
        i += 2;
    }
    if hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    if i >= bytes.len() || !bytes[i].is_ascii_whitespace() {
        return None;
    }
    skip_ws(&mut i);

    let tz_offset = parse_tz_offset(bytes.get(i..)?)?;
    let days = days_from_civil(year, month, day);
    let epoch_secs = days * 86_400 + i64::from(hour * 3600 + minute * 60 + second) - tz_offset;
    Some(epoch_secs * 1000)
}

fn decode_html_entity(name: &str) -> Option<&'static str> {
    match name {
        "amp" => Some("&"),
        "apos" => Some("'"),
        "gt" => Some(">"),
        "lt" => Some("<"),
        "quot" => Some("\""),
        "nbsp" => Some("\u{00a0}"),
        "copy" => Some("©"),
        "reg" => Some("®"),
        "trade" => Some("™"),
        "mdash" => Some("—"),
        "ndash" => Some("–"),
        "hellip" => Some("…"),
        "laquo" => Some("«"),
        "raquo" => Some("»"),
        "lsquo" => Some("‘"),
        "rsquo" => Some("’"),
        "ldquo" => Some("“"),
        "rdquo" => Some("”"),
        "bull" => Some("•"),
        "para" => Some("¶"),
        "sect" => Some("§"),
        "deg" => Some("°"),
        "frac12" => Some("½"),
        "frac14" => Some("¼"),
        "frac34" => Some("¾"),
        "cent" => Some("¢"),
        "pound" => Some("£"),
        "curren" => Some("¤"),
        "yen" => Some("¥"),
        "euro" => Some("€"),
        "dollar" => Some("$"),
        "fnof" => Some("ƒ"),
        "inr" => Some("₹"),
        "af" => Some("؋"),
        "birr" => Some("ብር"),
        "peso" => Some("₱"),
        "rub" => Some("₽"),
        "won" => Some("₩"),
        "yuan" => Some("¥"),
        "cedil" => Some("¸"),
        _ => None,
    }
}

fn decode_entities(raw: &str) -> String {
    if !raw.contains('&') {
        return raw.to_string();
    }
    let bytes = raw.as_bytes();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0usize;
    while i < bytes.len() {
        let Some(rel) = bytes[i..].iter().position(|&b| b == b'&') else {
            out.push_str(&raw[i..]);
            break;
        };
        let amp = i + rel;
        out.push_str(&raw[i..amp]);
        let mut j = amp + 1;
        let mut matched_end: Option<usize> = None;
        let mut replacement: Option<String> = None;
        if j < bytes.len() {
            if bytes[j] == b'#' {
                j += 1;
                if j < bytes.len() && matches!(bytes[j], b'x' | b'X') {
                    j += 1;
                    let start = j;
                    let mut cp = 0u32;
                    let mut overflow = false;
                    while j < bytes.len() && bytes[j].is_ascii_hexdigit() {
                        let d = match bytes[j] {
                            b'0'..=b'9' => (bytes[j] - b'0') as u32,
                            b'a'..=b'f' => (bytes[j] - b'a' + 10) as u32,
                            _ => (bytes[j] - b'A' + 10) as u32,
                        };
                        if cp > 0x10_ffff {
                            overflow = true;
                        } else {
                            cp = (cp << 4) | d;
                        }
                        j += 1;
                    }
                    if j > start && bytes.get(j) == Some(&b';') {
                        matched_end = Some(j + 1);
                        if !overflow && cp <= 0x10_ffff {
                            if cp == 0
                                || (0xd800..=0xdfff).contains(&cp)
                                || (cp < 32 && !matches!(cp, 9 | 10 | 13))
                            {
                                replacement = Some(String::new());
                            } else if let Some(ch) = char::from_u32(cp) {
                                replacement = Some(ch.to_string());
                            }
                        }
                    }
                } else {
                    let start = j;
                    let mut cp = 0u32;
                    let mut overflow = false;
                    while j < bytes.len() && bytes[j].is_ascii_digit() {
                        if cp > 0x10_ffff {
                            overflow = true;
                        } else {
                            cp = cp * 10 + (bytes[j] - b'0') as u32;
                        }
                        j += 1;
                    }
                    if j > start && bytes.get(j) == Some(&b';') {
                        matched_end = Some(j + 1);
                        if !overflow && cp <= 0x10_ffff {
                            if cp == 0
                                || (0xd800..=0xdfff).contains(&cp)
                                || (cp < 32 && !matches!(cp, 9 | 10 | 13))
                            {
                                replacement = Some(String::new());
                            } else if let Some(ch) = char::from_u32(cp) {
                                replacement = Some(ch.to_string());
                            }
                        }
                    }
                }
            } else if bytes[j].is_ascii_alphabetic() {
                let start = j;
                j += 1;
                while j < bytes.len() && bytes[j].is_ascii_alphanumeric() {
                    j += 1;
                }
                if bytes.get(j) == Some(&b';') {
                    matched_end = Some(j + 1);
                    if let Some(decoded) = decode_html_entity(&raw[start..j]) {
                        replacement = Some(decoded.to_string());
                    }
                }
            }
        }
        if let Some(end) = matched_end {
            if let Some(rep) = replacement {
                out.push_str(&rep);
            } else {
                out.push_str(&raw[amp..end]);
            }
            i = end;
        } else {
            out.push('&');
            i = amp + 1;
        }
    }
    out
}

fn normalize_newlines(source: &str) -> String {
    if !source.contains('\r') {
        return source.to_string();
    }
    let mut out = String::with_capacity(source.len());
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            out.push('\n');
        } else {
            out.push(c);
        }
    }
    out
}

fn find_marker(bytes: &[u8], from: usize, marker: &[u8]) -> Option<usize> {
    bytes
        .get(from..)?
        .windows(marker.len())
        .position(|w| w == marker)
        .map(|rel| from + rel + marker.len())
}

fn skip_declaration(bytes: &[u8], pos: &mut usize) -> Result<(), FeedParseError> {
    let mut brackets = 0usize;
    let mut quote: u8 = 0;
    *pos += 2;
    while *pos < bytes.len() {
        let c = bytes[*pos];
        *pos += 1;
        if quote != 0 {
            if c == quote {
                quote = 0;
            }
            continue;
        }
        if c == b'<' && bytes.get(*pos..*pos + 3) == Some(b"!--") {
            *pos = find_marker(bytes, *pos + 3, b"-->")
                .ok_or_else(|| FeedParseError("Unclosed XML token".into()))?;
            continue;
        }
        match c {
            b'"' | b'\'' => quote = c,
            b'[' => brackets += 1,
            b']' => brackets = brackets.saturating_sub(1),
            b'>' if brackets == 0 => return Ok(()),
            _ => {}
        }
    }
    Err(FeedParseError("Unclosed XML declaration".into()))
}

struct Fields {
    wanted: &'static [&'static str],
    attr_map: &'static [(&'static str, &'static str)],
    seen: HashSet<String>,
    values: HashMap<String, String>,
}

impl Fields {
    fn new(
        wanted: &'static [&'static str],
        attr_map: &'static [(&'static str, &'static str)],
    ) -> Self {
        Self {
            wanted,
            attr_map,
            seen: HashSet::new(),
            values: HashMap::new(),
        }
    }

    fn open(&mut self, name: &str, attrs: &HashMap<String, String>) -> bool {
        let is_wanted = self.wanted.contains(&name);
        let attr_name = self
            .attr_map
            .iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| *v);
        if !is_wanted && attr_name.is_none() {
            return false;
        }
        if !self.seen.insert(name.to_string()) {
            return false;
        }
        if let Some(attr) = attr_name
            && let Some(val) = attrs.get(attr)
        {
            self.set(name, val.clone());
        }
        is_wanted
    }

    fn set(&mut self, name: &str, value: String) {
        if !value.is_empty() {
            self.values.insert(name.to_string(), value);
        }
    }

    fn get(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
    }
}

#[derive(Clone, Copy)]
enum FieldTarget {
    Channel,
    Image,
    Item,
}

const CHANNEL_WANTED: &[&str] = &[
    "link",
    "title",
    "itunes:author",
    "itunes:owner",
    "description",
    "itunes:summary",
];
const CHANNEL_ATTRS: &[(&str, &str)] = &[("itunes:image", "href")];
const IMAGE_WANTED: &[&str] = &["url"];
const ITEM_WANTED: &[&str] = &[
    "link",
    "guid",
    "title",
    "itunes:title",
    "content:encoded",
    "description",
    "itunes:summary",
    "pubDate",
    "itunes:duration",
];
const ITEM_ATTRS: &[(&str, &str)] = &[
    ("enclosure", "url"),
    ("itunes:image", "href"),
    ("podcast:chapters", "url"),
];

struct FeedHandler {
    root: Option<String>,
    depth: usize,
    channel_seen: bool,
    in_channel: bool,
    channel: Fields,
    image_seen: bool,
    in_image: bool,
    image: Fields,
    item: Option<Fields>,
    episodes: Vec<ParsedEpisode>,
    active_field: Option<(FieldTarget, String, usize, String)>,
}

impl FeedHandler {
    fn new() -> Self {
        Self {
            root: None,
            depth: 0,
            channel_seen: false,
            in_channel: false,
            channel: Fields::new(CHANNEL_WANTED, CHANNEL_ATTRS),
            image_seen: false,
            in_image: false,
            image: Fields::new(IMAGE_WANTED, &[]),
            item: None,
            episodes: Vec::new(),
            active_field: None,
        }
    }

    fn open(&mut self, name: String, attrs: HashMap<String, String>) {
        self.depth += 1;
        if self.active_field.is_some() {
            return;
        }
        let target = match self.depth {
            1 => {
                self.root = Some(name);
                return;
            }
            2 => {
                if name == "channel" && !self.channel_seen {
                    self.channel_seen = true;
                    self.in_channel = true;
                }
                return;
            }
            3 if self.in_channel => {
                if name == "item" {
                    self.item = Some(Fields::new(ITEM_WANTED, ITEM_ATTRS));
                    return;
                } else if name == "image" && !self.image_seen {
                    self.image_seen = true;
                    self.in_image = true;
                    return;
                } else {
                    Some(FieldTarget::Channel)
                }
            }
            4 => {
                if self.item.is_some() {
                    Some(FieldTarget::Item)
                } else if self.in_image {
                    Some(FieldTarget::Image)
                } else {
                    None
                }
            }
            _ => None,
        };
        if let Some(target) = target {
            let capture = match target {
                FieldTarget::Channel => self.channel.open(&name, &attrs),
                FieldTarget::Image => self.image.open(&name, &attrs),
                FieldTarget::Item => self.item.as_mut().is_some_and(|f| f.open(&name, &attrs)),
            };
            if capture {
                self.active_field = Some((target, name, self.depth, String::new()));
            }
        }
    }

    fn text(&mut self, chunk: String) {
        if let Some((_, _, field_depth, buf)) = self.active_field.as_mut()
            && self.depth == *field_depth
        {
            buf.push_str(&chunk);
        }
    }

    fn close(&mut self, name: String) {
        if let Some((_, _, field_depth, _)) = self.active_field.as_ref()
            && self.depth == *field_depth
            && let Some((target, field_name, _, buf)) = self.active_field.take()
        {
            match target {
                FieldTarget::Channel => self.channel.set(&field_name, buf),
                FieldTarget::Image => self.image.set(&field_name, buf),
                FieldTarget::Item => {
                    if let Some(f) = self.item.as_mut() {
                        f.set(&field_name, buf);
                    }
                }
            }
        }
        if self.in_channel
            && self.depth == 3
            && name == "item"
            && let Some(it) = self.item.take()
            && let Some(audio) = it.get("enclosure")
        {
            self.episodes.push(ParsedEpisode {
                guid: it.get("guid").unwrap_or(audio).to_string(),
                title: it
                    .get("title")
                    .or_else(|| it.get("itunes:title"))
                    .unwrap_or("Untitled episode")
                    .to_string(),
                description: it
                    .get("content:encoded")
                    .or_else(|| it.get("description"))
                    .or_else(|| it.get("itunes:summary"))
                    .unwrap_or("")
                    .to_string(),
                published: parse_date(it.get("pubDate")),
                duration: parse_duration(it.get("itunes:duration")),
                audio_url: audio.to_string(),
                link: it.get("link").map(str::to_string),
                artwork_url: it.get("itunes:image").map(str::to_string),
                chapters_url: it.get("podcast:chapters").map(str::to_string),
            });
        }
        if self.in_channel && self.depth == 3 && name == "image" {
            self.in_image = false;
        }
        if self.in_channel && self.depth == 2 {
            self.in_channel = false;
        }
        self.depth = self.depth.saturating_sub(1);
    }

    fn finish(self) -> Result<ParsedFeed, FeedParseError> {
        if self.root.as_deref() != Some("rss") || !self.channel_seen {
            return Err(FeedParseError("Not an RSS feed: no <rss><channel>".into()));
        }
        let Some(title) = self.channel.get("title") else {
            return Err(FeedParseError("The feed has no title".into()));
        };
        Ok(ParsedFeed {
            title: title.to_string(),
            author: self
                .channel
                .get("itunes:author")
                .or_else(|| self.channel.get("itunes:owner"))
                .map(str::to_string),
            description: self
                .channel
                .get("description")
                .or_else(|| self.channel.get("itunes:summary"))
                .map(str::to_string),
            artwork_url: self
                .channel
                .get("itunes:image")
                .or_else(|| self.image.get("url"))
                .map(str::to_string),
            episodes: self.episodes,
            link: self.channel.get("link").map(str::to_string),
        })
    }
}

pub fn parse_feed(xml: &str) -> Result<ParsedFeed, FeedParseError> {
    if xml.len() > FEED_SIZE_LIMIT {
        return Err(FeedParseError("XML is too large".into()));
    }
    let normalized = normalize_newlines(xml);
    let bytes = normalized.as_bytes();
    let mut handler = FeedHandler::new();

    let mut stack: Vec<String> = Vec::with_capacity(16);
    let mut pending = String::new();
    let mut p = 0usize;

    let flush = |pending: &mut String, handler: &mut FeedHandler| {
        if pending.is_empty() {
            return;
        }
        let trimmed = pending.trim();
        if !trimmed.is_empty() {
            handler.text(decode_entities(trimmed));
        }
        pending.clear();
    };

    while p < bytes.len() {
        if bytes[p] != b'<' {
            let next_lt = bytes[p..]
                .iter()
                .position(|&b| b == b'<')
                .map(|r| p + r)
                .unwrap_or(bytes.len());
            pending.push_str(&normalized[p..next_lt]);
            p = next_lt;
            continue;
        }

        let next = bytes.get(p + 1).copied().unwrap_or(0);
        if next == b'/' {
            flush(&mut pending, &mut handler);
            let gt = bytes[p + 2..]
                .iter()
                .position(|&b| b == b'>')
                .map(|r| p + 2 + r)
                .ok_or_else(|| FeedParseError("Unclosed XML token".into()))?;
            p = gt + 1;
            if let Some(name) = stack.pop() {
                handler.close(name);
            }
        } else if next == b'!' {
            if bytes.get(p..p + 4) == Some(b"<!--") {
                p = find_marker(bytes, p + 4, b"-->")
                    .ok_or_else(|| FeedParseError("Unclosed XML token".into()))?;
            } else if bytes.get(p..p + 9) == Some(b"<![CDATA[") {
                flush(&mut pending, &mut handler);
                let end = find_marker(bytes, p + 9, b"]]>")
                    .ok_or_else(|| FeedParseError("Unclosed XML token".into()))?;
                handler.text(normalized[p + 9..end - 3].to_string());
                p = end;
            } else {
                skip_declaration(bytes, &mut p)?;
            }
        } else if next == b'?' {
            flush(&mut pending, &mut handler);
            p = find_marker(bytes, p + 2, b"?>")
                .ok_or_else(|| FeedParseError("Unclosed XML token".into()))?;
        } else {
            flush(&mut pending, &mut handler);
            p += 1;
            let name_start = p;
            while p < bytes.len()
                && !bytes[p].is_ascii_whitespace()
                && bytes[p] != b'/'
                && bytes[p] != b'>'
            {
                p += 1;
            }
            if p == name_start {
                return Err(FeedParseError("Missing tag name".into()));
            }
            let name = normalized[name_start..p].to_string();
            let mut attrs = HashMap::new();
            let mut self_closing = false;
            loop {
                while p < bytes.len() && bytes[p].is_ascii_whitespace() {
                    p += 1;
                }
                if p >= bytes.len() {
                    return Err(FeedParseError("Unclosed opening tag".into()));
                }
                if bytes[p] == b'>' {
                    p += 1;
                    break;
                }
                if bytes[p] == b'/' && bytes.get(p + 1) == Some(&b'>') {
                    self_closing = true;
                    p += 2;
                    break;
                }
                let key_start = p;
                while p < bytes.len()
                    && !bytes[p].is_ascii_whitespace()
                    && !matches!(bytes[p], b'=' | b'<' | b'>')
                    && !(bytes[p] == b'/' && bytes.get(p + 1) == Some(&b'>'))
                {
                    p += 1;
                }
                if p == key_start {
                    return Err(FeedParseError("Invalid attribute".into()));
                }
                let key = normalized[key_start..p].to_string();
                while p < bytes.len() && bytes[p].is_ascii_whitespace() {
                    p += 1;
                }
                if bytes.get(p) == Some(&b'=') {
                    p += 1;
                    while p < bytes.len() && bytes[p].is_ascii_whitespace() {
                        p += 1;
                    }
                    if let Some(&quote) = bytes.get(p)
                        && matches!(quote, b'"' | b'\'')
                    {
                        p += 1;
                        let val_start = p;
                        let close = bytes[p..]
                            .iter()
                            .position(|&b| b == quote)
                            .map(|r| p + r)
                            .ok_or_else(|| FeedParseError("Unclosed attribute".into()))?;
                        let trimmed = normalized[val_start..close].trim();
                        attrs.insert(key, decode_entities(trimmed));
                        p = close + 1;
                    }
                }
            }
            if !self_closing && stack.len() > 100 {
                return Err(FeedParseError("XML nesting is too deep".into()));
            }
            handler.open(name.clone(), attrs);
            if self_closing {
                handler.close(name);
            } else {
                stack.push(name);
            }
        }
    }

    while let Some(name) = stack.pop() {
        handler.close(name);
    }

    handler.finish()
}

pub fn backoff_millis(failures: i64) -> i64 {
    if failures <= 0 {
        return 0;
    }
    let exp = (failures - 1).min(20) as u32;
    POLL_INTERVAL_MILLIS
        .saturating_mul(1i64 << exp)
        .min(DAY_MILLIS)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FeedValidators {
    pub etag: Option<String>,
    pub last_modified: Option<String>,
}

pub fn conditional_feed_headers(validators: Option<&FeedValidators>) -> BTreeMap<String, String> {
    let mut headers = BTreeMap::new();
    if let Some(v) = validators {
        if let Some(etag) = v.etag.as_deref().filter(|s| !s.is_empty()) {
            headers.insert("if-none-match".into(), etag.to_string());
        }
        if let Some(lm) = v.last_modified.as_deref().filter(|s| !s.is_empty()) {
            headers.insert("if-modified-since".into(), lm.to_string());
        }
    }
    headers
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedPollDecision {
    pub due: bool,
    pub next_check_at: Option<i64>,
}

pub fn feed_poll_decision(
    checked_at: Option<i64>,
    failures: i64,
    now: i64,
    interval_millis: i64,
) -> FeedPollDecision {
    let interval = interval_millis.max(POLL_INTERVAL_MILLIS);
    let next_check_at = checked_at.map(|at| at + interval.max(backoff_millis(failures)));
    let due = next_check_at.is_none_or(|next| now >= next);
    FeedPollDecision { due, next_check_at }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppleDirectoryResult {
    pub title: String,
    pub author: Option<String>,
    pub feed_url: String,
    pub artwork_url: Option<String>,
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectoryPolicy {
    Standalone,
    Server,
}

fn is_playable_feed(address: &str) -> bool {
    let Ok(url) = Url::parse(address) else {
        return false;
    };
    matches!(url.scheme(), "http" | "https")
        && url.username().is_empty()
        && url.password().is_none()
}

pub fn normalize_apple_directory_results(
    rows: &[Value],
    policy: DirectoryPolicy,
) -> Vec<AppleDirectoryResult> {
    let standalone = policy == DirectoryPolicy::Standalone;
    let mut seen = HashSet::new();
    let mut results = Vec::new();
    let extract_text = |obj: &serde_json::Map<String, Value>, key: &str| -> Option<String> {
        let s = obj.get(key)?.as_str()?;
        let ok = if standalone {
            !s.trim().is_empty()
        } else {
            !s.is_empty()
        };
        ok.then(|| s.to_string())
    };

    for raw in rows {
        let Some(obj) = raw.as_object() else {
            continue;
        };
        let Some(feed_url) = obj.get("feedUrl").and_then(Value::as_str) else {
            continue;
        };
        if standalone && (!is_playable_feed(feed_url) || seen.contains(feed_url)) {
            continue;
        }
        seen.insert(feed_url.to_string());
        let title = if standalone {
            extract_text(obj, "collectionName").unwrap_or_else(|| feed_url.to_string())
        } else {
            obj.get("collectionName")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| feed_url.to_string())
        };
        let author = extract_text(obj, "artistName");
        let artwork_url =
            extract_text(obj, "artworkUrl600").or_else(|| extract_text(obj, "artworkUrl100"));
        results.push(AppleDirectoryResult {
            title,
            author,
            feed_url: feed_url.to_string(),
            artwork_url,
            source: "itunes".into(),
        });
    }
    results
}
