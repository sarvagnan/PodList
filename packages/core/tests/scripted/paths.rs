use podlist_core::storage::LocalDatabase;
use podlist_core::sync::{ImportStep, SyncClient, SyncError, SyncTransport};
use std::sync::Mutex;

/// Through a connection that also browses and edits, or one of its own, which reads further ahead.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Through {
    Shared,
    Own,
}

pub const BOTH: [Through; 2] = [Through::Shared, Through::Own];

/// A first sync, or what is left of it. How many Episodes a phone was told of.
pub fn import(
    db: &Mutex<LocalDatabase>,
    server: impl SyncTransport,
    through: Through,
) -> Result<usize, SyncError> {
    if through == Through::Own {
        let mut db = db.lock().unwrap();
        SyncClient::new(server).import(&mut db, "Mac", &mut |_| {})?;
        // Another connection can be importing beside this one. Read both counts together.
        let snapshot = db.connection().unchecked_transaction().unwrap();
        let size = db.catalogue_size().unwrap();
        let rows: i64 = snapshot
            .query_row("SELECT count(*) FROM episode", [], |r| r.get(0))
            .unwrap();
        assert_eq!(size, usize::try_from(rows).unwrap());
        return Ok(size);
    }
    let mut last = 0;
    SyncClient::new(server).import_with_db_mutex(db, "Phone", &mut |step, received| {
        assert!(received >= last);
        if step == ImportStep::Catalogue {
            last = received;
        }
    })?;
    Ok(last)
}
