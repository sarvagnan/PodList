//! Compact ordered episode list paging (64-row blocks) and bulk batch resolution
//! matching `EpisodeOrder.swift` and `Batch.swift`.

use super::database::{EpisodeSummary, LocalDatabase, StorageError};
use crate::domain::types::{
    PodcastFilter, PodcastFilterMode, PublishedFilter, View, ViewFilter, ViewSort,
};
use crate::domain::view_query::ViewQueryInput;
use serde::{Deserialize, Serialize};

pub const BLOCK_SIZE: usize = 64;
/// Rows per list request. A multiple of the UI's block, within the server's 200.
pub const PAGE_SIZE: usize = BLOCK_SIZE * 3;

/// The same Episodes in the same order, given the same Library.
pub(crate) fn same_list(a: &ViewQueryInput, b: &ViewQueryInput) -> bool {
    a.filter == b.filter && a.sort == b.sort && a.limit == b.limit
}

/// Edits can move Episodes in or out of the list.
pub(crate) fn follows_state(input: &ViewQueryInput) -> bool {
    let f = &input.filter;
    f.played.is_some() || f.starred.is_some() || f.not_in_any_playlist == Some(true)
}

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
    /// Every Episode of a Podcast that this Device has, in the order of `Podcast`. That
    /// one is a View, so after Unsubscribe it leaves out what is neither Starred nor an
    /// Entry. The server has no such list.
    RetainedPodcast {
        subscription_id: String,
    },
}

impl EpisodeListQuery {
    /// The View filter behind a Search, View or Podcast list, with the clock its
    /// relative dates use. The replica and the server's `/api/reads/filter` both
    /// compile this input, so a list reads the same from either.
    pub fn view_input(&self) -> Option<(ViewQueryInput, i64)> {
        let text = |t: &str| (!t.trim().is_empty()).then(|| t.to_owned());
        let newest = |filter| ViewQueryInput {
            filter,
            sort: ViewSort::PublishedDesc,
            limit: None,
        };
        match self {
            Self::Search { query } => Some((
                newest(ViewFilter {
                    text: text(query),
                    ..Default::default()
                }),
                0,
            )),
            Self::View { view, now, search } => {
                let mut filter = view.filter.clone();
                if let Some(extra) = search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    filter.text = Some(match &filter.text {
                        Some(prev) if !prev.trim().is_empty() => format!("{prev} {extra}"),
                        _ => extra.to_string(),
                    });
                }
                Some((
                    ViewQueryInput {
                        filter,
                        sort: view.sort,
                        limit: view.limit,
                    },
                    *now,
                ))
            }
            Self::Podcast {
                subscription_id,
                search,
            } => Some((
                newest(ViewFilter {
                    podcasts: Some(PodcastFilter {
                        mode: PodcastFilterMode::Include,
                        subscription_ids: vec![subscription_id.clone()],
                    }),
                    text: text(search),
                    ..Default::default()
                }),
                0,
            )),
            Self::Playlist { .. }
            | Self::History { .. }
            | Self::Downloads { .. }
            | Self::RetainedPodcast { .. } => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchSelection {
    pub generation: u64,
    pub ranges: Vec<[usize; 2]>,
    /// Explicit Select All on a provisional search, never inferred from its length.
    #[serde(default, rename = "allMatches")]
    pub all_matches: bool,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub boundary: Option<usize>,
}

impl BatchSelection {
    /// Translate an action issued on a title preview, even if it reached the
    /// actor just after the order changed. A manual range never grows.
    #[cfg(feature = "desktop")]
    pub(crate) fn remap_titles(&mut self, positions: &[usize], generation: u64) -> bool {
        if self.all_matches {
            if self.ranges != [[0, positions.len()]] {
                return false;
            }
        } else {
            let mut mapped = Vec::new();
            let mut end = 0;
            for &[a, b] in &self.ranges {
                if a < end || a >= b || b > positions.len() {
                    return false;
                }
                mapped.extend(positions[a..b].iter().map(|&i| [i, i + 1]));
                end = b;
            }
            self.ranges = mapped;
        }
        self.generation = generation;
        true
    }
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
        if selection.all_matches {
            // Commands may arrive either side of the preview handoff.
            let [[0, end]] = selection.ranges.as_slice() else {
                return None;
            };
            if *end == 0
                || *end > self.count()
                || !self
                    .query
                    .view_input()
                    .is_some_and(|(input, _)| input.filter.text.is_some())
            {
                return None;
            }
            return Some(self.ids.clone());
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

/// What decides a list's order. The same stamp means the same IDs, so an order read on
/// another connection is current if the stamps from before and after the read are the same.
#[derive(Debug, Clone)]
pub struct OrderStamp {
    input: Box<ViewQueryInput>,
    library: Option<String>,
    revision: i64,
    catalogue: u64,
}

impl OrderStamp {
    /// `connected` is whether this replica follows a server. `catalogue` counts the
    /// changes the caller knows other connections made: [`LocalDatabase::revision`] only
    /// sees those made through `db`. `None` for lists that aren't a View filter.
    pub fn read(
        db: &LocalDatabase,
        query: &EpisodeListQuery,
        connected: bool,
        catalogue: u64,
    ) -> Option<Self> {
        let input = Box::new(query.view_input()?.0);
        // Edits and merged State only reorder lists that filter on them. Episodes of an
        // unsubscribed Podcast stay listed because of their state.
        let fixed = connected
            && !follows_state(&input)
            && !matches!(
                input.filter.published,
                Some(PublishedFilter::LastDays { .. })
            )
            && db.all_subscribed().unwrap_or(false);
        Some(Self {
            input,
            library: db.get_meta("libraryCursor").ok()?,
            revision: if fixed { 0 } else { db.revision() },
            catalogue: if fixed { 0 } else { catalogue },
        })
    }

    pub fn same(&self, other: &Self) -> bool {
        same_list(&self.input, &other.input)
            && (&self.library, self.revision, self.catalogue)
                == (&other.library, other.revision, other.catalogue)
    }
}

/// The part of a large list that can be shown before its complete order is read.
#[derive(Debug, Clone)]
pub struct FirstPage {
    pub offset: usize,
    /// For a search, only the matches in `rows`.
    pub total: usize,
    pub rows: Vec<EpisodeSummary>,
    /// Matches in names only. Later ones in notes can sort between them.
    pub title_preview: bool,
}

impl FirstPage {
    /// `global` is whether the search covers the whole Library. `None` when nothing can
    /// be shown sooner than the complete order. Title matches need `title-preview`.
    pub fn read(
        db: &mut LocalDatabase,
        input: &ViewQueryInput,
        now: i64,
        offset: usize,
        global: bool,
    ) -> Option<Self> {
        let (total, ids, title_preview) = Self::ids(db, input, now, offset, global)?;
        Some(Self {
            offset,
            total,
            rows: db.summaries_by_ids(&ids, None).ok()?,
            title_preview,
        })
    }

    fn ids(
        db: &mut LocalDatabase,
        input: &ViewQueryInput,
        now: i64,
        offset: usize,
        global: bool,
    ) -> Option<(usize, Vec<String>, bool)> {
        if input.filter.text.is_some() {
            if offset != 0 {
                return None;
            }
            let ids = db.recent_search_ids(input, now, PAGE_SIZE).ok()?;
            // An empty prefix proves nothing about older episodes.
            if !ids.is_empty() {
                return Some((ids.len(), ids, false));
            }
            if cfg!(feature = "title-preview") && global && db.search_pending().ok()? {
                let text = input.filter.text.as_deref()?;
                let titles = db.title_search_ids(text, PAGE_SIZE).ok()?;
                return (!titles.is_empty()).then_some((titles.len(), titles, true));
            }
            return None;
        }
        let total = db.query_view_count(input, now, true).ok()?;
        let ids = db.page_view_ids(input, now, BLOCK_SIZE, offset).ok()?;
        Some((total.max(0) as usize, ids, false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::types::PlayedFilter;

    #[test]
    fn only_state_dependent_views_follow_state_changes() {
        let input = |filter| ViewQueryInput {
            filter,
            sort: ViewSort::PublishedDesc,
            limit: None,
        };
        assert!(!follows_state(&input(ViewFilter {
            text: Some("x".into()),
            ..Default::default()
        })));
        assert!(follows_state(&input(ViewFilter {
            played: Some(PlayedFilter::Unplayed),
            ..Default::default()
        })));
    }
}
