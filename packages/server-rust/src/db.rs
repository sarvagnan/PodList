use super::*;
use podlist_core::domain::{
    mentions,
    types::{Change, DownloadMode, DownloadRule, EpisodeState, Operation},
};
use rusqlite::{OpenFlags, functions::FunctionFlags, params};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

#[derive(serde::Deserialize)]
struct Migration {
    id: i64,
    name: String,
    statements: Vec<String>,
}

pub fn writer_lock(path: &str) -> Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    let f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(format!("{path}.server-lock"))
        .map_err(internal)?;
    f.try_lock()
        .map_err(|_| internal("another Rust server holds the writer lock"))?;
    Ok(f)
}

/// A second connection to a database `open` has already prepared.
pub fn open_read_only(path: &str) -> Result<Connection> {
    let db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    db.execute_batch(
        "PRAGMA busy_timeout=5000; PRAGMA cache_size=-16384; PRAGMA temp_store=MEMORY;
         PRAGMA mmap_size=268435456;",
    )?;
    Ok(db)
}

pub fn open(path: &str) -> Result<Connection> {
    let mut db = Connection::open(path)?;
    db.execute_batch(
        "PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; PRAGMA foreign_keys=ON;
 PRAGMA busy_timeout=5000; PRAGMA cache_size=-65536; PRAGMA temp_store=MEMORY; PRAGMA mmap_size=268435456;",
    )?;
    db.create_scalar_function(
        "fold",
        1,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |c| Ok(mentions::fold(&c.get::<String>(0)?)),
    )?;
    let migrations: BTreeMap<String, Vec<Migration>> =
        serde_json::from_str(include_str!("../migrations.json"))?;
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    for (table, steps) in migrations {
        tx.execute_batch(&format!(
            "CREATE TABLE IF NOT EXISTS {table}(migration_id INTEGER PRIMARY KEY NOT NULL,
            created_at datetime NOT NULL DEFAULT current_timestamp, name VARCHAR(255) NOT NULL)"
        ))?;
        let applied = tx
            .prepare(&format!(
                "SELECT migration_id,name FROM {table} ORDER BY migration_id"
            ))?
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        if applied.len() > steps.len()
            || applied
                .iter()
                .zip(&steps)
                .any(|((id, name), m)| *id != m.id || *name != m.name)
        {
            return Err(internal("unknown migration history"));
        }
        for m in steps.into_iter().skip(applied.len()) {
            for statement in m.statements {
                tx.execute_batch(&statement)?;
            }
            if table == "effect_sql_migrations" && m.id == 4 {
                tx.execute_batch(
                    "UPDATE subscription SET title_folded=fold(title);UPDATE episode SET
            title_folded=fold(title), description_folded=fold(description);",
                )?;
            }
            tx.execute(
                &format!("INSERT INTO {table}(migration_id,name) VALUES (?,?)"),
                params![m.id, m.name],
            )?;
        }
    }
    tx.commit()?;
    db.execute_batch("PRAGMA analysis_limit=400; PRAGMA optimize;")?;
    Ok(db)
}

// SQLite changes data_version only for commits made through another
// connection. A cached snapshot must follow external projection writes even
// when the log cursor hasn't moved. Call inside the request transaction.
pub fn refresh(db: &Connection, state: &mut Library, previous: &mut i64) -> Result<()> {
    let version = db.query_row("PRAGMA data_version", [], |r| r.get(0))?;
    if version != *previous {
        *state = load(db)?;
        *previous = version;
    }
    Ok(())
}

pub fn load(db: &Connection) -> Result<Library> {
    let mut state = json!({"episodeStates":{},"downloadRules":[]});
    let mut settings = db.prepare("SELECT key,value FROM setting")?;
    let mut rows = settings.query([])?;
    while let Some(r) = rows.next()? {
        state[r.get::<_, String>(0)?] = serde_json::from_str(&r.get::<_, String>(1)?)?;
    }
    if state.get("activePlaylistId").is_none() {
        if db.query_row(
            "SELECT EXISTS(SELECT 1 FROM setting) OR EXISTS(SELECT 1 FROM operation_log)",
            [],
            |r| r.get::<_, bool>(0),
        )? {
            return Err(internal("incomplete state projection"));
        }
        return Ok(Library::default());
    }
    for table in ["playlist", "view"] {
        let docs = db
            .prepare(&format!("SELECT doc FROM {table} ORDER BY ordinal"))?
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        state[format!("{table}s")] = Value::Array(
            docs.iter()
                .map(|doc| serde_json::from_str(doc))
                .collect::<serde_json::Result<_>>()?,
        );
    }
    let mut library: Library = serde_json::from_value(state)?;
    let mut stmt = db.prepare("SELECT episode_id,played_source,starred FROM episode_state")?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let id: String = r.get(0)?;
        library.episode_states.insert(
            id.clone(),
            EpisodeState {
                episode_id: id,
                played: r
                    .get::<_, Option<String>>(1)?
                    .map(|s| serde_json::from_str(&s))
                    .transpose()?,
                starred: r.get(2)?,
            },
        );
    }
    let mut stmt = db.prepare(
        "SELECT subscription_id, device_id, mode, keep_at_most, since FROM download_rule ORDER
            BY rowid",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        library.download_rules.push(DownloadRule {
            subscription_id: r.get(0)?,
            device_id: r.get(1)?,
            mode: serde_json::from_value(Value::String(r.get(2)?))?,
            keep_at_most: r.get(3)?,
            since: r.get(4)?,
        });
    }
    Ok(library)
}

// One exhaustive decision governs both replay and persistence. A new
// change must declare its episode-state dependencies before it can compile.
pub enum EpisodeChanges<'a> {
    Independent,
    ById(HashSet<&'a String>),
    All,
}

pub fn episode_changes(ops: &[Operation]) -> EpisodeChanges<'_> {
    let mut ids: Option<HashSet<_>> = None;
    for op in ops {
        match &op.change {
            Change::MarkPlayed { episode_id, .. }
            | Change::FinishEntry { episode_id, .. }
            | Change::MarkUnplayed { episode_id }
            | Change::SetStar { episode_id, .. } => {
                ids.get_or_insert_default().insert(episode_id);
            }
            Change::MarkSubscriptionPlayed { .. } => {
                // Expansion reads played status even when it generates no MarkPlayed.
                ids.get_or_insert_default();
            }
            // Rewind may clear any episode in the selected playlist's history.
            Change::Rewind { .. } => return EpisodeChanges::All,
            Change::AddEntry { .. }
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
            | Change::SetSubscriptionOverrides { .. } => {}
        }
    }
    ids.map_or(EpisodeChanges::Independent, EpisodeChanges::ById)
}

pub fn save(
    tx: &Connection,
    before: &Library,
    after: &Library,
    episodes: EpisodeChanges<'_>,
) -> Result<()> {
    let first: bool = tx.query_row("SELECT NOT EXISTS(SELECT 1 FROM setting)", [], |r| r.get(0))?;
    macro_rules! setting {
        ($field:ident,$key:literal) => {
            if first || before.$field != after.$field {
                let value = serde_json::to_string(&after.$field)?;
                if value == "null" {
                    tx.execute("DELETE FROM setting WHERE key=?", [$key])?;
                } else {
                    tx.execute(
                        "INSERT OR REPLACE INTO setting(key,value) VALUES (?,?)",
                        params![$key, value],
                    )?;
                }
            }
        };
    }
    setting!(listening_log, "listeningLog");
    setting!(active_playlist_id, "activePlaylistId");
    setting!(playback_settings, "playbackSettings");
    setting!(audio_settings, "audioSettings");
    setting!(play_choices, "playChoices");
    setting!(trash, "trash");
    setting!(trash_days, "trashDays");
    setting!(feed_refresh_minutes, "feedRefreshMinutes");
    if first || before.views != after.views {
        tx.execute("DELETE FROM view", [])?;
        for (i, v) in after.views.iter().enumerate() {
            tx.execute(
                "INSERT INTO view(id,doc,ordinal) VALUES (?,?,?)",
                params![v.id, serde_json::to_string(v)?, i as i64],
            )?;
        }
    }
    if first || before.download_rules != after.download_rules {
        tx.execute("DELETE FROM download_rule", [])?;
        for r in &after.download_rules {
            tx.execute(
                "INSERT INTO download_rule(subscription_id, device_id, mode, keep_at_most, since) VALUES
            (?, ?, ?, ?, ?)",
                params![r.subscription_id, r.device_id, serde_json::to_value(r.mode)?.as_str(), r.keep_at_most, if r.mode == DownloadMode::AllNew { r.since } else { None }],
            )?;
        }
    }
    for old in &before.playlists {
        if !after.playlists.iter().any(|p| p.id == old.id) {
            tx.execute("DELETE FROM playlist WHERE id=?", [&old.id])?;
            tx.execute("DELETE FROM entry_index WHERE playlist_id=?", [&old.id])?;
        }
    }
    for (i, p) in after.playlists.iter().enumerate() {
        if !first && before.playlists.get(i) == Some(p) {
            continue;
        }
        tx.execute(
            "INSERT OR REPLACE INTO playlist(id,doc,ordinal) VALUES (?,?,?)",
            params![p.id, serde_json::to_string(p)?, i as i64],
        )?;
        let old = before
            .playlists
            .iter()
            .find(|o| o.id == p.id)
            .filter(|_| !first);
        let mut put = tx.prepare_cached(
            "INSERT OR REPLACE INTO entry_index(playlist_id, episode_id, ordinal, position) VALUES
            (?, ?, ?, ?)",
        )?;
        for (j, e) in p.entries.iter().enumerate() {
            if old.and_then(|o| o.entries.get(j)) != Some(e) {
                put.execute(params![p.id, e.episode_id, j as i64, e.position])?;
            }
        }
        if let Some(old) = old {
            let ids: std::collections::HashSet<_> =
                p.entries.iter().map(|e| &e.episode_id).collect();
            for e in &old.entries {
                if !ids.contains(&e.episode_id) {
                    tx.execute(
                        "DELETE FROM entry_index WHERE playlist_id=? AND episode_id=?",
                        [&p.id, &e.episode_id],
                    )?;
                }
            }
        }
    }
    let changed = match episodes {
        EpisodeChanges::Independent => return Ok(()),
        EpisodeChanges::ById(ids) => ids,
        EpisodeChanges::All => before
            .episode_states
            .keys()
            .chain(after.episode_states.keys())
            .collect(),
    };
    let mut put = tx.prepare_cached(
        "INSERT OR REPLACE INTO episode_state(episode_id, played_at, played_source, starred)
            VALUES (?, ?, ?, ?)",
    )?;
    for id in changed {
        let new = after.episode_states.get(id);
        if new == before.episode_states.get(id) {
            continue;
        }
        if let Some(e) = new {
            put.execute(params![
                id,
                e.played.as_ref().map(|p| p.at),
                e.played.as_ref().map(serde_json::to_string).transpose()?,
                e.starred
            ])?;
        } else {
            tx.execute("DELETE FROM episode_state WHERE episode_id=?", [id])?;
        }
    }
    Ok(())
}
