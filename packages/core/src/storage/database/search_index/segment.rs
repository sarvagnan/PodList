//! Writes and reads segments of the `episode_search` FTS5 table.
//!
//! The formats are those of SQLite's `fts5_index.c`, for a table with `detail=none`: a posting is
//! only a rowid. Versions of SQLite must go on reading each other's files, so the formats don't
//! change. The writer makes the same bytes as FTS5's own merge, and a test compares them.

use std::ops::RangeInclusive;

/// Leaf size FTS5 uses by default. A record of this size just fits a database page.
const PAGE: usize = 4050;
/// Pages without a term after which a long posting list gets an index of its own.
const LONG_LIST: usize = 4;
/// Every term of the main index starts with this.
const MAIN: u8 = b'0';

/// SQLite's varint: seven bits a byte, highest first. The ninth byte would hold eight.
pub(super) fn put_varint(out: &mut Vec<u8>, value: u64) {
    if value < 0x80 {
        return out.push(value as u8);
    }
    if value >= 1 << 56 {
        out.extend((0..8).map(|i| 0x80 | (value >> (57 - 7 * i)) as u8));
        return out.push(value as u8);
    }
    let bytes = (64 - value.leading_zeros()).div_ceil(7);
    for i in (1..bytes).rev() {
        out.push(0x80 | (value >> (7 * i)) as u8);
    }
    out.push(value as u8 & 0x7f);
}

/// The value and its length, or `None` if it doesn't end within `data`.
pub(super) fn varint(data: &[u8]) -> Option<(u64, usize)> {
    let mut value = 0;
    for (i, &byte) in data.iter().enumerate().take(9) {
        if i == 8 {
            return Some((value << 8 | u64::from(byte), 9));
        }
        value = value << 7 | u64::from(byte & 0x7f);
        if byte < 0x80 {
            return Some((value, i + 1));
        }
    }
    None
}

/// Ids in `episode_search_data`: 16 bits of segment, one for a list index, 5 of height, 31 of page.
pub(super) fn first_id(segment: i64) -> i64 {
    segment << 37
}

fn list_index_id(segment: i64, height: usize, page: u64) -> i64 {
    first_id(segment) + (1 << 36) + ((height as i64) << 31) + page as i64
}

/// The shortest run of whole varints with at least `room` bytes, or all of them, and their sum.
fn take(deltas: &[u8], room: usize) -> Option<(usize, u64)> {
    let (mut at, mut sum) = (0, 0);
    while at < room.min(deltas.len()) {
        // Nearly every delta is one byte.
        if at + 8 <= room
            && let Some(word) = deltas[at..].first_chunk::<8>()
        {
            let word = u64::from_le_bytes(*word);
            if word & 0x8080_8080_8080_8080 == 0 {
                let pairs = (word & 0x00ff_00ff_00ff_00ff) + (word >> 8 & 0x00ff_00ff_00ff_00ff);
                sum += pairs.wrapping_mul(0x0001_0001_0001_0001) >> 48;
                at += 8;
                continue;
            }
        }
        let (delta, len) = varint(&deltas[at..])?;
        sum += delta;
        at += len;
    }
    Some((at, sum))
}

/// One level of the index of a long posting list: the first rowid of each page.
#[derive(Default)]
struct ListIndex {
    page: u64,
    last: Option<i64>,
    data: Vec<u8>,
}

/// Terms must be added in order, and the rowids of each term too.
pub(super) struct SegmentWriter {
    segment: i64,
    page: u64,
    data: Vec<u8>,
    /// Where each term starts on this page.
    footer: Vec<u8>,
    last_start: usize,
    term: Vec<u8>,
    last_rowid: i64,
    new_list: bool,
    page_has_rowid: bool,
    /// The page whose first term is `split`, until it is known if its last list is a long one.
    open: Option<(u64, Vec<u8>)>,
    without_term: usize,
    levels: Vec<ListIndex>,
    /// Finished rows for `episode_search_data`.
    pub blocks: Vec<(i64, Vec<u8>)>,
    /// Finished rows for `episode_search_idx`.
    pub splits: Vec<(Vec<u8>, i64)>,
}

impl SegmentWriter {
    pub fn new(segment: i64) -> Self {
        Self {
            segment,
            page: 1,
            data: vec![0; 4],
            footer: Vec::new(),
            last_start: 0,
            term: Vec::new(),
            last_rowid: 0,
            new_list: false,
            page_has_rowid: false,
            open: Some((1, Vec::new())),
            without_term: 0,
            levels: vec![ListIndex::default()],
            blocks: Vec::new(),
            splits: Vec::new(),
        }
    }

    fn used(&self) -> usize {
        self.data.len() + self.footer.len()
    }

    fn end_page(&mut self) {
        let size = self.data.len() as u16;
        self.data[2..4].copy_from_slice(&size.to_be_bytes());
        if self.footer.is_empty() {
            self.without_term += 1;
        }
        self.data.append(&mut self.footer);
        let next = Vec::with_capacity(PAGE + 32);
        let data = std::mem::replace(&mut self.data, next);
        self.data.extend([0; 4]);
        self.blocks
            .push((first_id(self.segment) + self.page as i64, data));
        self.last_start = 0;
        self.page += 1;
        self.page_has_rowid = false;
    }

    /// The last list of the open page is complete, so its row can be written.
    fn close_split(&mut self) {
        let Some((page, split)) = self.open.take() else {
            return;
        };
        let long = !self.levels[0].data.is_empty() && self.without_term >= LONG_LIST;
        for (height, level) in self.levels.iter_mut().enumerate() {
            if level.data.is_empty() {
                break;
            }
            let data = std::mem::take(&mut level.data);
            if long {
                let id = list_index_id(self.segment, height, level.page);
                self.blocks.push((id, data));
            }
            level.last = None;
        }
        self.without_term = 0;
        self.splits
            .push((split, (page << 1) as i64 | i64::from(long)));
    }

    pub fn term(&mut self, trigram: &[u8]) {
        let len = trigram.len() + 1;
        if self.used() + len + 2 >= PAGE && self.data.len() > 4 {
            self.end_page();
        }
        let start = self.data.len();
        let first = self.footer.is_empty();
        put_varint(&mut self.footer, (start - self.last_start) as u64);
        self.last_start = start;

        let shared = std::iter::once(&MAIN)
            .chain(trigram)
            .zip(&self.term)
            .take_while(|(a, b)| a == b)
            .count();
        self.term.truncate(shared);
        if shared == 0 {
            self.term.push(MAIN);
        }
        self.term.extend(&trigram[shared.max(1) - 1..]);
        let kept = if first {
            if self.page != 1 {
                self.close_split();
                self.open = Some((self.page, self.term[..=shared.min(len - 1)].to_vec()));
            }
            0
        } else {
            put_varint(&mut self.data, shared as u64);
            shared
        };
        put_varint(&mut self.data, (len - kept) as u64);
        self.data.extend(&self.term[kept..]);
        self.page_has_rowid = true;
        self.new_list = true;
        self.levels[0].page = self.page;
    }

    /// Add `first` and then the rowids that `deltas` lead to. `None` if they aren't in order.
    pub fn rowids(&mut self, first: i64, deltas: &[u8]) -> Option<()> {
        if self.used() >= PAGE {
            self.end_page();
        }
        if !self.new_list && first <= self.last_rowid {
            return None;
        }
        self.rowid(first);
        self.deltas(deltas)
    }

    /// Go on with the rowids that `deltas` lead to.
    pub fn deltas(&mut self, mut deltas: &[u8]) -> Option<()> {
        while !deltas.is_empty() {
            if self.used() >= PAGE {
                self.end_page();
                let (delta, len) = varint(deltas)?;
                self.rowid(self.last_rowid.checked_add_unsigned(delta)?);
                deltas = &deltas[len..];
                continue;
            }
            let (len, sum) = take(deltas, PAGE - self.used())?;
            self.data.extend(&deltas[..len]);
            self.last_rowid = self.last_rowid.checked_add_unsigned(sum)?;
            deltas = &deltas[len..];
        }
        Some(())
    }

    fn rowid(&mut self, rowid: i64) {
        if !self.page_has_rowid {
            let start = self.data.len() as u16;
            self.data[..2].copy_from_slice(&start.to_be_bytes());
            self.index_page(rowid);
            put_varint(&mut self.data, rowid as u64);
        } else if self.new_list {
            put_varint(&mut self.data, rowid as u64);
        } else {
            put_varint(&mut self.data, (rowid - self.last_rowid) as u64);
        }
        self.last_rowid = rowid;
        self.new_list = false;
        self.page_has_rowid = true;
    }

    /// `rowid` is the first on this page, and its list started on an earlier one.
    fn index_page(&mut self, rowid: i64) {
        for height in 0.. {
            let full = self.levels[height].data.len() >= PAGE;
            if full {
                if self.levels.len() == height + 1 {
                    self.levels.push(ListIndex::default());
                }
                let level = &mut self.levels[height];
                let mut data = std::mem::take(&mut level.data);
                data[0] = 1;
                let page = level.page;
                level.page += 1;
                level.last = None;
                let above = &mut self.levels[height + 1];
                if above.data.is_empty() {
                    let mut at = 1;
                    let mut value = 0;
                    for _ in 0..2 {
                        let (v, len) = varint(&data[at..]).unwrap_or_default();
                        (value, at) = (v as i64, at + len);
                    }
                    above.page = page;
                    above.data.push(0);
                    put_varint(&mut above.data, page);
                    put_varint(&mut above.data, value as u64);
                    above.last = Some(value);
                }
                self.blocks
                    .push((list_index_id(self.segment, height, page), data));
            }
            let below = match height {
                0 => self.page,
                _ => self.levels[height - 1].page,
            };
            let level = &mut self.levels[height];
            if let Some(last) = level.last {
                put_varint(&mut level.data, (rowid - last) as u64);
            } else {
                level.data.push(u8::from(full));
                put_varint(&mut level.data, below);
                put_varint(&mut level.data, rowid as u64);
            }
            level.last = Some(rowid);
            if !full {
                break;
            }
        }
    }

    /// The number of the last page. The rest of the rows are in `blocks` and `splits`.
    pub fn finish(&mut self) -> i64 {
        if self.data.len() > 4 {
            self.end_page();
        }
        self.close_split();
        self.page as i64 - 1
    }
}

/// What comes next in a segment.
#[derive(Debug, PartialEq)]
pub(super) enum Item<'a> {
    /// In [`SegmentReader::term`].
    Term,
    /// Rowids of that term: the first, and the deltas to the rest.
    Rowids(i64, &'a [u8]),
}

/// Reads the pages of a segment made by [`SegmentWriter`] in order.
#[derive(Default)]
pub(super) struct SegmentReader {
    page: Vec<u8>,
    /// End of the lists, and start of the footer.
    size: usize,
    footer: usize,
    next_term: usize,
    at: usize,
    /// Rowids come next. Only a page's own start can hold them without a term before them.
    list: bool,
    /// The first term of a page is stored whole.
    whole: bool,
    /// Without the prefix that all terms share.
    term: Vec<u8>,
}

impl SegmentReader {
    pub fn term(&self) -> &[u8] {
        self.term.get(1..).unwrap_or_default()
    }

    /// `None` if this can't be a page.
    pub fn load(&mut self, page: Vec<u8>) -> Option<()> {
        let field = |at: usize| {
            Some(usize::from(u16::from_be_bytes([
                *page.get(at)?,
                *page.get(at + 1)?,
            ])))
        };
        self.list = field(0)? != 0;
        self.size = field(2)?;
        (4..=page.len()).contains(&self.size).then_some(())?;
        self.page = page;
        self.footer = self.size;
        self.next_term = 0;
        self.at = 4;
        self.whole = true;
        self.find_term()?;
        (self.list == (self.next_term > 4)).then_some(())
    }

    fn find_term(&mut self) -> Option<()> {
        if self.footer == self.page.len() {
            self.next_term = self.size;
            return Some(());
        }
        let (step, len) = varint(&self.page[self.footer..])?;
        self.footer += len;
        self.next_term += usize::try_from(step).ok()?;
        (self.at..self.size).contains(&self.next_term).then_some(())
    }

    /// Another page has to be loaded.
    pub fn at_end(&self) -> bool {
        self.at >= self.size
    }

    /// `None` if it can't be read.
    pub fn next(&mut self) -> Option<Item<'_>> {
        if self.list {
            self.list = false;
            let list = &self.page[self.at..self.next_term];
            let (first, len) = varint(list)?;
            self.at = self.next_term;
            return Some(Item::Rowids(first as i64, &list[len..]));
        }
        let mut shared = 0;
        if !std::mem::take(&mut self.whole) {
            let (value, len) = varint(&self.page[self.at..])?;
            (shared, self.at) = (usize::try_from(value).ok()?, self.at + len);
        }
        let (len, read) = varint(&self.page[self.at..])?;
        self.at += read;
        let end = self.at.checked_add(usize::try_from(len).ok()?)?;
        let rest = self.page.get(self.at..end)?;
        (shared <= self.term.len() && end <= self.size).then_some(())?;
        self.term.truncate(shared);
        self.term.extend(rest);
        self.at = end;
        self.find_term()?;
        self.list = self.at < self.next_term;
        Some(Item::Term)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Segment {
    pub id: i64,
    pub first: i64,
    pub last: i64,
}

impl Segment {
    pub fn pages(&self) -> i64 {
        self.last - self.first + 1
    }
}

/// Segments from oldest to newest. FTS5 is merging the first `merging` into the next level.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Level {
    pub merging: u64,
    pub segments: Vec<Segment>,
}

/// The record that says which segments make up the index. Lower levels are newer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Structure {
    cookie: [u8; 4],
    written: u64,
    pub levels: Vec<Level>,
}

impl Structure {
    /// `None` for a form this doesn't know, such as the one for `contentless_delete`.
    pub fn parse(record: &[u8]) -> Option<Self> {
        let (cookie, mut rest) = record.split_first_chunk::<4>()?;
        if rest.starts_with(&[0xff]) {
            return None;
        }
        let mut next = || {
            let (value, len) = varint(rest)?;
            rest = &rest[len..];
            Some(value)
        };
        let (count, total, written) = (next()?, next()?, next()?);
        let mut levels = Vec::new();
        for _ in 0..count {
            let (merging, size) = (next()?, next()?);
            let mut segments = Vec::new();
            for _ in 0..size {
                segments.push(Segment {
                    id: next()? as i64,
                    first: next()? as i64,
                    last: next()? as i64,
                });
            }
            levels.push(Level { merging, segments });
        }
        let found: usize = levels.iter().map(|l: &Level| l.segments.len()).sum();
        (found as u64 == total).then_some(Self {
            cookie: *cookie,
            written,
            levels,
        })
    }

    pub fn record(&self) -> Vec<u8> {
        let mut out = self.cookie.to_vec();
        let total: usize = self.levels.iter().map(|l| l.segments.len()).sum();
        put_varint(&mut out, self.levels.len() as u64);
        put_varint(&mut out, total as u64);
        put_varint(&mut out, self.written);
        for level in &self.levels {
            put_varint(&mut out, level.merging);
            put_varint(&mut out, level.segments.len() as u64);
            for s in &level.segments {
                for field in [s.id, s.first, s.last] {
                    put_varint(&mut out, field as u64);
                }
            }
        }
        out
    }

    pub fn segments(&self) -> impl Iterator<Item = &Segment> {
        self.levels.iter().flat_map(|level| &level.segments)
    }

    /// Add a segment that is newer than everything in the index. `ours` are the ids of such
    /// segments. Each gets a level of its own, since FTS5 merges a level with four.
    pub fn add_newest(&mut self, ours: &RangeInclusive<i64>, segment: Segment) {
        let is_ours = |level: &Level| level.segments.iter().any(|s| ours.contains(&s.id));
        // What FTS5 added after our last segment has to stay between it and this one.
        let at = self.levels.iter().position(is_ours).unwrap_or(0);
        let older = self.levels.split_off(at);
        let mut newer: Vec<Segment> = Vec::new();
        for level in self.levels.drain(..).rev() {
            newer.extend(level.segments);
        }
        newer.push(segment);
        // Level 0 is where FTS5 adds its next one.
        self.levels.push(Level::default());
        self.levels.push(Level {
            merging: 0,
            segments: newer,
        });
        self.levels.extend(older);
    }

    /// Our segments that have no other between them, from oldest to newest, as `(level, index)`.
    fn neighbours(&self, ours: &RangeInclusive<i64>) -> Vec<Vec<Segment>> {
        let mut groups = vec![Vec::new()];
        for level in self.levels.iter().rev() {
            for s in &level.segments {
                if level.merging == 0 && ours.contains(&s.id) && s.first == 1 {
                    if let Some(group) = groups.last_mut() {
                        group.push(*s);
                    }
                } else {
                    groups.push(Vec::new());
                }
            }
        }
        groups
    }

    /// Which segments to merge so that at most `most` are next to each other. Includes older
    /// ones that aren't much larger, so that nothing is merged again and again.
    pub fn to_merge(&self, ours: &RangeInclusive<i64>, most: usize) -> Option<Vec<Segment>> {
        let mut group = self
            .neighbours(ours)
            .into_iter()
            .find(|group| group.len() > most)?;
        let mut start = most.saturating_sub(1);
        let mut pages: i64 = group[start..].iter().map(Segment::pages).sum();
        while start > 0 && group[start - 1].pages() <= 2 * pages {
            start -= 1;
            pages += group[start].pages();
        }
        Some(group.split_off(start))
    }

    /// Put `merged` in the place of `parts`. False, and nothing changed, if those aren't next to
    /// each other any more.
    pub fn replace(
        &mut self,
        ours: &RangeInclusive<i64>,
        parts: &[Segment],
        merged: Segment,
    ) -> bool {
        let groups = self.neighbours(ours);
        let whole = |group: &Vec<Segment>| group.windows(parts.len()).any(|w| w == parts);
        if parts.is_empty() || !groups.iter().any(whole) {
            return false;
        }
        for level in &mut self.levels {
            level.segments.retain_mut(|s| {
                if *s == parts[0] {
                    *s = merged;
                }
                !parts.contains(s)
            });
        }
        true
    }

    /// With our segments at the levels where FTS5 would have them for their size, so that it
    /// doesn't merge them with small ones. `None` if they are there.
    pub fn settled(&self, ours: &RangeInclusive<i64>) -> Option<Self> {
        let is_ours = |s: &&Segment| ours.contains(&s.id);
        let mut levels: Vec<Level> = Vec::new();
        let mut merging = false;
        for level in &self.levels {
            let sizes = level.segments.iter().filter(is_ours).map(Segment::pages);
            // Nothing may come between two levels that FTS5 is merging.
            if let Some(largest) = sizes.max().filter(|_| !merging) {
                let mut lowest = 0;
                while largest > 250 << (2 * lowest) {
                    lowest += 1;
                }
                let filled = levels.iter().rposition(|l| !l.segments.is_empty());
                levels.resize(filled.map_or(0, |l| l + 1).max(lowest), Level::default());
            }
            merging = level.merging > 0;
            levels.push(level.clone());
        }
        (levels != self.levels).then(|| Self {
            levels,
            ..self.clone()
        })
    }
}
