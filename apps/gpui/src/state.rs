// Fixtures are reseeded on every launch. Server IDs and ports change, RSS GUIDs do not.
use crate::library::List;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, io, path::Path};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    pub playlist: String,
    pub guid: String,
}

impl Track {
    pub fn at(list: &List, index: usize) -> Self {
        Self {
            playlist: list.id.clone(),
            guid: list.rows[index].guid.clone(),
        }
    }
    pub fn find(&self, lists: &[List]) -> Option<(usize, usize)> {
        let list = lists.iter().position(|l| l.id == self.playlist)?;
        let row = lists[list].rows.iter().position(|r| r.guid == self.guid)?;
        Some((list, row))
    }
}

#[derive(Deserialize, Serialize)]
struct Snapshot {
    now: Option<Track>,
    queues: HashMap<String, Vec<(String, u64)>>,
}

pub fn save(path: &Path, lists: &[List], now: Option<Track>) -> io::Result<()> {
    let mut queues = HashMap::new();
    for list in lists {
        queues.insert(
            list.id.clone(),
            list.rows
                .iter()
                .map(|r| (r.guid.clone(), r.position_ms))
                .collect(),
        );
    }
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&temp, serde_json::to_vec(&Snapshot { now, queues })?)?;
    fs::rename(temp, path)
}

pub fn restore(path: &Path, lists: &mut [List]) -> io::Result<Option<Track>> {
    let data = match fs::read(path) {
        Ok(data) => data,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let saved: Snapshot = serde_json::from_slice(&data)?;
    for list in lists.iter_mut() {
        if let Some(queue) = saved.queues.get(&list.id) {
            let order: HashMap<_, _> = queue
                .iter()
                .enumerate()
                .map(|(i, (guid, ms))| (guid, (i, *ms)))
                .collect();
            list.rows
                .sort_by_key(|row| order.get(&row.guid).map_or(usize::MAX, |entry| entry.0));
            for row in &mut list.rows {
                if let Some(&(_, ms)) = order.get(&row.guid) {
                    row.position_ms = ms.min(u64::from(row.duration) * 1000);
                }
            }
        }
    }
    Ok(saved.now.filter(|track| track.find(lists).is_some()))
}
