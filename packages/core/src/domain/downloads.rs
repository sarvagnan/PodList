//! Pure offline download planning (`DownloadPlanner.ts`).

use super::types::{DownloadMode, State};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub fn active_entries(state: &State) -> HashSet<String> {
    state
        .playlists
        .iter()
        .flat_map(|p| p.entries.iter().map(|e| e.episode_id.clone()))
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleFacts {
    pub subscription_id: String,
    pub mode: DownloadMode,
    pub keep_at_most: Option<i64>,
    pub since: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EpisodeFacts {
    pub id: String,
    pub subscription_id: String,
    pub published: i64,
    pub played: bool,
    pub starred: bool,
    pub entry: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredFacts {
    pub episode_id: String,
    pub manual: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadPlan {
    pub fetch: Vec<String>,
    pub discard: Vec<String>,
}

pub fn plan_downloads(
    rules: &[RuleFacts],
    episodes: &[EpisodeFacts],
    stored: &[StoredFacts],
) -> DownloadPlan {
    let mut wanted_order = Vec::new();
    let mut wanted = HashSet::new();
    let mut by_subscription: HashMap<&str, Vec<&EpisodeFacts>> = HashMap::new();
    for e in episodes {
        by_subscription
            .entry(e.subscription_id.as_str())
            .or_default()
            .push(e);
    }

    for rule in rules {
        if rule.mode == DownloadMode::Never {
            continue;
        }
        let Some(own) = by_subscription.get(rule.subscription_id.as_str()) else {
            continue;
        };
        for e in own {
            if e.entry && !e.played && wanted.insert(e.id.clone()) {
                wanted_order.push(e.id.clone());
            }
        }
        if rule.mode == DownloadMode::AllNew {
            let mut fresh: Vec<&EpisodeFacts> = own
                .iter()
                .copied()
                .filter(|e| !e.played && !e.entry && e.published >= rule.since)
                .collect();
            fresh.sort_by_key(|a| std::cmp::Reverse(a.published));
            let limit = rule
                .keep_at_most
                .map(|n| n.max(0) as usize)
                .unwrap_or(fresh.len());
            for e in fresh.into_iter().take(limit) {
                if wanted.insert(e.id.clone()) {
                    wanted_order.push(e.id.clone());
                }
            }
        }
    }

    let stored_ids: HashSet<&str> = stored.iter().map(|s| s.episode_id.as_str()).collect();
    let starred: HashSet<&str> = episodes
        .iter()
        .filter(|e| e.starred)
        .map(|e| e.id.as_str())
        .collect();

    DownloadPlan {
        fetch: wanted_order
            .into_iter()
            .filter(|id| !stored_ids.contains(id.as_str()))
            .collect(),
        discard: stored
            .iter()
            .filter(|s| {
                !s.manual
                    && !wanted.contains(s.episode_id.as_str())
                    && !starred.contains(s.episode_id.as_str())
            })
            .map(|s| s.episode_id.clone())
            .collect(),
    }
}
