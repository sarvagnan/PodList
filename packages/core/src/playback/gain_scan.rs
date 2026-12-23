//! Makes the [`GainMap`]s of the open Library's downloads, one file at a time on one
//! background thread that rests as long as it works.

use super::gain_map::{GainMap, Stamp, is_awaited, map_path, publish};
use podlist_audio::Scan;
use std::collections::VecDeque;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::TimeBase;

/// Work this long, then rest as long, so a scan takes at most half of one core.
const SLICE: Duration = Duration::from_millis(20);
/// A busy computer stretches a slice. It never needs a longer rest than this.
const LONGEST_REST: Duration = Duration::from_millis(200);
/// The most source time that damaged packets may leave out in one place.
const LONGEST_GAP: f64 = 60.0;

/// The open Library's scans. Dropping it ends them within one slice and leaves only
/// finished maps on disk. The next Library to open these downloads does the rest.
pub struct DownloadGains {
    shared: Arc<Shared>,
}

#[derive(Default)]
struct Shared {
    queue: Mutex<VecDeque<PathBuf>>,
    changed: Condvar,
    stop: AtomicBool,
}

impl DownloadGains {
    /// Scan what has no current map in this directory, and delete maps without audio.
    /// Everything happens on the new thread.
    pub fn open(downloads: impl Into<PathBuf>) -> Self {
        let shared = Arc::<Shared>::default();
        let (worker, downloads) = (shared.clone(), downloads.into());
        // Without a thread playback still works, as without a map.
        let _ = thread::Builder::new()
            .name("podlist-gain-scan".into())
            .spawn(move || {
                worker.add(sweep(&downloads));
                while let Some(audio) = worker.next() {
                    worker.prepare(&audio);
                }
            });
        Self { shared }
    }

    /// `audio` is a completed download, new or replaced. It goes before older ones.
    pub fn completed(&self, audio: PathBuf) {
        let mut queue = self.shared.queue();
        queue.retain(|queued| *queued != audio);
        queue.push_front(audio);
        self.shared.changed.notify_all();
    }

    /// Call after `audio` was deleted. A scan of it ends by itself.
    pub fn removed(&self, audio: &Path) {
        self.shared.queue().retain(|queued| queued != audio);
        let _ = fs::remove_file(map_path(audio));
    }
}

impl Drop for DownloadGains {
    fn drop(&mut self) {
        let _queue = self.shared.queue();
        self.shared.stop.store(true, Ordering::Release);
        self.shared.changed.notify_all();
    }
}

impl Shared {
    fn queue(&self) -> std::sync::MutexGuard<'_, VecDeque<PathBuf>> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }

    fn add(&self, found: Vec<PathBuf>) {
        let mut queue = self.queue();
        for audio in found {
            if !queue.contains(&audio) {
                queue.push_back(audio);
            }
        }
    }

    /// The next file, and one that plays without a map before any other. None once the
    /// Library has closed.
    fn next(&self) -> Option<PathBuf> {
        let mut queue = self.queue();
        loop {
            if self.stopped() {
                return None;
            }
            let playing = queue.iter().position(|audio| is_awaited(audio));
            if let Some(audio) = queue.remove(playing.unwrap_or(0)) {
                return Some(audio);
            }
            queue = self
                .changed
                .wait(queue)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn prepare(&self, audio: &Path) {
        let Some(stamp) = Stamp::of(audio) else {
            return;
        };
        if let Some(map) = GainMap::load(audio, stamp) {
            publish(audio, stamp, &map);
            return;
        }
        let mut began = Instant::now();
        let map = scan(audio, || {
            let worked = began.elapsed();
            if worked < SLICE {
                return true;
            }
            thread::sleep(worked.min(LONGEST_REST));
            began = Instant::now();
            !self.stopped() && Stamp::of(audio) == Some(stamp)
        });
        if let Some(map) = map
            && Stamp::of(audio) == Some(stamp)
        {
            // On a full disk this run still gets the map.
            let _ = map.store(audio, stamp);
            publish(audio, stamp, &map);
        }
    }
}

/// Every download in the directory. Deletes maps whose audio is gone and maps that an
/// earlier run did not finish.
fn sweep(downloads: &Path) -> Vec<PathBuf> {
    let files: Vec<PathBuf> = fs::read_dir(downloads)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    let (audio, other): (Vec<_>, Vec<_>) = files
        .into_iter()
        .partition(|path| path.extension().is_some_and(|ending| ending == "audio"));
    for path in other {
        let Some(name) = path.to_str() else { continue };
        let unfinished = name.ends_with(".audio.gain.part");
        let orphan = name
            .strip_suffix(".gain")
            .is_some_and(|audio| audio.ends_with(".audio") && !Path::new(audio).exists());
        if unfinished || orphan {
            let _ = fs::remove_file(&path);
        }
    }
    audio
}

/// Decode the file once. Calls `go_on` after every packet and gives up with None when
/// it returns false or the file can't be read. Audio that can't have a map gets an
/// empty one.
fn scan(audio: &Path, mut go_on: impl FnMut() -> bool) -> Option<GainMap> {
    let none = || Some(GainMap::new(&[]));
    let media = MediaSourceStream::new(Box::new(File::open(audio).ok()?), Default::default());
    // The same options as playback, so both count source time alike.
    let options = FormatOptions {
        enable_gapless: true,
        ..Default::default()
    };
    let probed = symphonia::default::get_probe().format(
        &Hint::new(),
        media,
        &options,
        &MetadataOptions::default(),
    );
    let mut format = match probed {
        Ok(probed) => probed.format,
        Err(error) => return if is_read_error(&error) { None } else { none() },
    };
    let Some(track) = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
    else {
        return none();
    };
    let (track_id, params) = (track.id, track.codec_params.clone());
    let rate = params.sample_rate.unwrap_or(44_100);
    let time_base = params.time_base.unwrap_or_else(|| TimeBase::new(1, rate));
    let codec = symphonia::default::get_codecs().make(&params, &DecoderOptions::default());
    let (Ok(mut decoder), true) = (codec, (8_000..=192_000).contains(&rate)) else {
        return none();
    };

    // Playback gives the processor two channels, so one channel counts twice here too.
    let mut scan = Box::new(Scan::new(rate as usize, 2));
    let mut frames = 0u64;
    loop {
        if !go_on() {
            return None;
        }
        let packet = match format.next_packet() {
            Ok(packet) if packet.track_id() == track_id => packet,
            Ok(_) => continue,
            Err(SymphoniaError::IoError(error))
                if error.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                return Some(GainMap::new(scan.finish()));
            }
            Err(error) => return if is_read_error(&error) { None } else { none() },
        };
        let time = time_base.calc_time(packet.ts());
        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(_) => return none(),
        };
        let spec = *decoded.spec();
        if spec.rate != rate {
            return none();
        }

        // Playback takes its Position from the packets. Fill what damaged ones left
        // out, so later gains stay on their source time.
        let at = time.seconds as f64 + time.frac;
        let gap = at - frames as f64 / f64::from(rate);
        if !(-1.0..LONGEST_GAP).contains(&gap) {
            return none();
        }
        if gap > 0.01 {
            let missing = (gap * f64::from(rate)).round() as usize;
            if !push(&mut scan, std::iter::repeat_n([0.0; 2], missing)) {
                return none();
            }
            frames += missing as u64;
        }

        let channels = spec.channels.count().max(1);
        let mut samples = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        samples.copy_interleaved_ref(decoded);
        let packet = samples.samples().chunks_exact(channels);
        frames += packet.len() as u64;
        let stereo = packet.map(|frame| match *frame {
            [left, right, ..] => [left, right],
            [one] => [one; 2],
            [] => [0.0; 2],
        });
        if !push(&mut scan, stereo) {
            return none();
        }
    }
}

/// False for samples or a length that the scanner does not take.
fn push(scan: &mut Scan, mut frames: impl Iterator<Item = [f32; 2]>) -> bool {
    loop {
        let mut filled = 0;
        for (slot, frame) in scan
            .input
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .zip(&mut frames)
        {
            *slot = frame;
            filled += 2;
        }
        if filled == 0 {
            return true;
        }
        if !scan.push(filled) {
            return false;
        }
    }
}

/// The disk failed, not the audio, so another try can work.
fn is_read_error(error: &SymphoniaError) -> bool {
    matches!(error, SymphoniaError::IoError(e) if e.kind() != std::io::ErrorKind::UnexpectedEof)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_scan_stops_at_the_packet_where_it_is_told_to() {
        let name = format!("podlist-gain-scan-{}.audio", std::process::id());
        let audio = std::env::temp_dir().join(name);
        let mut wav = b"RIFF".to_vec();
        wav.extend_from_slice(&(36u32 + 64_000).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        for word in [16u32, 1 | 1 << 16, 8_000, 16_000, 2 | 16 << 16] {
            wav.extend_from_slice(&word.to_le_bytes());
        }
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&64_000u32.to_le_bytes());
        wav.resize(44 + 64_000, 1);
        fs::write(&audio, wav).unwrap();

        let mut packets = 0;
        let whole = scan(&audio, || {
            packets += 1;
            true
        });
        assert!(whole.is_some_and(|map| !map.is_empty()));
        assert!(packets > 2);
        for stop in 0..packets {
            let mut left = stop;
            let stopped = scan(&audio, || {
                left -= 1;
                left >= 0
            });
            assert_eq!(stopped, None);
        }
        fs::remove_file(audio).unwrap();
    }
}
