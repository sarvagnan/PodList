//! Unsaved text in the docked editors, kept on this computer so a relaunch
//! brings it back. Drafts are scoped to one Library (local or a server), keyed
//! by field and the View or Playlist they belong to, and removed when the
//! edit is saved or cancelled. Only the fields in [`FIELDS`] are kept: prompts
//! (a pairing link carries a secret) and searches never are.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Editor fields whose unsaved text survives a relaunch.
pub const FIELDS: [&str; 7] = [
    "view-name",
    "view-text",
    "view-from",
    "view-to",
    "view-min",
    "view-max",
    "playlist-name",
];

/// Drafts older than this are dropped when the file is read.
const KEEP_MS: i64 = 30 * 86_400_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Draft {
    value: String,
    saved_ms: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Drafts {
    /// Library scope → "field target" → draft.
    libraries: BTreeMap<String, BTreeMap<String, Draft>>,
}

fn path() -> PathBuf {
    podlist_core::storage::default_data_dir().join("gpui-drafts.json")
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default()
}

/// A stable, opaque scope for a Library's source label ("On this computer" or
/// a server's host), so the file does not repeat server names.
pub fn scope(source: &str) -> Option<String> {
    let source = source.trim();
    if source.is_empty() {
        return None;
    }
    // FNV-1a, 64 bit: stable across runs and Rust versions.
    let hash = source.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    Some(format!("{hash:016x}"))
}

fn key(field: &str, target: &str) -> String {
    format!("{field} {target}")
}

impl Drafts {
    pub fn load() -> Self {
        Self::parse(
            &std::fs::read_to_string(path()).unwrap_or_default(),
            now_ms(),
        )
    }

    pub fn parse(text: &str, now: i64) -> Self {
        let mut drafts: Self = serde_json::from_str(text).unwrap_or_default();
        for entries in drafts.libraries.values_mut() {
            entries.retain(|k, d| {
                now - d.saved_ms < KEEP_MS && FIELDS.iter().any(|f| k.starts_with(&format!("{f} ")))
            });
        }
        drafts.libraries.retain(|_, entries| !entries.is_empty());
        drafts
    }

    pub fn get(&self, library: &str, field: &str, target: &str) -> Option<&str> {
        self.libraries
            .get(library)?
            .get(&key(field, target))
            .map(|d| d.value.as_str())
    }

    /// Keep `value` as the draft. Returns whether anything changed.
    pub fn set(&mut self, library: &str, field: &str, target: &str, value: &str, now: i64) -> bool {
        if !FIELDS.contains(&field) {
            return false;
        }
        let entries = self.libraries.entry(library.to_owned()).or_default();
        let k = key(field, target);
        if entries.get(&k).is_some_and(|d| d.value == value) {
            return false;
        }
        entries.insert(
            k,
            Draft {
                value: value.to_owned(),
                saved_ms: now,
            },
        );
        true
    }

    pub fn clear(&mut self, library: &str, field: &str, target: &str) -> bool {
        let Some(entries) = self.libraries.get_mut(library) else {
            return false;
        };
        let removed = entries.remove(&key(field, target)).is_some();
        if entries.is_empty() {
            self.libraries.remove(library);
        }
        removed
    }

    /// Drop every draft for a View or Playlist that was deleted.
    pub fn clear_target(&mut self, library: &str, target: &str) -> bool {
        let Some(entries) = self.libraries.get_mut(library) else {
            return false;
        };
        let before = entries.len();
        let suffix = format!(" {target}");
        entries.retain(|k, _| !k.ends_with(&suffix));
        let changed = entries.len() != before;
        if entries.is_empty() {
            self.libraries.remove(library);
        }
        changed
    }

    pub fn save(&self) {
        self.save_to(&path());
    }

    /// Write through a temporary file so a crash never leaves half a file.
    pub fn save_to(&self, path: &Path) {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let Ok(text) = serde_json::to_string_pretty(self) else {
            return;
        };
        let partial = path.with_extension("json.partial");
        if std::fs::write(&partial, text).is_ok() {
            let _ = std::fs::rename(&partial, path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drafts_are_scoped_per_library_and_target() {
        let a = scope("On this computer").unwrap_or_default();
        let b = scope("podlist.example:8443").unwrap_or_default();
        assert_ne!(a, b);
        assert_eq!(scope("  "), None);
        assert_eq!(scope("On this computer"), Some(a.clone()));
        assert!(!a.contains("computer"));
        let mut d = Drafts::default();
        assert!(d.set(&a, "view-name", "v1", "Morning", 10));
        assert!(!d.set(&a, "view-name", "v1", "Morning", 11));
        assert!(d.set(&b, "view-name", "v1", "Evening", 10));
        assert!(d.set(&a, "view-text", "v2", "rust", 10));
        assert_eq!(d.get(&a, "view-name", "v1"), Some("Morning"));
        assert_eq!(d.get(&b, "view-name", "v1"), Some("Evening"));
        assert_eq!(d.get(&a, "view-name", "v2"), None);
        // Prompts and searches are never kept.
        assert!(!d.set(&a, "prompt", "", "https://pair?token=x", 10));
        assert!(!d.set(&a, "subscribe", "", "query", 10));
        assert!(d.clear(&a, "view-name", "v1"));
        assert!(!d.clear(&a, "view-name", "v1"));
        assert!(d.clear_target(&a, "v2"));
        assert_eq!(d.get(&a, "view-text", "v2"), None);
        assert_eq!(d, {
            let mut only_b = Drafts::default();
            only_b.set(&b, "view-name", "v1", "Evening", 10);
            only_b
        });
    }

    #[test]
    fn drafts_survive_a_round_trip_and_old_ones_expire() {
        let lib = scope("On this computer").unwrap_or_default();
        let mut d = Drafts::default();
        d.set(&lib, "view-from", "v", "2026-12-01", 1_000);
        d.set(&lib, "playlist-name", "p", "Commute", KEEP_MS + 5_000);
        let dir = std::env::temp_dir().join(format!("podlist-drafts-{}", now_ms()));
        let file = dir.join("gpui-drafts.json");
        d.save_to(&file);
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(Drafts::parse(&text, 2_000), d);
        let later = Drafts::parse(&text, KEEP_MS + 6_000);
        assert_eq!(later.get(&lib, "view-from", "v"), None);
        assert_eq!(later.get(&lib, "playlist-name", "p"), Some("Commute"));
        assert_eq!(Drafts::parse("not json", 0), Drafts::default());
        let foreign = r#"{"libraries":{"x":{"prompt ":{"value":"secret","saved_ms":1}}}}"#;
        assert_eq!(Drafts::parse(foreign, 2), Drafts::default());
    }
}
