//! Streamed audio kept on disk for as long as one Library is open, so going back
//! and starting the next Entry don't fetch it again.
//!
//! Every Library has its own cache, in its own directory. It starts empty, deletes
//! what an earlier run left and is deleted when the Library closes. Files are
//! numbered inside a randomly named directory: what they hold is known only in
//! memory, so no address, Episode or credential can be read from a name.

use super::CHUNK_SIZE;
use crate::domain::stream_policy::{SourceIdentity, disk_cache_limit, may_write_cache};
use std::collections::HashMap;
use std::collections::hash_map::RandomState;
use std::fs;
use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How long one look at the free space is trusted. Little is written in between.
const RECHECK: Duration = Duration::from_secs(30);

type FreeSpace = Box<dyn Fn(&Path) -> Option<u64> + Send + Sync>;

/// One version of one address. The Library is the cache itself.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct StreamKey {
    pub url: String,
    /// When the feed last changed the enclosure, which a host may not reveal.
    pub updated_at: Option<i64>,
}

/// Cheap to clone. All clones are the same cache.
#[derive(Clone)]
pub struct StreamCache {
    inner: Arc<Inner>,
}

struct Inner {
    /// Holds nothing but this cache's directories.
    root: PathBuf,
    dir: PathBuf,
    free: FreeSpace,
    state: Mutex<State>,
    /// Players waiting for their host. Audio fetched ahead makes way for them.
    waiting: AtomicUsize,
}

#[derive(Default)]
struct State {
    files: HashMap<StreamKey, CachedFile>,
    /// By [`CachedFile::id`] and the chunk's index.
    chunks: HashMap<(u64, u64), Chunk>,
    bytes: u64,
    limit: u64,
    writable: bool,
    measured: Option<Instant>,
    next: u64,
    closed: bool,
}

struct CachedFile {
    id: u64,
    identity: SourceIdentity,
}

#[derive(Clone, Copy)]
struct Chunk {
    /// Names never come back, so deleting an old chunk can't take a new one with it.
    name: u64,
    length: u64,
    used: u64,
}

impl State {
    fn number(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    fn find(&self, key: &StreamKey, identity: &SourceIdentity) -> Option<u64> {
        self.files
            .get(key)
            .filter(|file| &file.identity == identity)
            .map(|file| file.id)
    }

    /// Drop the chunks used longest ago until `room` more bytes fit. Returns their names.
    fn make_room(&mut self, room: u64) -> Vec<u64> {
        let mut dropped = Vec::new();
        while self.bytes + room > self.limit
            && let Some((&at, _)) = self.chunks.iter().min_by_key(|(_, chunk)| chunk.used)
        {
            dropped.extend(self.remove(at));
        }
        dropped
    }

    fn remove(&mut self, at: (u64, u64)) -> Option<u64> {
        let chunk = self.chunks.remove(&at)?;
        self.bytes -= chunk.length;
        Some(chunk.name)
    }

    fn forget(&mut self, key: &StreamKey) -> Vec<u64> {
        let Some(file) = self.files.remove(key) else {
            return Vec::new();
        };
        let old: Vec<_> = self
            .chunks
            .keys()
            .filter(|(id, _)| *id == file.id)
            .copied()
            .collect();
        old.into_iter().filter_map(|at| self.remove(at)).collect()
    }
}

/// What is known about a file before its host is asked.
pub(super) struct Held {
    pub identity: SourceIdentity,
    pub length: u64,
    /// The chunk to ask for first. None when all of the file is here.
    pub missing: Option<u64>,
}

impl StreamCache {
    pub(super) fn root(&self) -> &Path {
        &self.inner.root
    }

    /// Touches no disk until something is streamed, except to delete an earlier run's audio.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self::with_free_space(root, free_space)
    }

    /// `free` gives the bytes free where the path is. None, when it can't tell, keeps
    /// audio in memory only.
    pub fn with_free_space(
        root: impl Into<PathBuf>,
        free: impl Fn(&Path) -> Option<u64> + Send + Sync + 'static,
    ) -> Self {
        let root = root.into();
        // Enough to be unique; the name only has to say nothing.
        let run = RandomState::new().build_hasher().finish();
        let dir = root.join(format!("{run:016x}"));
        let cache = Self {
            inner: Arc::new(Inner {
                dir: dir.clone(),
                root: root.clone(),
                free: Box::new(free),
                state: Mutex::default(),
                waiting: AtomicUsize::new(0),
            }),
        };
        if root.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            in_background(move || {
                for entry in fs::read_dir(&root).into_iter().flatten().flatten() {
                    // A Library from an older release may contain unrelated
                    // folders. Only retire directories named by this cache.
                    let name = entry.file_name();
                    let bytes = name.as_encoded_bytes();
                    if bytes.len() == 16
                        && bytes.iter().all(u8::is_ascii_hexdigit)
                        && entry.file_type().is_ok_and(|t| t.is_dir())
                        && entry.path() != dir
                    {
                        let _ = fs::remove_dir_all(entry.path());
                    }
                }
            });
        }
        cache
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.inner
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn path(&self, name: u64) -> PathBuf {
        self.inner.dir.join(format!("{name:x}"))
    }

    fn delete(&self, names: Vec<u64>) {
        for name in names {
            let _ = fs::remove_file(self.path(name));
        }
    }

    /// Bytes on disk.
    pub fn bytes(&self) -> u64 {
        self.state().bytes
    }

    /// Nothing is read or written from here on, whoever still holds a clone. The
    /// audio is deleted before this returns.
    pub fn close(&self) {
        {
            let mut state = self.state();
            *state = State {
                closed: true,
                ..Default::default()
            };
        }
        let _ = fs::remove_dir_all(&self.inner.dir);
        // Only when nothing else is in it.
        let _ = fs::remove_dir(&self.inner.root);
    }

    pub(super) fn is_closed(&self) -> bool {
        self.state().closed
    }

    /// Whether audio may be written, from a recent look at the free space.
    pub(super) fn has_room(&self) -> bool {
        {
            let mut state = self.state();
            if state.closed {
                return false;
            }
            if state.measured.is_some_and(|at| at.elapsed() < RECHECK) {
                return state.writable;
            }
            // Others use the last answer while this one is found.
            state.measured = Some(Instant::now());
        }
        // The Library's directory exists before the cache's own does.
        let place = self.inner.root.ancestors().find(|path| path.is_dir());
        let free = place.and_then(|path| (self.inner.free)(path));
        let mut state = self.state();
        state.writable = free.is_some_and(may_write_cache);
        let mut dropped = Vec::new();
        if let Some(free) = free {
            state.limit = disk_cache_limit(free.saturating_add(state.bytes));
            dropped = state.make_room(0);
        }
        let writable = state.writable && !state.closed;
        drop(state);
        self.delete(dropped);
        writable
    }

    pub(super) fn held(&self, key: &StreamKey) -> Option<Held> {
        let state = self.state();
        let file = state.files.get(key)?;
        let length = file.identity.total.filter(|&total| total > 0)?;
        let last = (length - 1) / CHUNK_SIZE;
        let has = |index: u64| state.chunks.contains_key(&(file.id, index));
        // A host can advertise a huge length while only the first chunk
        // is cached. Bound the lookup by the cache, not the reported length.
        let newest = state
            .chunks
            .keys()
            .filter_map(|&(id, index)| (id == file.id && index <= last).then_some(index))
            .max()?;
        // Playback most likely goes on where the audio held stops.
        let missing = if newest < last {
            Some(newest + 1)
        } else {
            (0..last).rev().find(|&index| !has(index))
        };
        Some(Held {
            identity: file.identity.clone(),
            length,
            missing,
        })
    }

    pub(super) fn has(&self, key: &StreamKey, identity: &SourceIdentity, index: u64) -> bool {
        let state = self.state();
        state
            .find(key, identity)
            .is_some_and(|id| state.chunks.contains_key(&(id, index)))
    }

    /// Keep a chunk as if it had just been read. False when it isn't here.
    pub(super) fn touch(&self, key: &StreamKey, identity: &SourceIdentity, index: u64) -> bool {
        self.state().used(key, identity, index).is_some()
    }

    /// The bytes of chunk `index`, only if they came from the file `identity` names.
    pub(super) fn read(
        &self,
        key: &StreamKey,
        identity: &SourceIdentity,
        index: u64,
    ) -> Option<Vec<u8>> {
        let (id, chunk) = self.state().used(key, identity, index)?;
        let bytes = fs::read(self.path(chunk.name)).ok();
        if let Some(bytes) = bytes
            && bytes.len() as u64 == chunk.length
        {
            return Some(bytes);
        }
        // Something else deleted or cut it. Its host still has it.
        let mut state = self.state();
        if state
            .chunks
            .get(&(id, index))
            .is_some_and(|now| now.name == chunk.name)
        {
            state.remove((id, index));
        }
        None
    }

    /// Keep a chunk if there is room. Bytes of another version of the file are dropped,
    /// so one entry never mixes two. False when it wasn't kept.
    pub(super) fn put(
        &self,
        key: &StreamKey,
        identity: &SourceIdentity,
        index: u64,
        bytes: &[u8],
    ) -> bool {
        let length = bytes.len() as u64;
        if length == 0 || !self.has_room() {
            return false;
        }
        let (at, name, dropped) = {
            let mut state = self.state();
            if state.closed || length > state.limit {
                return false;
            }
            let mut dropped = Vec::new();
            let id = match state.find(key, identity) {
                Some(id) => id,
                None => {
                    dropped = state.forget(key);
                    let id = state.number();
                    let identity = identity.clone();
                    state.files.insert(key.clone(), CachedFile { id, identity });
                    id
                }
            };
            if state.chunks.contains_key(&(id, index)) {
                return true;
            }
            dropped.extend(state.make_room(length));
            // Held for this chunk while it is written.
            state.bytes += length;
            ((id, index), state.number(), dropped)
        };
        self.delete(dropped);
        let path = self.path(name);
        let written = fs::create_dir_all(&self.inner.dir).and_then(|()| fs::write(&path, bytes));

        let mut state = self.state();
        if state.closed {
            drop(state);
            let _ = fs::remove_dir_all(&self.inner.dir);
            let _ = fs::remove_dir(&self.inner.root);
            return false;
        }
        let current = state.files.values().any(|file| file.id == at.0);
        if written.is_ok() && current && !state.chunks.contains_key(&at) {
            let used = state.number();
            state.chunks.insert(at, Chunk { name, length, used });
            return true;
        }
        state.bytes -= length;
        if written.is_err() {
            // Full, whatever the last look said. Look again before writing more.
            state.writable = false;
        }
        drop(state);
        let _ = fs::remove_file(path);
        false
    }

    /// Drop a file whose host now serves something else.
    pub(super) fn forget(&self, key: &StreamKey) {
        let dropped = self.state().forget(key);
        self.delete(dropped);
    }

    pub(super) fn wait_for_host(&self) -> Waiting {
        self.inner.waiting.fetch_add(1, Ordering::SeqCst);
        Waiting(self.inner.clone())
    }

    pub(super) fn playback_waits(&self) -> bool {
        self.inner.waiting.load(Ordering::SeqCst) > 0
    }
}

impl State {
    fn used(
        &mut self,
        key: &StreamKey,
        identity: &SourceIdentity,
        index: u64,
    ) -> Option<(u64, Chunk)> {
        let id = self.find(key, identity)?;
        let now = self.number();
        let chunk = self.chunks.get_mut(&(id, index))?;
        chunk.used = now;
        Some((id, *chunk))
    }
}

pub(super) struct Waiting(Arc<Inner>);

impl Drop for Waiting {
    fn drop(&mut self) {
        self.0.waiting.fetch_sub(1, Ordering::SeqCst);
    }
}

fn in_background(work: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new()
        .name("podlist-stream-cache".into())
        .spawn(work);
}

/// Query the volume containing the Library, respecting the current user's quota.
/// If it cannot be measured, keep streaming from memory only.
fn free_space(path: &Path) -> Option<u64> {
    fs4::available_space(path).ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;

    const MB: u64 = 1024 * 1024;

    struct Dir(PathBuf);

    impl Dir {
        fn new() -> Self {
            let id = RandomState::new().build_hasher().finish();
            let dir = std::env::temp_dir().join(format!("podlist-cache-{id:x}"));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn files(&self) -> Vec<PathBuf> {
            let children = |dir: &Path| -> Vec<PathBuf> {
                let entries = fs::read_dir(dir).into_iter().flatten().flatten();
                entries.map(|entry| entry.path()).collect()
            };
            let runs = children(&self.0.join("streams"));
            runs.iter().flat_map(|run| children(run)).collect()
        }

        fn cache(&self, free: u64) -> (StreamCache, Arc<AtomicU64>) {
            let free = Arc::new(AtomicU64::new(free));
            let seen = free.clone();
            let cache = StreamCache::with_free_space(self.0.join("streams"), move |_| {
                Some(seen.load(Ordering::SeqCst))
            });
            (cache, free)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn key(name: &str) -> StreamKey {
        StreamKey {
            url: format!("https://host.example/{name}?token=private"),
            updated_at: Some(1),
        }
    }

    fn file(tag: &str) -> SourceIdentity {
        SourceIdentity {
            validator: Some(tag.into()),
            total: Some(1000 * CHUNK_SIZE),
        }
    }

    fn chunk(byte: u8) -> Vec<u8> {
        vec![byte; CHUNK_SIZE as usize]
    }

    fn look_again(cache: &StreamCache) {
        cache.state().measured = None;
    }

    #[test]
    fn the_least_recently_used_audio_makes_room() {
        let dir = Dir::new();
        // A twentieth of what is free: 16 MB, or 256 chunks.
        let (cache, _) = dir.cache(320 * MB);
        for index in 0..256 {
            assert!(cache.put(&key("a"), &file("1"), index, &chunk(1)));
        }
        assert_eq!(cache.bytes(), 16 * MB);
        assert!(cache.touch(&key("a"), &file("1"), 0));
        assert!(cache.put(&key("b"), &file("1"), 0, &chunk(2)));
        assert!(cache.has(&key("a"), &file("1"), 0));
        assert!(!cache.has(&key("a"), &file("1"), 1));
        assert_eq!((cache.bytes(), dir.files().len()), (16 * MB, 256));
    }

    #[test]
    fn little_free_space_stops_writing_and_gives_some_back() {
        let dir = Dir::new();
        let (cache, free) = dir.cache(299 * MB);
        assert!(!cache.put(&key("a"), &file("1"), 0, &chunk(1)));
        assert_eq!(dir.files().len(), 0);
        free.store(2000 * MB, Ordering::SeqCst);
        look_again(&cache);
        for index in 0..320 {
            assert!(cache.put(&key("a"), &file("1"), index, &chunk(1)));
        }
        free.store(100 * MB, Ordering::SeqCst);
        look_again(&cache);
        assert!(!cache.put(&key("a"), &file("1"), 999, &chunk(1)));
        // 20 MB of its own and 100 MB free allow 6 MB.
        assert_eq!((cache.bytes(), dir.files().len()), (6 * MB, 96));
        // What is left still plays.
        assert_eq!(cache.read(&key("a"), &file("1"), 319), Some(chunk(1)));
    }

    #[test]
    fn unknown_free_space_keeps_audio_off_the_disk() {
        let dir = Dir::new();
        let cache = StreamCache::with_free_space(dir.0.join("streams"), |_| None);
        assert!(!cache.has_room());
        assert!(!cache.put(&key("a"), &file("1"), 0, &chunk(1)));
        assert!(!dir.0.join("streams").exists());
    }

    #[test]
    fn versions_are_never_mixed() {
        let dir = Dir::new();
        let (cache, _) = dir.cache(1000 * MB);
        cache.put(&key("a"), &file("1"), 0, &chunk(1));
        assert_eq!(cache.read(&key("a"), &file("2"), 0), None);
        cache.put(&key("a"), &file("2"), 1, &chunk(2));
        assert_eq!(cache.read(&key("a"), &file("1"), 0), None);
        assert_eq!(cache.read(&key("a"), &file("2"), 0), None);
        assert_eq!(cache.read(&key("a"), &file("2"), 1), Some(chunk(2)));
        // The feed replaced the enclosure at the same address.
        let newer = StreamKey {
            updated_at: Some(2),
            ..key("a")
        };
        assert!(cache.held(&newer).is_none());
        assert_eq!(dir.files().len(), 1);
    }

    #[test]
    fn damaged_or_missing_files_are_not_served() {
        let dir = Dir::new();
        let (cache, _) = dir.cache(1000 * MB);
        cache.put(&key("a"), &file("1"), 0, &chunk(1));
        fs::write(&dir.files()[0], b"cut").unwrap();
        assert_eq!(cache.read(&key("a"), &file("1"), 0), None);
        assert!(!cache.has(&key("a"), &file("1"), 0));
        assert!(cache.put(&key("a"), &file("1"), 0, &chunk(1)));
        let _ = fs::remove_dir_all(dir.0.join("streams"));
        assert_eq!(cache.read(&key("a"), &file("1"), 0), None);
        assert!(cache.put(&key("a"), &file("1"), 0, &chunk(1)));
        assert_eq!(cache.bytes(), CHUNK_SIZE);
    }

    #[test]
    fn names_say_nothing_and_closing_leaves_nothing() {
        let dir = Dir::new();
        let (cache, _) = dir.cache(1000 * MB);
        cache.put(&key("private-episode"), &file("1"), 0, &chunk(1));
        for path in dir.files() {
            let inside = path.strip_prefix(&dir.0).unwrap().to_string_lossy();
            let name = inside.strip_prefix("streams").unwrap();
            assert!(
                name.chars()
                    .all(|c| c.is_ascii_hexdigit() || std::path::is_separator(c)),
                "{name}"
            );
        }
        let clone = cache.clone();
        cache.close();
        assert!(!dir.0.join("streams").exists());
        assert!(!clone.put(&key("a"), &file("1"), 0, &chunk(1)));
        assert_eq!(clone.read(&key("private-episode"), &file("1"), 0), None);
        assert!(!dir.0.join("streams").exists());
    }

    #[test]
    fn an_earlier_run_is_deleted() {
        let dir = Dir::new();
        let (old, _) = dir.cache(1000 * MB);
        old.put(&key("a"), &file("1"), 0, &chunk(1));
        let other = dir.0.join("streams").join("downloads");
        fs::create_dir(&other).unwrap();
        fs::write(other.join("episode"), b"stored").unwrap();
        let (new, _) = dir.cache(1000 * MB);
        for _ in 0..500 {
            if !old.inner.dir.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!old.inner.dir.exists());
        assert_eq!(fs::read(other.join("episode")).unwrap(), b"stored");
        assert!(new.put(&key("a"), &file("1"), 0, &chunk(1)));
    }

    #[test]
    fn sparse_audio_uses_the_newest_cached_chunk_even_for_huge_lengths() {
        let dir = Dir::new();
        let (cache, _) = dir.cache(1000 * MB);
        let mut identity = file("1");
        identity.total = Some(u64::MAX);
        assert!(cache.put(&key("a"), &identity, 7, &chunk(1)));
        assert!(cache.put(&key("a"), &identity, 0, &chunk(2)));
        assert_eq!(cache.held(&key("a")).unwrap().missing, Some(8));
    }

    #[test]
    fn free_space_uses_the_cache_volume() {
        let dir = Dir::new();
        assert!(free_space(&dir.0).is_some());
        let cache = StreamCache::new(dir.0.join("streams"));
        assert_eq!(
            cache.has_room(),
            free_space(&dir.0).is_some_and(may_write_cache)
        );
    }
}
