//! JSON text, validators and compression for the large responses of a first sync.
//! These run on the thread that read the rows, so they never hold up a Tokio worker.
use super::*;
use axum::{body::Body, http::header as h};

/// Marks a response that already carries its validator and, if any, its encoding.
#[derive(Clone)]
pub struct Finished;

/// Write `text` as a JSON string, exactly as `serde_json` does.
pub fn text(out: &mut Vec<u8>, text: &str) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let special = |b: &u8| (*b < 0x20) | (*b == b'"') | (*b == b'\\');
    let mut rest = text.as_bytes();
    out.push(b'"');
    loop {
        // Notes are mostly plain text. Without an early exit, the compiler checks a chunk at once.
        let plain = rest
            .as_chunks::<32>()
            .0
            .iter()
            .take_while(|chunk| !chunk.iter().fold(false, |hit, b| hit | special(b)))
            .count()
            * 32;
        let Some(next) = rest[plain..].iter().position(special) else {
            out.extend_from_slice(rest);
            break;
        };
        let (before, after) = rest.split_at(plain + next);
        out.extend_from_slice(before);
        out.push(b'\\');
        match after[0] {
            b @ (b'"' | b'\\') => out.push(b),
            8 => out.push(b'b'),
            9 => out.push(b't'),
            10 => out.push(b'n'),
            12 => out.push(b'f'),
            13 => out.push(b'r'),
            b => {
                out.extend_from_slice(b"u00");
                out.push(HEX[usize::from(b >> 4)]);
                out.push(HEX[usize::from(b & 15)]);
            }
        }
        rest = &after[1..];
    }
    out.push(b'"');
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Coding {
    Gzip,
    Zstd,
    /// Another coding, or none: `CompressionLayer` decides, as for every other response.
    Layer,
}

/// The coding the client ranks highest. Between equals, the one that costs least.
fn coding(headers: &HeaderMap) -> Coding {
    headers
        .get_all(h::ACCEPT_ENCODING)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .filter_map(|item| {
            let (name, weight) = item.split_once(';').unwrap_or((item, "q=1"));
            let weight = weight.trim();
            let weight = weight.strip_prefix("q=").or(weight.strip_prefix("Q="))?;
            let weight = weight.parse::<f32>().ok().filter(|q| *q <= 1.)?;
            let weight = Some((weight * 1000.) as u16).filter(|q| *q > 0)?;
            let name = name.trim().to_ascii_lowercase();
            Some(match name.as_str() {
                "zstd" => (weight, 2, Coding::Zstd),
                "gzip" | "x-gzip" => (weight, 1, Coding::Gzip),
                "br" | "deflate" => (weight, 0, Coding::Layer),
                _ => return None,
            })
        })
        .max_by_key(|(weight, cost, _)| (*weight, *cost))
        .map_or(Coding::Layer, |(_, _, coding)| coding)
}

/// A compressor and its output buffer, to use again.
pub struct Gzip(libdeflater::Compressor, Vec<u8>);

impl Gzip {
    /// Level 1 takes a tenth of the time of the usual level 6. Notes come out about 6% larger.
    pub fn new() -> Self {
        let level = libdeflater::CompressionLvl::new(1).unwrap_or_default();
        Self(libdeflater::Compressor::new(level), vec![])
    }
    fn compress(&mut self, body: &[u8]) -> Result<Vec<u8>> {
        let Self(gzip, room) = self;
        room.resize(gzip.gzip_compress_bound(body.len()), 0);
        let n = gzip.gzip_compress(body, room).map_err(internal)?;
        let out = room[..n].to_vec();
        recycle(room);
        Ok(out)
    }
}

/// Empty a buffer for the next page, unless an unusually large one made it grow.
pub fn recycle(buffer: &mut Vec<u8>) {
    buffer.clear();
    buffer.shrink_to(4 << 20);
}

/// The answer to a GET for `body`, or 304 if the client has it. The validator covers every byte
/// before compression. It only has to tell versions of one resource apart, so it isn't a
/// cryptographic digest.
pub fn finish(headers: &HeaderMap, body: &[u8], gzip: &mut Gzip) -> Result<Response> {
    let tag = format!("W/\"{:032x}\"", twox_hash::XxHash3_128::oneshot(body));
    let mut r = Response::new(Body::empty());
    let set = r.headers_mut();
    set.insert(h::CONTENT_TYPE, "application/json".parse().unwrap());
    set.insert(h::ETAG, tag.parse().unwrap());
    set.insert(h::VARY, web::VARY.parse().unwrap());
    if web::matches(header(headers, "if-none-match"), &tag) {
        *r.status_mut() = StatusCode::NOT_MODIFIED;
    } else {
        let (name, bytes) = match coding(headers) {
            Coding::Gzip => ("gzip", gzip.compress(body)?),
            Coding::Zstd => ("zstd", zstd::bulk::compress(body, 1).map_err(internal)?),
            Coding::Layer => ("", body.to_vec()),
        };
        if !name.is_empty() {
            set.insert(h::CONTENT_ENCODING, name.parse().unwrap());
        }
        *r.body_mut() = Body::from(bytes);
    }
    r.extensions_mut().insert(Finished);
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_matches_serde() {
        let every: String = (0..0x250).filter_map(char::from_u32).collect();
        let long = "plain notes, nothing to escape here at all. ".repeat(9);
        for sample in ["", "a", "\"", "\\\"\n", "“quoted” 🎧\u{7f}", &every, &long] {
            for cut in (0..=sample.len()).filter(|i| sample.is_char_boundary(*i)) {
                for piece in [
                    &sample[cut..],
                    &format!("{}\n{long}", &sample[..cut]),
                    &format!("{long}{}", &sample[..cut]),
                ] {
                    let mut out = vec![];
                    text(&mut out, piece);
                    assert_eq!(out, serde_json::to_vec(piece).unwrap());
                }
            }
        }
    }

    #[test]
    fn coding_follows_the_client() {
        for (accept, expected) in [
            ("gzip", Coding::Gzip),
            ("x-gzip", Coding::Gzip),
            ("gzip, deflate, br", Coding::Gzip),
            ("gzip, deflate, br, zstd", Coding::Zstd),
            ("br;q=1.0, gzip;q=0.8, *;q=0.1", Coding::Layer),
            ("gzip;q=0, br", Coding::Layer),
            ("gzip;q=0", Coding::Layer),
            ("identity", Coding::Layer),
            ("", Coding::Layer),
        ] {
            let mut headers = HeaderMap::new();
            headers.insert(h::ACCEPT_ENCODING, accept.parse().unwrap());
            assert_eq!(coding(&headers), expected, "{accept}");
        }
        assert_eq!(coding(&HeaderMap::new()), Coding::Layer);
    }
}
