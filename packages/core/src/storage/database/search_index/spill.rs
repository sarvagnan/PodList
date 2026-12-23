//! Runs that wait in a file to become one segment. Together they are too large for memory, and a
//! segment for each would make searches slower.

use super::postings::Run;
use std::fs::{File, OpenOptions, remove_file};
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use std::ops::Range;
use std::path::PathBuf;

/// Read at once from each run.
const BUFFER: usize = 64 << 10;
/// Before the deltas of each list: its trigram, its first rowid and their length.
const HEADER: usize = 20;

/// Consecutive Episodes, and what a segment of them adds to the index.
#[derive(Clone, Copy)]
pub(super) struct Part {
    /// How many waited.
    pub waiting: usize,
    /// The last rowid.
    pub last: i64,
    /// Episodes and the trigrams of each column.
    pub totals: [u64; 3],
}

#[derive(Default)]
pub(super) struct Spill {
    file: Option<File>,
    pub parts: Vec<Part>,
    ends: Vec<u64>,
}

impl Spill {
    /// Move a run to the file. It keeps its memory if there can't be a file next to the Library.
    pub fn add(&mut self, library: &str, run: &mut Run, part: Part) -> io::Result<bool> {
        if self.file.is_none() {
            self.file = create(library);
        }
        let Some(file) = &mut self.file else {
            return Ok(false);
        };
        let start = self.ends.last().copied().unwrap_or(0);
        file.seek(SeekFrom::Start(start))?;
        let mut out = BufWriter::with_capacity(4 * BUFFER, file);
        let mut end = start;
        for (key, first, pieces) in run.lists() {
            let pieces: Vec<&[u8]> = pieces.collect();
            let len: usize = pieces.iter().map(|piece| piece.len()).sum();
            out.write_all(&key.to_le_bytes())?;
            out.write_all(&first.to_le_bytes())?;
            out.write_all(&(len as u32).to_le_bytes())?;
            for piece in pieces {
                out.write_all(piece)?;
            }
            end += (HEADER + len) as u64;
        }
        out.flush()?;
        self.ends.push(end);
        self.parts.push(part);
        run.clear();
        Ok(true)
    }

    /// The lists of these parts. Those of one trigram are next to each other and in order.
    pub fn lists(&self, parts: Range<usize>) -> io::Result<Lists<'_>> {
        let mut streams = Vec::new();
        for i in parts {
            let at = if i == 0 { 0 } else { self.ends[i - 1] };
            let mut stream = Stream {
                file: self.file.as_ref().ok_or(io::ErrorKind::NotFound)?,
                at,
                end: self.ends[i],
                buffer: Vec::new(),
                used: 0,
                list: None,
            };
            stream.advance()?;
            streams.push(stream);
        }
        Ok(Lists(streams))
    }
}

/// A file without a name, so that nothing is left of it however this process ends.
fn create(library: &str) -> Option<File> {
    let path = PathBuf::from(format!("{library}-index-{}", std::process::id()));
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(true);
    let file = options.open(&path).ok()?;
    remove_file(&path).ok()?;
    Some(file)
}

struct Stream<'a> {
    file: &'a File,
    /// What wasn't read yet.
    at: u64,
    end: u64,
    buffer: Vec<u8>,
    used: usize,
    /// The next list: its trigram, its first rowid and the length of its deltas.
    list: Option<(u64, i64, usize)>,
}

impl Stream<'_> {
    /// Have the next `len` bytes in the buffer.
    fn fill(&mut self, len: usize) -> io::Result<()> {
        if self.buffer.len() - self.used >= len {
            return Ok(());
        }
        self.buffer.drain(..self.used);
        self.used = 0;
        let have = self.buffer.len();
        let more = (len.max(BUFFER) - have) as u64;
        let more = more.min(self.end - self.at);
        self.file.seek(SeekFrom::Start(self.at))?;
        self.file.take(more).read_to_end(&mut self.buffer)?;
        self.at += more;
        if self.buffer.len() < len {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        Ok(())
    }

    fn advance(&mut self) -> io::Result<()> {
        self.list = None;
        if self.at == self.end && self.used == self.buffer.len() {
            return Ok(());
        }
        self.fill(HEADER)?;
        let header = &self.buffer[self.used..self.used + HEADER];
        let number = |at: usize| {
            header[at..]
                .iter()
                .take(8)
                .rev()
                .fold(0, |n, &b| n << 8 | u64::from(b))
        };
        self.list = Some((number(0), number(8) as i64, number(16) as usize));
        self.used += HEADER;
        Ok(())
    }
}

pub(super) struct Lists<'a>(Vec<Stream<'a>>);

impl Lists<'_> {
    /// Give the next list to `take`: its trigram, its first rowid and its deltas. False at the end.
    pub fn next(&mut self, take: impl FnOnce(u64, i64, &[u8])) -> io::Result<bool> {
        // The first of equal ones, which has the lower rowids.
        let least = self.0.iter_mut().filter(|s| s.list.is_some());
        let Some(stream) = least.min_by_key(|s| s.list.map(|(key, ..)| key)) else {
            return Ok(false);
        };
        if let Some((key, first, len)) = stream.list {
            stream.fill(len)?;
            take(key, first, &stream.buffer[stream.used..stream.used + len]);
            stream.used += len;
            stream.advance()?;
        }
        Ok(true)
    }
}
