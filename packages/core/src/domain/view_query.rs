//! SQL View query compiler matching `ViewQuery.ts` and `views.json`.

use super::mentions;
use super::types::{PlayedFilter, PodcastFilterMode, PublishedFilter, ViewFilter, ViewSort};
use serde::{Deserialize, Serialize};

const DAY_MILLIS: i64 = 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum SqlParam {
    Text(String),
    Int(i64),
    Float(f64),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CompiledQuery {
    pub sql: String,
    pub params: Vec<SqlParam>,
}

#[derive(Debug, Clone, Default)]
pub struct CompileOptions {
    pub use_fts5: bool,
    pub all_subscribed: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ViewQueryInput {
    pub filter: ViewFilter,
    pub sort: ViewSort,
    pub limit: Option<i64>,
}

pub const COLUMNS: &[&str] = &[
    "e.id",
    "e.subscription_id",
    "e.title",
    "e.published",
    "e.duration",
    "e.artwork_url",
    "s.title AS podcast",
    "s.artwork_url AS podcast_artwork_url",
    "st.played_at",
    "COALESCE(st.starred, 0) AS starred",
];

const IN_ENTRY: &str = "EXISTS (SELECT 1 FROM entry_index x WHERE x.episode_id = e.id)";

const FROM_CLAUSE: &str = "FROM episode e\nJOIN subscription s ON s.id = e.subscription_id\nLEFT JOIN episode_state st ON st.episode_id = e.id";

fn escape_like(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

pub(crate) fn quote_fts5_phrase(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}

/// A positionless trigram index can answer individual terms but not phrases.
/// Use a bounded set of necessary fragments. The LIKE checks below still verify
/// the entire word, including order, punctuation and field boundaries.
pub(crate) fn episode_candidates(word: &str) -> String {
    fragments(word).collect::<Vec<_>>().join(" AND ")
}

pub(crate) fn fragments(word: &str) -> impl Iterator<Item = String> + use<> {
    let chars: Vec<_> = word.chars().collect();
    // Keep all overlapping trigrams for ordinary words. Bound the MATCH
    // expression for pasted URLs and other unusually long search terms.
    let fragments = chars.windows(3);
    let stride = fragments.len().div_ceil(12).max(1);
    let mut terms = Vec::new();
    for fragment in fragments.step_by(stride) {
        let term = quote_fts5_phrase(&fragment.iter().collect::<String>());
        if !terms.contains(&term) {
            terms.push(term);
        }
    }
    terms.into_iter()
}

#[cfg(all(test, feature = "storage"))]
#[test]
#[cfg_attr(miri, ignore = "opens SQLite")]
fn adjacent_fragments_filter_out_unrelated_words_before_like() -> rusqlite::Result<()> {
    let db = rusqlite::Connection::open_in_memory()?;
    db.execute_batch(
        "CREATE VIRTUAL TABLE ft USING fts5(notes, tokenize='trigram', detail=none);
         INSERT INTO ft VALUES ('question and reading'), ('questioning');",
    )?;
    let hits: i64 = db.query_row(
        "SELECT count(*) FROM ft WHERE ft MATCH ?",
        [episode_candidates("questioning")],
        |row| row.get(0),
    )?;
    assert_eq!(hits, 1);
    Ok(())
}

/// Cap estimates before sorting so a common Podcast name can't dominate
/// a more selective Episode term in a multi-word query.
#[cfg(feature = "storage")]
pub(crate) const TITLE_CANDIDATES: &str = "
    SELECT rowid FROM episode_title_search WHERE episode_title_search MATCH ?
    UNION ALL SELECT e2.rowid FROM episode e2 WHERE e2.subscription_id IN (
        SELECT s2.id FROM subscription s2 WHERE s2.rowid IN (
            SELECT rowid FROM subscription_search WHERE subscription_search MATCH ?
        )
    )";

/// Probe one necessary word, then verify all words in either name.
#[cfg(feature = "storage")]
pub(crate) fn compile_titles(
    words: &[String],
    key: &str,
    all_subscribed: bool,
    limit: usize,
) -> CompiledQuery {
    let mut sql =
        String::from("SELECT e.id FROM episode e JOIN subscription s ON s.id=e.subscription_id");
    if !all_subscribed {
        sql.push_str(" LEFT JOIN episode_state st ON st.episode_id=e.id");
    }
    sql.push_str(&format!(" WHERE e.rowid IN ({TITLE_CANDIDATES})"));
    if !all_subscribed {
        sql.push_str(&format!(
            " AND (s.unsubscribed_at IS NULL OR st.starred = 1 OR {IN_ENTRY})"
        ));
    }
    let mut params = vec![
        SqlParam::Text(episode_candidates(key)),
        SqlParam::Text(quote_fts5_phrase(key)),
    ];
    for word in words {
        sql.push_str(
            " AND (e.title_folded LIKE ? ESCAPE '\\' OR s.title_folded LIKE ? ESCAPE '\\')",
        );
        let pattern = SqlParam::Text(format!("%{}%", escape_like(word)));
        params.extend([pattern.clone(), pattern]);
    }
    sql.push_str(" ORDER BY e.published DESC, e.id LIMIT ?");
    params.push(SqlParam::Int(limit as i64));
    CompiledQuery { sql, params }
}

fn order_by(sort: ViewSort) -> &'static str {
    match sort {
        ViewSort::PublishedDesc => "e.published DESC, e.id",
        ViewSort::PublishedAsc => "e.published ASC, e.id",
        ViewSort::DurationAsc => "e.duration ASC NULLS LAST, e.id",
        ViewSort::DurationDesc => "e.duration DESC NULLS LAST, e.id",
    }
}

fn build_where(
    f: &ViewFilter,
    now: i64,
    options: &CompileOptions,
    local: bool,
) -> (Vec<String>, Vec<SqlParam>) {
    let mut clauses = Vec::new();
    let mut params = Vec::new();

    if !options.all_subscribed
        && f.starred != Some(true)
        && f.played != Some(PlayedFilter::InProgress)
    {
        clauses.push(format!(
            "(s.unsubscribed_at IS NULL OR st.starred = 1 OR {IN_ENTRY})"
        ));
    }

    if let Some(pub_filter) = &f.published {
        match pub_filter {
            PublishedFilter::LastDays { days } => {
                clauses.push("e.published >= ?".into());
                params.push(SqlParam::Int(now - days.saturating_mul(DAY_MILLIS)));
            }
            PublishedFilter::Between { from, to } => {
                if let Some(from) = from {
                    clauses.push("e.published >= ?".into());
                    params.push(SqlParam::Int(*from));
                }
                if let Some(to) = to {
                    clauses.push("e.published <= ?".into());
                    params.push(SqlParam::Int(*to));
                }
            }
        }
    }

    if let Some(podcasts) = &f.podcasts {
        let placeholders = vec!["?"; podcasts.subscription_ids.len()].join(", ");
        let op = match podcasts.mode {
            PodcastFilterMode::Include => "IN",
            PodcastFilterMode::Exclude => "NOT IN",
        };
        clauses.push(format!("e.subscription_id {op} ({placeholders})"));
        for id in &podcasts.subscription_ids {
            params.push(SqlParam::Text(id.clone()));
        }
    }

    if let Some(text) = &f.text {
        for word in text.split_whitespace() {
            let folded = mentions::fold(word);
            if options.use_fts5 && !folded.contains('\0') && folded.chars().count() >= 3 {
                let phrase = quote_fts5_phrase(&folded);
                // Pending documents still go through the exact LIKE predicates.
                let pending = if local {
                    " UNION SELECT episode_rowid FROM episode_search_pending"
                } else {
                    ""
                };
                clauses.push(format!(
                    "e.rowid IN (\n            SELECT rowid FROM episode_search WHERE episode_search MATCH ?{pending}\n            UNION\n            SELECT e2.rowid FROM episode e2\n            WHERE e2.subscription_id IN (\n              SELECT s2.id FROM subscription s2\n              WHERE s2.rowid IN (SELECT rowid FROM subscription_search WHERE subscription_search MATCH ?)\n            )\n          )"
                        ),
                );
                params.push(SqlParam::Text(if local {
                    episode_candidates(&folded)
                } else {
                    phrase.clone()
                }));
                params.push(SqlParam::Text(phrase));
            }
            clauses.push(
                "(e.title_folded LIKE ? ESCAPE '\\' OR e.description_folded LIKE ? ESCAPE '\\' OR s.title_folded LIKE ? ESCAPE '\\')"
                    .into(),
            );
            let pattern = format!("%{}%", escape_like(&folded));
            params.push(SqlParam::Text(pattern.clone()));
            params.push(SqlParam::Text(pattern.clone()));
            params.push(SqlParam::Text(pattern));
        }
    }

    match f.played {
        Some(PlayedFilter::Unplayed) => clauses.push("st.played_at IS NULL".into()),
        Some(PlayedFilter::Played) => clauses.push("st.played_at IS NOT NULL".into()),
        Some(PlayedFilter::InProgress) => clauses.push(
            "st.played_at IS NULL AND e.id IN (SELECT x.episode_id FROM entry_index x WHERE x.position > 0)"
                .into(),
        ),
        None => {}
    }

    match f.starred {
        Some(true) => clauses.push("st.starred = 1".into()),
        Some(false) => clauses.push("COALESCE(st.starred, 0) = 0".into()),
        None => {}
    }

    if f.not_in_any_playlist == Some(true) {
        clauses.push(format!("NOT {IN_ENTRY}"));
    }

    if let Some(min_duration) = f.min_duration {
        clauses.push("e.duration >= ?".into());
        params.push(SqlParam::Float(min_duration));
    }
    if let Some(max_duration) = f.max_duration {
        clauses.push("e.duration <= ?".into());
        params.push(SqlParam::Float(max_duration));
    }

    (clauses, params)
}

pub fn compile(view: &ViewQueryInput, now: i64, options: &CompileOptions) -> CompiledQuery {
    let (where_clauses, mut params) = build_where(&view.filter, now, options, false);
    let where_sql = if where_clauses.is_empty() {
        String::new()
    } else {
        format!("\nWHERE {}", where_clauses.join("\n  AND "))
    };
    let mut sql = format!(
        "SELECT {}\n{}{}\nORDER BY {}",
        COLUMNS.join(", "),
        FROM_CLAUSE,
        where_sql,
        order_by(view.sort)
    );
    if let Some(limit) = view.limit {
        sql.push_str("\nLIMIT ?");
        params.push(SqlParam::Int(limit));
    }
    CompiledQuery { sql, params }
}

pub fn compile_count(view: &ViewQueryInput, now: i64, options: &CompileOptions) -> CompiledQuery {
    compile_projection(view, now, options, false, Projection::Count)
}

#[cfg(feature = "storage")]
pub(crate) fn compile_local_count(
    view: &ViewQueryInput,
    now: i64,
    options: &CompileOptions,
    few_have_state: bool,
) -> CompiledQuery {
    count_podcasts(view, options, few_have_state)
        .unwrap_or_else(|| compile_projection(view, now, options, true, Projection::Count))
}

/// The length of a list of whole Podcasts, from the totals that are kept of each. Counting its
/// Episodes would read an index of the whole Library.
#[cfg(feature = "storage")]
fn count_podcasts(
    view: &ViewQueryInput,
    options: &CompileOptions,
    few_have_state: bool,
) -> Option<CompiledQuery> {
    let f = &view.filter;
    let whole = ViewFilter {
        podcasts: f.podcasts.clone(),
        text: f.text.clone().filter(|text| text.trim().is_empty()),
        not_in_any_playlist: f.not_in_any_playlist.filter(|only| !only),
        ..Default::default()
    };
    if *f != whole {
        return None;
    }
    let mut params = Vec::new();
    let mut chosen = String::new();
    if let Some(podcasts) = &f.podcasts {
        let op = match podcasts.mode {
            PodcastFilterMode::Include => "IN",
            PodcastFilterMode::Exclude => "NOT IN",
        };
        let marks = vec!["?"; podcasts.subscription_ids.len()].join(", ");
        chosen = format!(" AND s.id {op} ({marks})");
        params.extend(
            podcasts
                .subscription_ids
                .iter()
                .cloned()
                .map(SqlParam::Text),
        );
    }
    let mut total = format!(
        "(SELECT COALESCE(sum(t.episodes), 0) FROM subscription s
          JOIN episode_totals t ON t.subscription_id = s.id
          WHERE s.unsubscribed_at IS NULL{chosen})"
    );
    if !options.all_subscribed {
        // What Unsubscribe kept, from what keeps it or from all that those Podcasts had.
        total.push_str(&if few_have_state {
            format!(
                " + (SELECT count(*) FROM (
                 SELECT st.episode_id FROM episode_state st WHERE st.starred = 1
                 UNION SELECT x.episode_id FROM entry_index x) kept
                 CROSS JOIN episode e ON e.id = kept.episode_id
                 CROSS JOIN subscription s ON s.id = e.subscription_id
                 WHERE s.unsubscribed_at IS NOT NULL{chosen})"
            )
        } else {
            format!(
                " + (SELECT count(*) FROM subscription s
                 JOIN episode e ON e.subscription_id = s.id
                 LEFT JOIN episode_state st ON st.episode_id = e.id
                 WHERE s.unsubscribed_at IS NOT NULL AND (st.starred = 1 OR {IN_ENTRY}){chosen})"
            )
        });
        params.extend_from_within(..);
    }
    // As in SQL, a negative limit is none.
    if let Some(limit) = view.limit.filter(|&limit| limit >= 0) {
        total = format!("min({total}, ?)");
        params.push(SqlParam::Int(limit));
    }
    Some(CompiledQuery {
        sql: format!("SELECT {total} AS total"),
        params,
    })
}

/// The length of a list of what is Unplayed in whole Podcasts: all of them without those Played.
/// Better than [`compile_local_count`] while few have State, which is read one by one. Not for a list
/// with a limit, where that stops early.
#[cfg(feature = "storage")]
pub(crate) fn compile_unplayed(
    view: &ViewQueryInput,
    now: i64,
    options: &CompileOptions,
) -> Option<CompiledQuery> {
    // As in SQL, a negative limit is none.
    if view.filter.played != Some(PlayedFilter::Unplayed) || view.limit.is_some_and(|n| n >= 0) {
        return None;
    }
    let with = |played| ViewQueryInput {
        filter: ViewFilter {
            played,
            ..view.filter.clone()
        },
        sort: view.sort,
        limit: None,
    };
    let all = count_podcasts(&with(None), options, true)?;
    let played = with(Some(PlayedFilter::Played));
    let played = compile_projection(&played, now, options, true, Projection::Count);
    let mut params = all.params;
    params.extend(played.params);
    Some(CompiledQuery {
        sql: format!("SELECT ({}) - ({}) AS total", all.sql, played.sql),
        params,
    })
}

/// ID projection for bounded server pages. A deep offset walks only the
/// covering sort index, and the caller loads rows for one page.
pub fn compile_page_ids(
    view: &ViewQueryInput,
    now: i64,
    options: &CompileOptions,
) -> CompiledQuery {
    compile_projection(view, now, options, false, Projection::Ids(None))
}

#[cfg(feature = "storage")]
/// Local ID projection shared by the order reader and its query-plan probe.
pub fn compile_ids(view: &ViewQueryInput, now: i64, options: &CompileOptions) -> CompiledQuery {
    compile_projection(view, now, options, true, Projection::Ids(None))
}

/// The same list, for one range of dates at a time: their first and last are the last two
/// parameters. Selects what lists are ordered by.
#[cfg(feature = "storage")]
pub(crate) fn compile_dates(
    view: &ViewQueryInput,
    now: i64,
    options: &CompileOptions,
) -> CompiledQuery {
    compile_projection(view, now, options, true, Projection::Dates)
}

/// Everything a list asks for but its text, for rows that are found another way.
#[cfg(feature = "storage")]
pub(crate) struct Facts {
    /// From the Episode, which is read first, to its State if that is needed.
    pub sql: String,
    /// Conditions, to follow another.
    pub and: String,
    pub params: Vec<SqlParam>,
}

#[cfg(feature = "storage")]
pub(crate) fn compile_facts(view: &ViewQueryInput, now: i64, all_subscribed: bool) -> Facts {
    let filter = ViewFilter {
        text: None,
        ..view.filter.clone()
    };
    let options = CompileOptions {
        use_fts5: false,
        all_subscribed,
    };
    let (clauses, params) = build_where(&filter, now, &options, true);
    let mut sql = String::from("FROM episode e NOT INDEXED");
    if !all_subscribed {
        sql.push_str(" CROSS JOIN subscription s ON s.id = e.subscription_id");
    }
    if !all_subscribed || filter.played.is_some() || filter.starred.is_some() {
        sql.push_str(" LEFT JOIN episode_state st ON st.episode_id = e.id");
    }
    Facts {
        sql,
        and: clauses.iter().map(|c| format!(" AND {c}")).collect(),
        params,
    }
}

pub(crate) const SEARCH_WINDOW: usize = 2048;

#[cfg(feature = "storage")]
pub(crate) fn compile_recent_search(
    view: &ViewQueryInput,
    now: i64,
    all_subscribed: bool,
    offset: usize,
) -> Option<CompiledQuery> {
    // Only a prefix in the final sort order can be shown before the rest.
    if view.filter.text.is_none() || view.sort != ViewSort::PublishedDesc {
        return None;
    }
    let options = CompileOptions {
        use_fts5: false,
        all_subscribed,
    };
    Some(compile_projection(
        view,
        now,
        &options,
        true,
        Projection::Ids(Some(offset)),
    ))
}

#[derive(PartialEq)]
enum Projection {
    Count,
    /// Optional starting offset of a bounded publication window.
    Ids(Option<usize>),
    #[cfg(feature = "storage")]
    Dates,
}

// ID-only queries can use the covering sort index and skip joins exactly
// when the count query can. Keep the server's summary projection separate.
fn compile_projection(
    view: &ViewQueryInput,
    now: i64,
    options: &CompileOptions,
    local: bool,
    projection: Projection,
) -> CompiledQuery {
    let count = projection == Projection::Count;
    let f = &view.filter;
    if count
        && options.all_subscribed
        && view.limit.is_none()
        && f.played == Some(PlayedFilter::Unplayed)
        && f.starred.is_none()
        && f.published.is_none()
        && f.podcasts.is_none()
        && f.text.is_none()
        && f.not_in_any_playlist != Some(true)
        && f.min_duration.is_none()
        && f.max_duration.is_none()
    {
        let all = if local {
            "SELECT COALESCE(sum(episodes), 0) FROM episode_totals"
        } else {
            "SELECT count(*) FROM episode"
        };
        return CompiledQuery {
            sql: format!(
                "SELECT ({all}) - (\n  SELECT count(*) FROM episode_state st\n  JOIN episode e ON e.id = st.episode_id\n  WHERE st.played_at IS NOT NULL\n) AS total"
            ),
            params: Vec::new(),
        };
    }

    let (mut where_clauses, mut params) = build_where(f, now, options, local);
    if let Projection::Ids(Some(offset)) = projection {
        // Bound the work even for no hits. The publication index covers this
        // subquery, including the ID tie-breaker at the boundary.
        where_clauses.push(format!(
            "e.rowid IN (SELECT e.rowid FROM episode AS e ORDER BY {} LIMIT ? OFFSET ?)",
            order_by(view.sort)
        ));
        params.push(SqlParam::Int(SEARCH_WINDOW as i64));
        params.push(SqlParam::Int(offset as i64));
    }
    #[cfg(feature = "storage")]
    if projection == Projection::Dates {
        where_clauses.push("e.published BETWEEN ? AND ?".into());
        let mut joins = String::from("FROM episode e");
        if !options.all_subscribed {
            joins.push_str(" JOIN subscription s ON s.id = e.subscription_id");
        }
        if !options.all_subscribed || f.played.is_some() || f.starred.is_some() {
            joins.push_str(" LEFT JOIN episode_state st ON st.episode_id = e.id");
        }
        return CompiledQuery {
            sql: format!(
                "SELECT e.id, e.published, e.duration {joins} WHERE {} ORDER BY e.published DESC, e.id",
                where_clauses.join(" AND ")
            ),
            params,
        };
    }
    let needs_subscription = !options.all_subscribed || f.text.is_some();
    let needs_episode_state = !options.all_subscribed || f.played.is_some() || f.starred.is_some();

    // A full local text scan needs the notes on every row. Walking the
    // publication index instead causes random reads across the whole database.
    let scan =
        local && projection == Projection::Ids(None) && !options.use_fts5 && f.text.is_some();
    let mut joins = vec![if scan {
        "FROM episode e NOT INDEXED"
    } else {
        "FROM episode e"
    }];
    if needs_subscription {
        joins.push("JOIN subscription s ON s.id = e.subscription_id");
    }
    if needs_episode_state {
        let inner = f.starred == Some(true) || f.played == Some(PlayedFilter::Played);
        joins.push(if inner {
            "JOIN episode_state st ON st.episode_id = e.id"
        } else {
            "LEFT JOIN episode_state st ON st.episode_id = e.id"
        });
    }
    let count_from = joins.join("\n");
    let where_sql = if where_clauses.is_empty() {
        String::new()
    } else {
        format!("\nWHERE {}", where_clauses.join("\n  AND "))
    };

    if !count {
        let mut sql = format!(
            "SELECT e.id\n{count_from}{where_sql}\nORDER BY {}",
            order_by(view.sort)
        );
        if let Some(limit) = view.limit {
            sql.push_str("\nLIMIT ?");
            params.push(SqlParam::Int(limit));
        }
        return CompiledQuery { sql, params };
    }

    if let Some(limit) = view.limit {
        params.push(SqlParam::Int(limit));
        CompiledQuery {
            sql: format!(
                "SELECT count(*) AS total FROM (\nSELECT 1\n{}{}\nLIMIT ?\n)",
                count_from, where_sql
            ),
            params,
        }
    } else {
        CompiledQuery {
            sql: format!("SELECT count(*) AS total\n{}{}", count_from, where_sql),
            params,
        }
    }
}
