//! Artwork disk cache, downloaded audio file store, and plain show-notes helper.

use sha2::{Digest, Sha256};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Platform-appropriate PodList data directory (`PODLIST_UI_DATA_DIRECTORY` override
/// for isolated tests, otherwise OS local application data dir).
pub fn default_data_dir() -> PathBuf {
    if let Ok(override_dir) = std::env::var("PODLIST_UI_DATA_DIRECTORY")
        && !override_dir.trim().is_empty()
    {
        return PathBuf::from(override_dir);
    }
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("PodList")
}

fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        hex.push_str(&format!("{b:02x}"));
    }
    hex
}

/// Content-addressed disk cache for downloaded podcast/episode artwork images.
#[derive(Debug, Clone)]
pub struct ArtworkCache {
    dir: PathBuf,
}

impl ArtworkCache {
    pub fn new(dir: impl AsRef<Path>) -> io::Result<Self> {
        let dir = dir.as_ref().to_path_buf();
        fs::create_dir_all(&dir)?;
        Ok(Self { dir })
    }

    pub fn path_for(&self, url: &str) -> PathBuf {
        self.dir.join(format!("{}.img", sha256_hex(url)))
    }

    pub fn read(&self, url: &str) -> Option<Vec<u8>> {
        fs::read(self.path_for(url)).ok()
    }

    pub fn write(&self, url: &str, bytes: &[u8]) -> io::Result<PathBuf> {
        let dest = self.path_for(url);
        let tmp = dest.with_extension("tmp");
        fs::write(&tmp, bytes)?;
        fs::rename(&tmp, &dest)?;
        Ok(dest)
    }

    pub fn clear(&self) -> io::Result<()> {
        if self.dir.exists() {
            for entry in fs::read_dir(&self.dir)? {
                let path = entry?.path();
                if path.is_file() {
                    let _ = fs::remove_file(path);
                }
            }
        }
        Ok(())
    }
}

/// Offline audio file storage keyed by SHA-256 of episode ID.
#[derive(Debug, Clone)]
pub struct DownloadFiles {
    dir: PathBuf,
}

impl DownloadFiles {
    pub fn new(dir: impl AsRef<Path>) -> io::Result<Self> {
        let dir = dir.as_ref().to_path_buf();
        fs::create_dir_all(&dir)?;
        Ok(Self { dir })
    }

    pub fn path_for(&self, episode_id: &str) -> PathBuf {
        self.dir.join(format!("{}.audio", sha256_hex(episode_id)))
    }

    pub fn exists(&self, episode_id: &str) -> bool {
        self.path_for(episode_id).is_file()
    }

    pub fn write(&self, episode_id: &str, bytes: &[u8]) -> io::Result<PathBuf> {
        let dest = self.path_for(episode_id);
        let tmp = dest.with_extension("part");
        fs::write(&tmp, bytes)?;
        fs::rename(&tmp, &dest)?;
        Ok(dest)
    }

    pub fn remove(&self, episode_id: &str) -> io::Result<()> {
        let path = self.path_for(episode_id);
        if path.exists() {
            fs::remove_file(path)?;
        }
        Ok(())
    }
}

/// Convert HTML show notes into readable plain text for the desktop inspector.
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
                    .trim_start_matches('/')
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
            tag_buf.clear();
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
