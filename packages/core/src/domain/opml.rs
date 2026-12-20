//! Strict OPML decoding, validation, reading, and export (`Opml.ts`).

use encoding_rs::Encoding;
use roxmltree::Document;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const SIZE_LIMIT: usize = 8 * 1024 * 1024;
pub const SIZE_MESSAGE: &str = "Choose an OPML file under 8 MiB.";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpmlPodcast {
    pub feed_url: String,
    pub title: String,
}

pub fn invalid_encoding_message(encoding: &str) -> String {
    format!(
        "This OPML file contains characters that are not valid {encoding}. Save it as UTF-8 and try again."
    )
}

pub fn unsupported_encoding_message(encoding: &str) -> String {
    format!(
        "This OPML file uses the {encoding} encoding, which PodList cannot read. Save it as UTF-8 and try again."
    )
}

/// Extract the `encoding="..."` attribute from an ASCII-compatible XML declaration.
pub fn declared_encoding(bytes: &[u8]) -> Option<String> {
    let limit = bytes.len().min(256);
    let mut decl = String::with_capacity(limit);
    for &b in &bytes[..limit] {
        if b == b'>' {
            break;
        }
        decl.push(b as char);
    }
    let rest = decl.strip_prefix("<?xml")?;
    let first = rest.chars().next()?;
    if !first.is_ascii_whitespace() {
        return None;
    }
    let body = rest.split('?').next()?;
    // Find `encoding` preceded by whitespace or start of rest.
    let bytes_body = body.as_bytes();
    let mut i = 0;
    while i + 8 <= bytes_body.len() {
        let word_boundary = i == 0 || !bytes_body[i - 1].is_ascii_alphanumeric();
        if word_boundary && &bytes_body[i..i + 8] == b"encoding" {
            let mut j = i + 8;
            while j < bytes_body.len() && bytes_body[j].is_ascii_whitespace() {
                j += 1;
            }
            if bytes_body.get(j) == Some(&b'=') {
                j += 1;
                while j < bytes_body.len() && bytes_body[j].is_ascii_whitespace() {
                    j += 1;
                }
                if let Some(&quote) = bytes_body.get(j)
                    && matches!(quote, b'"' | b'\'')
                {
                    j += 1;
                    let start = j;
                    while j < bytes_body.len() && bytes_body[j] != quote {
                        j += 1;
                    }
                    if j > start && bytes_body.get(j) == Some(&quote) {
                        return Some(body[start..j].to_string());
                    }
                }
            }
        }
        i += 1;
    }
    None
}

fn decode_utf16_strict(bytes: &[u8], little_endian: bool, name: &str) -> Result<String, String> {
    if !bytes.len().is_multiple_of(2) {
        return Err(invalid_encoding_message(name));
    }
    let units: Vec<u16> = bytes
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
    String::from_utf16(&units).map_err(|_| invalid_encoding_message(name))
}

/// Decode raw OPML bytes using BOM → XML declaration → UTF-8. Rejects invalid bytes.
pub fn decode(bytes: &[u8]) -> Result<String, String> {
    if bytes.starts_with(&[0xef, 0xbb, 0xbf]) {
        return std::str::from_utf8(&bytes[3..])
            .map(str::to_string)
            .map_err(|_| invalid_encoding_message("UTF-8"));
    }
    if bytes.starts_with(&[0xff, 0xfe]) {
        return decode_utf16_strict(&bytes[2..], true, "UTF-16LE");
    }
    if bytes.starts_with(&[0xfe, 0xff]) {
        return decode_utf16_strict(&bytes[2..], false, "UTF-16BE");
    }

    if let Some(declared) = declared_encoding(bytes) {
        let lower = declared.to_ascii_lowercase();
        if matches!(lower.as_str(), "utf-16" | "utf-16le" | "utf-16be") {
            return Err(invalid_encoding_message(&declared));
        }
        if matches!(lower.as_str(), "utf-8" | "utf8" | "us-ascii" | "ascii") {
            return std::str::from_utf8(bytes)
                .map(str::to_string)
                .map_err(|_| invalid_encoding_message(&declared));
        }
        let Some(enc) = Encoding::for_label(lower.as_bytes()) else {
            return Err(unsupported_encoding_message(&declared));
        };
        let (cow, had_errors) = enc.decode_without_bom_handling(bytes);
        if had_errors {
            return Err(invalid_encoding_message(&declared));
        }
        return Ok(cow.into_owned());
    }

    std::str::from_utf8(bytes)
        .map(str::to_string)
        .map_err(|_| invalid_encoding_message("UTF-8"))
}

fn contains_doctype_or_entity(xml: &str) -> bool {
    let bytes = xml.as_bytes();
    bytes
        .windows(9)
        .any(|w| w.eq_ignore_ascii_case(b"<!doctype"))
        || bytes
            .windows(8)
            .any(|w| w.eq_ignore_ascii_case(b"<!entity"))
}

/// Validate a complete OPML XML document and extract deduplicated feeds in document order.
pub fn read(xml: &str) -> Result<Vec<OpmlPodcast>, String> {
    if xml.len() > SIZE_LIMIT {
        return Err(SIZE_MESSAGE.into());
    }
    if contains_doctype_or_entity(xml) {
        return Err(
            "This OPML file contains a DTD or entity declaration. Export it without these declarations."
                .into(),
        );
    }

    let doc = Document::parse(xml).map_err(|err| {
        let line = err.pos().row;
        format!("This file is not valid OPML. Check the XML near line {line}.")
    })?;

    let root = doc.root_element();
    if root.tag_name().name() != "opml" {
        return Err(
            "This is not an OPML file. Export an OPML file from your other podcast app.".into(),
        );
    }

    let bodies: Vec<_> = root
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "body")
        .collect();
    if bodies.is_empty() {
        return Err(
            "This OPML file is missing its body. Export it again from your other podcast app."
                .into(),
        );
    }

    let mut seen = HashSet::new();
    let mut podcasts = Vec::new();
    for body in bodies {
        for node in body.descendants() {
            if !node.is_element() || node.tag_name().name() != "outline" {
                continue;
            }
            let Some(feed_url) = node
                .attribute("xmlUrl")
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            if seen.insert(feed_url.to_string()) {
                let title = node
                    .attribute("text")
                    .filter(|s| !s.is_empty())
                    .or_else(|| node.attribute("title").filter(|s| !s.is_empty()))
                    .unwrap_or(feed_url)
                    .to_string();
                podcasts.push(OpmlPodcast {
                    feed_url: feed_url.to_string(),
                    title,
                });
            }
        }
    }
    Ok(podcasts)
}

fn escape_xml_attr(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Export subscriptions to standard OPML 2.0 XML.
pub fn write(podcasts: &[OpmlPodcast]) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<opml version=\"2.0\">\n  <head>\n    <title>PodList Subscriptions</title>\n  </head>\n  <body>\n",
    );
    for p in podcasts {
        out.push_str(&format!(
            "    <outline type=\"rss\" text=\"{}\" title=\"{}\" xmlUrl=\"{}\" />\n",
            escape_xml_attr(&p.title),
            escape_xml_attr(&p.title),
            escape_xml_attr(&p.feed_url)
        ));
    }
    out.push_str("  </body>\n</opml>\n");
    out
}
