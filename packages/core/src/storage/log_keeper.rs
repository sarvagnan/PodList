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
        // Waiting here is no reason for imports in other tests to give way.
        let plain = |conn: &Connection| conn.busy_timeout(Duration::from_secs(20)).unwrap();
        plain(db.connection());
        let reader = LocalDatabase::open_read_only(&path).unwrap();
        let commits = 40_i64;
        let done = std::sync::atomic::AtomicBool::new(false);
        std::thread::scope(|scope| {
            // Somebody is always reading, so the log never starts again by chance: whoever starts
            // to read does so before the last one ends.
            scope.spawn(|| {
                let read = |conn: &Connection| {
                    conn.execute_batch("BEGIN").unwrap();
                    conn.query_row("SELECT count(*) FROM sync_meta", [], |r| r.get::<_, i64>(0))
                        .unwrap();
                };
                let readers = [(); 2].map(|()| LocalDatabase::open_read_only(&path).unwrap());
                let [mut one, mut next] = readers.each_ref().map(|db| db.connection());
                read(one);
                while !done.load(std::sync::atomic::Ordering::Acquire) {
                    std::thread::sleep(Duration::from_millis(10));
                    read(next);
                    one.execute_batch("COMMIT").unwrap();
                    std::mem::swap(&mut one, &mut next);
                }
                one.execute_batch("COMMIT").unwrap();
            });
            scope.spawn(|| {
                let editor = LocalDatabase::open(&path).unwrap();
                plain(editor.connection());
                let mut n = 0;
                while !done.load(std::sync::atomic::Ordering::Acquire) {
                    n += 1;
                    let started = std::time::Instant::now();
                    editor.set_meta("edit", &n.to_string()).unwrap();
                    // On a slow disk an edit takes long, and with no rest it would hold the Library
                    // nearly all the time.
                    let rest = (Duration::from_millis(1), Duration::from_millis(20));
                    std::thread::sleep(started.elapsed().clamp(rest.0, rest.1));
                }
            });
            let mut log = LogKeeper::start(scope, &db).unwrap().unwrap();
            for n in 0..commits {
                // 16 MB, which would make a log of 640 MB.
                db.set_meta(
                    "filler",
                    &format!("{n}").repeat((16 << 20) / format!("{n}").len()),
                )
                .unwrap();
                log.committed().unwrap();
                let filler = reader.get_meta("filler").unwrap().unwrap();
                assert!(filler.starts_with(&n.to_string()));
            }
            log.stop(&db).unwrap();
            done.store(true, std::sync::atomic::Ordering::Release);
        });
        let size = std::fs::metadata(path.with_extension("sqlite-wal"))
            .unwrap()
            .len() as i64;
        // A moment can be missed on a slow disk. Without any the log has nearly all of it.
        assert!(size < (commits << 24) / 4 * 3, "{size}");
        let every: i64 = db
            .connection()
            .pragma_query_value(None, "wal_autocheckpoint", |r| r.get(0))
            .unwrap();
        assert!(every > 0);
        // All of it is in the database: the log isn't needed any more.
        let left: (i64, i64) = db
            .connection()
            .query_row("PRAGMA wal_checkpoint(PASSIVE)", [], |r| {
                Ok((r.get(1)?, r.get(2)?))
            })
            .unwrap();
        assert_eq!(left.0, left.1);
        drop((db, reader));
        std::fs::remove_dir_all(dir).unwrap();
        let memory = LocalDatabase::open_in_memory().unwrap();
        std::thread::scope(|scope| {
            assert!(LogKeeper::start(scope, &memory).unwrap().is_none());
        });
    }
}
