//! Played and Starred as the server last described them, kept until its State is first
//! merged into this replica.
//!
//! They live beside the Library, never in it: the server's rows say that an Episode is
//! Played, not when or how, so they can't become part of a State. An Episode without a
//! row here is unknown, which is different from Unplayed.
//!
//! The table exists only while it's needed. The merge drops it in its own transaction, so
//! a reader sees either these facts or the whole State.

#[cfg(feature = "sync")]
use super::database::{LocalDatabase, StorageError};
use super::schema::table_exists;
use std::borrow::Cow;

/// Played and Starred, by Episode.
#[cfg(feature = "desktop")]
pub(crate) type Facts = std::collections::HashMap<String, (bool, bool)>;

const TABLE: &str = "first_merge_fact";

/// As `episode_state`, with the server's facts wherever no edit waiting here decides one.
/// Bounded by the Episodes the server described and the edits, not by the Library.
const EFFECTIVE: &str = "WITH edited AS (
    SELECT json_extract(operation, '$.change.episodeId') AS id,
        max(json_extract(operation, '$.change._tag') = 'SetStar') AS starred,
        max(json_extract(operation, '$.change._tag') IN ('MarkPlayed', 'FinishEntry', 'MarkUnplayed')) AS played
    FROM outbox
    WHERE json_extract(operation, '$.change._tag') IN ('SetStar', 'MarkPlayed', 'FinishEntry', 'MarkUnplayed')
    GROUP BY 1
), effective_state AS MATERIALIZED (
    SELECT k.id AS episode_id,
        CASE WHEN x.played THEN own.played_at WHEN f.played THEN 0 END AS played_at,
        CASE WHEN x.starred THEN COALESCE(own.starred, 0) ELSE COALESCE(f.starred, 0) END AS starred
    FROM (SELECT episode_id AS id FROM first_merge_fact UNION SELECT id FROM edited) k
    LEFT JOIN first_merge_fact f ON f.episode_id = k.id
    LEFT JOIN edited x ON x.id = k.id
    LEFT JOIN episode_state own ON own.episode_id = k.id
)
";

/// Have a compiled query read the facts too, while there are any. Call this and run the
/// query in one snapshot: a merge drops the table.
pub(super) fn with_facts<'a>(
    conn: &rusqlite::Connection,
    sql: &'a str,
) -> rusqlite::Result<Cow<'a, str>> {
    const OWN: &str = "episode_state st";
    if !sql.contains(OWN) || !table_exists(conn, TABLE)? {
        return Ok(Cow::Borrowed(sql));
    }
    let sql = sql.replace(OWN, "effective_state st");
    Ok(Cow::Owned(format!("{EFFECTIVE}{sql}")))
}

#[cfg(feature = "desktop")]
impl LocalDatabase {
    /// Call this in a transaction that found the server's State not merged yet.
    pub(crate) fn write_provisional(&self, facts: &Facts) -> Result<(), StorageError> {
        let conn = self.connection();
        conn.execute_batch(&format!(
            "CREATE TABLE IF NOT EXISTS {TABLE} (episode_id TEXT PRIMARY KEY,
                played INTEGER NOT NULL, starred INTEGER NOT NULL) WITHOUT ROWID"
        ))?;
        let mut stmt = conn.prepare(&format!(
            "INSERT OR REPLACE INTO {TABLE} (episode_id, played, starred) VALUES (?, ?, ?)"
        ))?;
        for (id, (played, starred)) in facts {
            stmt.execute(rusqlite::params![id, played, starred])?;
        }
        Ok(())
    }

    pub(crate) fn provisional(&self) -> Result<Facts, StorageError> {
        if !table_exists(self.connection(), TABLE)? {
            return Ok(Facts::new());
        }
        let mut stmt = self
            .connection()
            .prepare(&format!("SELECT episode_id, played, starred FROM {TABLE}"))?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

#[cfg(feature = "sync")]
impl LocalDatabase {
    /// Call this in the transaction that merges the State.
    pub(crate) fn drop_provisional(&self) -> Result<(), StorageError> {
        // Asked first: a DROP of nothing would still write the schema.
        if table_exists(self.connection(), TABLE)? {
            self.connection()
                .execute_batch(&format!("DROP TABLE {TABLE}"))?;
        }
        Ok(())
    }
}

#[cfg(all(test, feature = "desktop"))]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::domain::types::{Change, Operation, PlayedFilter, PlayedSource, ViewFilter};
    use crate::domain::types::{Episode, State, Subscription, ViewSort};
    use crate::domain::{reducer::apply_operations, view_query::ViewQueryInput};
    use serde_json::json;

    /// Episodes 0 to 7 of one Podcast. The server said Played for 0 and 1 and Starred for 1
    /// and 2, and that 3 is neither. Here 0 was marked Unplayed, 2 unstarred, 4 Played and 5 finished.
    fn library() -> LocalDatabase {
        let mut db = LocalDatabase::open_in_memory().unwrap();
        let podcast = json!({ "id": "pod", "feedUrl": "https://a.test/feed", "title": "Podcast",
            "subscribedAt": 0 });
        let podcast: Subscription = serde_json::from_value(podcast).unwrap();
        db.upsert_subscriptions(&[podcast]).unwrap();
        let episode = |i: i64| -> Episode {
            serde_json::from_value(json!({ "id": i.to_string(), "subscriptionId": "pod",
                "guid": i.to_string(), "title": format!("Episode {i}"), "description": "",
                "published": 100 - i, "audioUrl": "https://a.test/a.mp3", "chapters": [] }))
            .unwrap()
        };
        db.upsert_episodes(&(0..8).map(episode).collect::<Vec<_>>())
            .unwrap();
        let edits = [
            Change::MarkUnplayed {
                episode_id: "0".into(),
            },
            Change::SetStar {
                episode_id: "2".into(),
                starred: false,
            },
            Change::MarkPlayed {
                episode_id: "4".into(),
                source: PlayedSource::User {},
            },
            Change::FinishEntry {
                episode_id: "5".into(),
                playlist_id: "default".into(),
            },
        ];
        let edits = (0..).zip(edits).map(|(sequence, change)| Operation {
            id: format!("op-{sequence}"),
            device_id: "desktop".into(),
            sequence,
            recorded_at: 5,
            change,
        });
        let edits: Vec<_> = edits.collect();
        for edit in &edits {
            db.append_outbox(edit).unwrap();
        }
        let state = apply_operations(&State::initial(Default::default()), &edits, None).state;
        db.save_state(&state).unwrap();
        let facts = [
            ("0", (true, false)),
            ("1", (true, true)),
            ("2", (false, true)),
        ];
        let facts = facts.into_iter().chain([("3", (false, false))]);
        db.write_provisional(&facts.map(|(id, f)| (id.to_owned(), f)).collect())
            .unwrap();
        db
    }

    fn listed(db: &LocalDatabase, played: Option<PlayedFilter>, starred: Option<bool>) -> String {
        let input = ViewQueryInput {
            filter: ViewFilter {
                played,
                starred,
                ..Default::default()
            },
            sort: ViewSort::PublishedDesc,
            limit: None,
        };
        let ids = db.query_view_ids(&input, 0, true).unwrap();
        let count = db.query_view_count(&input, 0, true).unwrap();
        assert_eq!(count, ids.len() as i64);
        assert_eq!(db.page_view_ids(&input, 0, 64, 0).unwrap(), ids);
        ids.concat()
    }

    #[test]
    fn filters_follow_edits_first_then_what_the_server_said() {
        let db = library();
        assert_eq!(listed(&db, Some(PlayedFilter::Unplayed), None), "02367");
        assert_eq!(listed(&db, Some(PlayedFilter::Played), None), "145");
        assert_eq!(listed(&db, None, Some(true)), "1");
        assert_eq!(listed(&db, None, Some(false)), "0234567");
        assert_eq!(listed(&db, None, None), "01234567");
        assert_eq!(db.count_podcasts().unwrap()["pod"].unplayed, 5);

        db.drop_provisional().unwrap();
        db.drop_provisional().unwrap();
        assert!(db.provisional().unwrap().is_empty());
        assert_eq!(listed(&db, Some(PlayedFilter::Played), None), "45");
        assert_eq!(db.count_podcasts().unwrap()["pod"].unplayed, 6);
    }
}
