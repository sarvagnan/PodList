import { Operation, type Playlist } from "@podlist/domain"
import { Schema } from "effect"
import { AsyncResult } from "effect/reactivity"
import { act, createElement, type ReactNode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"

const harness = vi.hoisted(() => ({
  canEdit: true,
  activePlaylistId: "p1",
  playing: null as {
    readonly playlistId: string
    readonly episodeId: string
    readonly playing: boolean
  } | null,
  target: null as Playlist.Playlist | null,
  episodes: new Map<
    string,
    {
      readonly title: string
      readonly podcast: string
      readonly duration: number | null
      readonly artworkUrl: string | null
    }
  >(),
  playbackCalls: [] as Array<unknown>,
  recordCalls: [] as Array<unknown>,
  moveUpcomingCalls: [] as Array<unknown>,
  moveUpcomingResult: null as {
    readonly undo: ReadonlyArray<unknown>
    readonly redo: unknown
  } | null,
  confirmCalls: [] as Array<{ readonly step: unknown; readonly options: unknown }>,
  episodeActionCalls: [] as Array<unknown>,
  lastSortableProps: null as {
    readonly ids: ReadonlyArray<string>
    readonly onMove: (id: string, after: string | null) => void
  } | null,
  sortableRowDisabled: new Map<string, boolean>()
}))

vi.mock("@effect/atom-react", () => ({
  useAtomValue: () => AsyncResult.success(harness.episodes),
  useAtomSet: (atom: unknown) => {
    if (atom === "playback") return (msg: unknown) => harness.playbackCalls.push(msg)
    if (atom === "record") return (change: unknown) => harness.recordCalls.push(change)
    if (atom === "moveUpcoming")
      return async (input: unknown) => {
        harness.moveUpcomingCalls.push(input)
        return harness.moveUpcomingResult
      }
    return () => {}
  }
}))

vi.mock("@tanstack/react-router", () => ({
  Link: ({
    children,
    onClick,
    className,
    ...rest
  }: {
    readonly children: ReactNode
    readonly onClick?: (event: MouseEvent) => void
    readonly className?: string
  }) =>
    createElement(
      "a",
      {
        href: "#episode",
        className,
        onClick,
        ...(rest as Record<string, unknown>)
      },
      children
    )
}))

vi.mock("../../app/data.ts", () => ({ entryEpisodesAtom: "entryEpisodes" }))
vi.mock("../../app/episodeActions.ts", () => ({ moveUpcomingEntryAtom: "moveUpcoming" }))
vi.mock("../../app/runtime.ts", () => ({ playbackAtom: "playback", recordAtom: "record" }))
vi.mock("../../app/hooks.ts", () => ({
  useAppState: () => ({ activePlaylistId: harness.activePlaylistId }),
  useNextLastTarget: () => harness.target ?? undefined,
  useCanEdit: () => harness.canEdit,
  useNowPlayingValue: (select: (now: typeof harness.playing) => unknown) => select(harness.playing)
}))
vi.mock("../feedback/Tip.tsx", () => ({
  Tip: ({ children }: { readonly children: ReactNode }) => children
}))
vi.mock("../feedback/useConfirm.ts", () => ({
  useConfirm: () => (step: unknown, _again: unknown, _focus?: unknown, options?: unknown) => {
    harness.confirmCalls.push({ step, options })
  }
}))
vi.mock("./useEpisodeActions.ts", () => ({
  useEpisodeActions: () => async (action: unknown) => {
    harness.episodeActionCalls.push(action)
  }
}))
vi.mock("../lists/SortableRow.tsx", () => ({
  SortableList: ({
    ids,
    onMove,
    children
  }: {
    readonly ids: ReadonlyArray<string>
    readonly onMove: (id: string, after: string | null) => void
    readonly children: ReactNode
  }) => {
    harness.lastSortableProps = { ids, onMove }
    return children
  },
  SortableRow: ({
    id,
    disabled = false,
    children
  }: {
    readonly id: string
    readonly disabled?: boolean
    readonly children: (sortable: {
      readonly ref: (node: HTMLElement | null) => void
      readonly style: Record<string, never>
      readonly dragging: boolean
      readonly handle: Record<string, never>
    }) => ReactNode
  }) => {
    harness.sortableRowDisabled.set(id, disabled)
    return children({ ref: () => {}, style: {}, dragging: false, handle: {} })
  }
}))

import { TargetPanel } from "./TargetPanel.tsx"

const makePlaylist = (
  cursor: string | null,
  episodeIds: ReadonlyArray<string>
): Playlist.Playlist =>
  ({
    id: "p1",
    name: "Queue",
    cursor,
    clearOnPlayed: false,
    entries: episodeIds.map((episodeId) => ({ episodeId, position: 0 }))
  }) as unknown as Playlist.Playlist

let root: Root
let host: HTMLDivElement
let opened: Array<string>

const render = () =>
  act(async () => {
    root.render(createElement(TargetPanel, { onOpen: (id) => opened.push(id) }))
  })

beforeEach(() => {
  harness.canEdit = true
  harness.activePlaylistId = "p1"
  harness.playing = null
  harness.target = makePlaylist("e1", ["e1", "e2", "e3"])
  harness.episodes = new Map([
    ["e1", { title: "First Episode", podcast: "Show A", duration: 1200, artworkUrl: null }],
    ["e2", { title: "Second Episode", podcast: "Show B", duration: 900, artworkUrl: null }],
    ["e3", { title: "Third Episode", podcast: "Show C", duration: 600, artworkUrl: null }]
  ])
  harness.playbackCalls = []
  harness.recordCalls = []
  harness.moveUpcomingCalls = []
  harness.moveUpcomingResult = null
  harness.confirmCalls = []
  harness.episodeActionCalls = []
  harness.lastSortableProps = null
  harness.sortableRowDisabled = new Map()
  opened = []
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

it("splits pinned nowEntry and reorderable after entries, plays, opens details, and removes", async () => {
  await render()

  expect(harness.lastSortableProps?.ids).toEqual(["e2", "e3"])
  expect(host.querySelector('button[aria-label="Move First Episode"]')).toBeNull()
  expect(host.querySelector('button[aria-label="Remove First Episode from Queue"]')).toBeNull()
  expect(host.querySelector('button[aria-label="Move Second Episode"]')).not.toBeNull()
  expect(host.querySelector('button[aria-label="Move Third Episode"]')).not.toBeNull()

  // Clicking title opens episode details.
  const link = host.querySelector<HTMLAnchorElement>('a[data-episode-title="e2"]')!
  await act(async () => {
    link.click()
  })
  expect(opened).toEqual(["e2"])

  // Clicking Play dispatches playEntry directly; when already playing, dispatches toggle.
  const playSecond = host.querySelector<HTMLButtonElement>(
    'button[aria-label="Play Second Episode from here"]'
  )!
  await act(async () => {
    playSecond.click()
  })
  expect(harness.playbackCalls).toEqual([{ _tag: "playEntry", playlistId: "p1", episodeId: "e2" }])

  harness.playing = { playlistId: "p1", episodeId: "e2", playing: true }
  await render()
  const pauseSecond = host.querySelector<HTMLButtonElement>(
    'button[aria-label="Pause Second Episode"]'
  )!
  await act(async () => {
    pauseSecond.click()
  })
  expect(harness.playbackCalls).toEqual([
    { _tag: "playEntry", playlistId: "p1", episodeId: "e2" },
    { _tag: "toggle" }
  ])

  // Clicking Remove calls Remove episode action.
  const removeSecond = host.querySelector<HTMLButtonElement>(
    'button[aria-label="Remove Second Episode from Queue"]'
  )!
  await act(async () => {
    removeSecond.click()
  })
  expect(harness.episodeActionCalls).toEqual([
    { _tag: "Remove", episodeId: "e2", playlistId: "p1" }
  ])
})

it("anchors index-0 drops after nowEntry when cursor matches and at null when cursor is null, without showing a toast", async () => {
  await render()
  await act(async () => {
    harness.lastSortableProps?.onMove("e3", null)
  })
  expect(harness.recordCalls).toEqual([
    Schema.decodeUnknownSync(Operation.Change)({
      _tag: "MoveEntry",
      playlistId: "p1",
      episodeId: "e3",
      after: "e1"
    })
  ])
  expect(harness.confirmCalls).toHaveLength(1)
  expect(harness.confirmCalls[0]?.options).toEqual({ toast: false })

  // When cursor is null, all entries are reorderable and index-0 anchors at null.
  harness.recordCalls = []
  harness.confirmCalls = []
  harness.target = makePlaylist(null, ["e1", "e2", "e3"])
  await render()
  expect(harness.lastSortableProps?.ids).toEqual(["e1", "e2", "e3"])
  await act(async () => {
    harness.lastSortableProps?.onMove("e2", null)
  })
  expect(harness.recordCalls).toEqual([
    Schema.decodeUnknownSync(Operation.Change)({
      _tag: "MoveEntry",
      playlistId: "p1",
      episodeId: "e2",
      after: null
    })
  ])
  expect(harness.confirmCalls[0]?.options).toEqual({ toast: false })
})

it("supports keyboard ArrowUp/ArrowDown reorder silently and gates edits on canEdit", async () => {
  const undoMove = Schema.decodeUnknownSync(Operation.Change)({
    _tag: "MoveEntry",
    playlistId: "p1",
    episodeId: "e2",
    after: "e1"
  })
  const redoMove = Schema.decodeUnknownSync(Operation.Change)({
    _tag: "MoveEntry",
    playlistId: "p1",
    episodeId: "e2",
    after: "e3"
  })
  harness.moveUpcomingResult = { undo: [undoMove], redo: redoMove }

  await render()
  const handle = host.querySelector<HTMLButtonElement>('button[aria-label="Move Second Episode"]')!
  await act(async () => {
    handle.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }))
  })
  expect(harness.moveUpcomingCalls).toEqual([
    { playlistId: "p1", episodeId: "e2", currentEpisodeId: "e1", direction: 1 }
  ])
  expect(harness.confirmCalls).toHaveLength(1)
  expect(harness.confirmCalls[0]?.options).toEqual({ toast: false })

  // When canEdit is false, reorder and remove controls are disabled, while Play stays usable.
  harness.canEdit = false
  harness.moveUpcomingCalls = []
  await render()
  expect(harness.sortableRowDisabled.get("e2")).toBe(true)
  expect(
    host.querySelector<HTMLButtonElement>('button[aria-label="Move Second Episode"]')?.disabled
  ).toBe(true)
  expect(
    host.querySelector<HTMLButtonElement>('button[aria-label="Remove Second Episode from Queue"]')
      ?.disabled
  ).toBe(true)
  expect(
    host.querySelector<HTMLButtonElement>('button[aria-label="Play Second Episode from here"]')
      ?.disabled
  ).toBe(false)
})
