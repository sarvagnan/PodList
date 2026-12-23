//! Asks the operating system for the part of the database file that some rows are in.
//!
//! SQLite reads one 4 KiB page at a time and waits for each. Off a cold disk that is most of the
//! time a catalogue page takes, although its rows usually lie close together. This looks the rows'
//! leaf pages up in the table's B-tree, so that they are read a stretch at a time while SQLite is
//! still busy with the first.
//!
//! It is only a hint. Nothing it finds is used for anything else, the file may be changing
//! meanwhile, and anything unexpected ends it early. The rows still come from SQLite.
use std::{
    collections::HashMap, fs::File, mem::ManuallyDrop, ops::RangeInclusive, os::unix::fs::FileExt,
};

/// Skipping less than this costs more than reading it.
const GAP: u64 = 64 << 10;

pub struct Leaves {
    /// Never closed. POSIX drops every lock the process holds on a file, SQLite's too, when any
    /// descriptor for it is closed.
    file: ManuallyDrop<File>,
    page: u64,
    root: u32,
}

/// An interior page: a pointer to a child before each key, which is the last row that child may
/// hold, and one to a child after them all.
struct Node {
    bytes: Vec<u8>,
    header: usize,
    cells: usize,
}

impl Node {
    /// `None` if the page is a leaf, or no table page at all.
    fn new(bytes: Vec<u8>, header: usize) -> Option<Self> {
        let b = bytes.get(header..header + 12)?;
        let cells = usize::from(u16::from_be_bytes([b[3], b[4]]));
        (b[0] == 5 && header + 12 + cells * 2 <= bytes.len()).then_some(Self {
            bytes,
            header,
            cells,
        })
    }
    fn word(&self, at: usize) -> Option<u32> {
        Some(u32::from_be_bytes(
            self.bytes.get(at..at + 4)?.try_into().ok()?,
        ))
    }
    fn cell(&self, i: usize) -> usize {
        let at = self.header + 12 + i * 2;
        usize::from(u16::from_be_bytes([self.bytes[at], self.bytes[at + 1]]))
    }
    fn key(&self, i: usize) -> Option<i64> {
        varint(self.bytes.get(self.cell(i) + 4..)?)
    }
    /// The children that may hold these rows.
    fn children(&self, rows: &RangeInclusive<i64>) -> Option<Vec<u32>> {
        let (mut low, mut high) = (0, self.cells);
        while low < high {
            let middle = (low + high) / 2;
            if self.key(middle)? < *rows.start() {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        let mut out = vec![];
        for i in low..self.cells {
            out.push(self.word(self.cell(i))?);
            if self.key(i)? >= *rows.end() {
                return Some(out);
            }
        }
        out.push(self.word(self.header + 8)?);
        Some(out)
    }
}

impl Leaves {
    pub fn open(path: &str, root: u32) -> Option<Self> {
        let file = ManuallyDrop::new(File::open(path).ok()?);
        let mut size = [0; 2];
        file.read_exact_at(&mut size, 16).ok()?;
        let page = match u16::from_be_bytes(size) {
            1 => 65536,
            n if n >= 512 && n.is_power_of_two() => u64::from(n),
            _ => return None,
        };
        Some(Self { file, page, root })
    }

    /// Have the leaves that hold these rows read soon.
    pub fn fetch(&self, rows: &[RangeInclusive<i64>]) {
        let mut runs: Vec<(u64, u64)> = vec![];
        for leaf in self.pages(rows) {
            let start = u64::from(leaf).saturating_sub(1) * self.page;
            match runs.last_mut() {
                Some((_, to)) if start <= *to + GAP => *to = start + self.page,
                _ => runs.push((start, start + self.page)),
            }
        }
        for (from, to) in runs {
            advise(&self.file, from, to - from);
        }
    }

    fn pages(&self, rows: &[RangeInclusive<i64>]) -> Vec<u32> {
        let mut leaves = vec![];
        let mut nodes = HashMap::new();
        for rows in rows {
            let count = (rows.end().saturating_sub(*rows.start())).clamp(0, 1 << 16) as usize + 1;
            let most = leaves.len() + count;
            let _ = self.find(self.root, rows, most, 0, &mut nodes, &mut leaves);
        }
        leaves.sort_unstable();
        leaves.dedup();
        leaves
    }

    /// Add leaves under a page until there are `most`.
    fn find(
        &self,
        page: u32,
        rows: &RangeInclusive<i64>,
        most: usize,
        depth: u8,
        nodes: &mut HashMap<u32, Option<Node>>,
        leaves: &mut Vec<u32>,
    ) -> Option<()> {
        let children = self.node(page, nodes)?.children(rows)?;
        // Every leaf is equally deep. Five levels hold billions of rows.
        let last = self.node(*children.first()?, nodes).is_none();
        for child in children {
            if leaves.len() >= most || depth > 6 {
                break;
            }
            if last {
                leaves.push(child);
            } else {
                self.find(child, rows, most, depth + 1, nodes, leaves)?;
            }
        }
        Some(())
    }

    fn node<'a>(&self, page: u32, nodes: &'a mut HashMap<u32, Option<Node>>) -> Option<&'a Node> {
        let read = || {
            let at = u64::from(page.checked_sub(1)?) * self.page;
            let mut bytes = vec![0; self.page as usize];
            self.file.read_exact_at(&mut bytes, at).ok()?;
            Node::new(bytes, if page == 1 { 100 } else { 0 })
        };
        nodes.entry(page).or_insert_with(read).as_ref()
    }
}

#[cfg(target_vendor = "apple")]
fn advise(file: &File, from: u64, length: u64) {
    let _ = rustix::fs::fcntl_rdadvise(file, from, length);
}

#[cfg(not(target_vendor = "apple"))]
fn advise(file: &File, from: u64, length: u64) {
    let length = std::num::NonZero::new(length);
    let _ = rustix::fs::fadvise(file, from, length, rustix::fs::Advice::WillNeed);
}

fn varint(bytes: &[u8]) -> Option<i64> {
    let mut value = 0_i64;
    for (i, b) in bytes.iter().take(9).enumerate() {
        if i == 8 {
            return Some(value << 8 | i64::from(*b));
        }
        value = value << 7 | i64::from(b & 0x7f);
        if b & 0x80 == 0 {
            return Some(value);
        }
    }
    None
}

#[cfg(test)]
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    #[test]
    fn finds_the_leaves_sqlite_uses() {
        let dir = tempfile::tempdir().unwrap();
        for size in [512, 4096, 65536] {
            let path = dir.path().join(format!("{size}.db"));
            let path = path.to_str().unwrap();
            let db = Connection::open(path).unwrap();
            db.execute_batch(&format!(
                "PRAGMA page_size={size}; CREATE TABLE other(x); CREATE TABLE t(x);
                 WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<9000)
                 INSERT INTO t(rowid,x) SELECT i*3, hex(zeroblob(20+i%200)) FROM n;"
            ))
            .unwrap();
            let root = |name: &str| {
                let sql = "SELECT rootpage FROM sqlite_schema WHERE name=?";
                db.query_row(sql, [name], |r| r.get(0)).unwrap()
            };
            let all: Vec<u32> = db
                .prepare("SELECT pageno FROM dbstat WHERE name='t' AND pagetype='leaf' ORDER BY 1")
                .unwrap()
                .query_map([], |r| r.get(0))
                .unwrap()
                .map(Result::unwrap)
                .collect();
            let leaves = Leaves::open(path, root("t")).unwrap();
            assert_eq!(leaves.page, size);
            assert_eq!(leaves.pages(&[0..=30_000]), all);
            // Every row's leaf, one by one, and no more than one for each.
            let mut each: Vec<u32> = (1..=9000)
                .flat_map(|i| {
                    let one = leaves.pages(&[i * 3..=i * 3]);
                    assert_eq!(one.len(), 1);
                    one
                })
                .collect();
            each.dedup();
            each.sort_unstable();
            assert_eq!(each, all);
            leaves.fetch(&[1..=5, 400..=9000, 26_990..=i64::MAX]);
            // Nothing to find under a table of one page, or outside the file.
            assert!(
                Leaves::open(path, root("other"))
                    .unwrap()
                    .pages(&[0..=9])
                    .is_empty()
            );
            assert!(
                Leaves::open(path, 1 << 30)
                    .unwrap()
                    .pages(&[0..=9])
                    .is_empty()
            );
        }
    }

    #[test]
    fn survives_damaged_pages() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("damaged");
        let mut seed = 1_u32;
        for _ in 0..500 {
            let mut bytes: Vec<u8> = (0..512 * 8)
                .map(|_| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (seed >> 24) as u8
                })
                .collect();
            bytes[16..18].copy_from_slice(&512_u16.to_be_bytes());
            for page in 1..8 {
                bytes[page * 512] = 5;
                // Children inside the file, so that it is followed in circles.
                bytes[page * 512 + 8..page * 512 + 12]
                    .copy_from_slice(&(page as u32).to_be_bytes());
            }
            std::fs::write(&path, bytes).unwrap();
            let leaves = Leaves::open(path.to_str().unwrap(), 2).unwrap();
            leaves.fetch(&[i64::MIN..=i64::MAX, -9..=700]);
        }
    }
}
