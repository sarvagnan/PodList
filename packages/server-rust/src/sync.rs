use super::*;
use axum::{extract::Query, http::Method};
use podlist_core::domain::{
    protocol,
    types::{Change, Device, Operation, PlayedSource},
};
use rusqlite::params;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeSet, HashSet};

#[derive(Deserialize)]
pub struct Since {
    since: i64,
}

pub async fn pull(
    State(app): State<Shared>,
    method: Method,
    headers: HeaderMap,
    Query(q): Query<Since>,
) -> Result<Response> {
    let version = version(&headers);
    let answer = query(app, move |s| {
        let tx = s.db.transaction()?;
        let cursor = cursors(&tx)?.state;
        let mut tags = BTreeSet::<String>::new();
        let mut operations = Vec::<Value>::new();
        let snapshot = if q.since <= 0 {
            db::refresh(&tx, &mut s.state, &mut s.data_version)?;
            // Steps from tag to tag in the index, instead of reading the whole log's.
            let sql =
                "WITH RECURSIVE tag(name) AS (SELECT min(change_tag) FROM operation_log UNION ALL
            SELECT (SELECT min(change_tag) FROM operation_log WHERE change_tag>name) FROM tag WHERE
            name IS NOT NULL) SELECT name FROM tag WHERE name IS NOT NULL UNION SELECT
            json_extract(operation, '$.change._tag') FROM operation_log WHERE change_tag IS NULL";
            let mut stmt = tx.prepare_cached(sql)?;
            for tag in stmt.query_map([], |r| r.get(0))? {
                tags.insert(tag?);
            }
            Some(&s.state)
        } else {
            let sql = "SELECT operation, change_tag FROM operation_log WHERE seq>? ORDER BY seq";
            let mut stmt = tx.prepare_cached(sql)?;
            let mut rows = stmt.query([q.since])?;
            while let Some(r) = rows.next()? {
                let op: Value = serde_json::from_str(&r.get::<_, String>(0)?)?;
                let tag = r.get::<_, Option<String>>(1)?.unwrap_or_else(|| {
                    op["change"]["_tag"].as_str().unwrap_or_default().to_owned()
                });
                tags.insert(tag);
                operations.push(op);
            }
            None
        };
        tx.commit()?;
        let unsupported: Vec<_> = tags
            .iter()
            .filter(|t| protocol::minimum_version(t).unwrap_or(PROTOCOL_VERSION + 1) > version)
            .collect();
        if version < protocol::LEGACY_VERSION || !unsupported.is_empty() {
            let required =
                protocol::required_version(&tags.iter().map(String::as_str).collect::<Vec<_>>());
            return Ok(Err((
                StatusCode::UPGRADE_REQUIRED,
                Json(json!({
                    "_tag": "UpdateRequired",
                    "minimumProtocolVersion": required,
                    "unsupportedOperations": unsupported
                })),
            )
                .into_response()));
        }
        #[derive(Serialize)]
        struct Pull<'a> {
            cursor: i64,
            snapshot: Option<&'a Library>,
            operations: Vec<Value>,
        }
        Ok(Ok(serde_json::to_vec(&Pull {
            cursor,
            snapshot,
            operations,
        })?))
    })
    .await?;
    let body = match answer {
        Ok(body) => body,
        Err(refusal) => return Ok(refusal),
    };
    if method != Method::GET {
        return Ok(([("content-type", "application/json")], body).into_response());
    }
    // The State of a large Library takes a while to compress. Other requests needn't wait for that.
    tokio::task::spawn_blocking(move || {
        encode::finish(&headers, &body, &mut encode::Compressors::default())
    })
    .await
    .map_err(internal)?
}

pub async fn register(State(app): State<Shared>, Json(body): Json<Value>) -> Result<Response> {
    let d: Device = decode("device", body)?;
    run(app, move |s| {
        let sql = "INSERT INTO device(id, name, kind, registered_at) VALUES(?, ?, ?, ?) ON CONFLICT(id) DO
            UPDATE SET name=excluded.name, kind=excluded.kind";
        s.db.execute(sql, params![d.id, d.name, serde_json::to_value(d.kind)?.as_str(), d.registered_at])?;
        playing::renamed(&s.db, &d.id)?;
        Ok(Json(d).into_response())
    })
    .await
}

pub async fn push(State(app): State<Shared>, Json(body): Json<Value>) -> Result<Response> {
    let items = body["operations"].as_array().ok_or(bad())?;
    let unknown = protocol::unknown_operations(items);
    if !unknown.is_empty() {
        return Ok((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "_tag": "UnsupportedOperation",
                "serverProtocolVersion": PROTOCOL_VERSION,
                "unsupportedOperations": unknown
            })),
        )
            .into_response());
    }
    let batch = items
        .iter()
        .map(|v| {
            decode::<Operation>("operation", v.clone())
                .map_err(|_| Fault(StatusCode::BAD_REQUEST, "InvalidOperation"))
        })
        .collect::<Result<Vec<_>>>()?;
    run(app, move |s| apply_batch(s, batch)).await
}

fn apply_batch(s: &mut Server, batch: Vec<Operation>) -> Result<Response> {
    let tx =
        s.db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    db::refresh(&tx, &mut s.state, &mut s.data_version)?;
    let mut acknowledged = Vec::new();
    let mut seen = HashSet::new();
    let mut ops = Vec::new();
    let mut accepted = 0;
    let mut base = None;
    let mut applied = 0;
    for op in batch {
        if !seen.insert(op.id.clone()) {
            continue;
        }
        acknowledged.push(op.id.clone());
        if tx
            .prepare_cached("SELECT EXISTS(SELECT 1 FROM operation_log WHERE id=?)")?
            .query_row([&op.id], |r| r.get::<_, bool>(0))?
        {
            continue;
        }
        accepted += 1;
        match &op.change {
            Change::SetSubscriptionOverrides {
                subscription_id,
                playback_settings,
                played_threshold,
            } => {
                tx.execute(
                    "UPDATE subscription SET playback_settings=?,played_threshold=? WHERE id=?",
                    params![
                        serde_json::to_string(playback_settings)?,
                        played_threshold,
                        subscription_id
                    ],
                )?;
            }
            Change::MarkSubscriptionPlayed { subscription_id } => {
                // Expand against preceding changes in this batch, including explicit unplays.
                if applied < ops.len() {
                    base = Some(
                        reducer::apply_operations(
                            base.as_ref().unwrap_or(&s.state),
                            &ops[applied..],
                            None,
                        )
                        .state,
                    );
                    applied = ops.len();
                }
                let state = base.as_ref().unwrap_or(&s.state);
                let mut stmt = tx.prepare_cached(
                    "SELECT id FROM episode WHERE subscription_id=? ORDER BY published",
                )?;
                let mut rows = stmt.query([subscription_id])?;
                ops.push(op.clone());
                while let Some(r) = rows.next()? {
                    let id: String = r.get(0)?;
                    if state
                        .episode_states
                        .get(&id)
                        .and_then(|e| e.played.as_ref())
                        .is_none()
                    {
                        ops.push(Operation {
                            id: format!("{}:{id}", op.id),
                            change: Change::MarkPlayed {
                                episode_id: id,
                                source: PlayedSource::User {},
                            },
                            ..op.clone()
                        });
                    }
                }
                continue;
            }
            _ => {}
        }
        ops.push(op);
    }
    // ReportPosition reads and writes only playlists, listening and trash.
    // Move the unrelated map out solely for the infallible reducer clone.
    // Restore it before any SQL can fail, then transfer ownership on commit.
    let positions = !ops.is_empty()
        && ops
            .iter()
            .all(|o| matches!(o.change, Change::ReportPosition { .. }));
    let mut next = None;
    if !ops.is_empty() {
        let untouched = positions.then(|| std::mem::take(&mut s.state.episode_states));
        let after =
            reducer::apply_operations(base.as_ref().unwrap_or(&s.state), &ops[applied..], None)
                .state;
        if let Some(rows) = untouched {
            s.state.episode_states = rows;
        }
        db::save(&tx, &s.state, &after, &ops)?;
        let now = now_ms();
        let mut put = tx.prepare_cached(
            "INSERT INTO operation_log(id, device_id, received_at, operation, change_tag) VALUES (?,
            ?, ?, ?, ?)",
        )?;
        for op in &ops {
            put.execute(params![
                op.id,
                op.device_id,
                now,
                serde_json::to_string(op)?,
                op.change.tag()
            ])?;
        }
        next = Some(after);
    }
    let cursor = cursors(&tx)?.state;
    tx.commit()?;
    if let Some(mut state) = next {
        if positions {
            state.episode_states = std::mem::take(&mut s.state.episode_states);
        }
        s.state = state;
        // The last one of a batch is the latest.
        let last = ops.iter().rev().find(|o| {
            matches!(
                o.change,
                Change::ReportPosition { .. } | Change::Rewind { .. }
            )
        });
        match last.map(|o| (&o.device_id, &o.change)) {
            Some((
                device,
                Change::ReportPosition {
                    playlist_id,
                    episode_id,
                    position,
                    listened_at,
                    ..
                },
            )) => playing::reported(
                &s.db,
                device,
                episode_id,
                playlist_id,
                *position,
                *listened_at,
            )?,
            Some((_, Change::Rewind { playlist_id, .. })) => playing::rewound(playlist_id)?,
            _ => {}
        }
        if ops
            .iter()
            .any(|o| matches!(o.change, Change::AddEntry { .. }))
        {
            duration::WAKE.notify_one();
        }
        if ops
            .iter()
            .any(|o| matches!(o.change, Change::SetSubscriptionOverrides { .. }))
        {
            s.announcements.publish(&s.db)?;
        }
    }
    Ok(
        Json(json!({"cursor":cursor,"accepted":accepted,"acknowledged":acknowledged}))
            .into_response(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn position_batches_match_full_replay_including_failure_and_retry() {
        let mut server = Server {
            db: db::open(":memory:").unwrap(),
            state: Library::default(),
            data_version: -1,
            paging_key: [0; 32],
            announcements: Default::default(),
            page_total: None,
        };
        let edit = |id: &str, change: Value| {
            serde_json::from_value::<Operation>(json!({
                "id":id,"sequence":1,"recordedAt":1800000000000_i64,"deviceId":"a","change":change
            }))
            .unwrap()
        };
        let position = |id: &str, at: i64| {
            edit(
                id,
                json!({
                    "_tag":"ReportPosition","playlistId":"default","episodeId":"e","position":at,
                    "listenedAt":at,"listening":[{"day":"2026-12-20","subscriptionId":"pod","seconds":5}]
                }),
            )
        };
        let mixed = vec![
            edit(
                "star",
                json!({"_tag":"SetStar","episodeId":"e","starred":true}),
            ),
            edit(
                "played",
                json!({"_tag":"MarkPlayed","episodeId":"other","source":{"_tag":"User"}}),
            ),
            edit(
                "add",
                json!({"_tag":"AddEntry","playlistId":"default","episodeId":"e","placement":"next"}),
            ),
            position("first", 10),
        ];
        let before = reducer::apply_operations(&Library::default(), &mixed, None).state;
        apply_batch(&mut server, mixed).unwrap();
        assert_eq!(server.state, before);
        let positions = vec![position("later", 50), position("stale", 20)];
        let expected = reducer::apply_operations(&before, &positions, None).state;
        server.db.execute_batch("CREATE TRIGGER reject BEFORE INSERT ON operation_log BEGIN SELECT RAISE(ABORT, 'forced'); END;").unwrap();
        assert!(apply_batch(&mut server, positions.clone()).is_err());
        assert_eq!(server.state, before);
        assert_eq!(db::load(&server.db).unwrap(), before);
        server.db.execute_batch("DROP TRIGGER reject").unwrap();
        apply_batch(&mut server, positions.clone()).unwrap();
        apply_batch(&mut server, positions).unwrap();
        assert_eq!(server.state, expected);
        assert_eq!(db::load(&server.db).unwrap(), expected);
    }

    #[test]
    fn projection_only_changes_on_commit_and_survives_a_pruned_log() {
        let mut server = Server {
            db: db::open(":memory:").unwrap(),
            state: Library::default(),
            data_version: -1,
            paging_key: [0; 32],
            announcements: Default::default(),
            page_total: None,
        };
        let operation: Operation = serde_json::from_value(json!({
            "id":"star","sequence":1,"recordedAt":123,"deviceId":"a",
            "change":{"_tag":"SetStar","episodeId":"e","starred":true}
        }))
        .unwrap();
        server.db.execute_batch("CREATE TRIGGER reject BEFORE INSERT ON operation_log BEGIN SELECT RAISE(ABORT, 'forced'); END;").unwrap();
        assert!(apply_batch(&mut server, vec![operation.clone()]).is_err());
        assert!(server.state.episode_states.is_empty());
        assert!(db::load(&server.db).unwrap().episode_states.is_empty());
        server.db.execute_batch("DROP TRIGGER reject").unwrap();
        apply_batch(&mut server, vec![operation.clone(), operation.clone()]).unwrap();
        apply_batch(&mut server, vec![operation]).unwrap();
        assert_eq!(cursors(&server.db).unwrap().state, 1);
        server
            .db
            .execute_batch("DELETE FROM operation_log")
            .unwrap();
        assert!(db::load(&server.db).unwrap().episode_states["e"].starred);
    }
}
