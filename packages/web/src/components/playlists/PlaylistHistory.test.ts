import { Playlist } from "@podlist/domain"
import { Schema } from "effect"
import { AsyncResult } from "effect/reactivity"
import { createElement } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, it, vi } from "vitest"
import { PlaylistHistory, PlaylistTimeline } from "./PlaylistHistory.tsx"

vi.mock("@effect/atom-react", () => ({
  useAtomValue: () => AsyncResult.success(new Map([["a", { title: "Episode A" }]])),
  useAtomSet: () => vi.fn()
}))
vi.mock("@tanstack/react-router", () => ({ Link: () => null }))
vi.mock("../../app/data.ts", () => ({ entryEpisodesAtom: null }))
vi.mock("../../app/hooks.ts", () => ({ useAppState: () => ({}) }))
vi.mock("../../app/runtime.ts", () => ({ beforeRewindAtom: null, recordAtom: null }))
vi.mock("../feedback/useConfirm.ts", () => ({ useConfirm: () => vi.fn() }))
vi.mock("../feedback/ConfirmDialog.tsx", () => ({ ConfirmDialog: () => null }))

const local = (day: number, hour = 0, minute = 0) => new Date(2026, 2, day, hour, minute).getTime()
const playlist = Schema.decodeUnknownSync(Playlist.Playlist)({
  id: "default",
  name: "Default",
  isDefault: true,
  clearOnPlayed: false,
  entries: [],
  cursor: null,
  history: [{ episodeId: "a", finishedAt: local(9) }],
  timeline: [
    { episodeId: "a", at: local(7, 13, 5), position: 10 },
    { episodeId: "a", at: local(9, 0, 1), position: 20 },
    { episodeId: "a", at: local(9, 0, 7), position: 30 }
  ]
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

it("uses the local rewind moment for headings, visible clocks and button names", () => {
  vi.setSystemTime(local(9, 12))
  const markup = renderToStaticMarkup(createElement(PlaylistTimeline, { playlist }))
  const older = new Date(local(7)).toLocaleDateString("en-GB", {
    weekday: "short",
    day: "numeric",
    month: "short"
  })
  expect(markup).toContain(">Today</h2>")
  expect(markup).toContain(">Yesterday</h2>")
  expect(markup).toContain(`>${older}</h2>`)
  // Finishing exactly at midnight rewinds to the last millisecond of the prior day.
  for (const time of ["00:01", "23:59", "13:05"]) {
    expect(markup).toContain(`>${time}</span>`)
    expect(markup).toContain(`aria-label="Rewind to here: ${time}, Episode A"`)
  }
  expect(markup).toContain("until 00:07")
})

it("shares the two local formatters across rows and renews them for each render", () => {
  const formatters = vi.spyOn(Intl, "DateTimeFormat")
  const render = () => renderToStaticMarkup(createElement(PlaylistTimeline, { playlist }))
  render()
  expect(formatters).toHaveBeenCalledTimes(2)
  render()
  expect(formatters).toHaveBeenCalledTimes(4)
})

it("groups History by finish time and refreshes local dates on the next render", () => {
  vi.setSystemTime(local(9, 23, 59))
  const render = () => renderToStaticMarkup(createElement(PlaylistHistory, { playlist }))
  const today = render()
  expect(today).toContain('aria-label="Today"')
  expect(today).toContain(">00:00</span>")
  vi.setSystemTime(local(10))
  expect(render()).toContain('aria-label="Yesterday"')
})
