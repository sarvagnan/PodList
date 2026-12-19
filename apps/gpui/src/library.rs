use serde::Deserialize;
use std::{collections::HashMap, error::Error, time::Duration};

#[derive(Deserialize)]
struct Pull {
    snapshot: Snapshot,
}
#[derive(Deserialize)]
struct Snapshot {
    playlists: Vec<Playlist>,
}
#[derive(Deserialize)]
struct Library {
    subscriptions: Vec<Subscription>,
    episodes: Vec<Episode>,
    more: bool,
}
#[derive(Deserialize)]
struct Subscription {
    id: String,
    title: String,
    author: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Episode {
    id: String,
    title: String,
    description: String,
    subscription_id: String,
    guid: String,
    audio_url: String,
    duration: u32,
}
#[derive(Deserialize)]
struct Playlist {
    name: String,
    id: String,
    entries: Vec<Entry>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    episode_id: String,
    position: u32,
}

pub struct Row {
    pub guid: String,
    pub audio_url: String,
    pub title: String,
    pub podcast: String,
    pub author: String,
    pub description: String,
    pub duration: u32,
    pub position_ms: u64,
    pub initials: String,
    pub color: u32,
}

pub struct List {
    pub id: String,
    pub name: String,
    pub rows: Vec<Row>,
    pub selected: usize,
    pub visible: Vec<usize>,
    pub query: String,
    undo: Vec<(usize, usize)>,
}

impl List {
    fn new(id: String, name: String, rows: Vec<Row>) -> Self {
        Self {
            id,
            name,
            visible: (0..rows.len()).collect(),
            rows,
            selected: 0,
            query: String::new(),
            undo: vec![],
        }
    }
    pub fn filter(&mut self, query: String) {
        let needle = query.to_lowercase();
        self.query = query;
        self.selected = 0;
        self.visible = (0..self.rows.len())
            .filter(|&index| {
                let row = &self.rows[index];
                row.title.to_lowercase().contains(&needle)
                    || row.podcast.to_lowercase().contains(&needle)
            })
            .collect();
    }
    pub fn move_to(&mut self, to: usize) {
        if self.query.is_empty() && to < self.rows.len() && self.selected != to {
            let from = self.selected;
            self.undo.push((from, to));
            let row = self.rows.remove(from);
            self.rows.insert(to, row);
            self.selected = to;
        }
    }
    pub fn undo(&mut self) {
        if self.query.is_empty()
            && let Some((from, to)) = self.undo.pop()
        {
            let row = self.rows.remove(to);
            self.rows.insert(from, row);
            self.selected = from;
        }
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty() && self.query.is_empty()
    }
}

// The demo has a complete snapshot and exactly one library page. Refuse truncation.
pub fn load(port: u16) -> Result<Vec<List>, Box<dyn Error>> {
    let base = format!("http://127.0.0.1:{port}/api");
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .into();
    let pull: Pull = agent
        .get(format!("{base}/sync/pull?since=0"))
        .call()?
        .body_mut()
        .read_json()?;
    let library: Library = agent
        .get(format!("{base}/library/changes?since=0&limit=1000"))
        .call()?
        .body_mut()
        .read_json()?;
    if library.more {
        return Err("Expected one demo library page".into());
    }
    let podcasts: HashMap<_, _> = library.subscriptions.iter().map(|s| (&s.id, s)).collect();
    let episodes: HashMap<_, _> = library.episodes.iter().map(|e| (&e.id, e)).collect();
    let mut lists = vec![];
    for playlist in pull.snapshot.playlists {
        let mut rows = vec![];
        for entry in playlist.entries {
            let episode = episodes
                .get(&entry.episode_id)
                .ok_or("Missing demo episode")?;
            let pod = podcasts
                .get(&episode.subscription_id)
                .ok_or("Missing demo subscription")?;
            rows.push(Row {
                guid: episode.guid.clone(),
                audio_url: episode.audio_url.clone(),
                title: episode.title.clone(),
                podcast: pod.title.clone(),
                author: pod.author.clone(),
                description: episode.description.clone(),
                duration: episode.duration,
                position_ms: u64::from(entry.position) * 1000,
                initials: pod
                    .title
                    .split_whitespace()
                    .filter_map(|word| word.chars().next())
                    .collect(),
                color: match pod.title.as_str() {
                    "Market Hours" => 0x8a5a10,
                    "Slow Build" => 0x1d6b45,
                    _ => 0x2b50c8,
                },
            })
        }
        if playlist.id == "large" {
            lists.insert(0, List::new(playlist.id, playlist.name, rows))
        } else {
            lists.push(List::new(playlist.id, playlist.name, rows))
        }
    }
    if lists
        .first()
        .is_none_or(|l| l.rows.len() != 500 || l.name != "Long listening")
    {
        return Err("Expected the 500-entry demo. Start with node run.mjs".into());
    }
    Ok(lists)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn move_and_undo_preserve_order_and_filtered_rows() {
        let mut list = List::new(
            "test".into(),
            "Test".into(),
            (1..=500)
                .map(|i| Row {
                    guid: i.to_string(),
                    audio_url: String::new(),
                    title: format!("Episode {i}"),
                    podcast: "Test".into(),
                    author: String::new(),
                    description: String::new(),
                    duration: 120,
                    position_ms: 0,
                    initials: "T".into(),
                    color: 0,
                })
                .collect(),
        );
        list.move_to(499);
        assert_eq!(list.rows[499].title, "Episode 1");
        list.filter("ePIsode 500".into());
        assert_eq!(list.visible, [498]);
        list.move_to(1);
        assert!(!list.can_undo());
        list.filter(String::new());
        list.undo();
        assert_eq!(list.rows[0].title, "Episode 1");
        assert_eq!(list.rows[499].title, "Episode 500");
        assert_eq!(list.selected, 0);
    }
}

#[cfg(test)]
mod persistence {
    use super::*;
    use crate::state::{Track, restore, save};

    fn fixture(guids: &[&str], port: u16) -> List {
        List::new(
            "test".into(),
            "Test".into(),
            guids
                .iter()
                .map(|guid| Row {
                    title: guid.to_string(),
                    guid: guid.to_string(),
                    audio_url: format!("http://127.0.0.1:{port}/audio/long-list/0.mp3"),
                    podcast: String::new(),
                    author: String::new(),
                    description: String::new(),
                    duration: 120,
                    position_ms: 0,
                    initials: String::new(),
                    color: 0,
                })
                .collect(),
        )
    }
    #[test]
    fn restart_keeps_edits_and_progress_with_fresh_audio_urls() {
        let dir = std::env::temp_dir().join(format!("gpui-state-test-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let file = dir.join("snapshot.json");
        let mut before = [fixture(&["a", "b", "c"], 5000)];
        let original = Track::at(&before[0], 0);
        before[0].rows[0].position_ms = 15890;
        before[0].move_to(2);
        save(&file, &before, Some(original.clone())).unwrap();
        let mut after = [fixture(&["a", "b", "c", "d"], 6000)];
        let now = restore(&file, &mut after).unwrap().unwrap();
        assert_eq!(now, original);
        assert_eq!(now.find(&after), Some((0, 2)));
        assert_eq!(after[0].rows[2].position_ms, 15890);
        assert!(after[0].rows[2].audio_url.contains(":6000/"));
        assert_eq!(after[0].rows[3].guid, "d");
        after[0].move_to(3);
        save(&file, &after, Some(now)).unwrap();
        let mut changed = [fixture(&["b", "c", "d"], 7000)];
        assert!(restore(&file, &mut changed).unwrap().is_none());
        assert_eq!(changed[0].rows[2].guid, "b");
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
