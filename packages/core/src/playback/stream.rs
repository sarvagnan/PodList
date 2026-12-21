//! Symphonia `MediaSource` adapters for local files, in-memory buffers, and
//! HTTP byte-range streams.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Cursor, Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::time::Duration;
use symphonia::core::io::MediaSource;
use ureq::Agent;

const CHUNK_SIZE: usize = 64 * 1024;
const MAX_CACHED_CHUNKS: usize = 64; // ~4 MiB rolling window

#[derive(Debug, Clone)]
pub enum AudioInput {
    LocalFile {
        path: PathBuf,
        hint: Option<String>,
    },
    RemoteUrl {
        url: String,
        bearer: Option<String>,
        hint: Option<String>,
    },
    Memory {
        bytes: Vec<u8>,
        hint: Option<String>,
    },
}

impl AudioInput {
    pub fn hint(&self) -> Option<&str> {
        match self {
            Self::LocalFile { hint, .. }
            | Self::RemoteUrl { hint, .. }
            | Self::Memory { hint, .. } => hint.as_deref(),
        }
    }

    pub fn is_local(&self) -> bool {
        !matches!(self, Self::RemoteUrl { .. })
    }

    pub fn open(self) -> io::Result<Box<dyn MediaSource>> {
        match self {
            Self::LocalFile { path, .. } => Ok(Box::new(File::open(path)?)),
            Self::Memory { bytes, .. } => Ok(Box::new(Cursor::new(bytes))),
            Self::RemoteUrl { url, bearer, .. } => {
                let source = HttpRangeSource::open(url, bearer)?;
                Ok(Box::new(source))
            }
        }
    }
}

/// Chunk-cached HTTP byte-range `MediaSource` for podcast streaming.
///
/// If the publisher does not support `Range` requests (or omits `Content-Length`),
/// falls back to reading into an in-memory buffer (up to 128 MiB) so seeking
/// still works cleanly.
pub struct HttpRangeSource {
    url: String,
    bearer: Option<String>,
    agent: Agent,
    length: u64,
    pos: u64,
    chunks: HashMap<u64, Vec<u8>>,
    full_fallback: Option<Vec<u8>>,
}

impl HttpRangeSource {
    pub fn open(url: String, bearer: Option<String>) -> io::Result<Self> {
        let agent: Agent = Agent::config_builder()
            .tls_config(crate::http::tls_config())
            .timeout_global(Some(Duration::from_secs(30)))
            .http_status_as_error(false)
            .build()
            .into();

        // Probe first 64 KiB via Range request; servers supporting ranges reply 206 with Content-Range.
        let mut req = agent
            .get(&url)
            .header("User-Agent", "PodList Desktop")
            .header("Range", &format!("bytes=0-{}", CHUNK_SIZE - 1));
        if let Some(auth) = &bearer {
            req = req.header("Authorization", auth);
        }
        let resp = req
            .call()
            .map_err(|e| io::Error::other(format!("HTTP stream error: {e}")))?;
        let status = resp.status().as_u16();
        let content_range = resp
            .headers()
            .get("content-range")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);

        if status == 206
            && let Some(total) = content_range.as_deref().and_then(parse_content_range_total)
        {
            let first_chunk = resp
                .into_body()
                .with_config()
                .limit((CHUNK_SIZE * 2) as u64)
                .read_to_vec()
                .map_err(|e| io::Error::other(e.to_string()))?;
            let mut chunks = HashMap::new();
            chunks.insert(0, first_chunk);
            return Ok(Self {
                url,
                bearer,
                agent,
                length: total,
                pos: 0,
                chunks,
                full_fallback: None,
            });
        }

        if !(200..300).contains(&status) {
            return Err(io::Error::other(format!(
                "Audio host returned HTTP {status}"
            )));
        }

        // Publisher returned 200 (ignored Range): buffer full body up to 128 MiB.
        let data = resp
            .into_body()
            .with_config()
            .limit(128 * 1024 * 1024)
            .read_to_vec()
            .map_err(|e| io::Error::other(e.to_string()))?;
        let length = data.len() as u64;
        Ok(Self {
            url,
            bearer,
            agent,
            length,
            pos: 0,
            chunks: HashMap::new(),
            full_fallback: Some(data),
        })
    }

    fn fetch_chunk(&mut self, chunk_idx: u64) -> io::Result<&[u8]> {
        if !self.chunks.contains_key(&chunk_idx) {
            let start = chunk_idx * CHUNK_SIZE as u64;
            let end = (start + CHUNK_SIZE as u64 - 1).min(self.length.saturating_sub(1));
            let mut req = self
                .agent
                .get(&self.url)
                .header("User-Agent", "PodList Desktop")
                .header("Range", &format!("bytes={start}-{end}"));
            if let Some(auth) = &self.bearer {
                req = req.header("Authorization", auth);
            }
            let resp = req
                .call()
                .map_err(|e| io::Error::other(format!("HTTP range fetch failed: {e}")))?;
            let status = resp.status().as_u16();
            if status != 206 && status != 200 {
                return Err(io::Error::other(format!(
                    "Audio range returned HTTP {status}"
                )));
            }
            let bytes = resp
                .into_body()
                .with_config()
                .limit((CHUNK_SIZE * 2) as u64)
                .read_to_vec()
                .map_err(|e| io::Error::other(e.to_string()))?;
            if self.chunks.len() >= MAX_CACHED_CHUNKS {
                // Evict the chunk farthest from current position.
                let cur_chunk = self.pos / CHUNK_SIZE as u64;
                if let Some(&farthest) = self.chunks.keys().max_by_key(|&&k| k.abs_diff(cur_chunk))
                {
                    self.chunks.remove(&farthest);
                }
            }
            self.chunks.insert(chunk_idx, bytes);
        }
        Ok(self
            .chunks
            .get(&chunk_idx)
            .map(Vec::as_slice)
            .unwrap_or(&[]))
    }
}

fn parse_content_range_total(header: &str) -> Option<u64> {
    let (_, total_str) = header.rsplit_once('/')?;
    total_str.trim().parse::<u64>().ok()
}

impl Read for HttpRangeSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.pos >= self.length || buf.is_empty() {
            return Ok(0);
        }
        if let Some(full) = &self.full_fallback {
            let start = self.pos as usize;
            let avail = full.len().saturating_sub(start).min(buf.len());
            buf[..avail].copy_from_slice(&full[start..start + avail]);
            self.pos += avail as u64;
            return Ok(avail);
        }
        let chunk_idx = self.pos / CHUNK_SIZE as u64;
        let offset = (self.pos % CHUNK_SIZE as u64) as usize;
        let chunk = self.fetch_chunk(chunk_idx)?;
        if offset >= chunk.len() {
            return Ok(0);
        }
        let n = (chunk.len() - offset).min(buf.len());
        buf[..n].copy_from_slice(&chunk[offset..offset + n]);
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for HttpRangeSource {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let next = match pos {
            SeekFrom::Start(p) => p as i64,
            SeekFrom::End(off) => self.length as i64 + off,
            SeekFrom::Current(off) => self.pos as i64 + off,
        };
        if next < 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "cannot seek before start of stream",
            ));
        }
        self.pos = (next as u64).min(self.length);
        Ok(self.pos)
    }
}

impl MediaSource for HttpRangeSource {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        Some(self.length)
    }
}
