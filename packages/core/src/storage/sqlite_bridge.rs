//! Safe, typed SQLite connection bridge backed by bundled `rusqlite`.
//!
//! Used by `packages/core-ffi` (`CoreSqliteDb`) so Apple and Android share
//! the exact same bundled SQLite engine (with `podlist_fold` / `podlist_contains`,
//! statement caching, `sqlite3_interrupt` cancellation, and `update_hook` tracking)
//! instead of shipping separate native SQLite copies.

use super::database::turns;
use crate::domain::mentions;
pub use rusqlite::InterruptHandle as InterruptHandleReexport;
use rusqlite::functions::FunctionFlags;
use rusqlite::hooks::Action;
use rusqlite::types::{Value as RusqliteValue, ValueRef};
use rusqlite::{Connection, InterruptHandle, OpenFlags, params_from_iter};
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, PartialEq)]
pub enum SqlBridgeValue {
    Null,
    Integer(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

impl From<&SqlBridgeValue> for RusqliteValue {
    fn from(v: &SqlBridgeValue) -> Self {
        match v {
            SqlBridgeValue::Null => Self::Null,
            SqlBridgeValue::Integer(i) => Self::Integer(*i),
            SqlBridgeValue::Real(f) => Self::Real(*f),
            SqlBridgeValue::Text(s) => Self::Text(s.clone()),
            SqlBridgeValue::Blob(b) => Self::Blob(b.clone()),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SqlBridgeResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<SqlBridgeValue>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlTableChange {
    pub action: String,
    pub table: String,
    pub rowid: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WalCheckpointResult {
    pub busy: i32,
    pub log_frames: i32,
    pub checkpointed_frames: i32,
}

pub struct SqliteBridge {
    conn: Connection,
    updates: Arc<Mutex<Vec<SqlTableChange>>>,
}

impl SqliteBridge {
    pub fn open(path: impl AsRef<Path>, read_only: bool) -> rusqlite::Result<Self> {
        let flags = if read_only {
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX
        } else {
            OpenFlags::SQLITE_OPEN_READ_WRITE
                | OpenFlags::SQLITE_OPEN_CREATE
                | OpenFlags::SQLITE_OPEN_NO_MUTEX
        };
        if !read_only
            && let Some(parent) = path.as_ref().parent()
            && !parent.as_os_str().is_empty()
        {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut conn = Connection::open_with_flags(path, flags)?;
        register_scalar_functions(&conn)?;
        if !read_only {
            // Edits come through this connection, and Rust's background work gives way to those it
            // knows of. `PRAGMA busy_timeout` would replace this.
            conn.busy_handler(Some(turns::wait))?;
        }
        Ok(Self {
            conn,
            updates: Arc::new(Mutex::new(Vec::new())),
        })
    }

    pub fn open_in_memory() -> rusqlite::Result<Self> {
        let conn = Connection::open_in_memory()?;
        register_scalar_functions(&conn)?;
        Ok(Self {
            conn,
            updates: Arc::new(Mutex::new(Vec::new())),
        })
    }

    pub fn interrupt_handle(&self) -> InterruptHandle {
        self.conn.get_interrupt_handle()
    }

    pub fn execute(&self, sql: &str, params: &[SqlBridgeValue]) -> rusqlite::Result<usize> {
        let mut stmt = self.conn.prepare_cached(sql)?;
        let bound: Vec<RusqliteValue> = params.iter().map(RusqliteValue::from).collect();
        stmt.execute(params_from_iter(bound))
    }

    pub fn execute_batch(&self, sql: &str) -> rusqlite::Result<()> {
        self.conn.execute_batch(sql)
    }

    pub fn query(&self, sql: &str, params: &[SqlBridgeValue]) -> rusqlite::Result<SqlBridgeResult> {
        let mut stmt = self.conn.prepare_cached(sql)?;
        let columns: Vec<String> = stmt.column_names().map(str::to_owned).collect();
        let col_count = columns.len();
        let bound: Vec<RusqliteValue> = params.iter().map(RusqliteValue::from).collect();
        let mut rows_cursor = stmt.query(params_from_iter(bound))?;
        let mut rows = Vec::new();
        while let Some(row) = rows_cursor.next()? {
            let mut values = Vec::with_capacity(col_count);
            for i in 0..col_count {
                let val = match row.get_ref(i)? {
                    ValueRef::Null => SqlBridgeValue::Null,
                    ValueRef::Integer(v) => SqlBridgeValue::Integer(v),
                    ValueRef::Real(v) => SqlBridgeValue::Real(v),
                    ValueRef::Text(bytes) => {
                        SqlBridgeValue::Text(String::from_utf8_lossy(bytes).into_owned())
                    }
                    ValueRef::Blob(bytes) => SqlBridgeValue::Blob(bytes.to_vec()),
                };
                values.push(val);
            }
            rows.push(values);
        }
        Ok(SqlBridgeResult { columns, rows })
    }

    pub fn last_insert_rowid(&self) -> i64 {
        self.conn.last_insert_rowid()
    }

    pub fn changes(&self) -> u64 {
        self.conn.changes()
    }

    pub fn enable_update_log(&mut self, enabled: bool) -> rusqlite::Result<()> {
        if enabled {
            let sink = Arc::clone(&self.updates);
            self.conn.update_hook(Some(
                move |action: Action, _db: &str, table: &str, rowid: i64| {
                    let kind = match action {
                        Action::SQLITE_INSERT => "insert",
                        Action::SQLITE_UPDATE => "update",
                        Action::SQLITE_DELETE => "delete",
                        _ => "other",
                    };
                    if let Ok(mut guard) = sink.lock() {
                        guard.push(SqlTableChange {
                            action: kind.to_string(),
                            table: table.to_string(),
                            rowid,
                        });
                    }
                },
            ))?;
        } else {
            self.conn.update_hook(None::<fn(Action, &str, &str, i64)>)?;
        }
        Ok(())
    }

    pub fn drain_update_log(&self) -> Vec<SqlTableChange> {
        self.updates
            .lock()
            .map(|mut guard| std::mem::take(&mut *guard))
            .unwrap_or_default()
    }

    pub fn wal_checkpoint_passive(&self) -> rusqlite::Result<WalCheckpointResult> {
        let (busy, log_frames, checkpointed_frames): (i32, i32, i32) =
            self.conn
                .query_row("PRAGMA wal_checkpoint(PASSIVE)", [], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })?;
        Ok(WalCheckpointResult {
            busy,
            log_frames,
            checkpointed_frames,
        })
    }
}

fn register_scalar_functions(conn: &Connection) -> rusqlite::Result<()> {
    let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    conn.create_scalar_function("podlist_fold", 1, flags, |ctx| {
        let text: Option<String> = ctx.get(0)?;
        Ok(text.map(|s| mentions::fold(&s)))
    })?;
    conn.create_scalar_function("podlist_contains", 2, flags, |ctx| {
        let haystack: Option<String> = ctx.get(0)?;
        let needle: Option<String> = ctx.get(1)?;
        match (haystack, needle) {
            (Some(h), Some(n)) => Ok(i64::from(h.contains(&n))),
            _ => Ok(0_i64),
        }
    })?;
    Ok(())
}
