//! Case- and accent-insensitive Unicode 17.0.0 text folding matching `Mentions.ts`.

use super::mentions_fold_data::FOLD_DATA;
use std::sync::OnceLock;

const PAGE: usize = 256;

#[derive(Clone, Copy)]
enum Folded {
    Same,
    One(char),
    /// None, or more than one: an index into [`Table::texts`].
    Text(u16),
}

/// What each code point folds to, looked up by page. Page 0 is shared by all that stay the same.
struct Table {
    pages: Vec<u16>,
    entries: Vec<Folded>,
    texts: Vec<String>,
}

impl Table {
    fn build() -> Self {
        let mut table = Self {
            pages: Vec::new(),
            entries: vec![Folded::Same; PAGE],
            texts: Vec::new(),
        };
        for row in FOLD_DATA.iter().flat_map(|chunk| chunk.split(';')) {
            if let Some((source, target)) = row.split_once(':')
                && let Ok(cp) = usize::from_str_radix(source, 16)
            {
                let mut chars = target
                    .split(',')
                    .filter_map(|hex| u32::from_str_radix(hex, 16).ok())
                    .filter_map(char::from_u32);
                *table.entry(cp) = match (chars.next(), chars.next()) {
                    (Some(one), None) => Folded::One(one),
                    (first, second) => {
                        let text = first.into_iter().chain(second).chain(chars).collect();
                        table.texts.push(text);
                        Folded::Text((table.texts.len() - 1) as u16)
                    }
                };
            }
        }
        table
    }

    fn entry(&mut self, cp: usize) -> &mut Folded {
        let page = cp / PAGE;
        if self.pages.len() <= page {
            self.pages.resize(page + 1, 0);
        }
        if self.pages[page] == 0 {
            self.pages[page] = (self.entries.len() / PAGE) as u16;
            self.entries.resize(self.entries.len() + PAGE, Folded::Same);
        }
        &mut self.entries[usize::from(self.pages[page]) * PAGE + cp % PAGE]
    }

    fn get(&self, ch: char) -> Folded {
        let cp = ch as usize;
        let page = self.pages.get(cp / PAGE).copied().unwrap_or(0);
        self.entries[usize::from(page) * PAGE + cp % PAGE]
    }
}

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(Table::build)
}

const BLOCK: usize = 16;

/// How many bytes at the start are in whole blocks of ASCII without NUL.
fn ascii_blocks(bytes: &[u8]) -> usize {
    let blocks = bytes.as_chunks::<BLOCK>().0.iter().take_while(|block| {
        // Without a branch per byte, so that the compiler can use SIMD.
        !block
            .iter()
            .fold(false, |other, &b| other | (b == 0) | (b >= 0x80))
    });
    blocks.count() * BLOCK
}

pub fn fold(text: &str) -> String {
    let table = table();
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let (ascii, other) = rest.split_at(ascii_blocks(rest.as_bytes()));
        let start = out.len();
        out.push_str(ascii);
        out[start..].make_ascii_lowercase();

        // One at a time until there has been a block's worth of ASCII again.
        let mut chars = other.chars();
        let mut run = 0;
        while run < BLOCK
            && let Some(ch) = chars.next()
        {
            if ch.is_ascii() {
                run += 1;
                // SQLite LIKE and FTS5 treat embedded NUL bytes as string terminators.
                if ch != '\0' {
                    out.push(ch.to_ascii_lowercase());
                }
            } else {
                run = 0;
                fold_char(ch, table, &mut out);
            }
        }
        rest = chars.as_str();
    }
    out
}

/// Folds a character outside ASCII.
fn fold_char(ch: char, table: &Table, out: &mut String) {
    let cp = ch as u32;
    if (0xac00..=0xd7a3).contains(&cp) {
        let syllable = cp - 0xac00;
        if let Some(l) = char::from_u32(0x1100 + syllable / 588) {
            out.push(l);
        }
        if let Some(v) = char::from_u32(0x1161 + (syllable % 588) / 28) {
            out.push(v);
        }
        let trailing = syllable % 28;
        if trailing != 0
            && let Some(t) = char::from_u32(0x11a7 + trailing)
        {
            out.push(t);
        }
        return;
    }
    match table.get(ch) {
        Folded::Same => out.push(ch),
        Folded::One(one) => out.push(one),
        Folded::Text(at) => out.push_str(&table.texts[usize::from(at)]),
    }
}

/// Indexes into the caller's active subscriptions, independent of Episode paging.
pub fn matching_podcasts(query: &str, titles: &[String]) -> Vec<u32> {
    let query = fold(query.trim());
    let words: Vec<_> = query.split_whitespace().collect();
    if words.is_empty() {
        return vec![];
    }
    let mut results = Vec::new();
    for (i, title) in titles.iter().enumerate() {
        let title = fold(title);
        if words.iter().all(|word| title.contains(word)) {
            results.push((title != query, !title.starts_with(&query), i as u32));
        }
    }
    results.sort_unstable();
    results.into_iter().map(|(_, _, i)| i).collect()
}

#[test]
fn podcast_matches_are_folded_and_prioritize_exact_names() {
    let names = ["Late Café Show", "Cafe Show Daily", "CAFÉ SHOW", "Daily"].map(String::from);
    assert_eq!(matching_podcasts(" café Show ", &names), [2, 1, 0]);
    assert_eq!(matching_podcasts("show late", &names), [0]);
    assert!(matching_podcasts(" ", &names).is_empty());
}
