//! Usage: podlist-bench-probe <copy-of-library.sqlite> [rounds]
//! Opens a disposable copy only. Prints milliseconds for each query of the
//! "All Episodes" Library rebuild: the compiled view SQL, the podcast counts
//! and the subscription list.
use podlist_core::domain::view_query::{CompileOptions, ViewQueryInput, compile};
use podlist_core::storage::LocalDatabase;
use podlist_core::domain::types::ViewSort;
use std::time::Instant;

fn main() {
    let path = std::env::args().nth(1).expect("database copy");
    assert!(path.contains(".noindex/") || path.contains("/scratchpad/"), "use a disposable copy");
    let rounds: usize = std::env::args().nth(2).and_then(|v| v.parse().ok()).unwrap_or(3);
    let db = LocalDatabase::open(std::path::Path::new(&path)).expect("open");
    let input = ViewQueryInput { filter: Default::default(), sort: ViewSort::PublishedDesc, limit: None };
    let sql = compile(&input, 0, &CompileOptions { use_fts5: true, all_subscribed: true });
    println!("SQL {}", sql.sql.replace('\n', " "));
    let conn = db.connection();
    let plan: Vec<String> = conn
        .prepare(&format!("EXPLAIN QUERY PLAN {}", sql.sql))
        .and_then(|mut s| s.query_map([], |r| r.get::<_, String>(3))?.collect())
        .unwrap_or_default();
    println!("PLAN {plan:?}");
    for round in 0..rounds {
        let t = Instant::now();
        let ids = db.query_view_ids(&input, 0, true).expect("ids");
        let view = t.elapsed().as_secs_f64() * 1000.;
        let t = Instant::now();
        let n: i64 = conn
            .query_row(
                "SELECT count(*) FROM (SELECT ec.subscription_id, ec.episodes, COALESCE(pc.played, 0)
                 FROM (SELECT subscription_id, count(*) AS episodes FROM episode GROUP BY subscription_id) ec
                 LEFT JOIN (SELECT e.subscription_id, count(*) AS played FROM episode_state st CROSS JOIN episode e ON e.id = st.episode_id
                 WHERE st.played_at IS NOT NULL GROUP BY e.subscription_id) pc ON pc.subscription_id = ec.subscription_id)",
                [],
                |r| r.get(0),
            )
            .expect("counts");
        let counts = t.elapsed().as_secs_f64() * 1000.;
        let t = Instant::now();
        let subs = db.list_subscriptions(false).expect("subs").len();
        let list = t.elapsed().as_secs_f64() * 1000.;
        println!(
            "ROUND {round} ids={} view_ms={view:.1} podcasts={n} counts_ms={counts:.1} subscriptions={subs} list_ms={list:.1}",
            ids.len()
        );
    }
}
