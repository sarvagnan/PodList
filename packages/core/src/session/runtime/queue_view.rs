//! Up next, Playlist target, Listening Timeline and Rewind for the session actor.
//!
//! Snapshots are resent only when their fingerprint changes, so Position reports during
//! playback do not copy Entries or Episodes; upcoming Entries go out in `BLOCK_SIZE`
//! pages fetched with `queueRange`, like Library rows.

use super::browse::Unknown;
use super::{REWIND_FINAL, SessionActor, now_millis};
use crate::domain::types::{Change, Playlist};
use crate::session::queue::{
    EntrySets, TimelineKind, entry_sets, first_live, place_after, preview_rewind,
    queue_fingerprint, restored_since, rewind_change, split_upcoming, step_after, timeline_events,
    timeline_fingerprint,
};
use crate::session::{
    Episode as UiEpisode, Event, QueueEntry, QueuePlaylist, QueueSnapshot, RestoredEntries,
    RewindPreview, TimelineRow, TimelineSnapshot,
};
use crate::storage::{BLOCK_SIZE, EpisodeSummary, LocalDatabase};
use crate::sync::first_merge;
use serde::Deserialize;
use std::collections::HashMap;

pub(super) const TARGET: &str = "target";
pub(super) const PLAYING: &str = "playing";
const TARGET_META: &str = "nextLastTarget";
/// SQLite variable limit headroom for title lookups.
const LOOKUP_CHUNK: usize = 500;

/// Upcoming Entry ids of the last snapshot of one role, for `queueRange`.
#[derive(Debug, Clone, Default)]
pub(super) struct QueueOrder {
    pub generation: u64,
    pub playlist_id: String,
    pub ids: Vec<String>,
    pub print: u64,
}

#[derive(Debug, Default)]
pub(super) struct QueueViews {
    /// The Playlist that Play Next and Play Last add to; empty follows the Active Playlist.
    pub target: String,
    pub generation: u64,
    pub orders: HashMap<&'static str, QueueOrder>,
    /// Playlist and fingerprint of the last Timeline sent.
    pub timeline: Option<(String, u64)>,
    /// Set by every recorded change; playback ticks check it before recomputing.
    pub dirty: bool,
    /// Player Episode and Playlist the `playing` snapshot was built for.
    pub player: (String, String),
    /// Bumped when the catalogue may have new titles or artwork.
    pub catalogue: u64,
    /// The Episode opened with `inspect`, beside a list it is not part of.
    pub inspected: Option<Inspected>,
    /// The Entry `reveal` selects as it browses to its Playlist.
    pub reveal: Option<String>,
}

#[derive(Debug, Default)]
pub(super) struct Inspected {
    id: String,
    /// The Playlist it was opened from, for its saved Position; may be empty.
    playlist: String,
    last: Option<UiEpisode>,
}

#[derive(Deserialize)]
struct MoveRequest {
    playlist: String,
    #[serde(default)]
    after: Option<String>,
}

impl SessionActor {
    pub(super) fn load_queue_target(&mut self) {
        self.queue.target = self
            .db
            .as_ref()
            .and_then(|db| db.get_meta(TARGET_META).ok().flatten())
            .unwrap_or_default();
    }

    /// The chosen target, or the Active Playlist when none is chosen or it is gone.
    pub(super) fn target_playlist_id(&self) -> String {
        let chosen = &self.queue.target;
        if !chosen.is_empty() && self.state.playlists.iter().any(|p| &p.id == chosen) {
            chosen.clone()
        } else {
            self.state.active_playlist_id.clone()
        }
    }

    fn playing_playlist_id(&self) -> String {
        let key = &self.player.key;
        if !key.is_empty() && self.state.playlists.iter().any(|p| &p.id == key) {
            key.clone()
        } else {
            self.state.active_playlist_id.clone()
        }
    }

    fn role_playlist_id(&self, role: &str) -> String {
        if role == PLAYING {
            self.playing_playlist_id()
        } else {
            self.target_playlist_id()
        }
    }

    pub(super) fn handle_target(&mut self, playlist_id: &str) {
        let id = playlist_id;
        if !id.is_empty() && !self.state.playlists.iter().any(|p| p.id == id) {
            return;
        }
        self.queue.target = id.to_owned();
        if let Some(db) = self.db.as_ref() {
            let _ = if id.is_empty() {
                db.delete_meta(TARGET_META)
            } else {
                db.set_meta(TARGET_META, id)
            };
        }
        self.refresh_queues(false);
    }

    /// Called after playback ticks: recompute only if a change was recorded or the
    /// playing Entry changed.
    pub(super) fn refresh_queues_after_tick(&mut self) {
        let player = (self.player.id.clone(), self.player.key.clone());
        if self.queue.dirty || self.queue.player != player {
            self.refresh_queues(false);
            self.refresh_timeline(false);
        }
    }

    pub(super) fn refresh_queues(&mut self, force: bool) {
        self.queue.dirty = false;
        self.queue.player = (self.player.id.clone(), self.player.key.clone());
        for role in [TARGET, PLAYING] {
            self.emit_queue(role, force);
        }
        self.emit_inspected();
    }

    /// Open an Episode beside the browsed list without changing the list or its
    /// selection (web Target panel title click). `playlist_id` is the Playlist it was
    /// opened from, for its Position. An empty id closes it.
    pub(super) fn handle_inspect(&mut self, episode_id: &str, playlist_id: &str) {
        if episode_id.is_empty() {
            self.queue.inspected = None;
            return;
        }
        self.queue.inspected = Some(Inspected {
            id: episode_id.to_owned(),
            playlist: playlist_id.to_owned(),
            last: None,
        });
        self.emit_inspected();
        // An unparsable generation leaves the list's selection alone and sends the notes.
        self.handle_select(episode_id, "", 0);
    }

    /// Resend the inspected Episode when what it shows changed.
    fn emit_inspected(&mut self) {
        let (Some(open), Some(db)) = (self.queue.inspected.as_ref(), self.db.as_ref()) else {
            return;
        };
        let playlist = Some(open.playlist.as_str()).filter(|p| !p.is_empty());
        let episode = db
            .summaries_by_ids(std::slice::from_ref(&open.id), playlist)
            .ok()
            .and_then(|mut rows| rows.pop())
            .or_else(|| self.known_row(&open.id).cloned())
            .and_then(|row| self.with_local_facts(vec![row], None).pop())
            .map_or_else(
                || UiEpisode {
                    id: open.id.clone(),
                    title: "Episode unavailable".into(),
                    ..Default::default()
                },
                |(s, unknown)| self.ui_episode_from_summary(s, unknown),
            );
        if open.last.as_ref() == Some(&episode) {
            return;
        }
        if let Some(open) = self.queue.inspected.as_mut() {
            open.last = Some(episode.clone());
        }
        let _ = self.events.try_send(Event::Inspected(episode));
    }

    /// The Entry ids of every Playlist, before a change that may bring Entries back.
    pub(super) fn entry_sets(&self) -> EntrySets {
        entry_sets(&self.state.playlists)
    }

    /// Offer the Entries that came back since `before` (web `restoredEntriesAtom`).
    pub(super) fn offer_restored(&self, before: &EntrySets) {
        let entries: Vec<RestoredEntries> = restored_since(before, &self.state.playlists)
            .into_iter()
            .map(|(playlist_id, episode_ids)| RestoredEntries {
                name: self
                    .state
                    .playlists
                    .iter()
                    .find(|p| p.id == playlist_id)
                    .map(|p| p.name.clone())
                    .unwrap_or_default(),
                playlist_id,
                episode_ids,
            })
            .collect();
        if !entries.is_empty() {
            let _ = self.events.try_send(Event::Restored { entries });
        }
    }

    /// Show Restored Entries: browse to the Playlist and select the first of `ids`
    /// (newline-separated) that is still an Entry, on the Entries list.
    pub(super) fn handle_reveal(&mut self, playlist_id: &str, ids: &str) {
        let Some(playlist) = self.state.playlists.iter().find(|p| p.id == playlist_id) else {
            self.emit_notice("That Playlist is no longer in your Library".into());
            return;
        };
        let Some(id) = first_live(playlist, ids.lines().map(str::trim)) else {
            let name = playlist.name.clone();
            self.emit_notice(format!("Those Entries are no longer in {name}"));
            return;
        };
        self.queue.reveal = Some(id);
        self.navigate("playlist", playlist_id, "", true);
        self.queue.reveal = None;
    }

    fn emit_queue(&mut self, role: &'static str, force: bool) {
        let Some(db) = self.db.as_ref() else {
            return;
        };
        let playlist_id = self.role_playlist_id(role);
        let Some(playlist) = self.state.playlists.iter().find(|p| p.id == playlist_id) else {
            return;
        };
        let playing = (self.player.key == playlist.id).then_some(self.player.id.as_str());
        let mut print = queue_fingerprint(&self.state, playlist, playing);
        print ^= self.queue.catalogue.rotate_left(17);
        print ^= u64::from(!self.queue.target.is_empty() && role == TARGET);
        if !force
            && self
                .queue
                .orders
                .get(role)
                .is_some_and(|o| o.print == print && o.playlist_id == playlist.id)
        {
            return;
        }

        let (current, upcoming) = split_upcoming(playlist);
        let ids: Vec<String> = upcoming.iter().map(|e| e.episode_id.clone()).collect();
        let current_row = current.map(|e| {
            self.queue_rows(db, playlist, std::slice::from_ref(&e.episode_id))
                .pop()
                .unwrap_or_default()
        });
        let rows = self.queue_rows(db, playlist, &ids[..ids.len().min(BLOCK_SIZE)]);
        let playlists = self
            .state
            .playlists
            .iter()
            .map(|p| QueuePlaylist {
                id: p.id.clone(),
                name: p.name.clone(),
                count: p.entries.len(),
                active: p.id == self.state.active_playlist_id,
            })
            .collect();
        self.queue.generation = self.queue.generation.wrapping_add(1);
        let snapshot = QueueSnapshot {
            role: role.to_owned(),
            generation: self.queue.generation,
            playlist_id: playlist.id.clone(),
            name: playlist.name.clone(),
            active: playlist.id == self.state.active_playlist_id,
            chosen: role == TARGET && !self.queue.target.is_empty(),
            playlists,
            current: current_row,
            upcoming: ids.len(),
            block: BLOCK_SIZE,
            offset: 0,
            rows,
        };
        self.queue.orders.insert(
            role,
            QueueOrder {
                generation: self.queue.generation,
                playlist_id: playlist.id.clone(),
                ids,
                print,
            },
        );
        let missing = pending_ids(snapshot.current.iter().chain(&snapshot.rows));
        let _ = self.events.try_send(Event::Queue(snapshot));
        self.want_titles(missing);
    }

    /// Up next rows for `ids` in order, Positions from the State and titles from the
    /// catalogue; an Episode missing from it is marked unavailable.
    fn queue_rows(
        &self,
        db: &LocalDatabase,
        playlist: &Playlist,
        ids: &[String],
    ) -> Vec<QueueEntry> {
        let mut summaries = summaries(db, ids);
        let known = ids.iter().filter_map(|id| {
            let local = summaries.remove(id);
            local.or_else(|| self.known_row(id).cloned())
        });
        let known = self.with_local_facts(known.collect(), None);
        let known: HashMap<&str, &(EpisodeSummary, Unknown)> =
            known.iter().map(|row| (row.0.id.as_str(), row)).collect();
        ids.iter()
            .map(|id| {
                let position = playlist
                    .entries
                    .iter()
                    .find(|e| &e.episode_id == id)
                    .map_or(0.0, |e| e.position);
                match known.get(id.as_str()) {
                    Some((s, unknown)) => QueueEntry {
                        id: id.clone(),
                        title: s.title.clone(),
                        podcast: s.podcast.clone(),
                        art: s.artwork_url.clone().unwrap_or_default(),
                        duration: s.duration.unwrap_or(0.0),
                        position,
                        played: s.played,
                        played_unknown: unknown.played,
                        available: true,
                    },
                    None => QueueEntry {
                        id: id.clone(),
                        title: if self.sync_in_flight && self.server.is_some() {
                            "Still syncing · Play from server"
                        } else {
                            "Episode unavailable"
                        }
                        .into(),
                        position,
                        played: self
                            .state
                            .episode_states
                            .get(id)
                            .is_some_and(|s| s.played.is_some()),
                        ..Default::default()
                    },
                }
            })
            .collect()
    }

    pub(super) fn handle_queue_range(&mut self, generation: &str, role: &str, offset: usize) {
        let role = if role == PLAYING { PLAYING } else { TARGET };
        let Ok(generation) = generation.parse::<u64>() else {
            return;
        };
        let (Some(db), Some(order)) = (self.db.as_ref(), self.queue.orders.get(role)) else {
            return;
        };
        if order.generation != generation {
            return;
        }
        let Some(playlist) = self
            .state
            .playlists
            .iter()
            .find(|p| p.id == order.playlist_id)
        else {
            return;
        };
        let start = (offset / BLOCK_SIZE) * BLOCK_SIZE;
        let end = order.ids.len().min(start + BLOCK_SIZE);
        let rows = if start < end {
            self.queue_rows(db, playlist, &order.ids[start..end])
        } else {
            Vec::new()
        };
        let missing = pending_ids(rows.iter());
        let _ = self.events.try_send(Event::QueueRows {
            role: role.to_owned(),
            generation,
            offset: start,
            rows,
        });
        self.want_titles(missing);
    }

    fn entry_title(&self, episode_id: &str) -> String {
        self.db
            .as_ref()
            .and_then(|db| summaries(db, &[episode_id.to_owned()]).remove(episode_id))
            .or_else(|| self.known_row(episode_id).cloned())
            .map_or_else(|| "Entry".into(), |s| s.title)
    }

    fn record_move(&mut self, playlist_id: &str, episode_id: &str, after: Option<String>) {
        let title = format!("Moved “{}”", self.entry_title(episode_id));
        self.apply_single_undoable(
            &title,
            Change::MoveEntry {
                playlist_id: playlist_id.to_owned(),
                episode_id: episode_id.to_owned(),
                after,
            },
        );
    }

    /// Move an upcoming Entry one place, never above the Entry at the Cursor.
    pub(super) fn handle_queue_step(&mut self, episode_id: &str, playlist_id: &str, delta: f64) {
        let Some(after) = self
            .state
            .playlists
            .iter()
            .find(|p| p.id == playlist_id)
            .and_then(|p| step_after(p, episode_id, delta))
        else {
            return;
        };
        self.record_move(playlist_id, episode_id, after);
    }

    /// Drop an upcoming Entry after another; `after` empty or null puts it first.
    pub(super) fn handle_queue_move(&mut self, episode_id: &str, payload: &str) {
        let Ok(request) = serde_json::from_str::<MoveRequest>(payload) else {
            return;
        };
        let after = request.after.unwrap_or_default();
        let Some(anchor) = self
            .state
            .playlists
            .iter()
            .find(|p| p.id == request.playlist)
            .and_then(|p| place_after(p, episode_id, &after))
        else {
            return;
        };
        self.record_move(&request.playlist, episode_id, anchor);
    }

    /// The Timeline of the Playlist on screen, if any.
    pub(super) fn refresh_timeline(&mut self, force: bool) {
        if !matches!(self.scope.as_str(), "playlist" | "history") {
            self.queue.timeline = None;
            return;
        }
        let key = self.key.clone();
        self.emit_timeline(&key, force);
    }

    pub(super) fn emit_timeline(&mut self, playlist_id: &str, force: bool) {
        let Some(playlist) = self.state.playlists.iter().find(|p| p.id == playlist_id) else {
            return;
        };
        let print = timeline_fingerprint(playlist) ^ self.queue.catalogue.rotate_left(29);
        if !force
            && self
                .queue
                .timeline
                .as_ref()
                .is_some_and(|(id, p)| id == playlist_id && *p == print)
        {
            return;
        }
        let events = timeline_events(playlist);
        let mut ids: Vec<String> = events.iter().map(|e| e.episode_id.clone()).collect();
        ids.sort_unstable();
        ids.dedup();
        let titles = self
            .db
            .as_ref()
            .map(|db| summaries(db, &ids))
            .unwrap_or_default();
        let now = now_millis();
        let mut rows = Vec::with_capacity(events.len() + 8);
        let mut last_day = String::new();
        for event in &events {
            let at = event.moment();
            let day = day_label(at, now);
            if day != last_day {
                rows.push(TimelineRow {
                    kind: "day".into(),
                    at,
                    label: day.clone(),
                    ..Default::default()
                });
                last_day = day;
            }
            rows.push(TimelineRow {
                kind: event.kind.as_str().into(),
                episode_id: event.episode_id.clone(),
                title: titles
                    .get(&event.episode_id)
                    .map_or_else(|| "Episode unavailable".into(), |s| s.title.clone()),
                at,
                end: event.end,
                from: event.from,
                to: event.to,
                label: clock(at),
                end_label: if event.kind == TimelineKind::Listened && event.end > event.start {
                    clock(event.end)
                } else {
                    String::new()
                },
            });
        }
        self.queue.timeline = Some((playlist_id.to_owned(), print));
        let _ = self.events.try_send(Event::Timeline(TimelineSnapshot {
            playlist_id: playlist.id.clone(),
            name: playlist.name.clone(),
            rows,
        }));
    }

    pub(super) fn handle_preview_rewind(&mut self, playlist_id: &str, to: i64) {
        let Some(playlist) = self.state.playlists.iter().find(|p| p.id == playlist_id) else {
            return;
        };
        let name = playlist.name.clone();
        let outcome = preview_rewind(&self.state, playlist_id, to, now_millis());
        let preview = match outcome {
            None => RewindPreview {
                playlist_id: playlist_id.to_owned(),
                name,
                to,
                label: clock(to),
                ..Default::default()
            },
            Some(o) => {
                let mut ids: Vec<String> = o
                    .unplayed
                    .iter()
                    .chain(&o.restored)
                    .chain(o.cursor.iter())
                    .cloned()
                    .collect();
                ids.sort_unstable();
                ids.dedup();
                let titles = self
                    .db
                    .as_ref()
                    .map(|db| summaries(db, &ids))
                    .unwrap_or_default();
                let title = |id: &String| {
                    titles
                        .get(id)
                        .map_or_else(|| "Episode unavailable".into(), |s| s.title.clone())
                };
                RewindPreview {
                    playlist_id: playlist_id.to_owned(),
                    name,
                    to,
                    label: clock(to),
                    changes: true,
                    unverified: self.unmerged(),
                    cursor_title: o.cursor.as_ref().map(title).unwrap_or_default(),
                    position: o.position,
                    unplayed: o.unplayed.iter().map(title).collect(),
                    restored: o.restored.iter().map(title).collect(),
                }
            }
        };
        let _ = self.events.try_send(Event::RewindPreview(preview));
    }

    /// Rewind as one undoable step; Undo restores Positions, the Cursor, Played and
    /// takes the restored Entries back out.
    pub(super) fn handle_rewind(&mut self, playlist_id: &str, to: i64) {
        if preview_rewind(&self.state, playlist_id, to, now_millis()).is_none() {
            return;
        }
        let name = self
            .state
            .playlists
            .iter()
            .find(|p| p.id == playlist_id)
            .map(|p| p.name.clone())
            .unwrap_or_default();
        let entries = entry_sets(&self.state.playlists);
        let rewind = rewind_change(playlist_id, to);
        let undo = first_merge::undo_one(&self.state, &rewind, now_millis());
        // Before the first merge this State doesn't say what a Rewind replaces.
        if undo.changes.is_empty() && !self.unmerged() {
            self.emit_error(REWIND_FINAL.into());
            return;
        }
        if !self.try_record_changes(vec![rewind.clone()]) {
            return;
        }
        let title = format!("Rewind {name} to {}", clock(to));
        self.record_rewind(title, undo, rewind);
        self.emit_library();
        self.offer_restored(&entries);
    }
}

fn pending_ids<'a>(rows: impl Iterator<Item = &'a QueueEntry>) -> Vec<String> {
    rows.filter(|r| !r.available)
        .map(|r| r.id.clone())
        .collect()
}

fn summaries(db: &LocalDatabase, ids: &[String]) -> HashMap<String, EpisodeSummary> {
    let mut out = HashMap::with_capacity(ids.len());
    for chunk in ids.chunks(LOOKUP_CHUNK) {
        if let Ok(rows) = db.summaries_by_ids(chunk, None) {
            out.extend(rows.into_iter().map(|s| (s.id.clone(), s)));
        }
    }
    out
}

fn zoned(ms: i64) -> jiff::Zoned {
    jiff::Timestamp::from_millisecond(ms)
        .unwrap_or(jiff::Timestamp::UNIX_EPOCH)
        .to_zoned(jiff::tz::TimeZone::system())
}

/// Local time of day, 24-hour, as the web Timeline shows it.
pub(super) fn clock(ms: i64) -> String {
    zoned(ms).strftime("%H:%M").to_string()
}

/// "Today", "Yesterday" or "Mon 21 Dec" in local time.
pub(super) fn day_label(ms: i64, now: i64) -> String {
    let date = zoned(ms).date();
    let today = zoned(now).date();
    match today.since(date).map(|span| span.get_days()) {
        Ok(0) => "Today".into(),
        Ok(1) => "Yesterday".into(),
        _ => zoned(ms).strftime("%a %-d %b").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_labels_are_relative_to_now() {
        let now = 1_766_318_400_000; // 21 Dec 2025 12:00 UTC
        assert_eq!(day_label(now, now), "Today");
        assert_eq!(day_label(now - 86_400_000, now), "Yesterday");
        let older = day_label(now - 5 * 86_400_000, now);
        assert!(!older.is_empty() && older != "Today" && older != "Yesterday");
        assert_eq!(clock(now).len(), 5);
    }
}
