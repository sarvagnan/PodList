import type { EpisodeId } from "./Ids.ts"
import {
  clonePlaylist,
  historyLimit,
  type HistoryItem,
  makePlaylistEdit,
  makeTimelinePoint,
  type Playlist,
  type PlaylistEdit,
  type TimelinePoint
} from "./Playlist.ts"
import type { EpochMillis, Seconds } from "./Units.ts"

/** The Listening Timeline keeps 30 days (Q43). */
export const retentionMillis = 30 * 24 * 60 * 60 * 1000
/** At most one point a minute per Episode, so the Timeline stays small. */
export const spacingMillis = 60 * 1000

const isSortedByAt = (items: ReadonlyArray<{ readonly at: number }>): boolean => {
  for (let i = 1; i < items.length; i++) {
    if (items[i]!.at < items[i - 1]!.at) return false
  }
  return true
}

/** Keep the display prefix even when old. Offline finishes arrive in replay order, not time order. */
export const retainedHistory = (
  history: ReadonlyArray<HistoryItem>,
  timeline: ReadonlyArray<TimelinePoint>
): ReadonlyArray<HistoryItem> => {
  if (history.length <= historyLimit) return history
  let newest = 0
  for (const point of timeline) newest = Math.max(newest, point.at)
  // A fast clock on a finish must not invalidate a still selectable Timeline point.
  if (timeline.length === 0) {
    for (const item of history) newest = Math.max(newest, item.finishedAt)
  }
  const cutoff = newest - retentionMillis
  return history.filter((item, i) => i < historyLimit || item.finishedAt >= cutoff)
}

const withTimeline = (playlist: Playlist, timeline: ReadonlyArray<TimelinePoint>) =>
  clonePlaylist(playlist, { timeline, history: retainedHistory(playlist.history, timeline) })

/** Records where playback was. Reports may arrive out of order from several Devices. */
export const record = (
  playlist: Playlist,
  episodeId: EpisodeId,
  position: Seconds,
  at: EpochMillis
): Playlist => {
  const existing = playlist.timeline
  const len = existing.length
  if (len === 0) {
    return withTimeline(playlist, [makeTimelinePoint({ at, episodeId, position })])
  }
  const sorted = isSortedByAt(existing)
  const last = existing[len - 1]!
  if (sorted && at >= last.at) {
    // O(1) amortized fast path for in-order appends (timeline is oldest-first).
    const minSpacingAt = at - spacingMillis
    for (let i = len - 1; i >= 0; i--) {
      const t = existing[i]!
      if (t.at <= minSpacingAt) break
      if (t.episodeId === episodeId) return playlist
    }
    const cutoff = at - retentionMillis
    let firstKeep = 0
    while (firstKeep < len && existing[firstKeep]!.at < cutoff) firstKeep++
    const point = makeTimelinePoint({ at, episodeId, position })
    const timeline = firstKeep === 0 ? [...existing, point] : [...existing.slice(firstKeep), point]
    return withTimeline(playlist, timeline)
  }

  // Out-of-order report or unsorted stored timeline: scan without spread to avoid stack overflow.
  let newest: number = at
  for (let i = 0; i < len; i++) {
    const tAt = existing[i]!.at
    if (tAt > newest) newest = tAt
  }
  const cutoff = newest - retentionMillis
  if (at < cutoff) return playlist
  for (let i = 0; i < len; i++) {
    const t = existing[i]!
    if (t.episodeId === episodeId && Math.abs(t.at - at) < spacingMillis) return playlist
  }
  const point = makeTimelinePoint({ at, episodeId, position })
  const timeline: Array<TimelinePoint> = []
  if (sorted) {
    let inserted = false
    for (let i = 0; i < len; i++) {
      const t = existing[i]!
      if (t.at < cutoff) continue
      if (!inserted && at < t.at) {
        timeline.push(point)
        inserted = true
      }
      timeline.push(t)
    }
  } else {
    for (let i = 0; i < len; i++) {
      const t = existing[i]!
      if (t.at >= cutoff) timeline.push(t)
    }
    timeline.push(point)
    timeline.sort((a, b) => a.at - b.at)
  }
  return withTimeline(playlist, timeline)
}

/** The last point at or before `to`, which is where a Rewind returns to. */
export const pointAt = (playlist: Playlist, to: EpochMillis): TimelinePoint | undefined =>
  playlist.timeline.findLast((t) => t.at <= to)

/** At most this many edits are kept per Playlist, besides the 30 days. */
export const editLimit = 300

/** Records one of the person's own edits, for the Listening Timeline. */
export const recordEdit = (
  playlist: Playlist,
  kind: PlaylistEdit["kind"],
  episodeId: EpisodeId,
  at: EpochMillis
): Playlist => {
  const existing = playlist.edits ?? []
  const len = existing.length
  const edit = makePlaylistEdit({ at, kind, episodeId })
  const cutoff = at - retentionMillis
  if (len === 0) return clonePlaylist(playlist, { edits: [edit] })
  if (at >= existing[len - 1]!.at && isSortedByAt(existing)) {
    let firstKeep = 0
    while (firstKeep < len && existing[firstKeep]!.at < cutoff) firstKeep++
    const total = len - firstKeep + 1
    if (total > editLimit) firstKeep += total - editLimit
    const edits = firstKeep === 0 ? [...existing, edit] : [...existing.slice(firstKeep), edit]
    return clonePlaylist(playlist, { edits })
  }
  const edits = [...existing, edit]
    .filter((e) => e.at >= cutoff)
    .sort((a, b) => a.at - b.at)
    .slice(-editLimit)
  return clonePlaylist(playlist, { edits })
}
