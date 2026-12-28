//! Plain-text HTML show-notes extractor.

/// Convert HTML show notes into readable plain text.
pub fn plain_show_notes(html: &str) -> String {
    if html.is_empty() {
        return String::new();
    }
    let mut text = String::with_capacity(html.len());
    let mut in_tag = false;
    let mut tag_buf = String::new();
    for ch in html.chars() {
        if in_tag {
            if ch == '>' {
                let lower = tag_buf.trim().to_ascii_lowercase();
                let name = lower
                    .trim_matches('/')
                    .split_whitespace()
                    .next()
                    .unwrap_or("");
                if matches!(name, "br" | "p" | "div" | "li" | "h1" | "h2" | "h3" | "h4") {
                    if !text.ends_with('\n') && !text.is_empty() {
                        text.push('\n');
                    }
                    if lower == "li" {
                        text.push_str("• ");
                    }
                }
                tag_buf.clear();
                in_tag = false;
            } else {
                tag_buf.push(ch);
            }
        } else if ch == '<' {
            in_tag = true;
        } else {
            text.push(ch);
        }
    }

    let decoded = text
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
        .replace("&mdash;", "—")
        .replace("&ndash;", "–")
        .replace("&hellip;", "…");

    let mut lines = Vec::new();
    let mut blank_run = 0usize;
    for raw_line in decoded.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            blank_run += 1;
            if blank_run <= 1 && !lines.is_empty() {
                lines.push("");
            }
        } else {
            blank_run = 0;
            lines.push(trimmed);
        }
    }
    lines.join("\n").trim().to_string()
}

/// Offsets address the displayed text, in UTF-16 units for native and browser links.
/// Only an ordered list of at least two titled lines supplies fallback chapters.
#[derive(Debug, serde::Serialize)]
pub struct Timestamp {
    pub start: u32,
    pub end: u32,
    pub seconds: u32,
    pub title: Option<String>,
}

fn clock(token: &str) -> Option<u32> {
    let mut parts = token.split(':');
    let first = parts.next()?;
    if first.len() > 3 {
        return None;
    }
    let pair = |part: &str| {
        part.parse::<u32>()
            .ok()
            .filter(|n| part.len() == 2 && *n < 60)
    };
    let mut seconds = first.parse::<u32>().ok()? * 60 + pair(parts.next()?)?;
    if let Some(last) = parts.next() {
        seconds = seconds * 60 + pair(last)?;
    }
    parts.next().is_none().then_some(seconds)
}

pub fn timestamps(text: &str, duration: Option<f64>) -> Vec<Timestamp> {
    let mut marks = Vec::new();
    let mut offset = 0;
    let mut titles = 0;
    let mut previous = None;
    let mut ordered = true;
    for line in text.split_inclusive('\n') {
        let mut chars = line.char_indices().peekable();
        let mut position = offset;
        while let Some((start, c)) = chars.next() {
            let from = position;
            position += c.len_utf16() as u32;
            if !c.is_ascii_digit() {
                continue;
            }
            while let Some(&(_, c)) = chars.peek() {
                if !c.is_ascii_digit() && c != ':' {
                    break;
                }
                position += 1;
                chars.next();
            }
            let end = chars.peek().map_or(line.len(), |p| p.0);
            let Some(seconds) = clock(&line[start..end]) else {
                continue;
            };
            let before = &line[..start];
            let after = &line[end..];
            if before.ends_with(|c: char| c.is_alphanumeric() || ":/=".contains(c))
                || after.starts_with(char::is_alphanumeric)
                || duration.is_some_and(|d| d > 0. && seconds as f64 >= d)
            {
                continue;
            }
            let suffix = after.trim_start();
            if ["am", "pm"].iter().any(|s| {
                suffix.get(..2).is_some_and(|v| v.eq_ignore_ascii_case(s))
                    && !suffix[2..].starts_with(char::is_alphanumeric)
            }) {
                continue;
            }
            let title = if before
                .trim_matches(|c: char| c.is_whitespace() || "•*-–—[(".contains(c))
                .is_empty()
            {
                let label = after
                    .trim_start_matches(|c: char| c.is_whitespace() || ")]-–—:|".contains(c))
                    .trim_end();
                (!label.is_empty()).then(|| label.to_owned())
            } else {
                None
            };
            if title.is_some() {
                ordered &= previous.is_none_or(|last| seconds > last);
                previous = Some(seconds);
                titles += 1;
            }
            marks.push(Timestamp {
                start: from,
                end: position,
                seconds,
                title,
            });
        }
        offset = position;
    }
    if !ordered || titles < 2 {
        for mark in &mut marks {
            mark.title = None;
        }
    }
    marks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_and_chapters() {
        let text = "🎙 Intro at 0:05\n• [00:10] First\n(1:02:03) — Next\n99:99 bad\n1:08:22 end";
        let marks = timestamps(text, Some(4102.));
        assert_eq!(
            marks.iter().map(|m| m.seconds).collect::<Vec<_>>(),
            [5, 10, 3723]
        );
        assert_eq!(marks[0].start, 12);
        assert_eq!(marks[0].title, None);
        assert_eq!(marks[1].title.as_deref(), Some("First"));
        assert_eq!(marks[2].title.as_deref(), Some("Next"));
        assert!(timestamps("1:70:02 1:2 11:30 PM https://a.co/12:34 4:50am", None).is_empty());
        assert!(
            timestamps("2:00 one\n1:00 two", None)
                .iter()
                .all(|m| m.title.is_none())
        );
        assert_eq!(timestamps("90:00", None)[0].seconds, 5400);
    }
}
