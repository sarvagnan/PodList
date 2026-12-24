//! Runs that wait in a file to become one segment. Together they are too large for memory, and a
//! segment for each would make searches slower.

use super::postings::Run;
use super::segment::{put_varint, varint};
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::fs::{File, OpenOptions, remove_file};
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// Written at once, and about what the end of a run is written with.
const WRITE: usize = 256 << 10;
/// Read ahead from all runs of a segment together, and from each at least and at most.
const READ_ALL: usize = 1 << 20;
const READ: (usize, usize) = (4 << 10, 32 << 10);
/// Another file is begun after this much, so that the room of runs that are done is given back.
const FILE: u64 = 32 << 20;
/// The longest that what comes before the deltas of a list can be: its trigram less the one before,
/// its first rowid and the length of the deltas.
const HEADER: usize = 27;

/// Consecutive Episodes, what a segment of them adds to the index, and where their lists are.
pub(super) struct Part {
    /// How many waited.
    pub waiting: usize,
    /// The last rowid.
    pub last: i64,
    /// Episodes and the trigrams of each column.
    pub totals: [u64; 3],
    /// The count of changes when their text was read.
    pub changes: i64,
    lists: Stored,
}

#[derive(Clone)]
enum Stored {
    File {
        file: Arc<File>,
        at: u64,
        end: u64,
    },
    /// If there can't be a file next to the Library.
    Memory(Arc<Vec<u8>>),
}

/// Where one thread puts its runs.
pub(super) struct Spill {
    library: String,
    file: Option<Arc<File>>,
    end: u64,
}

impl Spill {
    pub fn new(library: &str) -> Self {
        Self {
            library: library.to_owned(),
            file: None,
            end: 0,
        }
    }

    /// Store the lists of a run, which can then be used for another one.
    pub fn add(
        &mut self,
        run: &mut Run,
        waiting: usize,
        last: i64,
        changes: i64,
    ) -> io::Result<Part> {
        if self.file.is_none() || self.end >= FILE {
            (self.file, self.end) = (create(&self.library).map(Arc::new), 0);
        }
        let (at, mut out, mut before) = (self.end, Vec::with_capacity(WRITE + WRITE / 4), 0);
        for (key, first, pieces) in run.lists() {
            let pieces: Vec<&[u8]> = pieces.collect();
            put_varint(&mut out, key - before);
            before = key;
            put_varint(&mut out, first as u64);
            put_varint(&mut out, pieces.iter().map(|p| p.len() as u64).sum());
            for piece in pieces {
                out.extend(piece);
            }
            if out.len() >= WRITE
                && let Some(file) = &self.file
            {
                positioned::write(file, &out, self.end)?;
                self.end += out.len() as u64;
                out.clear();
            }
        }
        let lists = if let Some(file) = &self.file {
            positioned::write(file, &out, self.end)?;
            self.end += out.len() as u64;
            Stored::File {
                file: Arc::clone(file),
                at,
                end: self.end,
            }
        } else {
            Stored::Memory(Arc::new(out))
        };
        let part = Part {
            waiting,
            last,
            totals: [run.rows as u64, run.tokens[0], run.tokens[1]],
            changes,
            lists,
        };
        run.clear();
        Ok(part)
    }
}

/// A file without a name, so that nothing is left of it however this process ends.
fn create(library: &str) -> Option<File> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = PathBuf::from(format!("{library}-index-{}-{number}", std::process::id()));
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(true);
    let file = options.open(&path).ok()?;
    remove_file(&path).ok()?;
    Some(file)
}

/// One thread writes to a file while another reads from it, so neither may move a shared place.
mod positioned {
    use std::fs::File;
    use std::io;

    #[cfg(unix)]
    pub fn write(file: &File, bytes: &[u8], at: u64) -> io::Result<()> {
        std::os::unix::fs::FileExt::write_all_at(file, bytes, at)
    }

    #[cfg(unix)]
    pub fn read(file: &File, bytes: &mut [u8], at: u64) -> io::Result<()> {
        std::os::unix::fs::FileExt::read_exact_at(file, bytes, at)
    }

    #[cfg(windows)]
    pub fn write(file: &File, mut bytes: &[u8], mut at: u64) -> io::Result<()> {
        while !bytes.is_empty() {
            match std::os::windows::fs::FileExt::seek_write(file, bytes, at)? {
                0 => return Err(io::ErrorKind::WriteZero.into()),
                n => (bytes, at) = (&bytes[n..], at + n as u64),
            }
        }
        Ok(())
    }

    #[cfg(windows)]
    pub fn read(file: &File, mut bytes: &mut [u8], mut at: u64) -> io::Result<()> {
        while !bytes.is_empty() {
            match std::os::windows::fs::FileExt::seek_read(file, bytes, at)? {
                0 => return Err(io::ErrorKind::UnexpectedEof.into()),
                n => (bytes, at) = (&mut bytes[n..], at + n as u64),
            }
        }
        Ok(())
    }
}

/// Goes through the lists of one part.
struct Stream {
    from: Stored,
    /// What was read and not used yet.
    buffer: Vec<u8>,
    used: usize,
    /// How much to read at once.
    read: usize,
    key: u64,
    first: i64,
    len: usize,
}

impl Stream {
    /// Have the next `len` bytes in the buffer, or all that are left.
    fn fill(&mut self, len: usize) -> io::Result<()> {
        let have = self.buffer.len() - self.used;
        if have >= len {
            return Ok(());
        }
        if let Stored::File { file, at, end } = &mut self.from {
            self.buffer.drain(..self.used);
            self.used = 0;
            let more = ((len.max(self.read) - have) as u64).min(*end - *at);
            self.buffer.resize(have + more as usize, 0);
            positioned::read(file, &mut self.buffer[have..], *at)?;
            *at += more;
        }
        Ok(())
    }

    /// Go to the next list. False at the end.
    fn advance(&mut self) -> io::Result<bool> {
        self.fill(HEADER)?;
        if self.used == self.buffer.len() {
            return Ok(false);
        }
        let mut number = || {
            let (value, len) = varint(&self.buffer[self.used..])?;
            self.used += len;
            Some(value)
        };
        let (Some(step), Some(first), Some(len)) = (number(), number(), number()) else {
            return Err(io::ErrorKind::UnexpectedEof.into());
        };
        (self.key, self.first, self.len) = (self.key + step, first as i64, len as usize);
        Ok(true)
    }
}

/// The lists of some parts. Those of one trigram are next to each other and in order.
pub(super) struct Lists {
    streams: Vec<Stream>,
    /// The trigram of each one's next list, with the first of them on top.
    next: BinaryHeap<Reverse<(u64, usize)>>,
}

impl Lists {
    pub fn of(parts: &[Part]) -> io::Result<Self> {
        let read = (READ_ALL / parts.len().max(1)).clamp(READ.0, READ.1);
        let mut streams = Vec::with_capacity(parts.len());
        let mut next = BinaryHeap::with_capacity(parts.len());
        for part in parts {
            let buffer = match &part.lists {
                Stored::File { .. } => Vec::new(),
                Stored::Memory(lists) => lists.to_vec(),
            };
            let mut stream = Stream {
                from: part.lists.clone(),
                buffer,
                used: 0,
                read,
                key: 0,
                first: 0,
                len: 0,
            };
            if stream.advance()? {
                next.push(Reverse((stream.key, streams.len())));
            }
            streams.push(stream);
        }
        Ok(Self { streams, next })
    }

    /// Give the next list to `take`: its trigram, its first rowid and its deltas. False at the end.
    pub fn next(&mut self, take: impl FnOnce(u64, i64, &[u8])) -> io::Result<bool> {
        // Of equal ones the first, which has the lower rowids.
        let Some(mut top) = self.next.peek_mut() else {
            return Ok(false);
        };
        let Reverse((key, index)) = *top;
        let stream = &mut self.streams[index];
        stream.fill(stream.len)?;
        let end = stream.used + stream.len;
        let Some(deltas) = stream.buffer.get(stream.used..end) else {
            return Err(io::ErrorKind::UnexpectedEof.into());
        };
        take(key, stream.first, deltas);
        stream.used = end;
        if stream.advance()? {
            top.0.0 = stream.key;
        } else {
            std::collections::binary_heap::PeekMut::pop(top);
        }
        Ok(true)
    }
}
