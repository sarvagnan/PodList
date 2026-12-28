//! Symphonia `MediaSource` adapters for local files, in-memory buffers, and
//! HTTP byte-range streams.

mod cache;
mod connector;
mod host;
mod loader;
mod prefetch;

pub use cache::StreamCache;
pub use prefetch::Prefetched;

use crate::domain::stream_policy::MAX_WHOLE_BYTES;
use cache::StreamKey;
use loader::{AHEAD, Loader};
use std::fmt;
use std::fs::File;
use std::io::{self, Cursor, Read, Seek, SeekFrom};
use std::ops::Range;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};
use symphonia::core::io::MediaSource;

const CHUNK_SIZE: u64 = 64 * 1024;

#[derive(Clone)]
pub enum AudioInput {
    LocalFile {
        path: PathBuf,
        hint: Option<String>,
    },
    /// Streamed with a small window in memory and nothing loaded ahead.
    RemoteUrl {
        url: String,
        bearer: Option<String>,
        hint: Option<String>,
    },
    /// Streamed through a Library's [`StreamCache`].
    Stream {
        request: StreamRequest,
        hint: Option<String>,
    },
    Memory {
        bytes: Vec<u8>,
        hint: Option<String>,
    },
}

/// Addresses can carry a listener's private feed token, so logs get neither those nor
/// the credential.
impl fmt::Debug for AudioInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::LocalFile { .. } => "LocalFile",
            Self::RemoteUrl { .. } => "RemoteUrl",
            Self::Stream { .. } => "Stream",
            Self::Memory { .. } => "Memory",
        };
        f.debug_struct(name)
            .field("hint", &self.hint())
            .finish_non_exhaustive()
    }
}

impl AudioInput {
    pub fn hint(&self) -> Option<&str> {
        match self {
            Self::LocalFile { hint, .. }
            | Self::RemoteUrl { hint, .. }
            | Self::Stream { hint, .. }
            | Self::Memory { hint, .. } => hint.as_deref(),
        }
    }

    pub fn is_local(&self) -> bool {
        !matches!(self, Self::RemoteUrl { .. } | Self::Stream { .. })
    }

    /// The request behind audio from a host. Clones of it are openings of one stream.
    pub(super) fn stream(&self) -> Option<StreamRequest> {
        match self {
            Self::Stream { request, .. } => Some(request.clone()),
            Self::RemoteUrl { url, bearer, .. } => {
                Some(StreamRequest::uncached(url.clone(), bearer.clone()))
            }
            Self::LocalFile { .. } | Self::Memory { .. } => None,
        }
    }

    pub fn open(self) -> io::Result<Box<dyn MediaSource>> {
        match self {
            Self::LocalFile { path, .. } => Ok(Box::new(File::open(path)?)),
            Self::Memory { bytes, .. } => Ok(Box::new(Cursor::new(bytes))),
            Self::RemoteUrl { url, bearer, .. } => {
                Ok(Box::new(HttpRangeSource::open(url, bearer)?))
            }
            Self::Stream { request, .. } => Ok(Box::new(request.open()?)),
        }
    }

    /// [`Self::open`], with what is known about a file that comes from a host.
    pub(super) fn open_watched(self) -> io::Result<(Box<dyn MediaSource>, Option<Arrival>)> {
        match self.stream() {
            Some(request) => {
                let source = request.open()?;
                let arrival = Arrival {
                    loader: source.loader.clone(),
                    scan_budget: Duration::from_millis(150),
                };
                Ok((Box::new(source), Some(arrival)))
            }
            None => Ok((self.open()?, None)),
        }
    }
}

/// What is here of a file from a host.
#[derive(Clone)]
pub(super) struct Arrival {
    loader: Arc<Loader>,
    pub(super) scan_budget: Duration,
}

impl Arrival {
    pub fn bind_index(&self) -> Option<super::seek_index::Key> {
        self.loader.bind_index()
    }

    pub fn extend_index(&self, index: &mut super::seek_index::Index, target: u64) {
        // One budget for the entire seek, including waits between batches.
        const SCAN: u64 = 8 * 1024 * 1024;
        let deadline = Instant::now() + self.scan_budget;
        let Some(start) = index.missing_before(target) else {
            return;
        };
        let first = start / CHUNK_SIZE;
        while let Some(at) = index.missing_before(target) {
            let chunk = at / CHUNK_SIZE;
            if chunk - first >= SCAN / CHUNK_SIZE {
                break;
            }
            let Some(bytes) = self.loader.for_index(at, deadline) else {
                break;
            };
            index.observe(chunk * CHUNK_SIZE, &bytes);
            if index.missing_before(target) == Some(at) {
                break;
            }
        }
    }

    /// The rest is still on its way, and can't be asked for sooner.
    pub fn is_arriving(&self) -> bool {
        self.loader.is_arriving()
    }

    /// These bytes are here already.
    pub fn holds(&self, bytes: Range<u64>) -> bool {
        self.loader.holds(bytes)
    }

    /// It ended without the host saying that this is the end.
    pub fn may_be_cut(&self) -> bool {
        self.loader.may_be_cut()
    }
}

/// Audio to stream or prefetch, and the Library's cache it goes through.
#[derive(Clone)]
pub struct StreamRequest {
    key: StreamKey,
    bearer: Option<String>,
    cache: Option<StreamCache>,
    /// Chunks to load past the one being read.
    ahead: u64,
    control: StreamControl,
    history: Arc<History>,
    reader: StreamReader,
}

impl StreamRequest {
    /// `updated_at` is when the feed last changed this enclosure. Audio from before
    /// then is never used.
    pub fn new(
        url: String,
        bearer: Option<String>,
        updated_at: Option<i64>,
        cache: StreamCache,
    ) -> Self {
        Self {
            key: StreamKey { url, updated_at },
            cache: Some(cache),
            ahead: AHEAD,
            ..Self::uncached(String::new(), bearer)
        }
    }

    /// With a small window in memory and nothing loaded ahead.
    fn uncached(url: String, bearer: Option<String>) -> Self {
        Self {
            key: StreamKey {
                url,
                updated_at: None,
            },
            bearer,
            cache: None,
            ahead: 0,
            control: StreamControl::default(),
            history: Arc::default(),
            reader: StreamReader::default(),
        }
    }

    /// The same stream for `reader`, which can be ended without ending the stream.
    pub(super) fn read_by(&self, reader: &StreamReader) -> Self {
        Self {
            reader: reader.clone(),
            ..self.clone()
        }
    }

    /// Whether the next opening takes one response for all of it, because its host
    /// changed the audio too often to join two.
    pub(super) fn needs_whole(&self) -> bool {
        self.history.needs_whole()
    }

    pub fn control(&self) -> StreamControl {
        self.control.clone()
    }

    /// Whether both would play the same version of the same audio.
    pub fn same_audio(&self, other: &Self) -> bool {
        self.key == other.key
    }

    pub fn open(self) -> io::Result<HttpRangeSource> {
        let source = {
            let reader = self.reader.clone();
            let mut state = reader.state();
            if state.ended {
                return Err(stopped());
            }
            let source = state.taken_over.take().unwrap_or_else(|| {
                let control = self.control.clone();
                let source = HttpRangeSource::new(Loader::new(self), 0);
                control.attach(&source.loader);
                source
            });
            // Still locked, so a reader that was ended can't replace its successor.
            state.loader = Arc::downgrade(&source.loader);
            source
        };
        source.loader.part(0, source.reader, false)?;
        Ok(source)
    }
}

/// What a host did to one stream, however often that was opened. Without it every opening
/// would give a host that always changes the audio the same chance to do so again.
#[derive(Default)]
struct History(Mutex<Changes>);

#[derive(Clone, Copy, Default)]
struct Changes {
    count: u32,
    /// The last version doesn't fit in memory.
    too_large: bool,
}

impl History {
    fn changes(&self) -> MutexGuard<'_, Changes> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The audio, `length` bytes of it, was replaced while it was needed.
    fn add_change(&self, length: u64) -> io::Error {
        let mut changes = self.changes();
        changes.count = changes.count.saturating_add(1);
        changes.too_large = length > MAX_WHOLE_BYTES;
        io::Error::new(
            io::ErrorKind::InvalidData,
            AudioChanged {
                hopeless: changes.count > 1 && changes.too_large,
            },
        )
    }

    /// A host that changes the file again and again is only consistent within one
    /// response. One that is too large for that has to settle first.
    fn needs_whole(&self) -> bool {
        let changes = self.changes();
        changes.count > 1 && !changes.too_large
    }
}

/// One opening of a stream. The player ends it when it wants to be elsewhere, which lets
/// go of its request at once and leaves the [`StreamRequest`] and later openings alone.
#[derive(Clone, Default)]
pub(super) struct StreamReader {
    state: Arc<Mutex<ReaderState>>,
    /// Held by its threads for as long as they may wait for a host.
    threads: Weak<()>,
}

#[derive(Default)]
struct ReaderState {
    ended: bool,
    loader: Weak<Loader>,
    /// From the reader before this one, until this one is opened.
    taken_over: Option<HttpRangeSource>,
}

impl StreamReader {
    pub fn new(threads: &Arc<()>, taken_over: Option<HttpRangeSource>) -> Self {
        let loader = taken_over
            .as_ref()
            .map_or_else(Weak::new, |source| Arc::downgrade(&source.loader));
        Self {
            state: Arc::new(Mutex::new(ReaderState {
                ended: false,
                loader,
                taken_over,
            })),
            threads: Arc::downgrade(threads),
        }
    }

    fn state(&self) -> MutexGuard<'_, ReaderState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A read that waits for the host fails at once, and its request ends.
    pub fn end(&self) {
        let (loader, taken_over) = {
            let mut state = self.state();
            state.ended = true;
            (std::mem::take(&mut state.loader), state.taken_over.take())
        };
        if let Some(loader) = loader.upgrade() {
            loader.close();
        }
        drop(taken_over);
    }

    /// [`Self::end`], but keep a file that only comes from its start and is on its way.
    /// It is for the next reader, from its first byte.
    pub fn hand_over(&self) -> Option<HttpRangeSource> {
        let mut state = self.state();
        let loader = state.loader.upgrade()?;
        let reader = loader.hand_over()?;
        state.ended = true;
        state.loader = Weak::new();
        Some(HttpRangeSource::new(loader, reader))
    }
}

/// How much of a stream is loaded, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Loaded {
    /// From where the decoder reads, without a gap.
    pub ahead: u64,
    pub total: u64,
    /// The decoder is waiting for the host now.
    pub waiting: bool,
}

/// Watches and ends a stream from another thread than the one that plays it.
#[derive(Clone, Default)]
pub struct StreamControl {
    state: Arc<Mutex<ControlState>>,
}

#[derive(Default)]
struct ControlState {
    cancelled: bool,
    loader: Weak<Loader>,
}

impl StreamControl {
    fn attach(&self, loader: &Arc<Loader>) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.loader = Arc::downgrade(loader);
        if state.cancelled {
            loader.close();
        }
    }

    /// Ends the stream for good, before or after it is opened. A read that waits for the
    /// host fails at once.
    pub fn cancel(&self) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.cancelled = true;
        if let Some(loader) = state.loader.upgrade() {
            loader.close();
        }
    }

    /// None until the host has described the file, and after the player dropped it.
    pub fn loaded(&self) -> Option<Loaded> {
        let loader = self
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .loader
            .upgrade()?;
        loader.loaded()
    }
}

#[derive(Debug, Default)]
struct AudioChanged {
    /// It does so again and again, and one response can't hold all of it.
    hopeless: bool,
}

impl fmt::Display for AudioChanged {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.hopeless {
            "Audio keeps changing on its host and is too large to stream in one piece. \
             Download it instead"
        } else {
            "Audio changed on its host. Press Play to continue with the new version"
        })
    }
}

impl std::error::Error for AudioChanged {}

fn changed() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, AudioChanged::default())
}

fn stopped() -> io::Error {
    io::Error::other("Streaming was stopped")
}

pub(super) fn is_changed(error: &io::Error) -> bool {
    error.get_ref().is_some_and(|e| e.is::<AudioChanged>())
}

/// HTTP `MediaSource` for podcast streaming.
///
/// `domain::stream_policy` decides what each response means. When a host's ranges
/// can't be used, the file is held in memory instead so seeking still works. It plays
/// while it arrives, and a seek past that waits for the host to get there. Only the end
/// tells how long a file is when its host doesn't.
/// Audio that changes on its host fails the read, so it is never silently joined to
/// what came before. The next read, such as after pressing Play, takes the new file.
///
/// Failures never use `ErrorKind::UnexpectedEof`: the decoder takes that as the
/// end of the Episode, which would mark it Played.
pub struct HttpRangeSource {
    loader: Arc<Loader>,
    /// Its number there.
    reader: u64,
    pos: u64,
    /// The file changed since the last seek, so its end says nothing about `pos`.
    moved: bool,
}

impl HttpRangeSource {
    /// A stream of its own, with no cache on disk and nothing loaded ahead.
    pub fn open(url: String, bearer: Option<String>) -> io::Result<Self> {
        StreamRequest::uncached(url, bearer).open()
    }

    fn new(loader: Arc<Loader>, reader: u64) -> Self {
        Self {
            loader,
            reader,
            pos: 0,
            moved: false,
        }
    }
}

impl Drop for HttpRangeSource {
    fn drop(&mut self) {
        self.loader.leave(self.reader);
    }
}

impl Read for HttpRangeSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let ends_before = |length| !self.moved && self.pos >= length;
        if buf.is_empty() || self.loader.length().is_some_and(ends_before) {
            return Ok(0);
        }
        let part = self
            .loader
            .part(self.pos, self.reader, true)
            .inspect_err(|error| self.moved |= is_changed(error))?;
        if part.ended {
            return Ok(0);
        }
        let available = part
            .bytes
            .get(part.offset..)
            .filter(|bytes| !bytes.is_empty())
            .ok_or_else(|| io::Error::other("Streamed audio is missing bytes"))?;
        let n = available.len().min(buf.len());
        buf[..n].copy_from_slice(&available[..n]);
        self.pos += n as u64;
        // Inside the new version, whose end is the end again.
        self.moved = false;
        Ok(n)
    }
}

impl Seek for HttpRangeSource {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let length = match pos {
            SeekFrom::End(_) => Some(self.loader.whole_length(self.reader)?),
            _ => self.loader.length(),
        };
        let next = match pos {
            SeekFrom::Start(p) => Some(p),
            SeekFrom::End(off) => length.and_then(|length| length.checked_add_signed(off)),
            SeekFrom::Current(off) => self.pos.checked_add_signed(off),
        };
        let next = next.ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "cannot seek before start of stream",
            )
        })?;
        self.pos = length.map_or(next, |length| next.min(length));
        self.moved = false;
        Ok(self.pos)
    }
}

impl MediaSource for HttpRangeSource {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        self.loader.length()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::playback::DecoderError;
    use symphonia::core::errors::Error as SymphoniaError;

    #[test]
    fn only_a_version_change_can_restart_the_stream() {
        let decode = |error| DecoderError::from(SymphoniaError::IoError(error));
        let same_text = io::Error::new(io::ErrorKind::InvalidData, changed().to_string());
        assert!(!decode(same_text).audio_changed());
        assert!(decode(changed()).audio_changed());
        assert!(!decode(changed()).seek_refused());
        assert!(!decode(io::Error::other("end of stream")).seek_refused());
        assert!(decode(io::ErrorKind::UnexpectedEof.into()).seek_refused());
    }
}
