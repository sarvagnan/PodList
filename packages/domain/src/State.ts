import { Schema } from "effect"
import * as AudioSettings from "./AudioSettings.ts"
import { DownloadRule } from "./Device.ts"
import type { EpisodeId, PlaylistId } from "./Ids.ts"
import { EpisodeState, Played } from "./Library.ts"
import * as Listening from "./Listening.ts"
import type { Change, Operation } from "./Operation.ts"
import { PlaybackSettings } from "./PlaybackSettings.ts"
import * as PlayedRules from "./PlayedRules.ts"
import { cloneEntry, clonePlaylist, DefaultPlaylistId, makeEntry, Playlist } from "./Playlist.ts"
import * as PlayChoices from "./PlayChoices.ts"
import * as PlaylistRules from "./PlaylistRules.ts"
import * as TimelineRules from "./TimelineRules.ts"
import { EpochMillis, FeedRefreshMinutes, PositiveInt, Seconds } from "./Units.ts"
import { View } from "./View.ts"

/** Everything a user owns that operations change. The Library catalogue is separate. */
/** A deleted Playlist, kept with its History and Listening Timeline (CONTEXT.md › Trash). */
export class TrashedPlaylist extends Schema.Class<TrashedPlaylist>(
  "@podlist/domain/TrashedPlaylist"
)({
  playlist: Playlist,
  deletedAt: EpochMillis
}) {}

export class State extends Schema.Class<State>("@podlist/domain/State")({
  playlists: Schema.Array(Playlist),
  activePlaylistId: Schema.String,
  /** Only Episodes with a non-default state (Played or Starred) appear here. */
  episodeStates: Schema.Record(Schema.String, EpisodeState),
  views: Schema.Array(View),
  downloadRules: Schema.Array(DownloadRule),
  playbackSettings: PlaybackSettings,
  audioSettings: Schema.optionalKey(AudioSettings.Settings),
  /** Absent until someone chooses one (protocol v13). */
  playChoices: Schema.optionalKey(PlayChoices.PlayChoices),
  /** Deleted Playlists, oldest first; absent when empty (states from before the Trash). */
  trash: Schema.optionalKey(Schema.Array(TrashedPlaylist)),
  /** How many days the Trash keeps a Playlist; absent means 30. */
  trashDays: Schema.optionalKey(PositiveInt),
  /** Permanent daily listening totals; absent in older saved States. */
  listeningLog: Schema.optionalKey(Listening.Log),
  /** How often every feed may be checked, in minutes; absent means 30 (protocol v8). */
  feedRefreshMinutes: Schema.optionalKey(FeedRefreshMinutes)
}) {}

/** Fast prototype-preserving clone for already-validated internal State transitions. */
export const cloneState = (
  state: State,
  patch: Partial<ConstructorParameters<typeof State>[0]>
): State => Object.assign(Object.create(State.prototype) as State, state, patch)

const makeEpisodeState = (props: ConstructorParameters<typeof EpisodeState>[0]): EpisodeState =>
  Object.assign(Object.create(EpisodeState.prototype) as EpisodeState, props)

const makePlayed = (props: ConstructorParameters<typeof Played>[0]): Played =>
  Object.assign(Object.create(Played.prototype) as Played, props)

const makeTrashedPlaylist = (
  props: ConstructorParameters<typeof TrashedPlaylist>[0]
): TrashedPlaylist =>
  Object.assign(Object.create(TrashedPlaylist.prototype) as TrashedPlaylist, props)

const makePlaylist = (props: ConstructorParameters<typeof Playlist>[0]): Playlist =>
  Object.assign(Object.create(Playlist.prototype) as Playlist, props)

const makeDownloadRule = (props: ConstructorParameters<typeof DownloadRule>[0]): DownloadRule =>
  Object.assign(Object.create(DownloadRule.prototype) as DownloadRule, props)

export const defaultTrashDays = 30
const day = 86_400_000

export const trashOf = (state: State): ReadonlyArray<TrashedPlaylist> => state.trash ?? []
export const trashDaysOf = (state: State): number => state.trashDays ?? defaultTrashDays
export const defaultFeedRefreshMinutes: FeedRefreshMinutes = 30
export const feedRefreshMinutesOf = (state: State): FeedRefreshMinutes =>
  state.feedRefreshMinutes ?? defaultFeedRefreshMinutes

/** Lets go of Playlists kept longer than the Trash keeps them. */
const purgeTrash = (state: State, at: EpochMillis): State => {
  const trash = state.trash
  if (trash === undefined || trash.length === 0) return state
  const cutoff = at - trashDaysOf(state) * day
  let expired = false
  for (let i = 0; i < trash.length; i++) {
    if (trash[i]!.deletedAt < cutoff) {
      expired = true
      break
    }
  }
  if (!expired) return state
  return cloneState(state, { trash: trash.filter((t) => t.deletedAt >= cutoff) })
}

export const initial = (playbackSettings: PlaybackSettings): State =>
  new State({
    playlists: [
      new Playlist({
        id: DefaultPlaylistId,
        name: "Default",
        isDefault: true,
        clearOnPlayed: true,
        entries: [],
        cursor: null,
        history: [],
        timeline: []
      })
    ],
    activePlaylistId: DefaultPlaylistId,
    episodeStates: {},
    views: [],
    downloadRules: [],
    playbackSettings
  })

/** What `apply` needs besides the change itself. */
export interface Context {
  /** The operation's time, used for new Entries and Played facts. */
  readonly at: EpochMillis
}

/** Copy-on-write mutable draft used only inside batch `applyOperations` and `rewind`. */
interface EpisodeStatesDraft {
  episodeStates: Record<string, EpisodeState> | null
}

const findPlaylist = (state: State, id: PlaylistId) => state.playlists.find((p) => p.id === id)

/** The Playlist after an edit, with the edit recorded; no change records nothing. */
const edited = (
  before: Playlist,
  after: Playlist,
  kind: "added" | "moved" | "removed",
  episodeId: EpisodeId,
  at: EpochMillis
) => (after === before ? before : TimelineRules.recordEdit(after, kind, episodeId, at))

const withPlaylist = (state: State, id: PlaylistId, f: (p: Playlist) => Playlist): State => {
  const index = state.playlists.findIndex((p) => p.id === id)
  if (index === -1) return state
  const playlist = state.playlists[index]!
  const next = f(playlist)
  if (next === playlist) return state
  const playlists = state.playlists.slice()
  playlists[index] = next
  return cloneState(state, { playlists })
}

const setOwnEpisodeState = (
  target: Record<string, EpisodeState>,
  episodeId: string,
  value: EpisodeState
): void => {
  if (episodeId === "__proto__") {
    Object.defineProperty(target, episodeId, {
      value,
      enumerable: true,
      writable: true,
      configurable: true
    })
  } else {
    target[episodeId] = value
  }
}

/** Sets an Episode's state, dropping the record when it is back to the default. */
const setEpisodeState = (
  episodeStates: Record<string, EpisodeState>,
  episodeId: EpisodeId,
  patch: { readonly played?: Played | null; readonly starred?: boolean },
  draft?: EpisodeStatesDraft
): Record<string, EpisodeState> => {
  const current = Object.hasOwn(episodeStates, episodeId) ? episodeStates[episodeId] : undefined
  const played = patch.played === undefined ? (current?.played ?? null) : patch.played
  const starred = patch.starred ?? current?.starred ?? false
  if (played === null && !starred) {
    if (current === undefined) return episodeStates
    if (draft !== undefined) {
      draft.episodeStates ??= { ...episodeStates }
      delete draft.episodeStates[episodeId]
      return draft.episodeStates
    }
    const next = { ...episodeStates }
    delete next[episodeId]
    return next
  }
  const value = makeEpisodeState({ episodeId, played, starred })
  if (draft !== undefined) {
    draft.episodeStates ??= { ...episodeStates }
    setOwnEpisodeState(draft.episodeStates, episodeId, value)
    return draft.episodeStates
  }
  return { ...episodeStates, [episodeId]: value }
}

const replace = cloneState

/**
 * Applies one change. A change whose target no longer exists, or that would break
 * an invariant (renaming or deleting the Default Playlist), leaves the state as it is.
 */
export const apply = (state: State, change: Change, context: Context): State =>
  purgeTrash(applyChange(state, change, context), context.at)

const applyChange = (
  state: State,
  change: Change,
  context: Context,
  draft?: EpisodeStatesDraft
): State => {
  switch (change._tag) {
    // Each edit that changes the Playlist goes on its Listening Timeline too.
    case "AddEntry":
      return withPlaylist(state, change.playlistId, (p) =>
        edited(
          p,
          PlaylistRules.addEntry(p, change.episodeId, change.placement, context.at),
          "added",
          change.episodeId,
          context.at
        )
      )
    case "MoveEntry":
      return withPlaylist(state, change.playlistId, (p) =>
        edited(
          p,
          PlaylistRules.moveEntry(p, change.episodeId, change.after),
          "moved",
          change.episodeId,
          context.at
        )
      )
    case "RemoveEntry":
      return withPlaylist(state, change.playlistId, (p) =>
        edited(
          p,
          PlaylistRules.removeEntry(p, change.episodeId),
          "removed",
          change.episodeId,
          context.at
        )
      )
    case "SetCursor":
      return withPlaylist(state, change.playlistId, (p) =>
        PlaylistRules.setCursor(p, change.episodeId)
      )
    case "CreatePlaylist":
      if (findPlaylist(state, change.playlistId) !== undefined) return state
      return replace(state, {
        playlists: [
          ...state.playlists,
          makePlaylist({
            id: change.playlistId,
            name: change.name,
            isDefault: false,
            clearOnPlayed: change.clearOnPlayed,
            entries: [],
            cursor: null,
            history: [],
            timeline: []
          })
        ]
      })
    case "RenamePlaylist":
      return withPlaylist(state, change.playlistId, (p) =>
        p.isDefault ? p : clonePlaylist(p, { name: change.name })
      )
    case "SetClearOnPlayed":
      return withPlaylist(state, change.playlistId, (p) =>
        clonePlaylist(p, { clearOnPlayed: change.clearOnPlayed })
      )
    case "DeletePlaylist": {
      const playlist = findPlaylist(state, change.playlistId)
      if (playlist === undefined || playlist.isDefault) return state
      return replace(state, {
        playlists: state.playlists.filter((p) => p.id !== change.playlistId),
        activePlaylistId:
          state.activePlaylistId === change.playlistId ? DefaultPlaylistId : state.activePlaylistId,
        trash: [
          ...trashOf(state).filter((t) => t.playlist.id !== change.playlistId),
          makeTrashedPlaylist({ playlist, deletedAt: context.at })
        ]
      })
    }
    case "RestorePlaylist": {
      const trashed = trashOf(state).find((t) => t.playlist.id === change.playlistId)
      const expired =
        trashed === undefined || trashed.deletedAt < context.at - trashDaysOf(state) * day
      if (expired || findPlaylist(state, change.playlistId) !== undefined) return state
      return replace(state, {
        playlists: [...state.playlists, trashed.playlist],
        trash: trashOf(state).filter((t) => t !== trashed)
      })
    }
    case "PurgePlaylist":
      return trashOf(state).some((t) => t.playlist.id === change.playlistId)
        ? replace(state, {
            trash: trashOf(state).filter((t) => t.playlist.id !== change.playlistId)
          })
        : state
    case "SetTrashDays":
      return replace(state, { trashDays: change.days })
    case "SetFeedRefreshInterval":
      return replace(state, { feedRefreshMinutes: change.minutes })
    case "SetActivePlaylist":
      if (findPlaylist(state, change.playlistId) === undefined) return state
      return replace(state, { activePlaylistId: change.playlistId })
    case "SetStar": {
      const episodeStates = setEpisodeState(
        state.episodeStates,
        change.episodeId,
        { starred: change.starred },
        draft
      )
      return episodeStates === state.episodeStates && !draft?.episodeStates
        ? state
        : replace(state, { episodeStates })
    }
    case "FinishEntry":
    case "MarkPlayed": {
      const source =
        change._tag === "FinishEntry"
          ? { _tag: "Playback" as const, playlistId: change.playlistId }
          : change.source
      const played = makePlayed({ at: context.at, source })
      const episodeStates = setEpisodeState(
        state.episodeStates,
        change.episodeId,
        { played },
        draft
      )
      let playlists: ReadonlyArray<Playlist> = state.playlists
      let copiedPlaylists: Array<Playlist> | null = null
      for (let i = 0; i < state.playlists.length; i++) {
        const p = state.playlists[i]!
        const nextBase = PlayedRules.onPlayed(
          p,
          change.episodeId,
          source._tag === "Playback" && source.playlistId === p.id,
          context.at,
          change._tag === "FinishEntry"
        )
        // Marked Played by hand, while it was one of this Playlist's Entries.
        const byHand =
          source._tag === "User" &&
          (nextBase !== p || p.entries.some((e) => e.episodeId === change.episodeId))
        const next = byHand
          ? TimelineRules.recordEdit(nextBase, "markedPlayed", change.episodeId, context.at)
          : nextBase
        if (next !== p) {
          copiedPlaylists ??= state.playlists.slice()
          copiedPlaylists[i] = next
        }
      }
      if (copiedPlaylists !== null) playlists = copiedPlaylists
      return replace(state, { episodeStates, playlists })
    }
    case "MarkUnplayed": {
      const episodeStates = setEpisodeState(
        state.episodeStates,
        change.episodeId,
        { played: null },
        draft
      )
      return episodeStates === state.episodeStates && !draft?.episodeStates
        ? state
        : replace(state, { episodeStates })
    }
    case "SaveView":
      return replace(state, {
        views: state.views.some((v) => v.id === change.view.id)
          ? state.views.map((v) => (v.id === change.view.id ? change.view : v))
          : [...state.views, change.view]
      })
    case "DeleteView":
      return replace(state, { views: state.views.filter((v) => v.id !== change.viewId) })
    case "SetDownloadRule": {
      const same = (r: DownloadRule) =>
        r.subscriptionId === change.rule.subscriptionId && r.deviceId === change.rule.deviceId
      const previous = state.downloadRules.find(same)
      // The operation time belongs to the activation, not to cap edits or sync arrival.
      // Ignore any supplied since: callers cannot carry an old activation through Stream.
      const since =
        change.rule.mode === "allNew"
          ? previous?.mode === "allNew"
            ? previous.since
            : context.at
          : undefined
      const { since: _ignored, ...rule } = change.rule
      return replace(state, {
        downloadRules: [
          ...state.downloadRules.filter((r) => !same(r)),
          makeDownloadRule({ ...rule, ...(since === undefined ? {} : { since }) })
        ]
      })
    }
    case "SetAudioSettings":
      return replace(state, {
        audioSettings: AudioSettings.update(
          state.audioSettings,
          change.subscriptionId,
          change.settings
        )
      })
    case "SetPlayChoices": {
      const playChoices = PlayChoices.update(state.playChoices, change.choices, change.ifUnset)
      return playChoices === undefined ? state : replace(state, { playChoices })
    }
    case "SetPlaybackSettings":
      return replace(state, { playbackSettings: change.settings })
    case "RecordListening":
      return change.amounts.length === 0
        ? state
        : replace(state, { listeningLog: Listening.add(state.listeningLog ?? {}, change.amounts) })
    case "ReportPosition":
      return withPlaylist(
        change.listening?.length
          ? replace(state, {
              listeningLog: Listening.add(state.listeningLog ?? {}, change.listening)
            })
          : state,
        change.playlistId,
        (p) => {
          const entryIndex = p.entries.findIndex((e) => e.episodeId === change.episodeId)
          // The latest listen wins: a report older than what we have is stale (ADR 0003).
          if (entryIndex === -1) return p
          const entry = p.entries[entryIndex]!
          const recorded = TimelineRules.record(
            p,
            change.episodeId,
            change.position,
            change.listenedAt
          )
          if (change.listenedAt < entry.positionAt) return recorded
          const entries = recorded.entries.slice()
          entries[entryIndex] = cloneEntry(entry, {
            position: change.position,
            positionAt: change.listenedAt
          })
          return clonePlaylist(recorded, { entries })
        }
      )
    case "Rewind":
      return rewind(state, change.playlistId, change.to, context.at, draft)
    // Both need the Library catalogue (which Episodes a Subscription has, and the
    // Subscription record itself), so the server applies them to its own tables.
    case "MarkSubscriptionPlayed":
    case "SetSubscriptionOverrides":
      return state
  }
}

/**
 * Rewind a Playlist to a moment on its Listening Timeline (ADR 0006). Undoes only what
 * this Playlist's playback did since then: Episodes it finished become unplayed again
 * and, if Clear on Played removed them, return in the order they finished, just before
 * the current Entry. The Cursor and Position go back to the moment. Deliberate edits
 * (adds, reorders, Episodes marked Played by hand) are kept.
 */
const rewind = (
  state: State,
  playlistId: PlaylistId,
  to: EpochMillis,
  at: EpochMillis,
  outerDraft?: EpisodeStatesDraft
): State => {
  const playlistIndex = state.playlists.findIndex((p) => p.id === playlistId)
  const playlist = playlistIndex === -1 ? undefined : state.playlists[playlistIndex]
  const point = playlist === undefined ? undefined : TimelineRules.pointAt(playlist, to)
  if (playlist === undefined || point === undefined) return state

  const finished = playlist.history.filter((h) => h.finishedAt > to).reverse()
  const draft: EpisodeStatesDraft = outerDraft ?? { episodeStates: null }
  let episodeStates = state.episodeStates
  for (const { episodeId } of finished) {
    const played = Object.hasOwn(episodeStates, episodeId)
      ? episodeStates[episodeId]?.played
      : undefined
    const byThisPlayback =
      played?.source._tag === "Playback" && played.source.playlistId === playlistId
    if (played && byThisPlayback && played.at > to) {
      episodeStates = setEpisodeState(episodeStates, episodeId, { played: null }, draft)
    }
  }

  // Entries come back where they were: before the Entry that followed them when they
  // finished, newest first so earlier ones line up in front; otherwise before the Cursor.
  const entries = playlist.entries.slice()
  const present = new Set<string>(entries.map((e) => e.episodeId))
  const restore = (episodeId: EpisodeId, followedBy: EpisodeId | null | undefined) => {
    if (present.has(episodeId)) return
    const anchor =
      followedBy != null && present.has(followedBy)
        ? entries.findIndex((e) => e.episodeId === followedBy)
        : playlist.cursor !== null && present.has(playlist.cursor)
          ? entries.findIndex((e) => e.episodeId === playlist.cursor)
          : entries.length
    entries.splice(anchor, 0, makeEntry({ episodeId, position: Seconds.make(0), positionAt: at }))
    present.add(episodeId)
  }
  for (let i = finished.length - 1; i >= 0; i--) {
    const h = finished[i]!
    restore(h.episodeId, h.followedBy)
  }
  restore(point.episodeId, undefined)

  // Single O(T) pass over the oldest-first timeline to find both moved episodes and
  // each episode's last position at or before `to` (avoiding O(E×T) findLast scans).
  const movedSince = new Set<string>()
  const earlierPosition = new Map<string, Seconds>()
  for (let i = 0; i < playlist.timeline.length; i++) {
    const t = playlist.timeline[i]!
    if (t.at > to) {
      movedSince.add(t.episodeId)
    } else {
      earlierPosition.set(t.episodeId, t.position)
    }
  }

  const nextEntries = entries.map((e) => {
    if (e.episodeId === point.episodeId) {
      return cloneEntry(e, { position: point.position, positionAt: at })
    }
    if (!movedSince.has(e.episodeId)) return e
    return cloneEntry(e, {
      position: earlierPosition.get(e.episodeId) ?? Seconds.make(0),
      positionAt: at
    })
  })

  const playlists = state.playlists.slice()
  playlists[playlistIndex] = clonePlaylist(playlist, {
    entries: nextEntries,
    cursor: point.episodeId,
    history: playlist.history.filter((h) => h.finishedAt <= to)
  })

  return replace(state, { episodeStates, playlists })
}

/** The result of replaying operations: the new state and every operation id applied so far. */
export interface Replayed {
  readonly state: State
  readonly applied: ReadonlySet<string>
}

/**
 * Replays operations in order, skipping any whose id was already applied, so the same
 * operation delivered twice (a retry after a dropped connection) takes effect once.
 * Each change uses its own recording time. Optimistic edits can be replayed before
 * the Device has allocated their sequence numbers.
 */
export const applyOperations = (
  state: State,
  operations: Iterable<Pick<Operation, "id" | "change" | "recordedAt">>,
  applied: ReadonlySet<string> = new Set()
): Replayed => {
  const seen = new Set(applied)
  const draft: EpisodeStatesDraft = { episodeStates: null }
  let current = state
  for (const operation of operations) {
    if (seen.has(operation.id)) continue
    current = purgeTrash(
      applyChange(current, operation.change, { at: operation.recordedAt }, draft),
      operation.recordedAt
    )
    seen.add(operation.id)
  }
  return { state: current, applied: seen }
}
