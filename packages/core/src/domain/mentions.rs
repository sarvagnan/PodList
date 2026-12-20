//! Case- and accent-insensitive Unicode 17.0.0 text folding matching `Mentions.ts`.

use super::mentions_fold_data::FOLD_DATA;
use std::collections::HashMap;
use std::sync::OnceLock;

fn mappings() -> &'static HashMap<u32, String> {
    static MAP: OnceLock<HashMap<u32, String>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut map = HashMap::with_capacity(4096);
        for chunk in FOLD_DATA {
            for row in chunk.split(';') {
                if let Some((source, target)) = row.split_once(':')
                    && let Ok(cp) = u32::from_str_radix(source, 16)
                {
                    let mapped = if target.is_empty() {
                        String::new()
                    } else {
                        target
                            .split(',')
                            .filter_map(|hex| u32::from_str_radix(hex, 16).ok())
                            .filter_map(char::from_u32)
                            .collect()
                    };
                    map.insert(cp, mapped);
                }
            }
        }
        map
    })
}

pub fn fold(text: &str) -> String {
    if text
        .bytes()
        .all(|b| b > 0 && b < 0x80 && !b.is_ascii_uppercase())
    {
        return text.to_owned();
    }
    let map = mappings();
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        let cp = ch as u32;
        if cp == 0 {
            // SQLite LIKE and FTS5 treat embedded NUL bytes as string terminators.
            continue;
        }
        if cp < 0x80 {
            out.push(ch.to_ascii_lowercase());
        } else if (0xac00..=0xd7a3).contains(&cp) {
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
        } else if let Some(mapped) = map.get(&cp) {
            out.push_str(mapped);
        } else {
            out.push(ch);
        }
    }
    out
}
