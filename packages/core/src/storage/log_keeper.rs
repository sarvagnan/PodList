//! Copies the write-ahead log into the database while an import goes on writing.
//!
//! Every page is written twice, to the log and later to the database, and SQLite does the second
//! part inside the commit that made the log long enough. For a whole catalogue that is half of the
//! writer's time. SQLite lets another connection do it meanwhile, so this gives it to a thread.
//! What is durable, and when, stays the same.

use super::database::{LocalDatabase, StorageError};
use rusqlite::{Connection, OpenFlags};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread::Scope;
use std::time::Duration;

/// Past this size the log has to start from the beginning again. That takes a moment in which all
/// of it has been copied and nobody writes or reads from it, which edits and browsing would
/// otherwise keep from ever coming.
const MOST_LOG: i64 = 64 << 20;
/// How long edits may wait for that moment. It is tried again after the next commit.
const MOMENT: Duration = Duration::from_millis(100);

pub(crate) struct LogKeeper {
    /// Whether the log should start again afterwards.
    ask: SyncSender<bool>,
    /// Bytes in the log when it had been copied.
    copied: Receiver<rusqlite::Result<i64>>,
    copying: bool,
    /// What the writer's own commits did before.
    before: i64,
}

impl LogKeeper {
    /// `None` for a Library in memory, which has no log. Its thread ends when this is dropped.
    pub fn start<'scope>(
        scope: &'scope Scope<'scope, '_>,
        db: &LocalDatabase,
    ) -> Result<Option<Self>, StorageError> {
        let writer = db.connection();
        let Some(path) = writer.path().filter(|path| !path.is_empty()) else {
            return Ok(None);
        };
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        let number = |name: &str| writer.pragma_query_value(None, name, |r| r.get::<_, i64>(0));
        conn.pragma_update(None, "synchronous", number("synchronous")?)?;
        let (page, before) = (number("page_size")?, number("wal_autocheckpoint")?);
        conn.busy_timeout(MOMENT)?;
        let (ask, asked) = sync_channel(1);
        let (answer, copied) = sync_channel(1);
        scope.spawn(move || {
            // Whether it was held up, and the bytes in the log.
            let copy = |how: &str| {
                conn.query_row(&format!("PRAGMA wal_checkpoint({how})"), [], |r| {
                    Ok((r.get(0)?, r.get::<_, i64>(1)?.max(0) * page))
                })
            };
            while let Ok(again) = asked.recv() {
                // This never waits for a writer or a reader, nor they for it.
                let mut log = copy("PASSIVE").map(|(_, log)| log);
                // This does, so leave it only what was added meanwhile.
                if again && log.is_ok() {
                    log = copy("RESTART").map(|(busy, log)| if busy { log } else { 0 });
                }
                if answer.send(log).is_err() {
                    break;
                }
            }
        });
        writer.pragma_update(None, "wal_autocheckpoint", 0)?;
        Ok(Some(Self {
            ask,
            copied,
            copying: false,
            before,
        }))
    }

    /// After each commit: copy it while the next one is being made. If the one before is still
    /// being copied, the disk is behind, and going on would only make the log longer.
    pub fn committed(&mut self) -> Result<(), StorageError> {
        let long = self.wait()? > MOST_LOG;
        self.copying = self.ask.send(long).is_ok();
        if long {
            self.wait()?;
        }
        Ok(())
    }

    fn wait(&mut self) -> Result<i64, StorageError> {
        if !std::mem::take(&mut self.copying) {
            return Ok(0);
        }
        // The thread can only have gone if it panicked, and commits work without it.
        self.copied.recv().map_or(Ok(0), |log| Ok(log?))
    }

    /// Copy the rest, and let the writer do it again.
    pub fn stop(mut self, db: &LocalDatabase) -> Result<(), StorageError> {
        self.committed()?;
        self.wait()?;
        db.connection()
            .pragma_update(None, "wal_autocheckpoint", self.before)?;
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_log_is_copied_and_used_again_while_a_writer_goes_on() {
        let dir = std::env::temp_dir().join(format!("podlist-log-{}", std::process::id()));
        let path = dir.join("library.sqlite");
        let db = LocalDatabase::open(&path).unwrap();
        let reader = LocalDatabase::open_read_only(&path).unwrap();
        let editor = LocalDatabase::open(&path).unwrap();
        // Only the keeper should checkpoint these writes.
        editor
            .connection()
            .pragma_update(None, "wal_autocheckpoint", 0)
            .unwrap();
        let auto_checkpoint = || {
            db.connection()
                .pragma_query_value(None, "wal_autocheckpoint", |r| r.get::<_, i64>(0))
                .unwrap()
        };
        // Observe the log without helping the keeper copy it.
        let frames = || {
            db.connection()
                .query_row("PRAGMA wal_checkpoint(NOOP)", [], |r| {
                    Ok((r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))
                })
                .unwrap()
        };
        let before = auto_checkpoint();
        assert!(before > 0);
        std::thread::scope(|scope| {
            let mut log = LogKeeper::start(scope, &db).unwrap().unwrap();
            assert_eq!(auto_checkpoint(), 0);

            // Pin a snapshot across the first restart attempt. The editor can still
            // commit, but the keeper cannot copy past this reader's snapshot.
            db.set_meta("edit", "before").unwrap();
            reader.connection().execute_batch("BEGIN").unwrap();
            assert_eq!(reader.get_meta("edit").unwrap().as_deref(), Some("before"));
            // Exceed the 64 MiB restart threshold.
            let filler = "x".repeat(16 << 20);
            for n in 0..5 {
                db.set_meta(&format!("page-{n}"), &filler).unwrap();
            }
            log.committed().unwrap();
            editor.set_meta("edit", "during").unwrap();
            db.set_meta("page", "1").unwrap();
            log.committed().unwrap();
            assert!(
                !log.copying,
                "an oversized log must wait for a restart attempt"
            );
            let (pinned, copied) = frames();
            assert!(pinned > copied);
            assert_eq!(reader.get_meta("edit").unwrap().as_deref(), Some("before"));

            // The next passive copy still sees the oversized log. Give the retry
            // an explicit quiet moment, independent of disk and thread speed.
            db.set_meta("page", "2").unwrap();
            log.committed().unwrap();
            db.set_meta("page", "3").unwrap();
            reader.connection().execute_batch("COMMIT").unwrap();
            log.committed().unwrap();
            let (written, copied) = frames();
            assert!(written >= pinned);
            assert_eq!(copied, written);

            db.set_meta("page", "4").unwrap();
            assert!(frames().0 < pinned, "the writer must reuse the log");
            assert_eq!(reader.get_meta("edit").unwrap().as_deref(), Some("during"));
            assert_eq!(reader.get_meta("page").unwrap().as_deref(), Some("4"));
            log.stop(&db).unwrap();
        });
        assert_eq!(auto_checkpoint(), before);
        let (written, copied) = frames();
        assert_eq!(copied, written);
        drop((db, reader, editor));
        std::fs::remove_dir_all(dir).unwrap();
        let memory = LocalDatabase::open_in_memory().unwrap();
        std::thread::scope(|scope| {
            assert!(LogKeeper::start(scope, &memory).unwrap().is_none());
        });
    }
}
