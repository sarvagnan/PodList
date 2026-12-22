//! Best-effort enrichment of the ordinary synced episode row. Never wait for
//! a publisher while importing a feed or holding the database lock.
mod audio;
mod probe;
use super::*;
use probe::Window;
use rusqlite::{OptionalExtension, params};
use tokio::sync::Notify;

pub static WAKE: Notify = Notify::const_new();
const DAY: i64 = 86_400_000;

struct Candidate {
    id: String,
    url: String,
    updated: Option<i64>,
}

fn prepare(db: &Connection) -> Result<()> {
    // Negative results are disposable. Successful lengths are durable and use
    // the existing catalogue trigger, including on a server upgraded in place.
    db.execute_batch(
        "CREATE TEMP TABLE duration_retry(
        id TEXT PRIMARY KEY, url TEXT NOT NULL, retry_at INTEGER NOT NULL
    ) WITHOUT ROWID",
    )?;
    Ok(())
}

fn next(db: &Connection, now: i64) -> Result<Option<Candidate>> {
    // Cover current releases, the latest item in older/undated feeds and
    // older queue entries. Don't probe an entire archive on OPML import.
    // UNION ALL avoids sorting ids, and CROSS JOIN keeps the small candidate
    // set on the outside even when SQLite prefers a full scan in published order.
    let sql = "WITH candidates(id) AS (
        SELECT episode_id FROM entry_index
        UNION ALL SELECT id FROM episode INDEXED BY episode_pub_covering
              WHERE published >= ?1 AND coalesce(duration,0)<=0
        UNION ALL SELECT (SELECT id FROM episode WHERE subscription_id=s.id
                      ORDER BY published DESC LIMIT 1)
              FROM subscription s WHERE unsubscribed_at IS NULL
    )
    SELECT e.id,e.audio_url,e.audio_updated_at FROM candidates c
    CROSS JOIN episode e ON e.id=c.id CROSS JOIN subscription s ON s.id=e.subscription_id
    WHERE s.unsubscribed_at IS NULL AND coalesce(e.duration,0)<=0
      AND NOT EXISTS (SELECT 1 FROM duration_retry r WHERE r.id=e.id AND r.url=e.audio_url AND r.retry_at>?2)
    ORDER BY e.published DESC LIMIT 1";
    Ok(db
        .prepare_cached(sql)?
        .query_row(params![now - 7 * DAY, now], |r| {
            Ok(Candidate {
                id: r.get(0)?,
                url: r.get(1)?,
                updated: r.get(2)?,
            })
        })
        .optional()?)
}

fn finish(db: &Connection, item: Candidate, seconds: Option<f64>, now: i64) -> Result<()> {
    if let Some(seconds) = seconds {
        // A refresh, unsubscribe, or replacement may have raced the lookup.
        db.execute(
            "UPDATE episode SET duration=?1 WHERE id=?2 AND audio_url=?3
            AND audio_updated_at IS ?4 AND coalesce(duration,0)<=0
            AND EXISTS (SELECT 1 FROM subscription WHERE id=episode.subscription_id AND unsubscribed_at IS NULL)",
            params![seconds, item.id, item.url, item.updated],
        )?;
    } else {
        db.execute("DELETE FROM duration_retry WHERE retry_at<=?", [now])?;
        db.execute(
            "INSERT OR REPLACE INTO duration_retry(id,url,retry_at) VALUES(?,?,?)",
            params![item.id, item.url, now + DAY],
        )?;
    }
    Ok(())
}

async fn process(app: Shared, client: &reqwest::Client) -> Result<bool> {
    let Some(item) = query(app.clone(), |s| next(&s.db, now_ms())).await? else {
        return Ok(false);
    };
    let seconds = probe::measure(client, &item.url).await;
    query(app, move |s| finish(&s.db, item, seconds, now_ms())).await?;
    Ok(true)
}

pub async fn background(app: Shared) {
    if let Err(e) = query(app.clone(), |s| prepare(&s.db)).await {
        eprintln!("Duration worker unavailable: {e}");
        return;
    }
    loop {
        match process(app.clone(), &probe::CLIENT).await {
            Ok(true) => {
                tokio::time::sleep(Duration::from_secs(5)).await;
                continue;
            }
            Ok(false) => {}
            Err(e) => eprintln!("Duration lookup failed: {e}"),
        }
        let _ = tokio::time::timeout(Duration::from_secs(1800), WAKE.notified()).await;
    }
}

#[cfg(test)]
mod tests;
