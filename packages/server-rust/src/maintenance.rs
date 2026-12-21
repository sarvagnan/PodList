//! Offline operations never replace an existing database. A library copy
//! intentionally excludes access, setup codes and the optional artwork cache.
use super::*;
use rusqlite::OpenFlags;
use std::{fs, os::unix::fs::OpenOptionsExt};

fn library(path: &str) -> Result<Connection> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.query_row("SELECT count(*) FROM server_migrations", [], |_| Ok(()))?;
    db.query_row("SELECT count(*) FROM effect_sql_migrations", [], |_| Ok(()))?;
    Ok(db)
}

fn verify(db: &Connection) -> Result<()> {
    let check: String = db.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if check != "ok" || db.prepare("PRAGMA foreign_key_check")?.exists([])? {
        return Err(internal("SQLite integrity check failed"));
    }
    Ok(())
}

pub fn copy(source: &str, destination: &str) -> Result<()> {
    let db = library(source)?;
    // An existing sidecar could reconnect a restored library to an unrelated
    // service identity, or replay an older WAL over the copy.
    for suffix in ["", "-wal", "-shm", "-journal", ".access", ".access.setup"] {
        if fs::symlink_metadata(format!("{destination}{suffix}")).is_ok() {
            return Err(internal("destination already exists or has sidecars"));
        }
    }
    let temp = format!("{destination}.{}.tmp", uuid::Uuid::new_v4());
    let f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)
        .map_err(internal)?;
    let result = (|| {
        db.execute("VACUUM INTO ?", [&temp])?;
        verify(&library(&temp)?)?;
        f.sync_all().map_err(internal)?;
        fs::hard_link(&temp, destination).map_err(internal)?;
        Ok(())
    })();
    let _ = fs::remove_file(temp);
    result
}

pub fn command(args: &[String]) -> Result<()> {
    match args {
        [op, source, destination] if matches!(op.as_str(), "backup" | "restore") => {
            copy(source, destination)
        }
        [op, source] if op == "verify" => verify(&library(source)?),
        [op] if op == "--revoke-all" => {
            let file = env("DATABASE_PATH").ok_or_else(|| internal("set DATABASE_PATH first"))?;
            let _writer = db::writer_lock(&file)?;
            let path = format!("{file}.access");
            let mut db = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
            db.execute_batch("PRAGMA foreign_keys=ON")?;
            let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            tx.execute_batch(
                "DELETE FROM device; DELETE FROM config WHERE id IN ('recovery','setup')",
            )?;
            match fs::remove_file(format!("{path}.setup")) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(internal(e)),
                _ => {}
            }
            tx.commit()?;
            access::Access::open(&file, "127.0.0.1", 0)?;
            Ok(())
        }
        _ => Err(internal(
            "usage: podlist-server [backup SOURCE NEW_FILE | restore SOURCE NEW_FILE | verify SOURCE | --revoke-all]",
        )),
    }
}
