import * as Mentions from "./Mentions.ts"
import type { EpochMillis } from "./Units.ts"
import type { ViewFilter, ViewSort } from "./View.ts"

// Compiles a View (or an unsaved Search) into one SQL query over the shared schema
// (Sql.ts). All values travel as parameters. Text matching uses LIKE over folded
// companion columns, optionally accelerated by FTS5 trigram candidate pre-filtering
// when the host SQLite driver supports FTS5 (server).

export interface CompiledQuery {
  readonly sql: string
  readonly params: ReadonlyArray<string | number>
}

export interface ViewQueryInput {
  readonly filter: ViewFilter
  readonly sort: ViewSort
  readonly limit: number | null
}

export interface CompileOptions {
  /**
   * When true, accelerates >=3-codepoint text terms with the server's FTS5 trigram
   * virtual tables (`episode_search`, `subscription_search`) while keeping exact `LIKE`
   * post-filtering for 100% parity. Defaults to `false` for drivers without FTS5 (wa-sqlite).
   */
  readonly useFts5?: boolean
  /**
   * Internal optimization hint when the caller has verified in the same transaction that
   * no unsubscribed rows exist in `subscription`, allowing `compileCount` to omit the
   * orphan visibility check and unnecessary `subscription` join.
   */
  readonly allSubscribed?: boolean
}

const day = 24 * 60 * 60 * 1000

/** Columns every View returns: the Episode plus the user's state for it. */
export const columns = [
  "e.id",
  "e.subscription_id",
  "e.title",
  "e.published",
  "e.duration",
  "e.artwork_url",
  "s.title AS podcast",
  "s.artwork_url AS podcast_artwork_url",
  "st.played_at",
  "COALESCE(st.starred, 0) AS starred"
] as const

const escapeLike = (text: string) => text.replace(/[\\%_]/g, (c) => `\\${c}`)
const quoteFts5Phrase = (text: string) => `"${text.replace(/"/g, '""')}"`

const hasAtLeastThreeCodePoints = (text: string): boolean => {
  let count = 0
  for (let i = 0; i < text.length;) {
    const cp = text.codePointAt(i) ?? 0
    count++
    if (count >= 3) return true
    i += cp > 0xffff ? 2 : 1
  }
  return false
}

const inEntry = "EXISTS (SELECT 1 FROM entry_index x WHERE x.episode_id = e.id)"

const orderBy: Record<ViewSort, string> = {
  publishedDesc: "e.published DESC, e.id",
  publishedAsc: "e.published ASC, e.id",
  durationAsc: "e.duration ASC NULLS LAST, e.id",
  durationDesc: "e.duration DESC NULLS LAST, e.id"
}

const buildWhere = (
  f: ViewFilter,
  now: EpochMillis,
  options?: CompileOptions
): { readonly where: ReadonlyArray<string>; readonly params: Array<string | number> } => {
  const where: Array<string> = []
  const params: Array<string | number> = []
  const useFts5 = options?.useFts5 === true

  // The Library: subscribed podcasts, plus Orphaned Episodes that are still an Entry
  // somewhere or Starred (Q31). Guaranteed true when all podcasts are subscribed,
  // or when filtering for starred or inProgress.
  if (options?.allSubscribed !== true && f.starred !== true && f.played !== "inProgress") {
    where.push(`(s.unsubscribed_at IS NULL OR st.starred = 1 OR ${inEntry})`)
  }

  if (f.published !== undefined) {
    if (f.published._tag === "LastDays") {
      where.push("e.published >= ?")
      params.push(now - f.published.days * day)
    } else {
      if (f.published.from !== null) {
        where.push("e.published >= ?")
        params.push(f.published.from)
      }
      if (f.published.to !== null) {
        where.push("e.published <= ?")
        params.push(f.published.to)
      }
    }
  }

  if (f.podcasts !== undefined) {
    const ids = f.podcasts.subscriptionIds
    where.push(
      `e.subscription_id ${f.podcasts.mode === "include" ? "IN" : "NOT IN"} (${ids.map(() => "?").join(", ")})`
    )
    params.push(...ids)
  }

  if (f.text !== undefined) {
    // Every word must appear in the title, the show notes or the podcast's name
    // (case- and accent-insensitive).
    for (const word of f.text.trim().split(/\s+/)) {
      const folded = Mentions.fold(word)
      if (useFts5 && !folded.includes("\0") && hasAtLeastThreeCodePoints(folded)) {
        const phrase = quoteFts5Phrase(folded)
        where.push(
          `e.rowid IN (
            SELECT rowid FROM episode_search WHERE episode_search MATCH ?
            UNION
            SELECT e2.rowid FROM episode e2
            WHERE e2.subscription_id IN (
              SELECT s2.id FROM subscription s2
              WHERE s2.rowid IN (SELECT rowid FROM subscription_search WHERE subscription_search MATCH ?)
            )
          )`
        )
        params.push(phrase, phrase)
      }
      where.push(
        "(e.title_folded LIKE ? ESCAPE '\\' OR e.description_folded LIKE ? ESCAPE '\\' OR s.title_folded LIKE ? ESCAPE '\\')"
      )
      const pattern = `%${escapeLike(folded)}%`
      params.push(pattern, pattern, pattern)
    }
  }

  switch (f.played) {
    case "unplayed":
      where.push("st.played_at IS NULL")
      break
    case "played":
      where.push("st.played_at IS NOT NULL")
      break
    case "inProgress":
      where.push(
        "st.played_at IS NULL AND e.id IN (SELECT x.episode_id FROM entry_index x WHERE x.position > 0)"
      )
      break
    case undefined:
      break
  }

  if (f.starred === true) where.push("st.starred = 1")
  else if (f.starred === false) where.push("COALESCE(st.starred, 0) = 0")
  if (f.notInAnyPlaylist === true) where.push(`NOT ${inEntry}`)
  if (f.minDuration !== undefined) {
    where.push("e.duration >= ?")
    params.push(f.minDuration)
  }
  if (f.maxDuration !== undefined) {
    where.push("e.duration <= ?")
    params.push(f.maxDuration)
  }

  return { where, params }
}

const fromClause = `FROM episode e
JOIN subscription s ON s.id = e.subscription_id
LEFT JOIN episode_state st ON st.episode_id = e.id`

/** `now` resolves relative date conditions such as "last 7 days". */
export const compile = (
  view: ViewQueryInput,
  now: EpochMillis,
  options?: CompileOptions
): CompiledQuery => {
  const { where, params } = buildWhere(view.filter, now, options)
  const whereClause = where.length > 0 ? `\nWHERE ${where.join("\n  AND ")}` : ""
  let sql = `SELECT ${columns.join(", ")}
${fromClause}${whereClause}
ORDER BY ${orderBy[view.sort]}`
  if (view.limit !== null) {
    sql += "\nLIMIT ?"
    params.push(view.limit)
  }
  return { sql, params }
}

/** Lean count query without `ORDER BY` or column projections, respecting `view.limit`. */
export const compileCount = (
  view: ViewQueryInput,
  now: EpochMillis,
  options?: CompileOptions
): CompiledQuery => {
  const f = view.filter
  const allSubscribed = options?.allSubscribed === true

  // Fast subtraction path for unfiltered "unplayed" counts when all podcasts are subscribed.
  if (
    allSubscribed &&
    view.limit === null &&
    f.played === "unplayed" &&
    f.starred === undefined &&
    f.published === undefined &&
    f.podcasts === undefined &&
    f.text === undefined &&
    f.notInAnyPlaylist !== true &&
    f.minDuration === undefined &&
    f.maxDuration === undefined
  ) {
    return {
      sql: `SELECT (SELECT count(*) FROM episode) - (
  SELECT count(*) FROM episode_state st
  JOIN episode e ON e.id = st.episode_id
  WHERE st.played_at IS NOT NULL
) AS total`,
      params: []
    }
  }

  const { where, params } = buildWhere(f, now, options)
  const needsSubscription = !allSubscribed || f.text !== undefined
  const needsEpisodeState = !allSubscribed || f.played !== undefined || f.starred !== undefined
  const joins: Array<string> = ["FROM episode e"]
  if (needsSubscription) joins.push("JOIN subscription s ON s.id = e.subscription_id")
  if (needsEpisodeState) {
    const innerState = f.starred === true || f.played === "played"
    joins.push(`${innerState ? "JOIN" : "LEFT JOIN"} episode_state st ON st.episode_id = e.id`)
  }
  const countFrom = joins.join("\n")
  const whereClause = where.length > 0 ? `\nWHERE ${where.join("\n  AND ")}` : ""

  if (view.limit !== null) {
    params.push(view.limit)
    return {
      sql: `SELECT count(*) AS total FROM (
SELECT 1
${countFrom}${whereClause}
LIMIT ?
)`,
      params
    }
  }
  return {
    sql: `SELECT count(*) AS total
${countFrom}${whereClause}`,
    params
  }
}
