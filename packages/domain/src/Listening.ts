import { Schema } from "effect"
import { SubscriptionId } from "./Ids.ts"
import { Seconds } from "./Units.ts"

/** Calendar dates are captured on the listening Device, never reinterpreted on replay. */
export const Day = Schema.String.pipe(Schema.check(Schema.isPattern(/^\d{4}-\d{2}-\d{2}$/)))
export const Log = Schema.Record(Day, Schema.Record(Schema.String, Seconds))
export type Log = typeof Log.Type
export const Amount = Schema.Struct({ day: Day, subscriptionId: SubscriptionId, seconds: Seconds })
export type Amount = typeof Amount.Type

export interface Sample {
  readonly at: number
  readonly position: number
}

/** Reject jumps and long gaps; speed converts audio progress into actual listening time. */
export const sample = (
  before: Sample | null,
  after: Sample,
  speed: number,
  offsetMinutes: number
): ReadonlyArray<{ readonly day: string; readonly seconds: number }> => {
  if (before === null || speed <= 0) return []
  const elapsed = (after.at - before.at) / 1000
  const progress = (after.position - before.position) / speed
  if (elapsed <= 0 || elapsed > 30 || progress <= 0 || progress > elapsed + 1) return []
  const seconds = Math.min(elapsed, progress)
  if (!Number.isFinite(seconds)) return []
  const offset = offsetMinutes * 60_000
  const start = after.at - seconds * 1000
  const midnight = (Math.floor((start - offset) / 86_400_000) + 1) * 86_400_000 + offset
  const day = (at: number) => new Date(at - offset).toISOString().slice(0, 10)
  if (midnight >= after.at) return [{ day: day(start), seconds }]
  return [
    { day: day(start), seconds: (midnight - start) / 1000 },
    { day: day(after.at), seconds: (after.at - midnight) / 1000 }
  ]
}

/** Operation ids provide deduplication; addition preserves concurrent offline listening. */
export const add = (log: Log, amounts: ReadonlyArray<Amount>): Log => {
  const next = { ...log }
  for (const amount of amounts) {
    const podcasts = next[amount.day] ?? {}
    next[amount.day] = {
      ...podcasts,
      [amount.subscriptionId]: Seconds.make((podcasts[amount.subscriptionId] ?? 0) + amount.seconds)
    }
  }
  return next
}

/** Local date keys for display periods; logged days keep the listening Device's calendar. */
export const localDay = (date: Date): string =>
  `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`

const allTimeMinDate = (() => {
  const d = new Date(0)
  d.setFullYear(0, 0, 1)
  d.setHours(0, 0, 0, 0)
  return d.getTime()
})()

export const stats = (
  log: Log,
  played: ReadonlyArray<{ readonly at: number; readonly source: { readonly _tag: string } }>,
  now: Date
) => {
  const year = now.getFullYear()
  const monthIndex = now.getMonth()
  const dayOfMonth = now.getDate()
  const today = localDay(now)
  const weekDate = new Date(year, monthIndex, dayOfMonth - ((now.getDay() + 6) % 7))
  const monthDate = new Date(year, monthIndex, 1)
  const weekDay = localDay(weekDate)
  const monthDay = localDay(monthDate)

  let weekSeconds = 0
  let monthSeconds = 0
  let allTimeSeconds = 0
  const dayTotals = new Map<string, number>()
  const dayHasPositive = new Set<string>()
  const podcasts = new Map<string, number>()

  // Single pass over the listening log for period totals, per-day cache, and podcast totals.
  // Another Device can already be on tomorrow’s date; all-time still includes its listen.
  for (const [day, amounts] of Object.entries(log)) {
    let daySum = 0
    let positive = false
    for (const [id, seconds] of Object.entries(amounts)) {
      daySum += seconds
      if (seconds > 0) positive = true
      podcasts.set(id, (podcasts.get(id) ?? 0) + seconds)
    }
    dayTotals.set(day, daySum)
    if (positive) dayHasPositive.add(day)
    allTimeSeconds += daySum
    if (day <= today) {
      if (day >= weekDay) weekSeconds += daySum
      if (day >= monthDay) monthSeconds += daySum
    }
  }

  // Single pass over played facts using numeric local-midnight thresholds (no per-item Date/string).
  const nowMs = now.getTime()
  const weekMs = weekDate.getTime()
  const monthMs = monthDate.getTime()
  let weekFinished = 0
  let monthFinished = 0
  let allTimeFinished = 0
  for (let i = 0; i < played.length; i++) {
    const p = played[i]!
    if (p.source._tag !== "Playback" || p.at > nowMs) continue
    if (p.at >= allTimeMinDate) allTimeFinished++
    if (p.at >= monthMs) monthFinished++
    if (p.at >= weekMs) weekFinished++
  }

  const totals = [
    { seconds: weekSeconds, finished: weekFinished },
    { seconds: monthSeconds, finished: monthFinished },
    { seconds: allTimeSeconds, finished: allTimeFinished }
  ]

  const days = Array.from({ length: 30 }, (_, i) => {
    const day = localDay(new Date(year, monthIndex, dayOfMonth - 29 + i))
    return { day, seconds: dayTotals.get(day) ?? 0 }
  })

  const cursor = new Date(year, monthIndex, dayOfMonth)
  const heard = () => dayHasPositive.has(localDay(cursor))
  // Yesterday keeps the current streak alive until the user has had today to listen.
  if (!heard()) cursor.setDate(cursor.getDate() - 1)
  let streak = 0
  while (heard()) {
    streak++
    cursor.setDate(cursor.getDate() - 1)
  }
  return {
    totals,
    days,
    streak,
    podcasts: [...podcasts]
      .filter(([, seconds]) => seconds > 0)
      .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))
  }
}

/** Every stored Episode counts, including Episodes from unsubscribed podcasts. */
export function playedForStoredEpisodes<T>(
  facts: Iterable<{ readonly episodeId: string; readonly played: T | null }>,
  stored: { has(id: string): boolean }
): T[] {
  return Array.from(facts).flatMap((e) =>
    stored.has(e.episodeId) && e.played !== null ? [e.played] : []
  )
}
