//! ID3v2.3 / ID3v2.4 CHAP chapter extraction (`Id3Chapters.ts`).

use super::types::{Artwork, Chapter};
use serde_json::Value;

pub const INITIAL_PROBE_BYTES: usize = 16 * 1024;
pub const MAX_PROBE_BYTES: usize = 512 * 1024;

fn syncsafe(bytes: &[u8], at: usize) -> usize {
    (((bytes[at] as usize) & 0x7f) << 21)
        | (((bytes[at + 1] as usize) & 0x7f) << 14)
        | (((bytes[at + 2] as usize) & 0x7f) << 7)
        | ((bytes[at + 3] as usize) & 0x7f)
}

fn uint32(bytes: &[u8], at: usize) -> usize {
    u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]) as usize
}

/// Total byte length of an ID3v2.3/2.4 tag (10-byte header + size + optional 10-byte footer).
pub fn id3_tag_byte_length(bytes: &[u8]) -> Option<usize> {
    if bytes.len() < 10 || &bytes[0..3] != b"ID3" {
        return None;
    }
    let version = bytes[3];
    let flags = bytes[5];
    if (version != 3 && version != 4) || (flags & 0xc0) != 0 {
        return None;
    }
    if (bytes[6] | bytes[7] | bytes[8] | bytes[9]) & 0x80 != 0 {
        return None;
    }
    let footer = if version == 4 && (flags & 0x10) != 0 {
        10
    } else {
        0
    };
    Some(10 + syncsafe(bytes, 6) + footer)
}

fn decode_id3_text(body: &[u8]) -> String {
    let Some((&encoding, data)) = body.split_first() else {
        return String::new();
    };
    let text = match encoding {
        0 => {
            // ISO-8859-1 (Latin-1): each byte maps 1:1 to Unicode code point 0..=255.
            data.iter().map(|&b| b as char).collect::<String>()
        }
        1 => {
            if data.starts_with(&[0xfe, 0xff]) {
                decode_utf16(&data[2..], false)
            } else if data.starts_with(&[0xff, 0xfe]) {
                decode_utf16(&data[2..], true)
            } else {
                decode_utf16(data, true)
            }
        }
        2 => decode_utf16(data, false),
        3 => String::from_utf8_lossy(data).into_owned(),
        _ => data.iter().map(|&b| b as char).collect::<String>(),
    };
    text.split('\0').next().unwrap_or("").to_string()
}

fn decode_utf16(data: &[u8], little_endian: bool) -> String {
    let units: Vec<u16> = data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&pair| {
            if little_endian {
                u16::from_le_bytes(pair)
            } else {
                u16::from_be_bytes(pair)
            }
        })
        .collect();
    String::from_utf16_lossy(&units)
}

pub fn from_id3(bytes: &[u8]) -> Vec<Chapter> {
    if bytes.len() < 10 || &bytes[0..3] != b"ID3" {
        return Vec::new();
    }
    let version = bytes[3];
    if (version != 3 && version != 4) || (bytes[5] & 0xc0) != 0 {
        return Vec::new();
    }
    let end = bytes
        .len()
        .min(MAX_PROBE_BYTES)
        .min(10 + syncsafe(bytes, 6));
    let frame_size = |at: usize| {
        if version == 4 {
            syncsafe(bytes, at)
        } else {
            uint32(bytes, at)
        }
    };

    let mut chapters = Vec::new();
    let mut at = 10usize;
    while at + 10 <= end {
        let id = &bytes[at..at + 4];
        if !id
            .iter()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        {
            break;
        }
        let size = frame_size(at + 4);
        let body_start = at + 10;
        let Some(body_end) = body_start.checked_add(size) else {
            break;
        };
        if size == 0 || body_end > end {
            break;
        }
        let format_flags = bytes[at + 9];
        at = body_end;
        if id != b"CHAP" || format_flags != 0 {
            continue;
        }
        let body = &bytes[body_start..body_end];
        let Some(id_end) = body.iter().position(|&b| b == 0) else {
            continue;
        };
        if id_end + 17 > body.len() {
            continue;
        }
        let start = uint32(body, id_end + 1) as f64 / 1000.0;
        let mut title = String::new();
        let mut sub = body_start + id_end + 17;
        while sub + 10 <= body_end {
            let sub_size = frame_size(sub + 4);
            let Some(sub_end) = (sub + 10).checked_add(sub_size) else {
                break;
            };
            if sub_size == 0 || sub_end > body_end {
                break;
            }
            if &bytes[sub..sub + 4] == b"TIT2" && bytes[sub + 9] == 0 {
                title = decode_id3_text(&bytes[sub + 10..sub_end]);
            }
            sub = sub_end;
        }
        chapters.push(Chapter {
            start,
            title,
            artwork: None,
            url: None,
        });
    }
    chapters.sort_by(|a, b| {
        a.start
            .partial_cmp(&b.start)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    chapters
}

/// Parse Podcasting 2.0 JSON chapters (`{"chapters":[{"startTime":0,"title":"...","img":"...","url":"..."}]}`).
pub fn parse_json_chapters(raw: &str) -> Vec<Chapter> {
    let Ok(Value::Object(root)) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let Some(Value::Array(items)) = root.get("chapters") else {
        return Vec::new();
    };
    let mut chapters = Vec::new();
    for item in items {
        let Some(obj) = item.as_object() else {
            continue;
        };
        if obj.get("toc").and_then(Value::as_bool) == Some(false) {
            continue;
        }
        let Some(start) = obj.get("startTime").and_then(Value::as_f64) else {
            continue;
        };
        if !start.is_finite() || start < 0.0 {
            continue;
        }
        let title = obj
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let artwork = obj
            .get("img")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|u| !u.is_empty() && (u.starts_with("http://") || u.starts_with("https://")))
            .map(|u| Artwork { url: u.to_string() });
        let url = obj
            .get("url")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|u| !u.is_empty() && (u.starts_with("http://") || u.starts_with("https://")))
            .map(str::to_string);
        chapters.push(Chapter {
            start,
            title,
            artwork,
            url,
        });
    }
    chapters.sort_by(|a, b| {
        a.start
            .partial_cmp(&b.start)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    chapters
}
