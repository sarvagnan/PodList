import { Schema } from "effect"
import { EpisodeId, PlaylistId } from "./Ids.ts"
import { EpochMillis, Seconds } from "./Units.ts"

/**
 * An Episode's membership in one Playlist. An Episode appears at most once per
 * Playlist, so the Episode id identifies the Entry within it. Position lives here,
 * not on the Episode (ADR 0001).
 */
export class Entry extends Schema.Class<Entry>("@podlist/domain/Entry")({
  episodeId: EpisodeId,
  position: Seconds,
  /** When `position` was listened to; the latest listen wins across Devices (ADR 0003). */
  positionAt: EpochMillis
}) {}

/** An Entry finished by this Playlist's own playback. */
export class HistoryItem extends Schema.Class<HistoryItem>("@podlist/domain/HistoryItem")({
  episodeId: EpisodeId,
  finishedAt: EpochMillis,
  /** The Entry that came next when it finished: where Rewind puts it back. */
  followedBy: Schema.optionalKey(Schema.NullOr(EpisodeId))
}) {}

/** One sample of what a Playlist was playing, and where, at a moment (ADR 0006). */
export class TimelinePoint extends Schema.Class<TimelinePoint>("@podlist/domain/TimelinePoint")({
  at: EpochMillis,
  episodeId: EpisodeId,
  position: Seconds
}) {}

/** One of the person's own edits to a Playlist, shown on its Listening Timeline. */
export class PlaylistEdit extends Schema.Class<PlaylistEdit>("@podlist/domain/PlaylistEdit")({
  at: EpochMillis,
  kind: Schema.Literals(["added", "moved", "removed", "markedPlayed"]),
  episodeId: EpisodeId
}) {}

/** An ordered collection of Entries with its own playback state. */
export class Playlist extends Schema.Class<Playlist>("@podlist/domain/Playlist")({
  id: PlaylistId,
  name: Schema.NonEmptyString,
  /** The one Playlist that always exists and cannot be deleted or renamed. */
  isDefault: Schema.Boolean,
  /** Entries leave once their Episode becomes Played, wherever that happened. */
  clearOnPlayed: Schema.Boolean,
  entries: Schema.Array(Entry),
  /** The current Entry, or null when the Playlist has run past its end. */
  cursor: Schema.NullOr(EpisodeId),
  /** Most recent arrival first. Display the first `historyLimit`, keep the rest for Rewind. */
  history: Schema.Array(HistoryItem),
  /** Set on the first v14 finish so delayed legacy marks use the same retention. */
  rewindHistory: Schema.optionalKey(Schema.Boolean),
  /** Oldest first, sampled at most once a minute and kept for 30 days. */
  timeline: Schema.Array(TimelinePoint),
  /** The person's own edits, oldest first, kept as long as the Timeline (30 days). */
  edits: Schema.optionalKey(Schema.Array(PlaylistEdit))
}) {}

export const historyLimit = 500

/** The Default Playlist's fixed id; it exists for every user from the start. */
export const DefaultPlaylistId = PlaylistId.make("default")

/** Fast prototype-preserving clone for already-validated internal reducer transitions. */
export const clonePlaylist = (
  playlist: Playlist,
  patch: Partial<ConstructorParameters<typeof Playlist>[0]>
): Playlist => Object.assign(Object.create(Playlist.prototype) as Playlist, playlist, patch)

/** Fast prototype-preserving clone for already-validated Entry transitions. */
export const cloneEntry = (
  entry: Entry,
  patch: Partial<ConstructorParameters<typeof Entry>[0]>
): Entry => Object.assign(Object.create(Entry.prototype) as Entry, entry, patch)

/** Fast prototype-preserving constructors for already-validated internal fields. */
export const makeEntry = (props: ConstructorParameters<typeof Entry>[0]): Entry =>
  Object.assign(Object.create(Entry.prototype) as Entry, props)

export const makeHistoryItem = (props: ConstructorParameters<typeof HistoryItem>[0]): HistoryItem =>
  Object.assign(Object.create(HistoryItem.prototype) as HistoryItem, props)

export const makeTimelinePoint = (
  props: ConstructorParameters<typeof TimelinePoint>[0]
): TimelinePoint => Object.assign(Object.create(TimelinePoint.prototype) as TimelinePoint, props)

export const makePlaylistEdit = (
  props: ConstructorParameters<typeof PlaylistEdit>[0]
): PlaylistEdit => Object.assign(Object.create(PlaylistEdit.prototype) as PlaylistEdit, props)
