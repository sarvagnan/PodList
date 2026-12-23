//! Libraries that a native client prepared for Rust, and may take back.
//!
//! Kotlin and Swift bring a standalone Library to a server by replaying `local_operation`, which
//! holds every edit in order. Rust's own standalone Libraries log only Playlist edits, in
//! `standalone_playlist_log`, and derive the rest from State. Neither client reads that.
//!
//! The client writes [`NATIVE_PROFILE_KEY`] in the transaction that prepares its Library, while
//! nothing else has it open. From then on:
//!
//! - Every connection commits with `synchronous = FULL`, as Kotlin does. Swift uses NORMAL, so
//!   this is stricter there. `fullfsync` stays off, so on Apple devices FULL still doesn't
//!   flush the drive's own cache.
//! - Standalone edits are appended to `local_operation` as the clients would write them, and the
//!   `playlistLog*` keys and `confirmedState` aren't used.
//! - Rust refuses whatever would leave a gap in that history, and changes nothing.
//!
//! Kotlin goes on owning its file, and lends it by writing [`HANDOFF_KEY`] too. Rust opens such a
//! file only while it is lent, and decides that before it writes anything. Each loan has its own
//! generation, so a connection from an earlier loan can't write in a later one. Every write
//! compares the keys with those it opened with, after taking SQLite's write lock: Kotlin takes
//! the Library back under the same lock, so a late write either finishes first or is refused.
//! The SQL bridge isn't covered. That is Kotlin's own connection.
//!
//! Without either key nothing here applies. [`COMPUTED_NOTES`] and [`WITHOUT_KEYS`] count as none. Kotlin writes both in `PortableHandoff.kt`. Swift has
//! no shipped conversion. One must write it together with `nextSequence`: the `apple_library` journal
//! row alone keeps Rust's own logging, because older Rust builds used Libraries in that form.

use super::{LocalDatabase, StorageError};
#[cfg(feature = "sync")]
use crate::domain::reducer::apply_operations;
use crate::domain::types::Operation;
#[cfg(feature = "sync")]
use crate::domain::types::{Change, PlayedSource, State};
use crate::storage::schema;
use rusqlite::Connection;
#[cfg(feature = "sync")]
use rusqlite::OptionalExtension;
use rusqlite::config::DbConfig;
use serde::Deserialize;
use std::fmt;

const NATIVE_PROFILE_KEY: &str = "nativeProfile";
/// Not a profile: marks a Library of Rust's own whose `description_folded` is computed. Builds that
/// would fail to save Episodes in it refuse any profile they don't know, and say to update.
const COMPUTED_NOTES: &str = "rustComputedNotes";
/// The same while a first import goes without the keys of `episode`: see `importing.rs`.
const WITHOUT_KEYS: &str = "rustImportingWithoutKeys";
const HANDOFF_KEY: &str = "portableHandoff";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NativeProfile {
    Standalone,
    Paired,
}

#[derive(Debug)]
struct Refused(&'static str);

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}. Nothing in this library was changed.", self.0)
    }
}

impl std::error::Error for Refused {}

fn refused(why: &'static str) -> rusqlite::Error {
    rusqlite::Error::UserFunctionError(Box::new(Refused(why)))
}

#[cfg(feature = "sync")]
fn refuse<T>(why: &'static str) -> Result<T, StorageError> {
    Err(refused(why).into())
}

/// Both ownership keys as they stood when a connection opened. They stay as written until the
/// client takes its Library back, so equality is all that a later check needs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::storage) struct Claim {
    profile: Option<String>,
    handoff: Option<String>,
}

/// The rest of the record is for Kotlin to check when it takes the Library back.
#[derive(Deserialize)]
struct Handoff {
    owner: String,
    #[serde(default)]
    generation: i64,
}

impl Claim {
    /// Whether Rust may open this Library. Call this before anything is written, since even
    /// switching to WAL changes a backup.
    pub(in crate::storage) fn preflight(conn: &Connection) -> rusqlite::Result<Self> {
        let claim = schema::refuse_unconverted_apple_library(conn).and_then(|()| Self::read(conn));
        if claim.is_err() {
            // Closing the last connection would otherwise move the log into the file we refused.
            conn.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)?;
        }
        claim
    }

    fn read(conn: &Connection) -> rusqlite::Result<Self> {
        // A new file has no `sync_meta` yet.
        let claim = if schema::table_exists(conn, "sync_meta")? {
            Self::keys(conn)?
        } else {
            Self::default()
        };
        claim.profile()?;
        match &claim.handoff {
            Some(record) => {
                let lent: Handoff = serde_json::from_str(record)
                    .map_err(|_| refused("The record of who owns this library is unreadable"))?;
                if lent.owner != "Rust" {
                    return Err(refused(
                        "This library belongs to PodList for Android, which has taken it back",
                    ));
                }
                if lent.generation < 1 || claim.profile.is_none() {
                    return Err(refused(
                        "PodList for Android must take this library back and lend it again",
                    ));
                }
            }
            None if schema::is_android_library(conn)? => {
                return Err(refused(
                    "This library belongs to PodList for Android, which hasn't prepared it to be opened here",
                ));
            }
            None => {}
        }
        Ok(claim)
    }

    /// One statement, so both come from the same snapshot.
    fn keys(conn: &Connection) -> rusqlite::Result<Self> {
        conn.prepare_cached(
            "SELECT (SELECT value FROM sync_meta WHERE key = ?1 AND value NOT IN (?3, ?4)),
                    (SELECT value FROM sync_meta WHERE key = ?2)",
        )?
        .query_row(
            [
                NATIVE_PROFILE_KEY,
                HANDOFF_KEY,
                COMPUTED_NOTES,
                WITHOUT_KEYS,
            ],
            |r| {
                Ok(Self {
                    profile: r.get(0)?,
                    handoff: r.get(1)?,
                })
            },
        )
    }

    pub(super) fn profile(&self) -> rusqlite::Result<Option<NativeProfile>> {
        match self.profile.as_deref() {
            None => Ok(None),
            Some("standalone") => Ok(Some(NativeProfile::Standalone)),
            Some("paired") => Ok(Some(NativeProfile::Paired)),
            // Written for a contract that this build doesn't know.
            Some(_) => Err(refused("This library needs a newer version of PodList")),
        }
    }

    /// For a migration, which may run before `sync_meta` exists. Call it with the write lock held.
    pub(in crate::storage) fn check_migration(&self, conn: &Connection) -> rusqlite::Result<()> {
        self.same_as(&Self::read(conn)?)
    }

    fn same_as(&self, now: &Self) -> rusqlite::Result<()> {
        if self == now {
            Ok(())
        } else {
            Err(refused(
                "This library changed hands while it was open. Open it again",
            ))
        }
    }
}

/// What is different about a Library of Rust's own.
#[cfg(feature = "sync")]
pub(in crate::storage) enum Own {
    ComputedNotes,
    WithoutKeys,
}

/// Have older builds refuse this Library. Connections of this build that are open don't notice.
#[cfg(feature = "sync")]
pub(in crate::storage) fn mark_own(conn: &Connection, own: Own) -> rusqlite::Result<()> {
    let mark = match own {
        Own::ComputedNotes => COMPUTED_NOTES,
        Own::WithoutKeys => WITHOUT_KEYS,
    };
    conn.execute(
        "INSERT INTO sync_meta (key, value) VALUES (?, ?)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [NATIVE_PROFILE_KEY, mark],
    )?;
    Ok(())
}

impl LocalDatabase {
    /// Fails once the client has taken the Library back, even if it has lent it again since.
    /// This settles a write only if the write lock is already held, as in [`Self::write`].
    pub(crate) fn require_owner(&self) -> Result<(), StorageError> {
        Ok(self.claim.same_as(&Claim::keys(&self.conn)?)?)
    }

    /// SQLite can't change `synchronous` inside a transaction, so a connection keeps to the
    /// profile it opened with.
    pub(crate) fn native_profile(&self) -> Result<Option<NativeProfile>, StorageError> {
        self.require_owner()?;
        Ok(self.claim.profile()?)
    }

    pub(super) fn append_native_history(&self, edits: &[Operation]) -> Result<(), StorageError> {
        let mut log = self
            .conn
            .prepare("INSERT INTO local_operation (id, operation) VALUES (?, ?)")?;
        for op in edits {
            log.execute([&op.id, &serde_json::to_string(op)?])?;
        }
        Ok(())
    }
}

#[cfg(feature = "sync")]
impl LocalDatabase {
    /// A pull would replace State that only `local_operation` explains.
    pub(crate) fn refuse_native_standalone_sync(&self) -> Result<(), StorageError> {
        match self.native_profile()? {
            Some(NativeProfile::Standalone) => {
                refuse("A standalone library can't sync. Bring it over to the server instead")
            }
            _ => Ok(()),
        }
    }

    /// The sequence for the next edit of a native profile, or `None` for Rust's own Libraries.
    /// Call this in the transaction that records the edit.
    pub(crate) fn next_native_sequence(
        &self,
        device_id: &str,
        at: i64,
        standalone: bool,
    ) -> Result<Option<i64>, StorageError> {
        let Some(profile) = self.native_profile()? else {
            return Ok(None);
        };
        if standalone != (profile == NativeProfile::Standalone) {
            return refuse("An edit must match the library: standalone or paired");
        }
        // Zero in place of an unreadable value would reuse every sequence.
        let next = match self.get_meta("nextSequence")? {
            None => 0,
            Some(raw) => match raw.parse::<i64>() {
                Ok(next) if next >= 0 => next,
                _ => return refuse("nextSequence isn't a number"),
            },
        };
        let queue = if standalone {
            "local_operation"
        } else {
            "outbox"
        };
        let last: Option<Option<i64>> = self
            .conn
            .query_row(
                &format!(
                    "SELECT json_extract(operation, '$.sequence') FROM {queue}
                     ORDER BY seq DESC LIMIT 1"
                ),
                [],
                |r| r.get(0),
            )
            .optional()?;
        if last.is_some_and(|last| last.is_none_or(|last| last >= next)) {
            return refuse("An earlier edit already uses the next sequence");
        }
        if standalone {
            if self.get_meta("playlistLogNext")?.is_some() {
                return refuse("An older version made standalone edits that can't be brought over");
            }
            if device_id.is_empty() || at < 0 {
                return refuse("A standalone edit needs a device and a time");
            }
            match self.get_meta("deviceId")? {
                Some(owner) if owner != device_id => {
                    return refuse("A standalone edit must come from this device");
                }
                Some(_) => {}
                None => self.set_meta("deviceId", device_id)?,
            }
        }
        Ok(Some(next))
    }

    /// The history rows for standalone edits. The reducer leaves out what needs the catalogue,
    /// so do that here: bring-over skips `MarkSubscriptionPlayed` and sends the Episodes it marked,
    /// since the server may have others.
    pub(crate) fn native_history(
        &self,
        before: &State,
        ops: &[Operation],
    ) -> Result<Vec<Operation>, StorageError> {
        let mut history = Vec::with_capacity(ops.len());
        for op in ops {
            history.push(op.clone());
            match &op.change {
                Change::SetSubscriptionOverrides {
                    subscription_id,
                    playback_settings,
                    played_threshold,
                } => {
                    self.conn.execute(
                        "UPDATE subscription SET playback_settings = ?, played_threshold = ? WHERE id = ?",
                        rusqlite::params![
                            serde_json::to_string(playback_settings)?,
                            played_threshold,
                            subscription_id
                        ],
                    )?;
                }
                Change::MarkSubscriptionPlayed { subscription_id } => {
                    let state = apply_operations(before, &history, None).state;
                    let mut stmt = self.conn.prepare(
                        "SELECT id FROM episode WHERE subscription_id = ? ORDER BY published, id",
                    )?;
                    for id in stmt.query_map([subscription_id], |r| r.get::<_, String>(0))? {
                        let id = id?;
                        if state
                            .episode_states
                            .get(&id)
                            .is_some_and(|s| s.played.is_some())
                        {
                            continue;
                        }
                        history.push(Operation {
                            id: format!("{}:{id}", op.id),
                            change: Change::MarkPlayed {
                                episode_id: id,
                                source: PlayedSource::User {},
                            },
                            ..op.clone()
                        });
                    }
                }
                _ => {}
            }
        }
        Ok(history)
    }
}
