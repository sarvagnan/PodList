//! ID3v2.3 / ID3v2.4 CHAP chapter extraction (`Id3Chapters.ts`).

use super::types::{Artwork, Chapter};
use serde_json::Value;
use std::ops::Range;

/// The first read of a client that asks twice. It says how long the tag is, and is often all of it.
pub const INITIAL_PROBE_BYTES: usize = 16 * 1024;
/// The longest tag that is read. Pictures make real ones a few megabytes. A longer one counts as
/// unreadable: part of a tag must never pass for all of its chapters.
pub const MAX_TAG_BYTES: usize = 32 * 1024 * 1024;
/// Lookups saved before this moment (1 February 2027, UTC) are of apps that read at most 512 KB of
/// a tag, and ignored its pictures. They are made again at the next play.
pub const WHOLE_TAGS_SINCE: i64 = 1_801_440_000_000;

/// Whether a saved lookup still answers.
pub fn lookup_counts(fetched_at: Option<i64>) -> bool {
    fetched_at.is_some_and(|at| at >= WHOLE_TAGS_SINCE)
}

/// What to save as the time of a lookup made now, so that it counts at once.
pub fn lookup_time(now: i64) -> i64 {
    now.max(WHOLE_TAGS_SINCE)
}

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

/// The frames of `bytes[at..end]`: id, format flags, and where the body is.
fn frames(
    bytes: &[u8],
    mut at: usize,
    end: usize,
) -> impl Iterator<Item = (&[u8], u8, Range<usize>)> {
    std::iter::from_fn(move || {
        let head = bytes[..end].get(at..at + 10)?;
        let size = match bytes[3] {
            4 => syncsafe(head, 4),
            _ => uint32(head, 4),
        };
        let body = at + 10..(at + 10).checked_add(size)?;
        let named = head[..4]
            .iter()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
        if !named || size == 0 || body.end > end {
            return None;
        }
        at = body.end;
        Some((&head[..4], head[9], body))
    })
}

/// Where the frames of a tag that can be read end, within `bytes`.
fn frames_end(bytes: &[u8]) -> Option<usize> {
    if bytes.len() < 10 || &bytes[0..3] != b"ID3" {
        return None;
    }
    if !matches!(bytes[3], 3 | 4) || (bytes[5] & 0xc0) != 0 {
        return None;
    }
    Some(bytes.len().min(10 + syncsafe(bytes, 6)))
}

pub fn from_id3(bytes: &[u8]) -> Vec<Chapter> {
    chapters(bytes, None)
}

/// With `audio_url`, a chapter's own picture becomes its artwork.
fn chapters(bytes: &[u8], audio_url: Option<&str>) -> Vec<Chapter> {
    let Some(end) = frames_end(bytes) else {
        return Vec::new();
    };
    let mut chapters = Vec::new();
    for (id, flags, range) in frames(bytes, 10, end) {
        if id != b"CHAP" || flags != 0 {
            continue;
        }
        let body = &bytes[range.clone()];
        let Some(id_end) = body.iter().position(|&b| b == 0) else {
            continue;
        };
        if id_end + 17 > body.len() {
            continue;
        }
        let start = uint32(body, id_end + 1) as f64 / 1000.0;
        let mut title = String::new();
        let mut artwork = None;
        for (id, flags, sub) in frames(bytes, range.start + id_end + 17, range.end) {
            match id {
                b"TIT2" if flags == 0 => title = decode_id3_text(&bytes[sub]),
                b"APIC" if flags == 0 && artwork.is_none() => {
                    artwork = audio_url
                        .zip(picture(bytes, sub))
                        .map(|(url, picture)| picture.artwork(url));
                }
                _ => {}
            }
        }
        chapters.push(Chapter {
            start,
            title,
            artwork,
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

/// What the tag at the start of an audio file says of its Episode.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct Tag {
    pub chapters: Vec<Chapter>,
    /// The cover inside the file.
    pub artwork: Option<Artwork>,
}

/// The whole tag in the first bytes of the audio at `audio_url`. None if `bytes` ends before it
/// does, so that a part of it never passes for everything. Audio without a tag has an empty one.
pub fn read_tag(bytes: &[u8], audio_url: &str) -> Option<Tag> {
    let Some(end) = frames_end(bytes) else {
        return Some(Tag::default());
    };
    if end < 10 + syncsafe(bytes, 6) {
        return None;
    }
    let covers = || {
        frames(bytes, 10, end)
            .filter(|(id, flags, _)| *id == b"APIC" && *flags == 0)
            .filter_map(|(_, _, range)| picture(bytes, range))
    };
    Some(Tag {
        chapters: chapters(bytes, Some(audio_url)),
        artwork: covers()
            .find(|picture| picture.front)
            .or_else(|| covers().next())
            .map(|picture| picture.artwork(audio_url)),
    })
}

/// A picture inside a tag.
struct Picture {
    /// Marked as the front cover.
    front: bool,
    data: Range<usize>,
}

impl Picture {
    fn artwork(&self, audio_url: &str) -> Artwork {
        Artwork {
            url: picture_url(audio_url, &self.data),
        }
    }
}

/// The picture in the APIC frame at `body`, unless it is too small to replace the Podcast's.
fn picture(bytes: &[u8], body: Range<usize>) -> Option<Picture> {
    let frame = &bytes[body.clone()];
    let mime = 1 + frame.get(1..)?.iter().position(|&b| b == 0)?;
    let front = *frame.get(mime + 1)? == 3;
    let text = frame.get(mime + 2..)?;
    // The description ends with one zero, or with two in UTF-16.
    let described = match frame[0] {
        1 | 2 => 2 + 2 * text.as_chunks::<2>().0.iter().position(|c| c == &[0, 0])?,
        _ => 1 + text.iter().position(|&b| b == 0)?,
    };
    let data = body.start + mime + 2 + described..body.end;
    let (width, height) = image_size(&bytes[data.clone()])?;
    (width.min(height) >= LEAST_PICTURE_SIDE).then_some(Picture { front, data })
}

/// Players show artwork at up to 512 pixels.
const LEAST_PICTURE_SIDE: usize = 300;

/// Width and height of a JPEG or a PNG.
fn image_size(data: &[u8]) -> Option<(usize, usize)> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") && data.len() >= 24 {
        return Some((uint32(data, 16), uint32(data, 20)));
    }
    if !data.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let mut at = 2;
    loop {
        let marker = data.get(at..at + 9)?;
        if marker[0] != 0xff {
            return None;
        }
        let two = |i: usize| u16::from_be_bytes([marker[i], marker[i + 1]]) as usize;
        match marker[1] {
            // Fill before a marker.
            0xff => at += 1,
            // The frame headers. The others in this range are tables.
            0xc0..=0xcf if !matches!(marker[1], 0xc4 | 0xc8 | 0xcc) => {
                return Some((two(7), two(5)));
            }
            _ => at += 2 + two(2),
        }
    }
}

const PICTURE_MARK: &str = "#podlist-picture=";

/// The address of a picture inside an audio file: the audio's own, with the bytes the picture is
/// at. A fragment stays with the client, so the address without it still is the audio.
fn picture_url(audio_url: &str, data: &Range<usize>) -> String {
    let audio = audio_url.split('#').next().unwrap_or(audio_url);
    format!("{audio}{PICTURE_MARK}{}-{}", data.start, data.end - 1)
}

/// The audio's address, and the bytes of the picture in it, if `url` is one from [`read_tag`].
pub fn picture_in_audio(url: &str) -> Option<(&str, Range<usize>)> {
    let (audio, range) = url.split_once(PICTURE_MARK)?;
    let (first, last) = range.split_once('-')?;
    let (first, last) = (first.parse().ok()?, last.parse::<usize>().ok()?);
    (first <= last && last < MAX_TAG_BYTES).then_some((audio, first..last + 1))
}

/// The SQL condition that `column` is the address of a picture inside audio.
pub fn is_picture(column: &str) -> String {
    format!("coalesce(instr({column}, '{PICTURE_MARK}'), 0) > 0")
}

/// SQL for the artwork an Episode keeps when its feed gives `feed`: the feed's, or else the cover
/// that a lookup found, while `same_audio`.
pub fn kept_artwork(feed: &str, same_audio: &str) -> String {
    let cover = is_picture("episode.artwork_url");
    format!("coalesce({feed}, CASE WHEN {same_audio} AND {cover} THEN episode.artwork_url END)")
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const AUDIO: &str = "https://audio.example/e.mp3?key=1";

    fn frame(version: u8, id: &str, body: &[u8]) -> Vec<u8> {
        let n = body.len() as u32;
        let size = match version {
            4 => [n >> 21, n >> 14, n >> 7, n].map(|b| (b & 0x7f) as u8),
            _ => n.to_be_bytes(),
        };
        [id.as_bytes(), &size, &[0, 0], body].concat()
    }

    fn tag(version: u8, frames: &[Vec<u8>]) -> Vec<u8> {
        let mut out = frame(version, "ID3?", &frames.concat());
        // A tag's length is syncsafe in every version.
        let n = out.len() as u32 - 10;
        out[3..6].copy_from_slice(&[version, 0, 0]);
        out[6..10].copy_from_slice(&[n >> 21, n >> 14, n >> 7, n].map(|b| (b & 0x7f) as u8));
        out
    }

    /// The start of a JPEG of this size, padded to `bytes`.
    fn jpeg(side: u16, bytes: usize) -> Vec<u8> {
        let [high, low] = side.to_be_bytes();
        let mut out = vec![0xff, 0xd8, 0xff, 0xe0, 0, 4, 0, 0, 0xff, 0xff];
        out.extend([0xc0, 0, 11, 8, high, low, high, low, 1, 0, 0]);
        out.resize(bytes, 7);
        out
    }

    fn apic(version: u8, kind: u8, description: &[u8], image: &[u8]) -> Vec<u8> {
        let encoding = if description.len() > 1 { 1 } else { 0 };
        let body = [
            &[encoding][..],
            b"image/jpeg\0",
            &[kind],
            description,
            image,
        ]
        .concat();
        frame(version, "APIC", &body)
    }

    fn chapter(version: u8, seconds: u32, image: Option<&[u8]>) -> Vec<u8> {
        let mut body = b"c\0".to_vec();
        body.extend((seconds * 1000).to_be_bytes());
        body.extend([255; 12]);
        body.extend(frame(
            version,
            "TIT2",
            format!("\x03At {seconds}").as_bytes(),
        ));
        if let Some(image) = image {
            body.extend(apic(version, 0, b"\0", image));
        }
        frame(version, "CHAP", &body)
    }

    #[test]
    fn a_tag_of_megabytes_gives_every_chapter_and_picture() {
        for version in [3, 4] {
            let pictures = [jpeg(1400, 450_000), jpeg(1080, 220_000), jpeg(640, 90_000)];
            let cover = jpeg(1400, 500_000);
            let mut frames = vec![apic(version, 0, b"\0", &jpeg(500, 40_000))];
            for n in 0..10 {
                let image = (n % 3 == 0).then(|| &pictures[n as usize % pictures.len()][..]);
                frames.push(chapter(version, n * 60, image));
            }
            frames.push(apic(version, 3, b"\xff\xfeA\0\0\0", &cover));
            let mut file = tag(version, &frames);
            let whole = file.len();
            assert!(whole > 2 * 512 * 1024);
            file.extend([0xff, 0xfb, 0x90, 0]);

            let read = read_tag(&file, AUDIO).unwrap();
            assert_eq!(read.chapters.len(), 10);
            assert_eq!(read.chapters[9].title, "At 540");
            assert_eq!(read.chapters[1].artwork, None);
            let bytes_of = |art: &Option<Artwork>| {
                let url = &art.as_ref().unwrap().url;
                let (audio, range) = picture_in_audio(url).unwrap();
                assert_eq!(audio, AUDIO);
                &file[range]
            };
            assert_eq!(bytes_of(&read.chapters[3].artwork), pictures[0]);
            // The front cover, although another picture comes first.
            assert_eq!(bytes_of(&read.artwork), cover);
            // The chapters alone are the same ones, without pictures.
            assert_eq!(from_id3(&file).len(), 10);

            assert_eq!(read_tag(&file[..whole - 1], AUDIO), None, "cut off");
            assert_eq!(read_tag(&file[..512 * 1024], AUDIO), None, "cut off");
        }
    }

    #[test]
    fn audio_without_a_tag_or_with_a_thumbnail_has_no_artwork() {
        assert_eq!(
            read_tag(b"\xff\xfb\x90\0audio", AUDIO),
            Some(Tag::default())
        );
        assert_eq!(read_tag(b"", AUDIO), Some(Tag::default()));
        let small = tag(3, &[apic(3, 3, b"\0", &jpeg(120, 900))]);
        assert_eq!(read_tag(&small, AUDIO).unwrap().artwork, None);
        let odd = tag(3, &[apic(3, 3, b"\0", b"not a picture")]);
        assert_eq!(read_tag(&odd, AUDIO).unwrap().artwork, None);
        let png = [
            b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x02\0\0\0\x02\0".as_slice(),
            &[0; 9],
        ]
        .concat();
        let found = tag(4, &[apic(4, 0, b"\0", &png)]);
        assert!(read_tag(&found, AUDIO).unwrap().artwork.is_some());
    }

    #[test]
    fn only_picture_addresses_name_a_part_of_the_audio() {
        let url = picture_url("https://a.example/e.mp3#t=1", &(20..30));
        assert_eq!(url, "https://a.example/e.mp3#podlist-picture=20-29");
        assert_eq!(
            picture_in_audio(&url),
            Some(("https://a.example/e.mp3", 20..30))
        );
        for other in [
            "https://a.example/cover.jpg",
            "https://a.example/e.mp3#podlist-picture=30-20",
            "https://a.example/e.mp3#podlist-picture=x-20",
            "https://a.example/e.mp3#podlist-picture=0-99999999999",
        ] {
            assert_eq!(picture_in_audio(other), None, "{other}");
        }
    }

    #[test]
    fn lookups_of_part_of_a_tag_are_made_again() {
        assert!(!lookup_counts(None));
        assert!(!lookup_counts(Some(WHOLE_TAGS_SINCE - 1)));
        // One of this app counts before that day too.
        assert!(lookup_counts(Some(lookup_time(5))));
        assert_eq!(lookup_time(i64::MAX), i64::MAX);
    }
}
