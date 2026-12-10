import { Toast } from "@base-ui/react/toast"
import { RegistryContext } from "@effect/atom-react"
import { Operation, PlaybackSettings, State, Units } from "@podlist/domain"
import { Effect, Schema } from "effect"
import { AsyncResult, Atom, AtomRegistry } from "effect/reactivity"
import { act, type ComponentProps, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it, vi } from "vitest"
import type { ViewEpisode } from "../src/app/data.ts"
import { EpisodeList } from "../src/components/episodes/EpisodeList.tsx"
import { listTextMatcher } from "../src/components/shell/ContextualSearch.tsx"
import type { DownloadStatus } from "../src/downloads/DownloadService.ts"
import type { EpisodeAction } from "../src/lib/episodeActions.ts"
import { showNotes } from "../src/lib/showNotes.ts"
import { formatPublished } from "../src/lib/time.ts"

const { stateAtom, downloadsAtom } = await vi.hoisted(async () => {
  const { AsyncResult, Atom } = await import("effect/reactivity")
  return {
    stateAtom: Atom.make<AsyncResult.AsyncResult<State.State>>(AsyncResult.initial()),
    downloadsAtom: Atom.make<AsyncResult.AsyncResult<ReadonlyMap<string, DownloadStatus>>>(
      AsyncResult.success(new Map())
    )
  }
})

vi.mock("#client", () => ({ localClient: true }))
vi.mock("../src/app/runtime.ts", () => ({
  stateAtom,
  downloadsAtom,
  syncStatusAtom: Atom.make(
    AsyncResult.success({
      pending: 0,
      lastSyncedAt: Date.now(),
      error: null,
      ready: true,
      writable: true
    })
  ),
  downloadAtom: Atom.make(null)
}))
vi.mock("../src/app/episodeActions.ts", () => ({
  nextLastTargetAtom: Atom.make(null),
  undoAtom: Atom.fn(() => Effect.succeed([])),
  undoStackAtom: Atom.make([]),
  redoStackAtom: Atom.make([]),
  episodeActionAtom: Atom.fn((action: EpisodeAction, context) =>
    Effect.sync(() => {
      if (action._tag === "Star") {
        const star = Schema.decodeUnknownSync(Operation.Change)({
          _tag: "SetStar",
          episodeId: action.episodeId,
          starred: action.starred
        })
        const state = AsyncResult.getOrThrow(context(stateAtom))
        const next = State.apply(state, star, { at: Units.EpochMillis.make(1) })
        context.set(stateAtom, AsyncResult.success(next))
        return { message: "Starred", undo: [] }
      }
      return { message: "Done", undo: [] }
    })
  )
}))
vi.mock("../src/app/data.ts", () => ({
  episodeDetailAtom: () => Atom.make(null)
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
vi.mock("../src/lib/scrollMemory.ts", () => ({ useScrollMemory: () => {} }))
vi.mock("../src/lib/useWide.ts", () => ({ useMinWidth: () => true }))
vi.mock("../src/components/shell/DesktopPanes.tsx", () => ({ desktopBuild: false }))
vi.mock("../src/components/episodes/AddToPlaylist.tsx", () => ({ AddToPlaylist: () => null }))
vi.mock("../src/lib/time.ts", async (importOriginal) => {
  const time = await importOriginal<typeof import("../src/lib/time.ts")>()
  return { ...time, formatPublished: vi.fn(time.formatPublished) }
})

function buildRealisticShowNotes(seed: number): string {
  const blocks: string[] = []
  blocks.push(
    `<p><strong>Episode ${seed}:</strong> Deep dive into distributed podcast architecture, rendering budgets, and feed parsing &amp; sanitization.</p>`
  )
  blocks.push(`<script>alert("xss-${seed}")</script><style>.evil { display: none }</style>`)
  for (let p = 0; p < 24; p++) {
    blocks.push(
      `<p>Chapter ${p + 1}: In this segment we discuss <a href="https://podcast.example.test/ep/${seed}/chapter-${p}?utm=1&amp;ref=notes" onclick="evil()">topic ${p} notes</a>, ` +
        `benchmarks &mdash; including <em>frame times</em>, <b>layout thrashing</b>, and ` +
        `<a href="javascript:alert(${p})">unsafe script link</a> plus ` +
        `<a href="mailto:hosts+${seed}@podcast.example.test">listener mail</a>.<br />` +
        `Follow-up references and timestamps (00:${String(p * 2).padStart(2, "0")}:15) cover SQLite WAL, virtualized rows, and keyboard accessibility across desktop &amp; mobile browsers.</p>`
    )
  }
  blocks.push(
    `<ul><li>Sponsor one: <a href="https://sponsor.example.test/deal/${seed}">Save 20%</a></li>` +
      `<li>Sponsor two: <a href="https://cloud.example.test/${seed}">Fast storage</a></li>` +
      `<li>Transcripts: <a href="https://transcripts.example.test/${seed}.txt">Full transcript</a></li></ul>` +
      `<iframe src="https://evil.example.test/embed">hidden</iframe>` +
      `<svg><a href="https://evil.example.test/svg">svg link</a></svg>`
  )
  return blocks.join("\n")
}

const initial = State.initial(
  new PlaybackSettings.PlaybackSettings({
    speed: 1,
    skipIntro: Units.Seconds.make(0),
    skipOutro: Units.Seconds.make(0),
    volumeBoost: false
  })
)

const make200Episodes = (): ReadonlyArray<ViewEpisode> =>
  Array.from({ length: 200 }, (_, i) => ({
    id: `ep-${String(i).padStart(3, "0")}`,
    title: `Episode ${i + 1}: Engineering Performance Deep Dive Part ${i % 19}`,
    podcast: `Systems Podcast ${(i % 12) + 1}`,
    published: Date.UTC(2025, 0, 1) + i * 86_400_000,
    duration: 1800 + (i % 40) * 60,
    artworkUrl: `https://cdn.example.test/art-${i % 12}.jpg`,
    starred: i % 10 === 0,
    played: i % 7 === 0
  }))

let root: Root | null = null
let host: HTMLDivElement | null = null
let registry: ReturnType<typeof AtomRegistry.make> | null = null

afterEach(async () => {
  if (root !== null) {
    await act(async () => root?.unmount())
    root = null
  }
  registry?.dispose()
  registry = null
  host?.remove()
  host = null
})

describe("UI performance benchmarks", () => {
  it("benchmarks showNotes cold (50 x ~10KB HTML) and warm cache hit", () => {
    const samples = Array.from({ length: 50 }, (_, i) => buildRealisticShowNotes(i))
    expect(samples[0]!.length).toBeGreaterThan(9_000)

    // Cold parse of 50 distinct ~10KB realistic show notes
    const coldStart = performance.now()
    let totalParagraphs = 0
    for (const html of samples) {
      totalParagraphs += showNotes(html).length
    }
    const coldMs = performance.now() - coldStart
    expect(totalParagraphs).toBeGreaterThan(50 * 20)

    // Warm parse: 10 iterations over the same 50 notes (500 parses)
    const warmStart = performance.now()
    let warmParagraphs = 0
    for (let iter = 0; iter < 10; iter++) {
      for (const html of samples) {
        warmParagraphs += showNotes(html).length
      }
    }
    const warmMs = performance.now() - warmStart
    expect(warmParagraphs).toBe(totalParagraphs * 10)

    console.log(
      "BENCH showNotes:",
      JSON.stringify({
        sampleBytes: samples[0]!.length,
        cold50Ms: Number(coldMs.toFixed(2)),
        coldPerNoteMs: Number((coldMs / 50).toFixed(3)),
        warm500Ms: Number(warmMs.toFixed(2)),
        warmPerNoteMs: Number((warmMs / 500).toFixed(4))
      })
    )
  })

  it("benchmarks EpisodeList (200 rows) initial render and single-row selection/star/play updates", async () => {
    const episodes = make200Episodes()
    const renderFacts = vi.mocked(formatPublished)
    host = document.createElement("div")
    document.body.append(host)
    root = createRoot(host)
    registry = AtomRegistry.make()
    // Seed playlist with an entry so SetCursor exercises a real cursor change below.
    const seededState = State.apply(
      initial,
      Schema.decodeUnknownSync(Operation.Change)({
        _tag: "AddEntry",
        playlistId: "default",
        episodeId: "ep-001",
        placement: "last"
      }),
      { at: Units.EpochMillis.make(1) }
    )
    registry.set(stateAtom, AsyncResult.success(seededState))

    const renderList = (selected?: string) =>
      root!.render(
        createElement(
          RegistryContext.Provider,
          { value: registry! },
          createElement(
            Toast.Provider,
            null,
            createElement(EpisodeList, {
              episodes,
              label: "Bench Episodes",
              ready: true,
              selected,
              checked: new Set<string>(),
              onOpen: () => {},
              setChecked: () => {}
            })
          )
        )
      )

    renderFacts.mockClear()
    const initStart = performance.now()
    await act(async () => renderList(undefined))
    const initMs = performance.now() - initStart
    const initialRowRenders = renderFacts.mock.calls.length
    expect(initialRowRenders).toBeGreaterThan(0)

    // Single-row selection change: undefined -> ep-001
    renderFacts.mockClear()
    const selectStart = performance.now()
    await act(async () => renderList("ep-001"))
    const selectMs = performance.now() - selectStart
    const selectRowRenders = renderFacts.mock.calls.length

    // Move selection: ep-001 -> ep-003 (20 sweeps averaged)
    renderFacts.mockClear()
    const sweepStart = performance.now()
    for (let i = 0; i < 20; i++) {
      await act(async () => renderList(episodes[(i % 8) + 1]!.id))
    }
    const sweepMs = performance.now() - sweepStart
    const sweepRowRenders = renderFacts.mock.calls.length

    // Single-row star toggle via stateAtom
    renderFacts.mockClear()
    const starStart = performance.now()
    const starBtn = host
      .querySelector(`[data-episode-title="ep-002"]`)
      ?.closest("[data-row]")
      ?.querySelector<HTMLButtonElement>('button[aria-label="Star"]')
    expect(starBtn).toBeInstanceOf(HTMLButtonElement)
    await act(async () => starBtn?.click())
    const starMs = performance.now() - starStart
    const starRowRenders = renderFacts.mock.calls.length

    // Playlist cursor update via stateAtom (simulating play/cursor change)
    renderFacts.mockClear()
    const cursorStart = performance.now()
    const setCursor = Schema.decodeUnknownSync(Operation.Change)({
      _tag: "SetCursor",
      playlistId: "default",
      episodeId: "ep-001"
    })
    const curState = AsyncResult.getOrThrow(registry.get(stateAtom))
    const afterCursorState = State.apply(curState, setCursor, { at: Units.EpochMillis.make(2) })
    await act(async () => registry!.set(stateAtom, AsyncResult.success(afterCursorState)))
    const cursorUpdateMs = performance.now() - cursorStart
    const cursorUpdateRowRenders = renderFacts.mock.calls.length

    // Unrelated episode star update via stateAtom
    renderFacts.mockClear()
    const unrelatedStarStart = performance.now()
    const unrelatedStar = Schema.decodeUnknownSync(Operation.Change)({
      _tag: "SetStar",
      episodeId: "ep-unrelated-999",
      starred: true
    })
    const afterUnrelatedStar = State.apply(afterCursorState, unrelatedStar, {
      at: Units.EpochMillis.make(3)
    })
    await act(async () => registry!.set(stateAtom, AsyncResult.success(afterUnrelatedStar)))
    const unrelatedStarMs = performance.now() - unrelatedStarStart
    const unrelatedStarRowRenders = renderFacts.mock.calls.length

    console.log(
      "BENCH EpisodeList:",
      JSON.stringify({
        initialRowRenders,
        initMs: Number(initMs.toFixed(2)),
        selectRowRenders,
        selectMs: Number(selectMs.toFixed(2)),
        sweep20Ms: Number(sweepMs.toFixed(2)),
        sweep20AvgRowRenders: Number((sweepRowRenders / 20).toFixed(2)),
        starRowRenders,
        starMs: Number(starMs.toFixed(2)),
        cursorUpdateRowRenders,
        cursorUpdateMs: Number(cursorUpdateMs.toFixed(2)),
        unrelatedStarRowRenders,
        unrelatedStarMs: Number(unrelatedStarMs.toFixed(2))
      })
    )
  })

  it("benchmarks contextual search listTextMatcher filtering 1,000 items across 10 keystrokes", () => {
    const items = Array.from({ length: 1000 }, (_, i) => ({
      title: `Episode ${i}: Distributed Systems & Café Architecture Review`,
      author: `Host Naïve ${i % 25}`,
      feedUrl: `https://feeds.example.test/podcast-${i % 25}.xml`
    }))
    const queries = [
      "d",
      "di",
      "dis",
      "dist",
      "distr",
      "distri",
      "distrib",
      "distribu",
      "distributed",
      "distributed cafe"
    ]
    const start = performance.now()
    let totalMatches = 0
    for (const q of queries) {
      const match = listTextMatcher(q)
      for (const item of items) {
        if (match([item.title, item.author, item.feedUrl])) totalMatches++
      }
    }
    const elapsedMs = performance.now() - start
    expect(totalMatches).toBeGreaterThan(0)
    console.log(
      "BENCH listTextMatcher:",
      JSON.stringify({
        items: items.length,
        keystrokes: queries.length,
        totalMs: Number(elapsedMs.toFixed(2)),
        perKeystrokeMs: Number((elapsedMs / queries.length).toFixed(2))
      })
    )
  })
})
