//! Episode identity reconciliation (`EpisodeIdentity.ts`).

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EpisodeIdentity {
    pub guid: String,
    pub audio_url: String,
    pub title: String,
    pub published: i64,
}

pub trait HasEpisodeIdentity {
    fn guid(&self) -> &str;
    fn audio_url(&self) -> &str;
    fn title(&self) -> &str;
    fn published(&self) -> i64;
}

impl HasEpisodeIdentity for EpisodeIdentity {
    fn guid(&self) -> &str {
        &self.guid
    }
    fn audio_url(&self) -> &str {
        &self.audio_url
    }
    fn title(&self) -> &str {
        &self.title
    }
    fn published(&self) -> i64 {
        self.published
    }
}

/// Match an incoming episode against stored candidates of the same subscription.
/// Fallbacks (audio URL or title+published) are enabled only when `guids_in_feed`
/// is supplied for a complete feed and the stored candidate's old GUID is absent.
pub fn match_episode<'a, T: HasEpisodeIdentity>(
    incoming: &impl HasEpisodeIdentity,
    candidates: impl IntoIterator<Item = &'a T>,
    guids_in_feed: Option<&HashSet<String>>,
) -> Option<&'a T> {
    let mut fallback: Option<&'a T> = None;
    let mut ambiguous = false;
    for stored in candidates {
        if stored.guid() == incoming.guid() {
            return Some(stored);
        }
        let Some(feed_guids) = guids_in_feed else {
            continue;
        };
        if feed_guids.contains(stored.guid()) {
            continue;
        }
        if stored.audio_url() == incoming.audio_url()
            || (stored.title() == incoming.title() && stored.published() == incoming.published())
        {
            if fallback.is_some() {
                ambiguous = true;
            } else {
                fallback = Some(stored);
            }
        }
    }
    if ambiguous { None } else { fallback }
}

/// Indexed candidate lookup for reconciling a complete feed in O(N).
pub struct EpisodeCandidateIndex<'a, T: HasEpisodeIdentity> {
    by_guid: HashMap<&'a str, usize>,
    by_audio: HashMap<&'a str, Vec<usize>>,
    by_title_date: HashMap<(&'a str, i64), Vec<usize>>,
    items: &'a [T],
}

impl<'a, T: HasEpisodeIdentity> EpisodeCandidateIndex<'a, T> {
    pub fn new(items: &'a [T]) -> Self {
        let mut by_guid = HashMap::with_capacity(items.len());
        let mut by_audio: HashMap<&'a str, Vec<usize>> = HashMap::new();
        let mut by_title_date: HashMap<(&'a str, i64), Vec<usize>> = HashMap::new();
        for (idx, ep) in items.iter().enumerate() {
            by_guid.insert(ep.guid(), idx);
            by_audio.entry(ep.audio_url()).or_default().push(idx);
            by_title_date
                .entry((ep.title(), ep.published()))
                .or_default()
                .push(idx);
        }
        Self {
            by_guid,
            by_audio,
            by_title_date,
            items,
        }
    }

    pub fn candidates(&self, incoming: &impl HasEpisodeIdentity) -> Vec<&'a T> {
        if let Some(&idx) = self.by_guid.get(incoming.guid()) {
            return vec![&self.items[idx]];
        }
        let mut seen = HashSet::new();
        let mut result = Vec::new();
        if let Some(list) = self.by_audio.get(incoming.audio_url()) {
            for &idx in list {
                if seen.insert(idx) {
                    result.push(&self.items[idx]);
                }
            }
        }
        if let Some(list) = self
            .by_title_date
            .get(&(incoming.title(), incoming.published()))
        {
            for &idx in list {
                if seen.insert(idx) {
                    result.push(&self.items[idx]);
                }
            }
        }
        result
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredItem {
    id: String,
    #[serde(flatten)]
    identity: EpisodeIdentity,
}
impl HasEpisodeIdentity for StoredItem {
    fn guid(&self) -> &str {
        &self.identity.guid
    }
    fn audio_url(&self) -> &str {
        &self.identity.audio_url
    }
    fn title(&self) -> &str {
        &self.identity.title
    }
    fn published(&self) -> i64 {
        self.identity.published
    }
}

/// Resolve each incoming item independently. Only a complete feed can confirm
/// that an old GUID has disappeared and enable a fallback match.
pub fn match_episodes<'a>(
    incoming: &[EpisodeIdentity],
    stored: &'a [StoredItem],
    complete_feed: bool,
) -> Vec<Option<&'a str>> {
    let guids: Option<HashSet<String>> =
        complete_feed.then(|| incoming.iter().map(|e| e.guid.clone()).collect());
    let index = EpisodeCandidateIndex::new(stored);
    incoming
        .iter()
        .map(|ep| {
            let cands = index.candidates(ep);
            match_episode(ep, cands, guids.as_ref()).map(|m| m.id.as_str())
        })
        .collect()
}
