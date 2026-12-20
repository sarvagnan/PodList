//! Compact ordered episode list paging (64-row blocks) and bulk batch resolution
//! matching `EpisodeOrder.swift` and `Batch.swift`.

use super::database::{EpisodeSummary, LocalDatabase, StorageError};
use crate::domain::types::View;
use serde::{Deserialize, Serialize};

pub const BLOCK_SIZE: usize = 64;

#[derive(Debug, Clone)]
pub enum EpisodeListQuery {
    Search {
        query: String,
    },
    View {
        view: View,
        now: i64,
        search: Option<String>,
    },
    Playlist {
        playlist_id: String,
        search: Option<String>,
    },
    History {
        playlist_id: String,
    },
    Podcast {
        subscription_id: String,
        search: String,
    },
    Downloads {
        episode_ids: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchSelection {
    pub generation: u64,
    pub ranges: Vec<[usize; 2]>,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub boundary: Option<usize>,
}

/// Compact snapshot of a list's full row ordering so GPUI can scroll across
/// 1,000,000+ rows while only fetching visible 64-row blocks.
#[derive(Debug, Clone)]
pub struct EpisodeOrder {
    pub generation: u64,
    pub revision: i64,
    pub query: EpisodeListQuery,
    /// Ordered episode IDs for fast O(1) slice paging and selection lookup.
    pub ids: Vec<String>,
}

impl EpisodeOrder {
    pub fn build(
        db: &LocalDatabase,
        query: EpisodeListQuery,
        generation: u64,
    ) -> Result<Self, StorageError> {
        let revision = db.revision();
        let ids = db.list_episode_ids(&query)?;
        Ok(Self {
            generation,
            revision,
            query,
            ids,
        })
    }

    pub fn count(&self) -> usize {
        self.ids.len()
    }

    pub fn index_of(&self, selected: &str, near: usize) -> usize {
        let fallback = near.min(self.ids.len().saturating_sub(1));
        if selected.is_empty() {
            return fallback;
        }
        if self.ids.get(near).is_some_and(|id| id == selected) {
            return near;
        }
        self.ids
            .iter()
            .position(|id| id == selected)
            .unwrap_or(fallback)
    }

    pub fn rows(
        &self,
        db: &LocalDatabase,
        start: usize,
    ) -> Result<Option<Vec<EpisodeSummary>>, StorageError> {
        if db.revision() != self.revision {
            return Ok(None);
        }
        if start >= self.ids.len() {
            return Ok(Some(Vec::new()));
        }
        let end = self.ids.len().min(start + BLOCK_SIZE);
        let playlist_id = match &self.query {
            EpisodeListQuery::Playlist { playlist_id, .. }
            | EpisodeListQuery::History { playlist_id } => Some(playlist_id.as_str()),
            _ => None,
        };
        let rows = db.summaries_by_ids(&self.ids[start..end], playlist_id)?;
        if rows.len() != end - start {
            return Ok(None);
        }
        Ok(Some(rows))
    }

    /// Resolve only the selected index intervals in display order without forcing
    /// uncached rows into the UI cache. Returns `None` on stale generation/bounds.
    pub fn resolve_batch(&self, selection: &BatchSelection) -> Option<Vec<String>> {
        if selection.generation != self.generation {
            return None;
        }
        let mut resolved = Vec::new();
        let mut end = 0usize;
        for &[a, b] in &selection.ranges {
            if a < end || a >= b || b > self.ids.len() {
                return None;
            }
            end = b;
            resolved.extend(self.ids[a..b].iter().cloned());
        }
        Some(resolved)
    }
}
