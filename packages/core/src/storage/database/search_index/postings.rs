//! Finds the trigrams of Episodes, as FTS5's `trigram` tokenizer does, and collects which
//! Episodes have each.

use super::segment::put_varint;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// A character that [`Trigrams`] has no direct slot for.
const OTHER: u8 = u8::MAX;
/// The 64 characters that make up nearly all folded text in Latin scripts.
const COMMON: &[u8; 64] = b" !\"#$%&'()*+,-./0123456789:;<=>?@abcdefghijklmnopqrstuvwxyz\n\t[]_";
const DIRECT: usize = 64 * 64 * 64;
/// Bits for each character of a trigram's key. Keys sort as the UTF-8 of their characters does.
const CHAR: u32 = 21;

const fn codes() -> [u8; 128] {
    let mut codes = [OTHER; 128];
    let mut i = 0;
    while i < 64 {
        codes[COMMON[i] as usize] = i as u8;
        i += 1;
    }
    let mut upper = b'A';
    while upper <= b'Z' {
        codes[upper as usize] = codes[upper as usize + 32];
        upper += 1;
    }
    codes
}
const CODES: [u8; 128] = codes();

/// For keys that are already nearly random in their low bits.
#[derive(Default)]
pub(super) struct KeyHasher(u64);

impl Hasher for KeyHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.write_u64(u64::from(byte));
        }
    }
    fn write_u64(&mut self, key: u64) {
        let product = u128::from(self.0 ^ key) * 0x9e37_79b9_7f4a_7c15;
        self.0 = (product >> 64) as u64 ^ product as u64;
    }
}
type Keys<T> = HashMap<u64, T, BuildHasherDefault<KeyHasher>>;

/// FTS5 lowers case with tables of its own, whatever the text went through before: first code,
/// index into `OFFSETS` times two, plus one if only every second character changes, and count.
#[rustfmt::skip]
const RULES: &[(u16, u8, u8)] = &[
    (65, 14, 26), (181, 64, 1), (192, 14, 23), (216, 14, 7), (256, 1, 48), (306, 1, 6),
    (313, 1, 16), (330, 1, 46), (376, 116, 1), (377, 1, 6), (383, 104, 1), (385, 50, 1),
    (386, 1, 4), (390, 44, 1), (391, 0, 1), (393, 42, 2), (395, 0, 1), (398, 32, 1),
    (399, 38, 1), (400, 40, 1), (401, 0, 1), (403, 42, 1), (404, 46, 1), (406, 52, 1),
    (407, 48, 1), (408, 0, 1), (412, 52, 1), (413, 54, 1), (415, 56, 1), (416, 1, 6),
    (422, 60, 1), (423, 0, 1), (425, 60, 1), (428, 0, 1), (430, 60, 1), (431, 0, 1),
    (433, 58, 2), (435, 1, 4), (439, 62, 1), (440, 0, 1), (444, 0, 1), (452, 2, 1),
    (453, 0, 1), (455, 2, 1), (456, 0, 1), (458, 2, 1), (459, 1, 18), (478, 1, 18),
    (497, 2, 1), (498, 1, 4), (502, 122, 1), (503, 134, 1), (504, 1, 40), (544, 110, 1),
    (546, 1, 18), (570, 70, 1), (571, 0, 1), (573, 108, 1), (574, 68, 1), (577, 0, 1),
    (579, 106, 1), (580, 28, 1), (581, 30, 1), (582, 1, 10), (837, 36, 1), (880, 1, 4),
    (886, 0, 1), (902, 18, 1), (904, 16, 3), (908, 26, 1), (910, 24, 2), (913, 14, 17),
    (931, 14, 9), (962, 0, 1), (975, 4, 1), (976, 140, 1), (977, 142, 1), (981, 146, 1),
    (982, 144, 1), (984, 1, 24), (1008, 136, 1), (1009, 138, 1), (1012, 130, 1), (1013, 128, 1),
    (1015, 0, 1), (1017, 152, 1), (1018, 0, 1), (1021, 110, 3), (1024, 34, 16), (1040, 14, 32),
    (1120, 1, 34), (1162, 1, 54), (1216, 6, 1), (1217, 1, 14), (1232, 1, 88), (1329, 22, 38),
    (4256, 66, 38), (4295, 66, 1), (4301, 66, 1), (7680, 1, 150), (7835, 132, 1), (7838, 96, 1),
    (7840, 1, 96), (7944, 150, 8), (7960, 150, 6), (7976, 150, 8), (7992, 150, 8), (8008, 150, 6),
    (8025, 151, 8), (8040, 150, 8), (8072, 150, 8), (8088, 150, 8), (8104, 150, 8), (8120, 150, 2),
    (8122, 126, 2), (8124, 148, 1), (8126, 100, 1), (8136, 124, 4), (8140, 148, 1), (8152, 150, 2),
    (8154, 120, 2), (8168, 150, 2), (8170, 118, 2), (8172, 152, 1), (8184, 112, 2), (8186, 114, 2),
    (8188, 148, 1), (8486, 98, 1), (8490, 92, 1), (8491, 94, 1), (8498, 12, 1), (8544, 8, 16),
    (8579, 0, 1), (9398, 10, 26), (11264, 22, 47), (11360, 0, 1), (11362, 88, 1), (11363, 102, 1),
    (11364, 90, 1), (11367, 1, 6), (11373, 84, 1), (11374, 86, 1), (11375, 80, 1), (11376, 82, 1),
    (11378, 0, 1), (11381, 0, 1), (11390, 78, 2), (11392, 1, 100), (11499, 1, 4), (11506, 0, 1),
    (42560, 1, 46), (42624, 1, 24), (42786, 1, 14), (42802, 1, 62), (42873, 1, 4), (42877, 76, 1),
    (42878, 1, 10), (42891, 0, 1), (42893, 74, 1), (42896, 1, 4), (42912, 1, 10), (42922, 72, 1),
    (65313, 14, 26),
];
#[rustfmt::skip]
const OFFSETS: &[u16] = &[
    1, 2, 8, 15, 16, 26, 28, 32, 37, 38, 40, 48,
    63, 64, 69, 71, 79, 80, 116, 202, 203, 205, 206, 207,
    209, 210, 211, 213, 214, 217, 218, 219, 775, 7264, 10792, 10795,
    23228, 23256, 30204, 54721, 54753, 54754, 54756, 54787, 54793, 54809, 57153, 57274,
    57921, 58019, 58363, 61722, 65268, 65341, 65373, 65406, 65408, 65410, 65415, 65424,
    65436, 65439, 65450, 65462, 65472, 65476, 65478, 65480, 65482, 65488, 65506, 65511,
    65514, 65521, 65527, 65528, 65529,
];

/// What the tokenizer indexes for a character.
fn indexed_char(ch: char) -> u32 {
    let c = ch as u32;
    match c {
        0..0x80 => u32::from(ch.to_ascii_lowercase()),
        0xfffe | 0xffff => 0xfffd,
        0x80..0x1_0000 => {
            let rule = RULES.partition_point(|rule| u32::from(rule.0) <= c) - 1;
            let (first, flags, count) = RULES[rule];
            let first = u32::from(first);
            if c < first + u32::from(count) && u32::from(flags) & 1 & (first ^ c) == 0 {
                (c + u32::from(OFFSETS[usize::from(flags >> 1)])) & 0xffff
            } else {
                c
            }
        }
        66_560..66_600 => c + 40,
        _ => c,
    }
}

/// The characters of a trigram, as they are stored.
pub(super) fn text(key: u64) -> String {
    let part = |i: u32| char::from_u32((key >> (CHAR * i)) as u32 & 0x1f_ffff);
    [part(2), part(1), part(0)].into_iter().flatten().collect()
}

/// The rows that have one trigram: `first`, then the deltas in `bytes` up to `end`.
pub(super) struct List {
    pub key: u64,
    pub first: i64,
    pub last: i64,
    pub end: usize,
}

/// Consecutive Episodes, with lists by trigram in no particular order.
#[derive(Default)]
pub(super) struct Chunk {
    pub rows: usize,
    /// Trigrams of each column, repeats included. FTS5 keeps the totals.
    pub tokens: [u64; 2],
    pub lists: Vec<List>,
    pub bytes: Vec<u8>,
}

/// Reused from chunk to chunk.
pub(super) struct Trigrams {
    /// The last row of this chunk that had the trigram, above the number of rows that have it,
    /// with 16 bits each. While the chunk is finished, where the trigram's next row goes.
    slots: Vec<u32>,
    /// Trigrams with other characters, in the slots after the direct ones.
    others: Keys<u32>,
    other_keys: Vec<u64>,
    row: u32,
    rowids: Vec<i64>,
    tokens: [u64; 2],
    /// The slots of every row, one row after another, and where each row's end.
    found: Vec<u32>,
    ends: Vec<usize>,
    used: Vec<u32>,
    sorted: Vec<u32>,
}

impl Trigrams {
    pub fn new() -> Self {
        Self {
            slots: vec![0; DIRECT],
            others: Keys::default(),
            other_keys: Vec::new(),
            row: 0,
            rowids: Vec::new(),
            tokens: [0; 2],
            found: Vec::new(),
            ends: Vec::new(),
            used: Vec::new(),
            sorted: Vec::new(),
        }
    }

    /// At most 65,535 rows go into a chunk.
    pub fn add(&mut self, rowid: i64, columns: [&str; 2]) {
        self.row += 1;
        for (column, text) in columns.into_iter().enumerate() {
            self.tokens[column] += self.scan(text);
        }
        self.rowids.push(rowid);
        self.ends.push(self.found.len());
    }

    fn scan(&mut self, text: &str) -> u64 {
        // The last characters are in `key`, and at least `common` of them have codes in `direct`.
        let (mut key, mut direct, mut common, mut chars) = (0u64, 0, 0u32, 0u64);
        let bytes = text.as_bytes();
        let mut at = 0;
        while let Some(&byte) = bytes.get(at) {
            let mut code = OTHER;
            let c = if byte < 0x80 {
                at += 1;
                code = CODES[usize::from(byte)];
                u32::from(byte.to_ascii_lowercase())
            } else {
                let Some(ch) = text[at..].chars().next() else {
                    break;
                };
                at += ch.len_utf8();
                indexed_char(ch)
            };
            if c == 0 {
                continue;
            }
            key = (key << CHAR | u64::from(c)) & ((1 << (3 * CHAR)) - 1);
            direct = (direct << 6 | usize::from(code & 63)) % DIRECT;
            common = if code == OTHER { 0 } else { common + 1 };
            chars += 1;
            if chars < 3 {
                continue;
            }
            if common < 3 {
                let slot = self.other(key);
                self.mark(slot);
                continue;
            }
            self.mark(direct);
            // Nearly all text is read here.
            let from = at;
            while let Some(&byte) = bytes.get(at)
                && let code = CODES.get(usize::from(byte)).copied().unwrap_or(OTHER)
                && code != OTHER
            {
                at += 1;
                direct = (direct << 6 | usize::from(code)) % DIRECT;
                self.mark(direct);
            }
            chars += (at - from) as u64;
            key = Self::direct_key(direct);
        }
        chars.saturating_sub(2)
    }

    fn mark(&mut self, slot: usize) {
        let entry = &mut self.slots[slot];
        if *entry >> 16 != self.row {
            if *entry == 0 {
                self.used.push(slot as u32);
            }
            *entry = (self.row << 16) | ((*entry & 0xffff) + 1);
            self.found.push(slot as u32);
        }
    }

    fn other(&mut self, key: u64) -> usize {
        let slot = *self.others.entry(key).or_insert_with(|| {
            self.slots.push(0);
            self.other_keys.push(key);
            self.slots.len() as u32 - 1
        });
        slot as usize
    }

    fn key(&self, slot: u32) -> u64 {
        let slot = slot as usize;
        if slot >= DIRECT {
            return self.other_keys[slot - DIRECT];
        }
        Self::direct_key(slot)
    }

    fn direct_key(slot: usize) -> u64 {
        [slot >> 12, slot >> 6 & 63, slot & 63]
            .into_iter()
            .fold(0, |key, code| key << CHAR | u64::from(COMMON[code]))
    }

    /// Everything added since the last call.
    pub fn finish(&mut self) -> Chunk {
        // From rows with their trigrams to trigrams with their rows.
        let mut start = 0;
        for &slot in &self.used {
            let entry = &mut self.slots[slot as usize];
            start += std::mem::replace(entry, start) & 0xffff;
        }
        self.sorted.clear();
        self.sorted.resize(self.found.len(), 0);
        let mut from = 0;
        for (row, &end) in self.ends.iter().enumerate() {
            for &slot in &self.found[from..end] {
                let next = &mut self.slots[slot as usize];
                self.sorted[*next as usize] = row as u32;
                *next += 1;
            }
            from = end;
        }
        let mut chunk = Chunk {
            rows: self.rowids.len(),
            tokens: std::mem::take(&mut self.tokens),
            lists: Vec::with_capacity(self.used.len()),
            bytes: Vec::with_capacity(self.found.len() + self.found.len() / 4),
        };
        let mut from = 0;
        for &slot in &self.used {
            let end = std::mem::take(&mut self.slots[slot as usize]) as usize;
            let mut rows = self.sorted[from..end]
                .iter()
                .map(|&row| self.rowids[row as usize]);
            from = end;
            let first = rows.next().unwrap_or_default();
            let last = rows.fold(first, |last, rowid| {
                put_varint(&mut chunk.bytes, (rowid - last) as u64);
                rowid
            });
            chunk.lists.push(List {
                key: self.key(slot),
                first,
                last,
                end: chunk.bytes.len(),
            });
        }
        self.row = 0;
        self.used.clear();
        self.found.clear();
        self.ends.clear();
        self.rowids.clear();
        // Scripts with many characters have far too many trigrams to remember them all.
        if self.other_keys.len() > DIRECT / 16 {
            self.slots.truncate(DIRECT);
            self.other_keys.clear();
            self.others.clear();
        }
        chunk
    }
}

/// The lists of many chunks, added in order. Growing each list in place would copy it again and
/// again and leave holes in the heap, so what a chunk adds to a list stays where it is put first.
#[derive(Default)]
pub(super) struct Run {
    pub rows: usize,
    pub tokens: [u64; 2],
    lists: Vec<RunList>,
    keys: Keys<u32>,
    /// Each filled up to its capacity at most, and empty after the first `used`.
    slabs: Vec<Vec<u8>>,
    used: usize,
}

struct RunList {
    key: u64,
    first: i64,
    last: i64,
    /// Where the first and the last piece are.
    pieces: Option<(Place, Place)>,
}

/// A slab and an offset. There a piece starts: the slab and offset of the next one, the length of
/// its deltas, and the deltas.
#[derive(Clone, Copy)]
struct Place(u32, u32);

/// Small in tests, so that lists go from one to the next.
const SLAB: usize = if cfg!(test) { 1 << 12 } else { 1 << 20 };
const HEADER: usize = 12;

impl Run {
    /// With its key, and room that the vector and the map have left.
    const LIST: usize = size_of::<RunList>() * 3 / 2 + 32;

    /// About how much memory this uses.
    pub fn size(&self) -> usize {
        let slabs: usize = self.slabs.iter().map(Vec::len).sum();
        slabs + self.lists.len() * Self::LIST
    }

    /// Start another run in the same memory.
    pub fn clear(&mut self) {
        (self.rows, self.tokens, self.used) = (0, [0; 2], 0);
        self.lists.clear();
        self.keys.clear();
        self.slabs.iter_mut().for_each(Vec::clear);
    }

    pub fn add(&mut self, chunk: &Chunk) {
        self.rows += chunk.rows;
        for (total, new) in self.tokens.iter_mut().zip(chunk.tokens) {
            *total += new;
        }
        let mut from = 0;
        for new in &chunk.lists {
            let deltas = &chunk.bytes[from..new.end];
            from = new.end;
            let index = *self.keys.entry(new.key).or_insert(self.lists.len() as u32) as usize;
            if index == self.lists.len() {
                self.lists.push(RunList {
                    key: new.key,
                    first: new.first,
                    last: new.first,
                    pieces: None,
                });
                if deltas.is_empty() {
                    continue;
                }
            }
            let place = self.piece(new.first - self.lists[index].last, deltas);
            let list = &mut self.lists[index];
            list.last = new.last;
            let first = if let Some((first, last)) = list.pieces {
                let next = &mut self.slabs[last.0 as usize][last.1 as usize..][..8];
                next[..4].copy_from_slice(&place.0.to_ne_bytes());
                next[4..].copy_from_slice(&place.1.to_ne_bytes());
                first
            } else {
                place
            };
            list.pieces = Some((first, place));
        }
    }

    /// Store the first delta, unless it is 0, and the others.
    fn piece(&mut self, delta: i64, deltas: &[u8]) -> Place {
        let most = HEADER + 10 + deltas.len();
        let room = |slab: &Vec<u8>| slab.capacity() - slab.len() >= most;
        if self.used == 0 || !room(&self.slabs[self.used - 1]) {
            if !self.slabs.get(self.used).is_some_and(room) {
                self.slabs
                    .insert(self.used, Vec::with_capacity(SLAB.max(most)));
            }
            self.used += 1;
        }
        let index = self.used - 1;
        let slab = &mut self.slabs[index];
        let start = slab.len();
        slab.extend([0; HEADER]);
        if delta != 0 {
            put_varint(slab, delta as u64);
        }
        slab.extend(deltas);
        let len = (slab.len() - start - HEADER) as u32;
        slab[start + 8..start + HEADER].copy_from_slice(&len.to_ne_bytes());
        Place(index as u32, start as u32)
    }

    /// Trigrams in order, each with its first rowid and the deltas to the rest in pieces.
    pub fn lists(&mut self) -> impl Iterator<Item = (u64, i64, impl Iterator<Item = &[u8]>)> {
        self.lists.sort_unstable_by_key(|list| list.key);
        let slabs = &self.slabs;
        self.lists.iter().map(move |list| {
            let mut next = list.pieces;
            let pieces = std::iter::from_fn(move || {
                let (Place(slab, start), last) = next?;
                let piece = &slabs[slab as usize][start as usize..];
                let number = |at: usize| {
                    let bytes = [piece[at], piece[at + 1], piece[at + 2], piece[at + 3]];
                    u32::from_ne_bytes(bytes)
                };
                next = ((slab, start) != (last.0, last.1))
                    .then(|| (Place(number(0), number(4)), last));
                Some(&piece[HEADER..][..number(8) as usize])
            });
            (list.key, list.first, pieces)
        })
    }
}
