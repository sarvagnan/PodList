//! The part of the State that some edits need, and writing back only what they changed.
//!
//! A State has a row for every Episode that was ever Played or Starred, so reading and saving all
//! of it makes each edit cost as much as the Library is large. Everything else in it is small. An
//! edit names its Episodes, or finds them in a Playlist's History, so only their rows are read.
//! The reducer runs on that partial State, and the difference is what gets written.

use super::database::{LocalDatabase, StorageError};
use super::importing::ById;
use crate::domain::types::{Change, DownloadMode, EpisodeState, Playlist, State};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// A State whose `episode_states` say nothing about Episodes outside `episodes`.
#[derive(Debug, Clone)]
pub(crate) struct EditState {
    pub state: State,
    pub(super) episodes: BTreeSet<String>,
}

impl EditState {
    /// The same Episodes after edits that [`LocalDatabase::state_for`] was asked about.
    pub fn with(self, state: State) -> Self {
        Self { state, ..self }
    }

    /// A copy of a whole State to try these changes on.
    #[cfg(feature = "desktop")]
    pub fn copy<'a>(whole: &State, changes: impl IntoIterator<Item = &'a Change>) -> State {
        let named = changes.into_iter().flat_map(|c| named_by(c, whole));
        let known = named.filter_map(|id| whole.episode_states.get_key_value(id));
        State {
            episode_states: known.map(|(id, s)| (id.clone(), s.clone())).collect(),
            playlists: whole.playlists.clone(),
            active_playlist_id: whole.active_playlist_id.clone(),
            views: whole.views.clone(),
            download_rules: whole.download_rules.clone(),
            playback_settings: whole.playback_settings.clone(),
            audio_settings: whole.audio_settings.clone(),
            play_choices: whole.play_choices.clone(),
            trash: whole.trash.clone(),
            trash_days: whole.trash_days,
            listening_log: whole.listening_log.clone(),
            feed_refresh_minutes: whole.feed_refresh_minutes,
        }
    }

    /// Bring a whole State, as it was before the edits, up to this one.
    #[cfg(feature = "desktop")]
    pub fn patch(mut self, whole: &mut State) {
        let mut known = std::mem::take(&mut whole.episode_states);
        for id in self.episodes {
            match self.state.episode_states.remove(&id) {
                Some(state) => known.insert(id, state),
                None => known.remove(&id),
            };
        }
        *whole = self.state;
        whole.episode_states = known;
    }
}

/// The Episodes whose Played or Starred this change, or what undoes it, reads or replaces. Every
/// kind of change is listed, so that a new one has to be thought about.
fn named_by<'a>(change: &'a Change, state: &'a State) -> Vec<&'a str> {
    match change {
        Change::SetStar { episode_id, .. }
        | Change::MarkPlayed { episode_id, .. }
        | Change::FinishEntry { episode_id, .. }
        | Change::MarkUnplayed { episode_id } => vec![episode_id],
        // It takes back what this Playlist finished, which may be in Trash until an edit before
        // this one restores it.
        Change::Rewind { playlist_id, .. } => {
            let trash = state.trash_slice().iter().map(|t| &t.playlist);
            let playlists = state.playlists.iter().chain(trash);
            playlists
                .filter(|p| p.id == *playlist_id)
                .flat_map(|p| p.history.iter().map(|h| h.episode_id.as_str()))
                .collect()
        }
        // Only a native history marks these, and it reads them from the catalogue.
        Change::MarkSubscriptionPlayed { .. }
        | Change::AddEntry { .. }
        | Change::MoveEntry { .. }
        | Change::RemoveEntry { .. }
        | Change::SetCursor { .. }
        | Change::ReportPosition { .. }
        | Change::RecordListening { .. }
        | Change::CreatePlaylist { .. }
        | Change::RenamePlaylist { .. }
        | Change::SetClearOnPlayed { .. }
        | Change::DeletePlaylist { .. }
        | Change::PurgePlaylist { .. }
        | Change::RestorePlaylist { .. }
        | Change::SetTrashDays { .. }
        | Change::SetFeedRefreshInterval { .. }
        | Change::SetActivePlaylist { .. }
        | Change::SaveView { .. }
        | Change::DeleteView { .. }
        | Change::SetDownloadRule { .. }
        | Change::SetAudioSettings { .. }
        | Change::SetPlayChoices { .. }
        | Change::SetPlaybackSettings { .. }
        | Change::SetSubscriptionOverrides { .. } => Vec::new(),
    }
}

impl LocalDatabase {
    /// The State as far as these changes need it. Call this in the transaction that records them.
    pub(crate) fn state_for<'a>(
        &self,
        changes: impl Iterator<Item = &'a Change>,
    ) -> Result<EditState, StorageError> {
        let mut state = self.load_state_except_episodes()?;
        let mut episodes = BTreeSet::new();
        for change in changes {
            episodes.extend(named_by(change, &state).into_iter().map(str::to_owned));
            if let Change::MarkSubscriptionPlayed { subscription_id } = change {
                let these = ById::now(self.connection())?.of_podcast("episode", "?");
                let mut stmt = self
                    .connection()
                    .prepare_cached(&format!("SELECT id FROM episode WHERE {these}"))?;
                for id in stmt.query_map([subscription_id], |r| r.get(0))? {
                    episodes.insert(id?);
                }
            }
        }
        state.episode_states = self.episode_states_of(episodes.iter().map(String::as_str))?;
        Ok(EditState { state, episodes })
    }

    /// Played and Starred of these Episodes.
    pub fn episode_states_of<'a>(
        &self,
        episodes: impl Iterator<Item = &'a str>,
    ) -> Result<BTreeMap<String, EpisodeState>, StorageError> {
        let mut stmt = self.connection().prepare_cached(
            "SELECT episode_id, played_at, played_source, starred FROM episode_state
             WHERE episode_id = ?",
        )?;
        let mut states = BTreeMap::new();
        for id in episodes {
            let mut rows = stmt.query([id])?;
            if let Some(row) = rows.next()?
                && let Some(state) = Self::episode_state(row)?
            {
                states.insert(state.episode_id.clone(), state);
            }
        }
        Ok(states)
    }

    /// Save what differs between `before`, which is what [`Self::state_for`] read in this
    /// transaction, and `after`.
    pub(crate) fn write_changes(
        &self,
        before: &EditState,
        after: &State,
    ) -> Result<(), StorageError> {
        debug_assert!(
            after
                .episode_states
                .keys()
                .all(|id| before.episodes.contains(id)),
            "an edit changed an Episode that named_by left out"
        );
        if !self.has_whole_state()? {
            // A new Library. The first edit also saves what it starts with.
            let mut whole = self.load_state()?.episode_states;
            whole.retain(|id, _| !before.episodes.contains(id));
            let mut state = after.clone();
            state.episode_states.extend(whole);
            return self.replace_state(&state);
        }
        let conn = self.connection();
        let before = &before.state;
        write_playlists(conn, &before.playlists, &after.playlists)?;
        if before.views != after.views {
            Self::replace_views(conn, after)?;
        }
        write_episode_states(conn, &before.episode_states, &after.episode_states)?;
        if before.download_rules != after.download_rules {
            Self::replace_download_rules(conn, after)?;
        }
        write_settings(conn, before, after)
    }

    /// Whether every part that is always there has been saved.
    fn has_whole_state(&self) -> Result<bool, StorageError> {
        Ok(self
            .connection()
            .prepare_cached(
                "SELECT EXISTS(SELECT 1 FROM playlist) AND 2 =
                    (SELECT count(*) FROM setting WHERE key IN ('activePlaylistId', 'playbackSettings'))",
            )?
            .query_row([], |r| r.get(0))?)
    }
}

fn write_playlists(
    conn: &Connection,
    before: &[Playlist],
    after: &[Playlist],
) -> Result<(), StorageError> {
    let order = |playlists: &[Playlist]| -> Vec<String> {
        playlists.iter().map(|p| p.id.clone()).collect()
    };
    let old: HashMap<&str, &Playlist> = before.iter().map(|p| (p.id.as_str(), p)).collect();
    let kept: HashSet<&str> = after.iter().map(|p| p.id.as_str()).collect();
    for id in old.keys().filter(|id| !kept.contains(*id)) {
        conn.execute("DELETE FROM playlist WHERE id = ?", [id])?;
        conn.execute("DELETE FROM entry_index WHERE playlist_id = ?", [id])?;
    }
    let moved = order(before) != order(after);
    for (ordinal, playlist) in after.iter().enumerate() {
        let was = old.get(playlist.id.as_str());
        if was != Some(&playlist) {
            conn.prepare_cached(
                "INSERT INTO playlist (id, doc, ordinal) VALUES (?, ?, ?)
                 ON CONFLICT(id) DO UPDATE SET doc = excluded.doc",
            )?
            .execute(params![
                playlist.id,
                serde_json::to_string(playlist)?,
                ordinal as i64
            ])?;
            write_entries(conn, was.copied(), playlist)?;
        }
        if moved {
            conn.prepare_cached("UPDATE playlist SET ordinal = ? WHERE id = ?")?
                .execute(params![ordinal as i64, playlist.id])?;
        }
    }
    Ok(())
}

fn write_entries(
    conn: &Connection,
    before: Option<&Playlist>,
    after: &Playlist,
) -> Result<(), StorageError> {
    let mut old: HashMap<&str, (usize, f64)> = HashMap::new();
    for (ordinal, entry) in before.iter().flat_map(|p| p.entries.iter().enumerate()) {
        old.insert(&entry.episode_id, (ordinal, entry.position));
    }
    let mut seen = HashSet::with_capacity(after.entries.len());
    let mut put = conn.prepare_cached(
        "INSERT INTO entry_index (playlist_id, episode_id, ordinal, position) VALUES (?, ?, ?, ?)
         ON CONFLICT(playlist_id, episode_id) DO UPDATE
         SET ordinal = excluded.ordinal, position = excluded.position",
    )?;
    for (ordinal, entry) in after.entries.iter().enumerate() {
        let id = entry.episode_id.as_str();
        if !seen.insert(id) {
            // As when all of them were written each time: a Playlist holds an Episode once.
            conn.execute(
                "INSERT INTO entry_index (playlist_id, episode_id, ordinal, position)
                 VALUES (?, ?, ?, ?)",
                params![after.id, id, ordinal as i64, entry.position],
            )?;
        }
        if old.get(id) != Some(&(ordinal, entry.position)) {
            put.execute(params![after.id, id, ordinal as i64, entry.position])?;
        }
    }
    let mut remove =
        conn.prepare_cached("DELETE FROM entry_index WHERE playlist_id = ? AND episode_id = ?")?;
    for id in old.keys().filter(|id| !seen.contains(*id)) {
        remove.execute([after.id.as_str(), id])?;
    }
    Ok(())
}

fn write_episode_states(
    conn: &Connection,
    before: &BTreeMap<String, EpisodeState>,
    after: &BTreeMap<String, EpisodeState>,
) -> Result<(), StorageError> {
    let mut remove = conn.prepare_cached("DELETE FROM episode_state WHERE episode_id = ?")?;
    for id in before.keys().filter(|id| !after.contains_key(*id)) {
        remove.execute([id])?;
    }
    let mut put = conn.prepare_cached(
        "INSERT INTO episode_state (episode_id, played_at, played_source, starred)
         VALUES (?, ?, ?, ?)
         ON CONFLICT(episode_id) DO UPDATE SET played_at = excluded.played_at,
            played_source = excluded.played_source, starred = excluded.starred",
    )?;
    for (id, state) in after {
        if before.get(id) != Some(state) {
            LocalDatabase::put_episode_state(&mut put, state)?;
        }
    }
    Ok(())
}

/// `None` where the State leaves a setting out.
fn setting<T: Serialize>(value: Option<&T>) -> Result<Option<String>, StorageError> {
    Ok(value.map(serde_json::to_string).transpose()?)
}

/// Every setting that is in the State, by its key.
pub(super) fn settings(state: &State) -> Result<[(&'static str, Option<String>); 8], StorageError> {
    Ok([
        (
            "activePlaylistId",
            setting(Some(&state.active_playlist_id))?,
        ),
        ("playbackSettings", setting(Some(&state.playback_settings))?),
        ("audioSettings", setting(state.audio_settings.as_ref())?),
        ("playChoices", setting(state.play_choices.as_ref())?),
        ("trash", setting(state.trash.as_ref())?),
        ("trashDays", setting(state.trash_days.as_ref())?),
        ("listeningLog", setting(state.listening_log.as_ref())?),
        (
            "feedRefreshMinutes",
            setting(state.feed_refresh_minutes.as_ref())?,
        ),
    ])
}

fn write_settings(conn: &Connection, before: &State, after: &State) -> Result<(), StorageError> {
    for ((key, was), (_, now)) in settings(before)?.into_iter().zip(settings(after)?) {
        match now {
            now if now == was => {}
            Some(value) => {
                conn.prepare_cached(
                    "INSERT INTO setting (key, value) VALUES (?, ?)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                )?
                .execute([key, &value])?;
            }
            None => {
                conn.execute("DELETE FROM setting WHERE key = ?", [key])?;
            }
        }
    }
    Ok(())
}

pub(super) fn mode_name(mode: DownloadMode) -> &'static str {
    match mode {
        DownloadMode::Never => "never",
        DownloadMode::OnEntry => "onEntry",
        DownloadMode::AllNew => "allNew",
    }
}

/// In a Library without a server every edit is confirmed at once, so the confirmed State is the
/// State, and storing it again with each edit would cost as much as the whole State does. No
/// `confirmedState` stands for that, as it does for whoever reads it. It has to be written down
/// before something makes the two differ.
const CONFIRMED: &str = "confirmedState";

impl LocalDatabase {
    pub(super) fn confirm_every_edit(&self) -> Result<(), StorageError> {
        self.connection()
            .prepare_cached("DELETE FROM sync_meta WHERE key = ?")?
            .execute([CONFIRMED])?;
        Ok(())
    }

    /// Call this in the transaction that changes the State other than by a standalone edit, and
    /// before it does.
    pub(crate) fn settle_confirmed(&self) -> Result<(), StorageError> {
        let left_out: Option<bool> = self
            .connection()
            .prepare_cached(
                "SELECT 1 FROM sync_meta WHERE key = 'playlistLogNext'
                 AND NOT EXISTS (SELECT 1 FROM sync_meta WHERE key = ?)",
            )?
            .query_row([CONFIRMED], |r| r.get(0))
            .optional()?;
        if left_out.is_some() {
            self.set_meta(CONFIRMED, &serde_json::to_string(&self.load_state()?)?)?;
        }
        Ok(())
    }
}

#[cfg(all(test, feature = "sync"))]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]
    use super::*;
    use crate::domain::reducer::apply_operations;
    use crate::domain::types::Operation;
    use crate::sync::{Edit, HttpTransport, SyncClient};
    use rusqlite::types::ValueRef;
    use serde_json::{Value, json};

    type Client = SyncClient<HttpTransport>;

    /// Repeatable, and different for each seed.
    struct Dice(u64);
    impl Dice {
        fn roll(&mut self, sides: u64) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            (self.0 >> 33) % sides
        }

        fn change(&mut self, at: i64) -> Change {
            let episode = format!("e{}", self.roll(9));
            let playlist = ["default", "walks", "runs"][self.roll(3) as usize];
            let source = match self.roll(2) {
                0 => json!({"_tag": "User"}),
                _ => json!({"_tag": "Playback", "playlistId": playlist}),
            };
            let after =
                [Value::Null, json!(format!("e{}", self.roll(9)))][self.roll(2) as usize].clone();
            let yes = self.roll(2) == 0;
            let placement = ["now", "next", "last"][self.roll(3) as usize];
            let subscription = ["s", "t"][self.roll(2) as usize];
            let listening =
                json!([{"day": "2026-12-01", "subscriptionId": subscription, "seconds": 5.0}]);
            serde_json::from_value(match self.roll(27) {
                0 | 1 => json!({"_tag": "SetStar", "episodeId": episode, "starred": yes}),
                2..=3 => json!({"_tag": "MarkPlayed", "episodeId": episode, "source": source}),
                4 => json!({"_tag": "FinishEntry", "episodeId": episode, "playlistId": playlist}),
                5 => json!({"_tag": "MarkUnplayed", "episodeId": episode}),
                6..=8 => json!({"_tag": "AddEntry", "playlistId": playlist, "episodeId": episode,
                    "placement": placement}),
                9 => json!({"_tag": "MoveEntry", "playlistId": playlist, "episodeId": episode, "after": after}),
                10 => json!({"_tag": "RemoveEntry", "playlistId": playlist, "episodeId": episode}),
                11 => json!({"_tag": "SetCursor", "playlistId": playlist, "episodeId": after}),
                12 | 13 => json!({"_tag": "ReportPosition", "playlistId": playlist, "episodeId": episode,
                    "position": self.roll(900), "listenedAt": at, "listening": listening}),
                14 | 15 => json!({"_tag": "Rewind", "playlistId": playlist, "to": at - self.roll(900_000) as i64}),
                16 | 17 => json!({"_tag": "CreatePlaylist", "playlistId": playlist, "name": playlist, "clearOnPlayed": yes}),
                18 => json!({"_tag": "DeletePlaylist", "playlistId": playlist}),
                19 => json!({"_tag": "RestorePlaylist", "playlistId": playlist}),
                20 => json!({"_tag": "SetActivePlaylist", "playlistId": playlist}),
                21 => json!({"_tag": "SaveView", "view": {"id": episode, "name": "View", "filter": {"starred": yes},
                    "sort": "publishedDesc", "limit": null}}),
                22 => json!({"_tag": "DeleteView", "viewId": episode}),
                23 => json!({"_tag": "SetDownloadRule", "rule": {"subscriptionId": subscription, "deviceId": "d",
                    "mode": "allNew", "keepAtMost": self.roll(5)}}),
                24 => json!({"_tag": "SetAudioSettings", "subscriptionId": subscription, "settings": {"monoAudio": yes}}),
                25 => json!({"_tag": "SetPlayChoices", "choices": {"resumeContext": yes}, "ifUnset": self.roll(2) == 0}),
                _ => json!({"_tag": "SetTrashDays", "days": self.roll(4)}),
            })
            .unwrap()
        }
    }

    /// Every table that holds State. A Playlist that an edit left alone keeps its text, which can
    /// say that no Episode followed another. Reading and saving it again leaves that out, and
    /// means the same.
    fn tables(db: &LocalDatabase) -> Vec<String> {
        let mut all = Vec::new();
        for sql in [
            "SELECT id, ordinal, doc FROM playlist ORDER BY ordinal",
            "SELECT playlist_id, episode_id, ordinal, position FROM entry_index ORDER BY 1, 3",
            "SELECT id, ordinal, doc FROM view ORDER BY ordinal",
            "SELECT * FROM episode_state ORDER BY episode_id",
            "SELECT subscription_id, device_id, mode, keep_at_most, since, ordinal FROM download_rule ORDER BY ordinal",
            "SELECT * FROM setting ORDER BY key",
        ] {
            let mut stmt = db.connection().prepare(sql).unwrap();
            let columns = stmt.column_count();
            let mut rows = stmt.query([]).unwrap();
            while let Some(row) = rows.next().unwrap() {
                let cells = (0..columns).map(|i| match row.get_ref(i).unwrap() {
                    ValueRef::Text(text) => {
                        String::from_utf8_lossy(text).replace(",\"followedBy\":null", "")
                    }
                    other => format!("{other:?}"),
                });
                all.push(cells.collect::<Vec<_>>().join("|"));
            }
        }
        all
    }

    fn assert_same(edited: &LocalDatabase, whole: &LocalDatabase, what: &str) {
        let (left, right) = (tables(edited), tables(whole));
        let differs = left.iter().zip(&right).find(|(l, r)| l != r);
        assert_eq!(differs, None, "{what}");
        assert_eq!(left.len(), right.len(), "{what}");
        assert!(edited.load_state().unwrap() == whole.load_state().unwrap());
    }

    fn save_whole(db: &mut LocalDatabase, ops: &[Operation]) {
        let before = db.load_state().unwrap();
        db.save_state(&apply_operations(&before, ops, None).state)
            .unwrap();
    }

    #[test]
    fn edits_leave_what_saving_the_whole_state_would() {
        let mut rewinds = 0;
        for seed in 0..120 {
            let mut dice = Dice(seed * 7_919 + 1);
            let mut edited = LocalDatabase::open_in_memory().unwrap();
            let mut whole = LocalDatabase::open_in_memory().unwrap();
            edited.set_meta("serverProtocolVersion", "14").unwrap();
            for round in 0..60 {
                let at = 1_000_000_000 + round * 70_000;
                let changes: Vec<_> = (0..1 + dice.roll(3)).map(|_| dice.change(at)).collect();
                rewinds += usize::from(changes.iter().any(|c| matches!(c, Change::Rewind { .. })));
                let ops =
                    Client::record_edits(&mut edited, "d", changes, at, seed % 2 == 0).unwrap();
                save_whole(&mut whole, &ops);
                assert_same(
                    &edited,
                    &whole,
                    &format!("seed {seed}, round {round}: {ops:?}"),
                );
            }
        }
        assert!(rewinds > 100);
    }

    #[test]
    fn steps_undo_and_redo_as_they_would_from_the_whole_state() {
        for seed in 0..80 {
            let mut dice = Dice(seed * 104_729 + 3);
            let mut edited = LocalDatabase::open_in_memory().unwrap();
            let mut whole = LocalDatabase::open_in_memory().unwrap();
            edited.set_meta("serverProtocolVersion", "14").unwrap();
            for round in 0..30 {
                let at = 1_000_000_000 + round * 70_000;
                let step: Vec<_> = (0..1 + dice.roll(3))
                    .map(|_| Edit::from(dice.change(at)))
                    .collect();
                // A refused step changes nothing in either.
                let Ok(done) = Client::record_reversible(&mut edited, "d", step, at, false) else {
                    assert_same(&edited, &whole, "refused");
                    continue;
                };
                save_whole(&mut whole, &done.operations);
                let undo = done.undo.into_iter().map(|(change, at)| Edit {
                    change,
                    id: None,
                    at,
                });
                if let Ok(undone) =
                    Client::undo_reversible(&mut edited, "d", undo.collect(), at + 5, false)
                {
                    save_whole(&mut whole, &undone.operations);
                }
                assert_same(&edited, &whole, &format!("seed {seed}, round {round}"));
            }
        }
    }

    #[test]
    fn history_shows_only_500_but_rewind_reads_every_finish_from_sqlite() {
        use crate::domain::types::{Entry, TimelinePoint};
        use crate::storage::EpisodeListQuery;

        let mut db = LocalDatabase::open_in_memory().unwrap();
        let mut state = State::default();
        let playlist = &mut state.playlists[0];
        playlist.entries = (0..502)
            .map(|i| Entry {
                episode_id: format!("e{i}"),
                position: 0.0,
                position_at: 0,
            })
            .collect();
        playlist.cursor = Some("e0".into());
        playlist.timeline.push(TimelinePoint {
            episode_id: "e0".into(),
            position: 8.0,
            at: 10,
        });
        let finishes = playlist
            .entries
            .iter()
            .map(|e| Change::FinishEntry {
                episode_id: e.episode_id.clone(),
                playlist_id: playlist.id.clone(),
            })
            .collect();
        db.save_state(&state).unwrap();
        db.set_meta("serverProtocolVersion", "14").unwrap();
        Client::record_edits(&mut db, "d", finishes, 20, false).unwrap();
        let history = EpisodeListQuery::History {
            playlist_id: "default".into(),
        };
        let shown = db.list_episode_ids(&history).unwrap();
        assert_eq!(shown.len(), 500);
        assert_eq!(shown[0], "e501");
        assert_eq!(shown[499], "e2");
        let rewind = Change::Rewind {
            playlist_id: "default".into(),
            to: 10,
        };
        Client::record_edit(&mut db, "d", rewind, 30, false).unwrap();
        let restored = db.load_state().unwrap();
        let entries = &restored.playlists[0].entries;
        assert_eq!(entries.len(), 502);
        assert_eq!(entries[0].position, 8.0);
        for (i, entry) in entries.iter().enumerate() {
            assert_eq!(entry.episode_id, format!("e{i}"));
        }
        assert!(restored.episode_states.values().all(|e| e.played.is_none()));
        assert!(db.list_episode_ids(&history).unwrap().is_empty());
    }

    #[test]
    fn an_edit_reads_and_writes_only_its_own_episode() {
        let mut db = LocalDatabase::open_in_memory().unwrap();
        db.set_meta("serverProtocolVersion", "13").unwrap();
        let star = |id: &str| -> Change {
            serde_json::from_value(json!({"_tag": "SetStar", "episodeId": id, "starred": true}))
                .unwrap()
        };
        Client::record_edit(&mut db, "d", star("a"), 1, false).unwrap();
        // Reading this row would fail, and rewriting the State would lose it.
        db.connection()
            .execute(
                "INSERT INTO episode_state VALUES ('other', 5, 'unreadable', 0)",
                [],
            )
            .unwrap();
        for standalone in [false, true] {
            // The first standalone edit saves the State that its log starts from.
            if standalone {
                db.set_meta("playlistLogNext", "2").unwrap();
            }
            let before = db.connection().total_changes();
            Client::record_edit(&mut db, "d", star("b"), 2, standalone).unwrap();
            assert!(db.connection().total_changes() - before < 8);
        }
        let kept: i64 = db
            .connection()
            .query_row("SELECT count(*) FROM episode_state", [], |r| r.get(0))
            .unwrap();
        assert_eq!(kept, 3);
    }

    #[test]
    fn the_confirmed_state_is_written_down_before_it_differs() {
        let mut db = LocalDatabase::open_in_memory().unwrap();
        db.set_meta("serverProtocolVersion", "13").unwrap();
        let edit = |db: &mut LocalDatabase, id: &str, standalone| {
            let star = json!({"_tag": "SetStar", "episodeId": id, "starred": true});
            Client::record_edit(
                db,
                "d",
                serde_json::from_value(star).unwrap(),
                1,
                standalone,
            )
            .unwrap();
        };
        edit(&mut db, "a", true);
        assert_eq!(db.get_meta("confirmedState").unwrap(), None);
        let confirmed = db.load_state().unwrap();
        assert_eq!(Client::load_replica(&db).unwrap().confirmed, confirmed);
        for id in ["b", "c"] {
            edit(&mut db, id, false);
            let replica = Client::load_replica(&db).unwrap();
            assert_eq!(replica.confirmed, confirmed);
            assert!(replica.local.episode_states.contains_key(id));
        }
    }

    /// Undo on the desktop works on a copy without the Episodes that a step doesn't name.
    #[cfg(feature = "desktop")]
    #[test]
    fn a_partial_copy_undoes_as_the_whole_state_does() {
        use crate::domain::reducer::apply_in_place;
        use crate::sync::first_merge::undo_one;
        for seed in 0..40 {
            let mut dice = Dice(seed);
            let mut whole = State::default();
            for round in 0..60 {
                let at = 1_000_000_000 + round * 70_000;
                let step: Vec<_> = (0..1 + dice.roll(4)).map(|_| dice.change(at)).collect();
                let mut copy = EditState::copy(&whole, &step);
                for change in &step {
                    let (a, b) = (undo_one(&whole, change, at), undo_one(&copy, change, at));
                    assert_eq!(a.changes, b.changes, "seed {seed}, {change:?}");
                    assert_eq!(a.finishes, b.finishes, "seed {seed}, {change:?}");
                    apply_in_place(&mut whole, change, at);
                    apply_in_place(&mut copy, change, at);
                }
                for (id, state) in &copy.episode_states {
                    assert_eq!(whole.episode_states.get(id), Some(state));
                }
                copy.episode_states = whole.episode_states.clone();
                assert!(copy == whole, "seed {seed}");
            }
        }
    }
}
