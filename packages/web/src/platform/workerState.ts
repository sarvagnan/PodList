import { Device, Library, PlaybackSettings, Playlist, State, View } from "@podlist/domain"
import { Effect } from "effect"

const YIELD_BATCH = 4096

const cloneWithProto = <T extends object>(prototype: object, value: T): T =>
  Object.assign(Object.create(prototype) as T, value)

const restoreEntry = (entry: Playlist.Entry): Playlist.Entry => {
  const out = Object.create(Playlist.Entry.prototype) as {
    episodeId: Playlist.Entry["episodeId"]
    position: Playlist.Entry["position"]
    positionAt: Playlist.Entry["positionAt"]
  }
  out.episodeId = entry.episodeId
  out.position = entry.position
  out.positionAt = entry.positionAt
  return out as unknown as Playlist.Entry
}

const restoreHistoryItem = (item: Playlist.HistoryItem): Playlist.HistoryItem => {
  const out = Object.create(Playlist.HistoryItem.prototype) as {
    episodeId: Playlist.HistoryItem["episodeId"]
    finishedAt: Playlist.HistoryItem["finishedAt"]
    followedBy?: Playlist.HistoryItem["followedBy"]
  }
  out.episodeId = item.episodeId
  out.finishedAt = item.finishedAt
  if ("followedBy" in item) out.followedBy = item.followedBy
  return out as unknown as Playlist.HistoryItem
}

const restoreTimelinePoint = (point: Playlist.TimelinePoint): Playlist.TimelinePoint => {
  const out = Object.create(Playlist.TimelinePoint.prototype) as {
    at: Playlist.TimelinePoint["at"]
    episodeId: Playlist.TimelinePoint["episodeId"]
    position: Playlist.TimelinePoint["position"]
  }
  out.at = point.at
  out.episodeId = point.episodeId
  out.position = point.position
  return out as unknown as Playlist.TimelinePoint
}

const restorePlaylistEdit = (edit: Playlist.PlaylistEdit): Playlist.PlaylistEdit => {
  const out = Object.create(Playlist.PlaylistEdit.prototype) as {
    at: Playlist.PlaylistEdit["at"]
    kind: Playlist.PlaylistEdit["kind"]
    episodeId: Playlist.PlaylistEdit["episodeId"]
  }
  out.at = edit.at
  out.kind = edit.kind
  out.episodeId = edit.episodeId
  return out as unknown as Playlist.PlaylistEdit
}

const restorePlaylist = (playlist: Playlist.Playlist): Playlist.Playlist => {
  const entries = new Array<Playlist.Entry>(playlist.entries.length)
  for (let i = 0; i < playlist.entries.length; i++) {
    entries[i] = restoreEntry(playlist.entries[i]!)
  }
  const history = new Array<Playlist.HistoryItem>(playlist.history.length)
  for (let i = 0; i < playlist.history.length; i++) {
    history[i] = restoreHistoryItem(playlist.history[i]!)
  }
  const timeline = new Array<Playlist.TimelinePoint>(playlist.timeline.length)
  for (let i = 0; i < playlist.timeline.length; i++) {
    timeline[i] = restoreTimelinePoint(playlist.timeline[i]!)
  }
  const restored = cloneWithProto(Playlist.Playlist.prototype, playlist)
  ;(restored as { entries: ReadonlyArray<Playlist.Entry> }).entries = entries
  ;(restored as { history: ReadonlyArray<Playlist.HistoryItem> }).history = history
  ;(restored as { timeline: ReadonlyArray<Playlist.TimelinePoint> }).timeline = timeline
  if (playlist.edits !== undefined) {
    const edits = new Array<Playlist.PlaylistEdit>(playlist.edits.length)
    for (let i = 0; i < playlist.edits.length; i++) {
      edits[i] = restorePlaylistEdit(playlist.edits[i]!)
    }
    ;(restored as { edits?: ReadonlyArray<Playlist.PlaylistEdit> }).edits = edits
  }
  return restored
}

const restorePlayed = (played: Library.Played): Library.Played => {
  const out = Object.create(Library.Played.prototype) as {
    at: Library.Played["at"]
    source: Library.Played["source"]
  }
  out.at = played.at
  out.source = played.source
  return out as unknown as Library.Played
}

const restoreEpisodeState = (episode: Library.EpisodeState): Library.EpisodeState => {
  const out = Object.create(Library.EpisodeState.prototype) as {
    episodeId: Library.EpisodeState["episodeId"]
    played: Library.EpisodeState["played"]
    starred: Library.EpisodeState["starred"]
  }
  out.episodeId = episode.episodeId
  out.played = episode.played === null ? null : restorePlayed(episode.played)
  out.starred = episode.starred
  return out as unknown as Library.EpisodeState
}

// The worker validates the snapshot once. Structured clone keeps its fields and
// drops the prototypes that Effect Schema needs for later document encoding.
// Construct prototype-bearing instances directly (avoiding V8 Object.setPrototypeOf deopts
// and per-object Effect.gen allocations), yielding only every 4096 episodeStates.
export const restoreStateClasses = (state: State.State) =>
  Effect.gen(function* () {
    const playbackSettings = cloneWithProto(
      PlaybackSettings.PlaybackSettings.prototype,
      state.playbackSettings
    )
    const playlists = new Array<Playlist.Playlist>(state.playlists.length)
    for (let i = 0; i < state.playlists.length; i++) {
      playlists[i] = restorePlaylist(state.playlists[i]!)
    }
    const views = new Array<View.View>(state.views.length)
    for (let i = 0; i < state.views.length; i++) {
      views[i] = cloneWithProto(View.View.prototype, state.views[i]!)
    }
    const downloadRules = new Array<Device.DownloadRule>(state.downloadRules.length)
    for (let i = 0; i < state.downloadRules.length; i++) {
      downloadRules[i] = cloneWithProto(Device.DownloadRule.prototype, state.downloadRules[i]!)
    }

    let trash: Array<State.TrashedPlaylist> | undefined
    if (state.trash !== undefined) {
      trash = new Array<State.TrashedPlaylist>(state.trash.length)
      for (let i = 0; i < state.trash.length; i++) {
        const trashed = state.trash[i]!
        const restoredTrashed = cloneWithProto(State.TrashedPlaylist.prototype, trashed)
        ;(restoredTrashed as { playlist: Playlist.Playlist }).playlist = restorePlaylist(
          trashed.playlist
        )
        trash[i] = restoredTrashed
      }
    }

    const srcStates = state.episodeStates
    const keys = Object.keys(srcStates)
    const episodeStates: Record<string, Library.EpisodeState> = {}
    for (let i = 0; i < keys.length; i++) {
      const key = keys[i]!
      const restoredState = restoreEpisodeState(srcStates[key]!)
      if (key === "__proto__") {
        Object.defineProperty(episodeStates, key, {
          value: restoredState,
          enumerable: true,
          writable: true,
          configurable: true
        })
      } else {
        episodeStates[key] = restoredState
      }
      if ((i & (YIELD_BATCH - 1)) === YIELD_BATCH - 1) yield* Effect.yieldNow
    }

    const restored = cloneWithProto(State.State.prototype, state)
    ;(restored as { playbackSettings: PlaybackSettings.PlaybackSettings }).playbackSettings =
      playbackSettings
    ;(restored as { playlists: ReadonlyArray<Playlist.Playlist> }).playlists = playlists
    ;(restored as { views: ReadonlyArray<View.View> }).views = views
    ;(restored as { downloadRules: ReadonlyArray<Device.DownloadRule> }).downloadRules =
      downloadRules
    ;(restored as { episodeStates: Record<string, Library.EpisodeState> }).episodeStates =
      episodeStates
    if (trash !== undefined) {
      ;(restored as { trash?: ReadonlyArray<State.TrashedPlaylist> }).trash = trash
    }
    return restored
  })
