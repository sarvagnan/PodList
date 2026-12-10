import { Toast } from "@base-ui/react/toast"
import { RegistryContext } from "@effect/atom-react"
import { Operation, PlaybackSettings, State, Units } from "@podlist/domain"
import { Effect, Schema } from "effect"
import { AsyncResult, Atom, AtomRegistry } from "effect/reactivity"
import { act, createElement, type ComponentProps } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type { ViewEpisode } from "../../app/data.ts"
import { DownloadStatus } from "../../downloads/DownloadService.ts"
import type { EpisodeAction } from "../../lib/episodeActions.ts"
import { formatPublished } from "../../lib/time.ts"
import { EpisodeList } from "./EpisodeList.tsx"

const { stateAtom, downloadsAtom } = await vi.hoisted(async () => {
  const { AsyncResult, Atom } = await import("effect/reactivity")
  return {
    stateAtom: Atom.make<AsyncResult.AsyncResult<State.State>>(AsyncResult.initial()),
    downloadsAtom: Atom.make<AsyncResult.AsyncResult<ReadonlyMap<string, DownloadStatus>>>(
      AsyncResult.initial()
    )
  }
})

vi.mock("#client", () => ({ localClient: true }))
vi.mock("../../app/runtime.ts", () => ({
  stateAtom,
  downloadsAtom,
  syncStatusAtom: Atom.make(AsyncResult.initial()),
  downloadAtom: Atom.make(null)
}))
vi.mock("../../app/episodeActions.ts", () => ({
  nextLastTargetAtom: Atom.make(null),
  undoAtom: Atom.fn(() => Effect.succeed([])),
  undoStackAtom: Atom.make([]),
  redoStackAtom: Atom.make([]),
  episodeActionAtom: Atom.fn((action: EpisodeAction, context) =>
    Effect.sync(() => {
      if (action._tag !== "Star") throw new Error("Expected a Star action")
      const star = Schema.decodeUnknownSync(Operation.Change)({
        _tag: "SetStar",
        episodeId: action.episodeId,
        starred: action.starred
      })
      const state = AsyncResult.getOrThrow(context(stateAtom))
      const next = State.apply(state, star, { at: Units.EpochMillis.make(1) })
      context.set(stateAtom, AsyncResult.success(next))
      return { message: "Starred", undo: [] }
    })
  )
}))
const prefetchedEpisodes: string[] = []
vi.mock("../../app/data.ts", () => ({
  episodeDetailAtom: (id: string) => {
    prefetchedEpisodes.push(id)
    return Atom.make(null)
  }
}))
vi.mock("@tanstack/react-router", () => {
  const navigate = vi.fn()
  const router = { navigate }
  return {
    Link: ({
      children,
      to,
      params,
      ...props
    }: ComponentProps<"a"> & { to: string; params: { episodeId: string } }) =>
      createElement("a", { ...props, href: to.replace("$episodeId", params.episodeId) }, children),
    useNavigate: () => navigate,
    useRouter: () => router
  }
})
vi.mock("../../lib/scrollMemory.ts", () => ({ useScrollMemory: () => {} }))
vi.mock("../../lib/useWide.ts", () => ({ useMinWidth: () => true }))
vi.mock("../shell/DesktopPanes.tsx", () => ({ desktopBuild: false }))
vi.mock("./AddToPlaylist.tsx", () => ({ AddToPlaylist: () => null }))
vi.mock("../../lib/time.ts", async (importOriginal) => {
  const time = await importOriginal<typeof import("../../lib/time.ts")>()
  // Each real EpisodeRow calls this once every time it renders.
  return { ...time, formatPublished: vi.fn(time.formatPublished) }
})

const initial = State.initial(
  new PlaybackSettings.PlaybackSettings({
    speed: 1,
    skipIntro: Units.Seconds.make(0),
    skipOutro: Units.Seconds.make(0),
    volumeBoost: false
  })
)
const makeEpisode = (title: string, index: number): ViewEpisode => ({
  id: `test-${index}`,
  title,
  podcast: "Test Podcast",
  published: Date.UTC(2025, 0, index + 1),
  duration: null,
  artworkUrl: null,
  starred: false,
  played: false
})
const first = makeEpisode("First", 0)
const second = makeEpisode("Second", 1)
const third = makeEpisode("Third", 2)
const episodes = [first, second, third]
const renderFacts = vi.mocked(formatPublished)
const renderedEpisodes = () => new Set(renderFacts.mock.calls.map(([published]) => published))
let root: Root
let host: HTMLDivElement
let registry: ReturnType<typeof AtomRegistry.make>

const renderList = (items: ReadonlyArray<ViewEpisode>) =>
  root.render(
    createElement(
      RegistryContext.Provider,
      { value: registry },
      createElement(
        Toast.Provider,
        null,
        createElement(EpisodeList, {
          episodes: items,
          label: "Test Episodes",
          ready: true,
          checked: new Set<string>(),
          onOpen: () => {},
          setChecked: () => {}
        })
      )
    )
  )

beforeEach(async () => {
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
  registry = AtomRegistry.make()
  registry.set(stateAtom, AsyncResult.success(initial))
  registry.set(
    downloadsAtom,
    AsyncResult.success(
      new Map([
        [first.id, DownloadStatus.Downloading({ received: 1, total: 10 })],
        [second.id, DownloadStatus.Downloading({ received: 2, total: 10 })]
      ])
    )
  )
  renderFacts.mockClear()
  prefetchedEpisodes.length = 0
  await act(async () => renderList(episodes))
  expect(renderedEpisodes()).toEqual(new Set(episodes.map((episode) => episode.published)))
  renderFacts.mockClear()
})

afterEach(async () => {
  await act(async () => root.unmount())
  registry.dispose()
  host.remove()
})

it("renders only the starred Episode when the Star button confirms the action", async () => {
  const star = host
    .querySelector(`[data-episode-title="${third.id}"]`)
    ?.closest("[data-row]")
    ?.querySelector<HTMLButtonElement>('button[aria-label="Star"]')
  expect(star).toBeInstanceOf(HTMLButtonElement)
  await act(async () => star?.click())
  expect(renderedEpisodes()).toEqual(new Set([third.published]))
  expect(host.querySelectorAll('[aria-label="Starred"]')).toHaveLength(1)

  // An Episode read can also refresh the route with new summaries and callbacks.
  renderFacts.mockClear()
  await act(async () => renderList(episodes.map((episode) => ({ ...episode }))))
  expect(renderedEpisodes().size).toBe(0)
})

it("renders only the Episode whose download progresses", async () => {
  const downloads = new Map(AsyncResult.getOrElse(registry.get(downloadsAtom), () => undefined))
  downloads.set(second.id, DownloadStatus.Downloading({ received: 8, total: 10 }))
  await act(async () => registry.set(downloadsAtom, AsyncResult.success(downloads)))
  expect(renderedEpisodes()).toEqual(new Set([second.published]))
  expect(host.querySelector('[aria-label="Stop download (80%)"]')).not.toBeNull()
})

it("waits 200 ms on pointer hover before prefetching episode detail and cancels on leave", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] })
  try {
    const row = host
      .querySelector(`[data-episode-title="${first.id}"]`)
      ?.closest<HTMLElement>(".episode-row")
    expect(row).toBeInstanceOf(HTMLElement)
    // Brief sweep across the row (< 200 ms) must not prefetch.
    await act(async () => {
      row?.dispatchEvent(new PointerEvent("pointerover", { bubbles: true }))
    })
    await act(async () => vi.advanceTimersByTime(150))
    expect(prefetchedEpisodes).toEqual([])
    await act(async () => {
      row?.dispatchEvent(new PointerEvent("pointerout", { bubbles: true }))
    })
    await act(async () => vi.advanceTimersByTime(100))
    expect(prefetchedEpisodes).toEqual([])

    // Resting for 200 ms prefetches the episode detail once.
    await act(async () => {
      row?.dispatchEvent(new PointerEvent("pointerover", { bubbles: true }))
    })
    await act(async () => vi.advanceTimersByTime(199))
    expect(prefetchedEpisodes).toEqual([])
    await act(async () => vi.advanceTimersByTime(1))
    expect(prefetchedEpisodes).toEqual([first.id])
  } finally {
    vi.useRealTimers()
  }
})
