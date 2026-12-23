//! Normalize Volume for a completed download: ten gains per second of source time,
//! planned in `podlist-audio` from the whole file, so a passage has the same volume
//! however playback got there.
//!
//! The map is a file next to the audio and names the exact version it was made from.
//! It holds no settings: they only decide whether playback uses it. Without a map,
//! `podlist-audio` estimates the volume while playing, as for a stream.

use super::stream::AudioInput;
use std::fs::{self, File, Metadata};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};
use std::time::UNIX_EPOCH;

/// Raise the last byte when the planner in `podlist-audio` changes its gains.
const MAGIC: &[u8; 8] = b"PLGAIN\0\x02";
const HEADER: usize = 8 + 8 + 8 + 16;
const CHECKSUM: usize = 8;
const PER_SECOND: f64 = 10.0;
/// 24 hours, as the scanner's own limit.
const MOST_GAINS: usize = 24 * 36_000;

/// One version of a file. Downloads are replaced by renaming a new file over the old
/// one, so the same length and time still don't make it the same file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Stamp {
    file: u64,
    length: u64,
    modified: u128,
}

impl Stamp {
    pub fn of(path: &Path) -> Option<Self> {
        let data = fs::metadata(path).ok().filter(Metadata::is_file)?;
        let since_epoch = |time: io::Result<std::time::SystemTime>| {
            time.ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos())
        };
        #[cfg(unix)]
        let file = std::os::unix::fs::MetadataExt::ino(&data);
        #[cfg(not(unix))]
        let file = since_epoch(data.created()) as u64;
        Some(Self {
            file,
            length: data.len(),
            modified: since_epoch(data.modified()),
        })
    }

    fn header(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&self.file.to_le_bytes());
        out.extend_from_slice(&self.length.to_le_bytes());
        out.extend_from_slice(&self.modified.to_le_bytes());
        out
    }
}

/// Empty for audio that can't have one, so it isn't scanned again at every launch.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct GainMap(Arc<[f32]>);

impl GainMap {
    pub fn new(gains: &[f32]) -> Self {
        Self(gains.into())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The gain at a source time. The last one holds to the end of the file.
    pub fn at(&self, seconds: f64) -> f32 {
        let place = (seconds * PER_SECOND).max(0.0);
        let index = place as usize;
        let last = self.0.last().copied().unwrap_or(1.0);
        let from = self.0.get(index).copied().unwrap_or(last);
        let to = self.0.get(index + 1).copied().unwrap_or(last);
        from + (to - from) * (place - index as f64) as f32
    }

    /// Split `start..end` where the gain changes its slope, so a straight ramp over
    /// each part follows the map whatever the packet size.
    pub fn slopes(start: f64, end: f64) -> impl Iterator<Item = (f64, f64)> {
        let first = (start * PER_SECOND).floor() as i64;
        let last = (end * PER_SECOND).ceil() as i64;
        (first..last).filter_map(move |i| {
            let from = start.max(i as f64 / PER_SECOND);
            let to = end.min((i + 1) as f64 / PER_SECOND);
            (to > from).then_some((from, to))
        })
    }

    /// The stored map of this version of `audio`. None when there is none, or it is
    /// damaged or of another version.
    pub fn load(audio: &Path, stamp: Stamp) -> Option<Self> {
        let most = HEADER + MOST_GAINS * 4 + CHECKSUM;
        let mut bytes = Vec::new();
        File::open(map_path(audio))
            .ok()?
            .take(most as u64 + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.len() > most {
            return None;
        }
        let (content, sum) = bytes.split_last_chunk::<CHECKSUM>()?;
        if checksum(content) != u64::from_le_bytes(*sum) {
            return None;
        }
        let gains = content.strip_prefix(stamp.header().as_slice())?;
        let (gains, rest) = gains.as_chunks::<4>();
        let gains: Vec<f32> = gains.iter().map(|b| f32::from_le_bytes(*b)).collect();
        (rest.is_empty() && gains.iter().all(|g| (0.0..=4.0).contains(g)))
            .then(|| Self(gains.into()))
    }

    /// Store the map of this version of `audio`, whole or not at all.
    pub fn store(&self, audio: &Path, stamp: Stamp) -> io::Result<()> {
        let mut bytes = stamp.header();
        for gain in self.0.iter() {
            bytes.extend_from_slice(&gain.to_le_bytes());
        }
        bytes.extend_from_slice(&checksum(&bytes).to_le_bytes());
        let (part, path) = (part_path(audio), map_path(audio));
        let stored = fs::write(&part, &bytes).and_then(|()| fs::rename(&part, &path));
        if stored.is_err() {
            let _ = fs::remove_file(&part);
        }
        // Removing a download deletes the audio first, then the map. One of the two
        // sides therefore always sees this map.
        if Stamp::of(audio) != Some(stamp) {
            let _ = fs::remove_file(&path);
        }
        stored
    }
}

fn beside(audio: &Path, ending: &str) -> PathBuf {
    let mut path = audio.as_os_str().to_owned();
    path.push(ending);
    path.into()
}

pub(super) fn map_path(audio: &Path) -> PathBuf {
    beside(audio, ".gain")
}

pub(super) fn part_path(audio: &Path) -> PathBuf {
    beside(audio, ".gain.part")
}

/// FNV-1a. Finds damage; the file is not trusted for anything but gains in range.
fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// A playing file whose map may still arrive.
struct Slot {
    audio: PathBuf,
    stamp: Stamp,
    map: OnceLock<GainMap>,
}

/// Players that opened a download. Entries end with their player.
static SLOTS: Mutex<Vec<Weak<Slot>>> = Mutex::new(Vec::new());

fn playing() -> Vec<Arc<Slot>> {
    let mut slots = SLOTS.lock().unwrap_or_else(PoisonError::into_inner);
    slots.retain(|slot| slot.strong_count() > 0);
    slots.iter().filter_map(Weak::upgrade).collect()
}

/// Whether a player waits for the map of this file.
pub(super) fn is_awaited(audio: &Path) -> bool {
    playing()
        .iter()
        .any(|slot| slot.audio == audio && slot.map.get().is_none())
}

/// Hand a finished map to whoever plays exactly this version of the file.
pub(super) fn publish(audio: &Path, stamp: Stamp, map: &GainMap) {
    for slot in playing() {
        if slot.audio == audio && slot.stamp == stamp {
            let _ = slot.map.set(map.clone());
        }
    }
}

/// The decoder's side: the map of the file it has open.
pub(super) struct FileGain {
    audio: PathBuf,
    stamp: Stamp,
    slot: Option<Arc<Slot>>,
}

impl FileGain {
    /// Call before opening `input`. None for anything but a local file.
    pub fn of(input: &AudioInput) -> Option<Self> {
        let AudioInput::LocalFile { path, .. } = input else {
            return None;
        };
        Some(Self {
            stamp: Stamp::of(path)?,
            audio: path.clone(),
            slot: None,
        })
    }

    /// Whether the file is still the one seen before it was opened.
    pub fn is_current(&self) -> bool {
        Stamp::of(&self.audio) == Some(self.stamp)
    }

    /// Normalize Volume is on. The first call reads the stored map, at most 144 kB per
    /// hour of audio, and later calls do nothing. A map that is not there yet arrives
    /// from the scan without another call.
    pub fn want(&mut self) {
        if self.slot.is_some() {
            return;
        }
        let slot = Arc::new(Slot {
            audio: self.audio.clone(),
            stamp: self.stamp,
            map: OnceLock::new(),
        });
        // Listed before looking, so a scan that ends in between is not missed.
        SLOTS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Arc::downgrade(&slot));
        if let Some(map) = GainMap::load(&self.audio, self.stamp) {
            let _ = slot.map.set(map);
        }
        self.slot = Some(slot);
    }

    pub fn map(&self) -> Option<&GainMap> {
        let map = self.slot.as_ref()?.map.get()?;
        (!map.is_empty()).then_some(map)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    struct Temp(PathBuf);

    impl Temp {
        fn new(name: &str) -> Self {
            let run = std::process::id();
            let dir = std::env::temp_dir().join(format!("podlist-gain-map-{name}-{run}"));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("a.audio"), b"first").unwrap();
            Self(dir)
        }

        fn audio(&self) -> PathBuf {
            self.0.join("a.audio")
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn gains_run_straight_between_tenths_and_hold_at_the_end() {
        let map = GainMap::new(&[1.0, 2.0, 0.5]);
        for (at, gain) in [
            (-1.0, 1.0),
            (0.05, 1.5),
            (0.1, 2.0),
            (0.15, 1.25),
            (9.0, 0.5),
        ] {
            assert!((map.at(at) - gain).abs() < 1e-6, "{at}");
        }
        let parts: Vec<_> = GainMap::slopes(0.05, 0.25).collect();
        assert_eq!(parts, [(0.05, 0.1), (0.1, 0.2), (0.2, 0.25)]);
        assert_eq!(GainMap::slopes(0.1, 0.2).count(), 1);
        assert_eq!(GainMap::slopes(0.3, 0.3).count(), 0);
    }

    #[test]
    fn only_the_same_undamaged_version_loads() {
        let temp = Temp::new("load");
        let audio = temp.audio();
        let stamp = Stamp::of(&audio).unwrap();
        let map = GainMap::new(&[0.5, 1.0, 4.0]);
        assert_eq!(GainMap::load(&audio, stamp), None);
        map.store(&audio, stamp).unwrap();
        assert_eq!(GainMap::load(&audio, stamp), Some(map.clone()));
        assert!(!part_path(&audio).exists());

        let good = fs::read(map_path(&audio)).unwrap();
        for damaged in [
            good[..good.len() - 1].to_vec(),
            good[..4].to_vec(),
            Vec::new(),
            good.iter().map(|b| b ^ 1).collect(),
            [good.as_slice(), &[0]].concat(),
        ] {
            fs::write(map_path(&audio), damaged).unwrap();
            assert_eq!(GainMap::load(&audio, stamp), None);
        }

        // The same length and time, but another file.
        fs::write(map_path(&audio), &good).unwrap();
        let time = fs::metadata(&audio).unwrap().modified().unwrap();
        let next = temp.0.join("a.part");
        fs::write(&next, b"other").unwrap();
        let file = File::options().write(true).open(&next).unwrap();
        file.set_modified(time).unwrap();
        fs::rename(&next, &audio).unwrap();
        let replaced = Stamp::of(&audio).unwrap();
        assert_eq!(replaced.modified, stamp.modified);
        assert_eq!(GainMap::load(&audio, replaced), None);
    }

    #[test]
    fn a_map_that_finishes_after_its_audio_changed_is_not_kept() {
        let temp = Temp::new("late");
        let audio = temp.audio();
        let stamp = Stamp::of(&audio).unwrap();
        fs::write(&audio, b"a new version").unwrap();
        GainMap::new(&[1.0]).store(&audio, stamp).unwrap();
        assert!(!map_path(&audio).exists());
        fs::remove_file(&audio).unwrap();
        GainMap::new(&[1.0]).store(&audio, stamp).unwrap();
        assert!(!map_path(&audio).exists());
    }

    #[test]
    fn a_late_map_reaches_only_a_player_of_the_same_version() {
        let temp = Temp::new("publish");
        let audio = temp.audio();
        let input = AudioInput::LocalFile {
            path: audio.clone(),
            hint: None,
        };
        let mut file = FileGain::of(&input).unwrap();
        assert!(file.is_current() && !is_awaited(&audio));
        file.want();
        assert!(is_awaited(&audio) && file.map().is_none());

        let map = GainMap::new(&[2.0]);
        fs::write(&audio, b"a new version").unwrap();
        assert!(!file.is_current());
        publish(&audio, Stamp::of(&audio).unwrap(), &map);
        assert!(file.map().is_none());
        publish(&audio, file.stamp, &map);
        assert_eq!(file.map(), Some(&map));
        assert!(!is_awaited(&audio));
        drop(file);
        assert!(playing().iter().all(|slot| slot.audio != audio));
    }
}
