//! Sparse, verified seek anchors for bare MPEG audio and ADTS. Count consecutive
//! headers from playback and bounded read-ahead. A gap, an unsupported header
//! or an approximate seek cannot contribute an estimated time to the index.
use super::frames::{Header, Kind};
use super::seek_table::Tag;
use super::trail::Point;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const STEP: u64 = 64 * 1024;
const MAX: usize = 8192;
const FILES: usize = 256;
const PREFIX: usize = 48;
static WRITER: Mutex<()> = Mutex::new(());

pub(super) struct Key(Sha256);
impl Key {
    pub fn local(path: &Path, file: &File) -> Option<Self> {
        let meta = file.metadata().ok()?;
        let time = meta
            .modified()
            .ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?;
        let mut hash = Sha256::new();
        hash.update(b"local");
        hash.update(time.as_nanos().to_le_bytes());
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            for value in [
                meta.dev(),
                meta.ino(),
                meta.ctime() as u64,
                meta.ctime_nsec() as u64,
            ] {
                hash.update(value.to_le_bytes());
            }
        }
        hash.update(path.as_os_str().as_encoded_bytes());
        Some(Self(hash))
    }

    pub fn remote(
        root: &Path,
        url: &str,
        updated: Option<i64>,
        bearer: Option<&str>,
        tag: &str,
    ) -> Option<Self> {
        let opaque = tag.strip_prefix('"')?.strip_suffix('"')?;
        if opaque.contains('"') {
            return None;
        }
        let mut hash = Sha256::new();
        hash.update(b"stream");
        for part in [
            root.as_os_str().as_encoded_bytes(),
            url.as_bytes(),
            bearer.unwrap_or_default().as_bytes(),
            tag.as_bytes(),
        ] {
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part);
        }
        hash.update(updated.unwrap_or_default().to_le_bytes());
        Some(Self(hash))
    }
}

pub(super) struct Index {
    path: PathBuf,
    first: u64,
    length: u64,
    header: Header,
    anchors: Vec<Point>,
    saved: usize,
    next: Point,
    // Bytes of the header that straddled the last read.
    partial: Vec<u8>,
    stopped: bool,
}

impl Index {
    pub fn open(key: Key, first: u64, length: u64, header: Header, prefix: &[u8]) -> Option<Self> {
        #[cfg(not(test))]
        let root = dirs::cache_dir()?.join("podlist/seek-v1");
        #[cfg(test)]
        let root = std::env::temp_dir().join(format!("podlist-index-test-{}", std::process::id()));
        Self::at(root, key, first, length, header, prefix)
    }

    fn at(
        root: PathBuf,
        key: Key,
        first: u64,
        length: u64,
        header: Header,
        prefix: &[u8],
    ) -> Option<Self> {
        let digest = key
            .0
            .chain_update(first.to_le_bytes())
            .chain_update(length.to_le_bytes())
            .chain_update(prefix)
            .finalize();
        let path = root.join(format!("{digest:x}.idx"));
        let anchors = read(&path, length).unwrap_or_default();
        let next = anchors.last().copied().unwrap_or_default();
        Some(Self {
            path,
            first,
            length,
            header,
            saved: anchors.len(),
            anchors,
            next,
            partial: Vec::with_capacity(PREFIX),
            stopped: false,
        })
    }

    /// Never bridge a hole with a time inferred from the bitrate.
    pub fn missing_before(&self, target: u64) -> Option<u64> {
        (!self.stopped
            && self.anchors.len() < MAX
            && self.next.frame < target
            && self.next.byte < self.length)
            .then(|| self.first + self.next.byte + self.partial.len() as u64)
    }

    pub fn last_anchor(&self) -> Option<Point> {
        self.anchors.last().copied()
    }

    /// For a gap beyond the scan budget, prefer the preceding MiB over a
    /// single small bitrate sample. Both halves must agree, and the wider
    /// map must also predict a similar rate across the gap. This is never
    /// a counted position, even with a perfectly constant prefix.
    pub fn project(&self, frame: u64, mapped: f64) -> Option<(f64, f64)> {
        let end = self.next;
        let distance = frame.checked_sub(end.frame)? as f64;
        if self.stopped || distance == 0.0 {
            return None;
        }
        let back = |bytes| {
            let byte = end.byte.checked_sub(bytes)?;
            let n = self.anchors.partition_point(|p| p.byte < byte);
            self.anchors.get(n).copied()
        };
        let (start, mid) = (back(16 * STEP)?, back(8 * STEP)?);
        let rate = |a: Point, b: Point| (b.byte - a.byte) as f64 / (b.frame - a.frame) as f64;
        let per_frame = rate(start, end);
        let gap = distance * per_frame;
        let predicted = end.byte as f64 + gap;
        let mapped_gap = mapped - end.byte as f64;
        (gap <= 8. * (end.byte - start.byte) as f64
            && predicted < self.length as f64
            && (rate(start, mid) / rate(mid, end) - 1.).abs() < 0.08
            && (mapped_gap / gap - 1.).abs() < 0.15)
            .then_some((predicted, per_frame))
    }

    pub fn before(&self, frame: u64) -> Option<Point> {
        if frame > self.next.frame {
            return None;
        }
        let end = self.anchors.partition_point(|p| p.frame <= frame);
        self.anchors.get(end.checked_sub(1)?).copied()
    }

    pub fn duration(&self) -> Option<u64> {
        (self.next.byte == self.length).then_some(self.next.frame * self.header.samples)
    }

    pub fn observe(&mut self, at: u64, bytes: &[u8]) {
        while !self.stopped && self.anchors.len() < MAX && self.next.byte < self.length {
            let wanted = self.first + self.next.byte + self.partial.len() as u64;
            let Some(offset) = wanted.checked_sub(at) else {
                break;
            };
            let Some(rest) = bytes.get(offset as usize..) else {
                break;
            };
            let need = PREFIX.min((self.length - self.next.byte) as usize);
            self.partial
                .extend_from_slice(&rest[..rest.len().min(need - self.partial.len())]);
            if self.partial.len() < need {
                break;
            }
            let Some(h) = Header::parse(&self.partial).filter(|h| h.belongs_with(&self.header))
            else {
                self.stopped = true;
                break;
            };
            if (h.kind == Kind::Adts && self.partial.get(6).is_none_or(|b| b & 3 != 0))
                || h.length as u64 > self.length - self.next.byte
                || (h.kind == Kind::Mpeg && Tag::parse(&self.partial).is_some())
            {
                self.stopped = true;
                break;
            }
            self.next.frame += 1;
            self.next.byte += h.length as u64;
            if self.next.byte == self.length
                || self.next.byte >= self.anchors.last().map_or(0, |p| p.byte) + STEP
            {
                self.anchors.push(self.next);
            }
            // Tiny ADTS frames may have multiple headers inside one prefix.
            self.partial.drain(..h.length.min(self.partial.len()));
        }
    }
}

fn checksum(path: &Path, body: &[u8]) -> Option<[u8; 32]> {
    Some(
        Sha256::new()
            .chain_update(path.file_name()?.as_encoded_bytes())
            .chain_update(body)
            .finalize()
            .into(),
    )
}

fn read(path: &Path, length: u64) -> Option<Vec<Point>> {
    let mut data = vec![];
    File::open(path)
        .ok()?
        .take((MAX * 16 + 33) as u64)
        .read_to_end(&mut data)
        .ok()?;
    let (sum, body) = data.split_at_checked(32)?;
    if !body.len().is_multiple_of(16) || checksum(path, body)? != sum {
        return None;
    }
    let mut points = Vec::new();
    let mut prev = Point::default();
    for pair in body.as_chunks::<16>().0 {
        let (f, b) = pair.split_at(8);
        let frame = u64::from_le_bytes(f.try_into().ok()?);
        let byte = u64::from_le_bytes(b.try_into().ok()?);
        if frame <= prev.frame
            || byte <= prev.byte
            || byte > length
            || frame > byte / 8
            || frame > u64::MAX / 1152
            || byte - prev.byte > STEP + 8192
        {
            return None;
        }
        prev = Point { frame, byte };
        points.push(prev);
    }
    Some(points)
}

impl Drop for Index {
    fn drop(&mut self) {
        if self.anchors.len() == self.saved {
            return;
        }
        let Ok(_lock) = WRITER.lock() else { return };
        let Some(root) = self.path.parent() else {
            return;
        };
        if fs::create_dir_all(root).is_err()
            || read(&self.path, self.length).is_some_and(|old| old.len() >= self.anchors.len())
        {
            return;
        }
        let mut body = Vec::with_capacity(self.anchors.len() * 16);
        for p in &self.anchors {
            body.extend(p.frame.to_le_bytes());
            body.extend(p.byte.to_le_bytes());
        }
        let Some(sum) = checksum(&self.path, &body) else {
            return;
        };
        let temp = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        let Ok(mut f) = File::options().write(true).create_new(true).open(&temp) else {
            return;
        };
        let result = f.write_all(&sum).and_then(|_| f.write_all(&body));
        drop(f);
        if result.is_err() || fs::rename(&temp, &self.path).is_err() {
            let _ = fs::remove_file(temp);
            return;
        }
        let Ok(entries) = fs::read_dir(root) else {
            return;
        };
        let mut files: Vec<_> = entries
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|s| s == "idx"))
            .collect();
        if files.len() > FILES {
            files.sort_by_cached_key(|e| e.metadata().and_then(|m| m.modified()).ok());
            for file in files.iter().take(files.len() - FILES) {
                let _ = fs::remove_file(file.path());
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    #[test]
    fn a_projection_needs_matching_rates_and_never_counts_as_an_anchor() {
        let frame = [0xff, 0xf1, 0x50, 0x80, 1, 0x1f, 0xfc, 0];
        let header = Header::parse(&frame).unwrap();
        let root = std::env::temp_dir().join(format!("podlist-rate-{}", std::process::id()));
        let key = Key::remote(&root, "https://example.org", None, None, "\"one\"").unwrap();
        let mut index = Index::at(root.clone(), key, 0, 8 << 20, header, &frame).unwrap();
        let prefix = frame.repeat(3 << 16);
        index.observe(0, &prefix);
        let target = 5 << 16;
        assert_eq!(index.project(target, 2_700_000.), Some((2_621_440., 8.)));
        assert!(index.before(target).is_none());
        assert!(index.project(target, 3_000_000.).is_none());
        // Same format, twice the frame size across the second half.
        let longer = [
            0xff, 0xf1, 0x50, 0x80, 2, 0x1f, 0xfc, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ];
        index.observe(prefix.len() as u64, &longer.repeat(1 << 15));
        assert!(index.project(target, 3_100_000.).is_none());
        drop(index);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn gaps_corruption_and_a_new_entity_cannot_supply_anchors() {
        let root =
            std::env::temp_dir().join(format!("podlist-index-{}-corruption", std::process::id()));
        let frame = [0xff, 0xf1, 0x50, 0x80, 1, 0x1f, 0xfc, 0];
        let bytes = frame.repeat(20000);
        let header = Header::parse(&bytes).unwrap();
        let key = |tag| Key::remote(&root, "https://private.example/secret", None, None, tag);
        let open = |tag| {
            Index::at(
                root.clone(),
                key(tag).unwrap(),
                0,
                bytes.len() as u64,
                header,
                &bytes[..48],
            )
            .unwrap()
        };
        assert!(key("W/\"weak\"").is_none());
        let mut index = open("\"one\"");
        index.observe(65536, &bytes[65536..]);
        assert_eq!(index.next.frame, 0);
        for (i, block) in bytes.chunks(13).enumerate() {
            index.observe((i * 13) as u64, block);
        }
        assert_eq!(index.duration(), Some(20000 * 1024));
        let path = index.path.clone();
        drop(index);
        assert!(open("\"one\"").before(12000).is_some());
        assert!(open("\"two\"").before(12000).is_none());
        let mut data = fs::read(&path).unwrap();
        data[32] ^= 1;
        fs::write(&path, data).unwrap();
        assert!(open("\"one\"").before(12000).is_none());
        let _ = fs::remove_dir_all(root);
    }
}
