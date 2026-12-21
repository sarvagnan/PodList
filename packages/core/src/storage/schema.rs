//! Shared PodList SQLite schema and migrations (mirrors `Sql.ts` & `SharedSchema.swift`).

use crate::domain::mentions;
use rusqlite::{Connection, OptionalExtension, Transaction};

pub struct Migration {
    pub id: i64,
    pub name: &'static str,
    pub statements: &'static [&'static str],
}

pub const SHARED_MIGRATIONS: &[Migration] = &[
    Migration {
        id: 1,
        name: "library_and_state",
        statements: &[
            "CREATE TABLE subscription (
                id TEXT PRIMARY KEY,
                feed_url TEXT NOT NULL UNIQUE,
                title TEXT NOT NULL,
                author TEXT,
                description TEXT,
                artwork_url TEXT,
                subscribed_at INTEGER NOT NULL,
                unsubscribed_at INTEGER,
                played_threshold REAL,
                playback_settings TEXT NOT NULL DEFAULT '{}'
            )",
            "CREATE TABLE episode (
                id TEXT PRIMARY KEY,
                subscription_id TEXT NOT NULL REFERENCES subscription (id),
                guid TEXT NOT NULL,
                title TEXT NOT NULL,
                description TEXT NOT NULL,
                published INTEGER NOT NULL,
                duration REAL,
                audio_url TEXT NOT NULL,
                artwork_url TEXT,
                chapters TEXT NOT NULL DEFAULT '[]',
                audio_updated_at INTEGER,
                UNIQUE (subscription_id, guid)
            )",
            "CREATE INDEX episode_published ON episode (published DESC)",
            "CREATE INDEX episode_subscription_published ON episode (subscription_id, published DESC)",
            "CREATE TABLE episode_state (
                episode_id TEXT PRIMARY KEY,
                played_at INTEGER,
                played_source TEXT,
                starred INTEGER NOT NULL DEFAULT 0
            )",
            "CREATE TABLE entry_index (
                playlist_id TEXT NOT NULL,
                episode_id TEXT NOT NULL,
                ordinal INTEGER NOT NULL,
                position REAL NOT NULL,
                PRIMARY KEY (playlist_id, episode_id)
            )",
            "CREATE INDEX entry_index_episode ON entry_index (episode_id)",
            "CREATE TABLE playlist (id TEXT PRIMARY KEY, doc TEXT NOT NULL)",
            "CREATE TABLE view (id TEXT PRIMARY KEY, doc TEXT NOT NULL)",
            "CREATE TABLE download_rule (
                subscription_id TEXT NOT NULL,
                device_id TEXT NOT NULL,
                mode TEXT NOT NULL,
                keep_at_most INTEGER,
                PRIMARY KEY (subscription_id, device_id)
            )",
            "CREATE TABLE setting (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
        ],
    },
    Migration {
        id: 2,
        name: "episode_chapters_source",
        statements: &[
            "ALTER TABLE episode ADD COLUMN chapters_url TEXT",
            "ALTER TABLE episode ADD COLUMN chapters_fetched_at INTEGER",
        ],
    },
    Migration {
        id: 3,
        name: "list_order",
        statements: &[
            "ALTER TABLE playlist ADD COLUMN ordinal INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE view ADD COLUMN ordinal INTEGER NOT NULL DEFAULT 0",
            "UPDATE playlist SET ordinal = CASE WHEN id = 'default' THEN 0
                ELSE 1 + (SELECT count(*) FROM playlist p WHERE p.id <> 'default' AND p.rowid < playlist.rowid) END",
            "UPDATE view SET ordinal = (SELECT count(*) FROM view v WHERE v.rowid < view.rowid)",
        ],
    },
    Migration {
        id: 4,
        name: "mentions_and_rule_since",
        statements: &[
            "ALTER TABLE subscription ADD COLUMN title_folded TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE episode ADD COLUMN title_folded TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE episode ADD COLUMN description_folded TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE download_rule ADD COLUMN since INTEGER",
        ],
    },
];

pub const CLIENT_MIGRATIONS: &[Migration] = &[
    Migration {
        id: 1,
        name: "outbox",
        statements: &[
            "CREATE TABLE outbox (seq INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT NOT NULL UNIQUE, operation TEXT NOT NULL)",
            "CREATE TABLE sync_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
        ],
    },
    Migration {
        id: 2,
        name: "download",
        statements: &[
            "CREATE TABLE download (episode_id TEXT PRIMARY KEY, manual INTEGER NOT NULL, bytes INTEGER NOT NULL, saved_at INTEGER NOT NULL)",
        ],
    },
];

pub const PORTABLE_MIGRATIONS: &[Migration] = &[
    Migration {
        id: 1,
        name: "publisher_links",
        statements: &[
            "ALTER TABLE subscription ADD COLUMN website_url TEXT",
            "ALTER TABLE episode ADD COLUMN website_url TEXT",
        ],
    },
    Migration {
        id: 2,
        name: "download_rule_order",
        statements: &[
            "ALTER TABLE download_rule ADD COLUMN ordinal INTEGER NOT NULL DEFAULT 0",
            "WITH ranked AS (
                SELECT rowid AS id, row_number() OVER (ORDER BY rowid) - 1 AS ordinal FROM download_rule
            )
            UPDATE download_rule SET ordinal = (SELECT ordinal FROM ranked WHERE ranked.id = download_rule.rowid)",
        ],
    },
    Migration {
        id: 3,
        name: "covering_indexes_and_fts5",
        statements: &[
            "DROP INDEX IF EXISTS episode_published",
            "DROP INDEX IF EXISTS episode_subscription_published",
            "CREATE INDEX episode_published ON episode (published DESC, id, subscription_id, duration)",
            "CREATE INDEX episode_published_asc ON episode (published, id, subscription_id, duration)",
            "CREATE INDEX episode_subscription_published ON episode (subscription_id, published DESC, id, duration)",
            "CREATE INDEX episode_subscription_published_asc ON episode (subscription_id, published, id, duration)",
            "CREATE INDEX episode_duration_asc ON episode (duration, id, subscription_id, published)",
            "CREATE INDEX episode_duration_desc ON episode (duration DESC, id, subscription_id, published)",
            "CREATE INDEX episode_starred ON episode_state (episode_id) WHERE starred = 1",
            "CREATE INDEX entry_in_progress ON entry_index (episode_id) WHERE position > 0",
            "CREATE INDEX entry_playlist_ordinal ON entry_index (playlist_id, ordinal, episode_id, position)",
            "CREATE VIRTUAL TABLE episode_search USING fts5(
                title_folded, description_folded, content='episode', content_rowid='rowid',
                tokenize='trigram'
            )",
            "INSERT INTO episode_search (episode_search) VALUES ('rebuild')",
            "CREATE TRIGGER episode_search_insert AFTER INSERT ON episode BEGIN
                INSERT INTO episode_search (rowid, title_folded, description_folded)
                VALUES (new.rowid, new.title_folded, new.description_folded);
            END",
            "CREATE TRIGGER episode_search_delete AFTER DELETE ON episode BEGIN
                INSERT INTO episode_search (episode_search, rowid, title_folded, description_folded)
                VALUES ('delete', old.rowid, old.title_folded, old.description_folded);
            END",
            "CREATE TRIGGER episode_search_update AFTER UPDATE OF title_folded, description_folded ON episode
            WHEN old.title_folded IS NOT new.title_folded OR old.description_folded IS NOT new.description_folded BEGIN
                INSERT INTO episode_search (episode_search, rowid, title_folded, description_folded)
                VALUES ('delete', old.rowid, old.title_folded, old.description_folded);
                INSERT INTO episode_search (rowid, title_folded, description_folded)
                VALUES (new.rowid, new.title_folded, new.description_folded);
            END",
            "CREATE VIRTUAL TABLE subscription_search USING fts5(
                title_folded, content='subscription', content_rowid='rowid',
                tokenize='trigram'
            )",
            "INSERT INTO subscription_search (subscription_search) VALUES ('rebuild')",
            "CREATE TRIGGER subscription_search_insert AFTER INSERT ON subscription BEGIN
                INSERT INTO subscription_search (rowid, title_folded) VALUES (new.rowid, new.title_folded);
            END",
            "CREATE TRIGGER subscription_search_delete AFTER DELETE ON subscription BEGIN
                INSERT INTO subscription_search (subscription_search, rowid, title_folded)
                VALUES ('delete', old.rowid, old.title_folded);
            END",
            "CREATE TRIGGER subscription_search_update AFTER UPDATE OF title_folded ON subscription
            WHEN old.title_folded IS NOT new.title_folded BEGIN
                INSERT INTO subscription_search (subscription_search, rowid, title_folded)
                VALUES ('delete', old.rowid, old.title_folded);
                INSERT INTO subscription_search (rowid, title_folded) VALUES (new.rowid, new.title_folded);
            END",
        ],
    },
    Migration {
        id: 4,
        name: "feed_poll_state",
        statements: &[
            "CREATE TABLE feed_poll (
                subscription_id TEXT PRIMARY KEY REFERENCES subscription (id) ON DELETE CASCADE,
                checked_at INTEGER,
                failures INTEGER NOT NULL DEFAULT 0,
                etag TEXT,
                last_modified TEXT
            )",
        ],
    },
    Migration {
        id: 5,
        name: "resumable_catalogue_search",
        statements: &[
            // Preserve the existing index on upgrades. Pending rows have never
            // been inserted in FTS, so deleting their tokens would corrupt it.
            "CREATE TABLE episode_search_pending (episode_rowid INTEGER PRIMARY KEY)",
            "DROP TRIGGER episode_search_insert",
            "DROP TRIGGER episode_search_update",
            "DROP TRIGGER episode_search_delete",
            "CREATE TRIGGER episode_search_insert AFTER INSERT ON episode BEGIN
                INSERT INTO episode_search_pending SELECT new.rowid
                    WHERE EXISTS (SELECT 1 FROM sync_meta WHERE key='deferSearch');
                INSERT INTO episode_search(rowid,title_folded,description_folded)
                    SELECT new.rowid,new.title_folded,new.description_folded
                    WHERE NOT EXISTS (SELECT 1 FROM episode_search_pending WHERE episode_rowid=new.rowid);
            END",
            "CREATE TRIGGER episode_search_delete AFTER DELETE ON episode BEGIN
                INSERT INTO episode_search(episode_search,rowid,title_folded,description_folded)
                    SELECT 'delete',old.rowid,old.title_folded,old.description_folded
                    WHERE NOT EXISTS (SELECT 1 FROM episode_search_pending WHERE episode_rowid=old.rowid);
                DELETE FROM episode_search_pending WHERE episode_rowid=old.rowid;
            END",
            "CREATE TRIGGER episode_search_update AFTER UPDATE OF title_folded, description_folded ON episode
             WHEN (old.title_folded IS NOT new.title_folded OR old.description_folded IS NOT new.description_folded)
                AND NOT EXISTS (SELECT 1 FROM episode_search_pending WHERE episode_rowid=new.rowid) BEGIN
                INSERT INTO episode_search(episode_search,rowid,title_folded,description_folded)
                    VALUES ('delete',old.rowid,old.title_folded,old.description_folded);
                INSERT INTO episode_search(rowid,title_folded,description_folded)
                    VALUES (new.rowid,new.title_folded,new.description_folded);
            END",
        ],
    },
];

fn ensure_journal(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS _podlist_migrations (
            scope TEXT NOT NULL,
            id INTEGER NOT NULL,
            name TEXT NOT NULL,
            PRIMARY KEY (scope, id)
        )",
    )
}

fn has_column(tx: &Transaction<'_>, table: &str, column: &str) -> rusqlite::Result<bool> {
    let mut stmt = tx.prepare(&format!("PRAGMA table_info({table})"))?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let name: String = row.get(1)?;
        if name == column {
            return Ok(true);
        }
    }
    Ok(false)
}

fn table_exists(tx: &Transaction<'_>, table: &str) -> rusqlite::Result<bool> {
    let found: Option<i64> = tx
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type IN ('table', 'view') AND name = ?",
            [table],
            |r| r.get(0),
        )
        .optional()?;
    Ok(found.is_some())
}

fn backfill_mentions(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    let subs: Vec<(String, String)> = {
        let mut stmt = tx.prepare("SELECT id, title FROM subscription ORDER BY id")?;
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    {
        let mut update = tx.prepare("UPDATE subscription SET title_folded = ? WHERE id = ?")?;
        for (id, title) in subs {
            update.execute(rusqlite::params![mentions::fold(&title), id])?;
        }
    }

    let eps: Vec<(String, String, String)> = {
        let mut stmt = tx.prepare("SELECT id, title, description FROM episode ORDER BY id")?;
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    {
        let mut update =
            tx.prepare("UPDATE episode SET title_folded = ?, description_folded = ? WHERE id = ?")?;
        for (id, title, desc) in eps {
            update.execute(rusqlite::params![
                mentions::fold(&title),
                mentions::fold(&desc),
                id
            ])?;
        }
    }
    Ok(())
}

/// Run shared migrations up to `max_shared_id` (useful for testing upgrade migrations
/// like `migrations.json` from schema v3 → v4).
pub fn migrate_shared_up_to(conn: &mut Connection, max_shared_id: i64) -> rusqlite::Result<()> {
    ensure_journal(conn)?;
    for m in SHARED_MIGRATIONS.iter().filter(|m| m.id <= max_shared_id) {
        let applied: Option<i64> = conn
            .query_row(
                "SELECT id FROM _podlist_migrations WHERE scope = 'shared' AND id = ?",
                [m.id],
                |r| r.get(0),
            )
            .optional()?;
        if applied.is_some() {
            continue;
        }
        let tx = conn.transaction()?;
        // Handle pre-existing DBs created by Swift/TS migrations cleanly.
        let skip_ddl = match m.id {
            1 => table_exists(&tx, "subscription")?,
            2 => has_column(&tx, "episode", "chapters_url")?,
            3 => has_column(&tx, "playlist", "ordinal")?,
            4 => has_column(&tx, "episode", "title_folded")?,
            _ => false,
        };
        if !skip_ddl {
            for stmt in m.statements {
                tx.execute_batch(stmt)?;
            }
        }
        if m.id == 4 {
            backfill_mentions(&tx)?;
        }
        tx.execute(
            "INSERT INTO _podlist_migrations (scope, id, name) VALUES ('shared', ?, ?)",
            rusqlite::params![m.id, m.name],
        )?;
        tx.commit()?;
    }
    Ok(())
}

/// Run all shared, client, and portable migrations idempotently.
pub fn migrate_all(conn: &mut Connection) -> rusqlite::Result<()> {
    migrate_shared_up_to(conn, i64::MAX)?;
    run_scope(conn, "client", CLIENT_MIGRATIONS)?;
    run_scope(conn, "portable", PORTABLE_MIGRATIONS)?;
    Ok(())
}

fn run_scope(conn: &mut Connection, scope: &str, migrations: &[Migration]) -> rusqlite::Result<()> {
    ensure_journal(conn)?;
    for m in migrations {
        let applied: Option<i64> = conn
            .query_row(
                "SELECT id FROM _podlist_migrations WHERE scope = ? AND id = ?",
                rusqlite::params![scope, m.id],
                |r| r.get(0),
            )
            .optional()?;
        if applied.is_some() {
            continue;
        }
        let tx = conn.transaction()?;
        let skip_ddl = match (scope, m.id) {
            ("client", 1) => table_exists(&tx, "outbox")?,
            ("client", 2) => table_exists(&tx, "download")?,
            ("portable", 1) => has_column(&tx, "subscription", "website_url")?,
            ("portable", 2) => has_column(&tx, "download_rule", "ordinal")?,
            ("portable", 3) => table_exists(&tx, "episode_search")?,
            ("portable", 4) => table_exists(&tx, "feed_poll")?,
            _ => false,
        };
        if !skip_ddl {
            for stmt in m.statements {
                tx.execute_batch(stmt)?;
            }
        }
        tx.execute(
            "INSERT INTO _podlist_migrations (scope, id, name) VALUES (?, ?, ?)",
            rusqlite::params![scope, m.id, m.name],
        )?;
        tx.commit()?;
    }
    Ok(())
}
