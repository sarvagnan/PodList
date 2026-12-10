import { Toast } from "@base-ui/react/toast"
import { RegistryContext } from "@effect/atom-react"
import { Operation, PlaybackSettings, State, Units } from "@podlist/domain"
import { Schema } from "effect"
import { AsyncResult, AtomRegistry } from "effect/reactivity"
import { act, type ComponentProps, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import type { EpisodeSummary } from "../../app/data.ts"
import type { NowPlaying } from "../../playback/Playback.ts"

const {
  stateAtom,
  nowPlayingAtom,
  syncStatusAtom,
  entryEpisodesAtom,
  backgroundSyncAtom,
  flushPlaybackAtom,
  playbackAtom,
  recordAtom,
  downloadsAtom,
  downloadAtom,
  retrySyncAtom,
  episodeDetailAtom,
  contextualEpisodesAtom,
  nextLastTargetAtom,
  undoAtom,
  undoStackAtom,
  redoStackAtom,
  episodeActionAtom,
  moveUpcomingEntryAtom,
  addDroppedEpisodesAtom,
  shellRenderSpy,
  sidebarRenderSpy,
  playlistRenderSpy
} = await vi.hoisted(async () => {
  const { Effect } = await import("effect")
  const { AsyncResult, Atom } = await import("effect/reactivity")
  return {
    stateAtom: Atom.make<AsyncResult.AsyncResult<State.State>>(AsyncResult.initial()),
    nowPlayingAtom: Atom.make<AsyncResult.AsyncResult<NowPlaying | null>>(AsyncResult.initial()),
    syncStatusAtom: Atom.make<
      AsyncResult.AsyncResult<{
        pending: number
        lastSyncedAt: number | null
        error: string | null
        ready: boolean
        writable: boolean
      }>
    >(AsyncResult.initial()),
    entryEpisodesAtom: Atom.make<AsyncResult.AsyncResult<Map<string, EpisodeSummary>>>(
      AsyncResult.initial()
    ),
    backgroundSyncAtom: Atom.make(null),
    flushPlaybackAtom: Atom.fn(() => Effect.void),
    playbackAtom: Atom.fn(() => Effect.void),
    recordAtom: Atom.fn(() => Effect.void),
    downloadsAtom: Atom.make(AsyncResult.success(new Map())),
    downloadAtom: Atom.fn(() => Effect.void),
    retrySyncAtom: Atom.fn(() => Effect.void),
    episodeDetailAtom: () => Atom.make(AsyncResult.initial()),
    contextualEpisodesAtom: () => Atom.make(AsyncResult.success(new Set<string>())),
    nextLastTargetAtom: Atom.make(null),
    undoAtom: Atom.fn(() => Effect.succeed([])),
    undoStackAtom: Atom.make([]),
    redoStackAtom: Atom.make([]),
    episodeActionAtom: Atom.fn(() => Effect.succeed({ message: "", undo: [] })),
    moveUpcomingEntryAtom: Atom.fn(() => Effect.succeed(null)),
    addDroppedEpisodesAtom: Atom.fn(() => Effect.succeed({ message: "", undo: [] })),
    shellRenderSpy: vi.fn(),
    sidebarRenderSpy: vi.fn(),
    playlistRenderSpy: vi.fn()
  }
})

vi.mock("#client", () => ({ localClient: false }))
vi.mock("../../app/runtime.ts", () => ({
  stateAtom,
  nowPlayingAtom,
  syncStatusAtom,
  backgroundSyncAtom,
  flushPlaybackAtom,
  playbackAtom,
  recordAtom,
  downloadsAtom,
  downloadAtom,
  retrySyncAtom
}))
vi.mock("../../app/data.ts", () => ({
  entryEpisodesAtom,
  episodeDetailAtom,
  contextualEpisodesAtom
}))
vi.mock("../../app/episodeActions.ts", () => ({
  nextLastTargetAtom,
  undoAtom,
  undoStackAtom,
  redoStackAtom,
  episodeActionAtom,
  moveUpcomingEntryAtom,
  addDroppedEpisodesAtom
}))
vi.mock("../../app/journal.ts", () => ({ useReplayJournal: () => {} }))
vi.mock("../../lib/backLayers.ts", () => ({ useBackLayers: () => {} }))
vi.mock("../../lib/scrollMemory.ts", () => ({ useScrollMemory: () => {} }))
vi.mock("../../lib/useWide.ts", () => ({ useMinWidth: () => true }))
vi.mock("../../lib/rowGrid.ts", async (importOriginal) => {
  const original = await importOriginal<typeof import("../../lib/rowGrid.ts")>()
  return {
    ...original,
    useRowGrid: (...args: Parameters<typeof original.useRowGrid>) => {
      playlistRenderSpy()
      return original.useRowGrid(...args)
    }
  }
})
vi.mock("../shell/DesktopPanes.tsx", () => ({
  desktopBuild: false,
  DesktopPanes: ({ children }: { children: unknown }) => children,
  DesktopPaneToolbar: () => null,
  DesktopSidebar: ({ children }: { children: unknown }) => children,
  useDesktopPanes: () => {
    shellRenderSpy()
    return null
  }
}))
vi.mock("../views/useViewActions.ts", () => ({
  useViewActions: () => {
    sidebarRenderSpy()
    return { create: () => Promise.resolve() }
  }
}))
vi.mock("../episodes/EpisodeDetail.tsx", () => ({ EpisodeDetail: () => null }))
vi.mock("../episodes/DesktopEpisodeInspector.tsx", () => ({ DesktopEpisodeInspector: () => null }))
vi.mock("../episodes/AddToPlaylist.tsx", () => ({ AddToPlaylist: () => null }))
vi.mock("../player/NowPlayingDrawer.tsx", () => ({ NowPlayingDrawer: () => null }))
vi.mock("../playlists/PlaylistHistory.tsx", () => ({
  PlaylistHistory: () => null,
  PlaylistTimeline: () => null
}))
vi.mock("../lists/SortableRow.tsx", () => ({
  SortableRow: ({
    children
  }: {
    children: (sortable: {
      ref: () => void
      style: Record<string, never>
      dragging: boolean
      handle: Record<string, never>
    }) => ReturnType<typeof createElement>
  }) => children({ ref: () => {}, style: {}, dragging: false, handle: {} })
}))
vi.mock("../lists/VirtualSortableList.tsx", () => ({
  VirtualSortableList: ({
    ids,
    children
  }: {
    ids: ReadonlyArray<string>
    children: (id: string, index: number) => ReturnType<typeof createElement>
  }) => createElement("div", null, ...ids.map((id, index) => children(id, index)))
}))
vi.mock("../feedback/Toasts.tsx", () => ({ Toasts: () => null }))
vi.mock("../feedback/UndoShortcut.tsx", () => ({ UndoShortcut: () => null }))
vi.mock("../shell/VersionNotice.tsx", () => ({ VersionNotice: () => null }))
vi.mock("../shell/FirstRun.tsx", () => ({ FirstRun: () => null, showGettingStarted: () => {} }))
vi.mock("../shell/SyncIndicator.tsx", () => ({ SyncIndicator: () => null }))

let outletComponent: (() => ReturnType<typeof createElement>) | null = null

vi.mock("@tanstack/react-router", () => {
  const navigate = vi.fn(() => Promise.resolve())
  const router = {
    navigate,
    subscribe: () => () => {},
    state: { location: { pathname: "/playlists/default", state: {} } },
    options: {}
  }
  return {
    createFileRoute: () => (options: { component: () => ReturnType<typeof createElement> }) => ({
      options,
      useParams: () => ({ playlistId: "default" }),
      useSearch: () => ({}),
      useNavigate: () => navigate
    }),
    Link: ({
      children,
      to,
      params,
      search: _search,
      activeOptions: _activeOptions,
      ...props
    }: ComponentProps<"a"> & {
      to: string
      params?: Record<string, string>
      search?: unknown
      activeOptions?: unknown
    }) => {
      let href = to
      if (params) {
        for (const [k, v] of Object.entries(params)) href = href.replace(`$${k}`, v)
      }
      return createElement("a", { ...props, href }, children)
    },
    Outlet: () => (outletComponent ? createElement(outletComponent) : null),
    useRouter: () => router,
    useNavigate: () => navigate,
    useRouterState: ({
      select
    }: {
      select: (r: { location: { pathname: string; state: { __TSR_key?: string } } }) => unknown
    }) => select({ location: { pathname: "/playlists/default", state: {} } })
  }
})

import { sidebarStateAtom } from "../../app/hooks.ts"
import { Route as PlaylistRoute } from "../../routes/playlists/$playlistId.tsx"
import { AppShell } from "./AppShell.tsx"

const decodeChange = Schema.decodeUnknownSync(Operation.Change)
const makeState = () => {
  let state = State.initial(
    new PlaybackSettings.PlaybackSettings({
      speed: 1,
      skipIntro: Units.Seconds.make(0),
      skipOutro: Units.Seconds.make(0),
      volumeBoost: false
    })
  )
  const at = Units.EpochMillis.make(1)
  state = State.apply(
    state,
    decodeChange({ _tag: "AddEntry", playlistId: "default", episodeId: "ep-1", placement: "last" }),
    { at }
  )
  state = State.apply(
    state,
    decodeChange({ _tag: "AddEntry", playlistId: "default", episodeId: "ep-2", placement: "last" }),
    { at }
  )
  state = State.apply(
    state,
    decodeChange({ _tag: "SetCursor", playlistId: "default", episodeId: "ep-1" }),
    { at }
  )
  return state
}

const makeNow = (position: number): NowPlaying => ({
  playlistId: "default",
  episodeId: "ep-1",
  title: "Episode One",
  podcast: "Test Podcast",
  artworkUrl: null,
  playing: true,
  position,
  duration: 600,
  error: null,
  note: null,
  chapters: [],
  speed: 1,
  sleep: null
})

let root: Root
let host: HTMLDivElement
let registry: ReturnType<typeof AtomRegistry.make>

beforeEach(async () => {
  outletComponent = PlaylistRoute.options.component as () => ReturnType<typeof createElement>
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
  registry = AtomRegistry.make()
  registry.set(stateAtom, AsyncResult.success(makeState()))
  registry.set(
    syncStatusAtom,
    AsyncResult.success({
      pending: 0,
      lastSyncedAt: Date.now(),
      error: null,
      ready: true,
      writable: true
    })
  )
  registry.set(
    entryEpisodesAtom,
    AsyncResult.success(
      new Map<string, EpisodeSummary>([
        [
          "ep-1",
          {
            id: "ep-1",
            title: "Episode One",
            podcast: "Test Podcast",
            duration: 600,
            artworkUrl: null
          }
        ],
        [
          "ep-2",
          {
            id: "ep-2",
            title: "Episode Two",
            podcast: "Test Podcast",
            duration: 900,
            artworkUrl: null
          }
        ]
      ])
    )
  )
  registry.set(nowPlayingAtom, AsyncResult.success(makeNow(10)))
  await act(async () => {
    root.render(
      createElement(
        RegistryContext.Provider,
        { value: registry },
        createElement(Toast.Provider, null, createElement(AppShell))
      )
    )
  })
})

afterEach(async () => {
  await act(async () => root.unmount())
  registry.dispose()
  host.remove()
})

describe("playback-tick render isolation", () => {
  it("causes 0 Shell, Sidebar, and PlaylistDetail re-renders across 250ms position ticks", async () => {
    // Sanity-check initial render populated both the player bar and playlist rows.
    expect(host.querySelector('[aria-label="Now playing"]')).not.toBeNull()
    expect(host.textContent).toContain("9:50 left")

    shellRenderSpy.mockClear()
    sidebarRenderSpy.mockClear()
    playlistRenderSpy.mockClear()

    // Simulate 12 consecutive 250ms playback position ticks (+3 seconds).
    for (let tick = 1; tick <= 12; tick++) {
      await act(async () => {
        registry.set(nowPlayingAtom, AsyncResult.success(makeNow(10 + tick * 0.25)))
      })
    }

    // Live UI leaf components updated to 13s (9:47 left).
    expect(host.textContent).toContain("9:47 left")

    // Zero re-renders for Shell/EditRegion, Sidebar, and PlaylistDetail!
    expect(shellRenderSpy).toHaveBeenCalledTimes(0)
    expect(sidebarRenderSpy).toHaveBeenCalledTimes(0)
    expect(playlistRenderSpy).toHaveBeenCalledTimes(0)
  })

  it("keeps sidebarStateAtom previous projection isolated per AtomRegistry", () => {
    const regA = AtomRegistry.make()
    const regB = AtomRegistry.make()
    try {
      const stateA = makeState()
      const stateB = State.apply(
        makeState(),
        decodeChange({
          _tag: "CreatePlaylist",
          playlistId: "p-b",
          name: "Registry B",
          clearOnPlayed: false
        }),
        { at: Units.EpochMillis.make(2) }
      )
      regA.set(stateAtom, AsyncResult.success(stateA))
      regB.set(stateAtom, AsyncResult.success(stateB))
      const snapA1 = regA.get(sidebarStateAtom)
      const snapB1 = regB.get(sidebarStateAtom)
      expect(snapA1?.playlists).toHaveLength(1)
      expect(snapB1?.playlists).toHaveLength(2)

      // Unrelated edit in regA must preserve snapA1 reference even after regB evaluated sidebarStateAtom.
      const stateA2 = State.apply(
        stateA,
        decodeChange({ _tag: "SetStar", episodeId: "ep-1", starred: true }),
        { at: Units.EpochMillis.make(3) }
      )
      regA.set(stateAtom, AsyncResult.success(stateA2))
      expect(regA.get(sidebarStateAtom)).toBe(snapA1)
    } finally {
      regA.dispose()
      regB.dispose()
    }
  })
})
