import { PlaybackSettings, Playlist, State, Units } from "@podlist/domain"
import { Schema } from "effect"
import { AsyncResult } from "effect/reactivity"
import { act, createElement } from "react"
import { createRoot } from "react-dom/client"
import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, it, vi } from "vitest"
import type { useConfirm } from "../feedback/useConfirm.ts"
import { PlaylistHistory, PlaylistTimeline } from "./PlaylistHistory.tsx"

const { stopElsewhere, record, confirm } = vi.hoisted(() => ({
  stopElsewhere: vi.fn<(id: string) => Promise<State.State | null>>(),
  record: vi.fn(),
  confirm: vi.fn<ReturnType<typeof useConfirm>>()
}))

vi.mock("@effect/atom-react", () => ({
  useAtomValue: () => AsyncResult.success(new Map([["a", { title: "Episode A" }]])),
  useAtomSet: (atom: unknown) => atom
}))
vi.mock("@tanstack/react-router", () => ({ Link: () => null }))
vi.mock("../../app/data.ts", () => ({ entryEpisodesAtom: null }))
vi.mock("../../app/hooks.ts", () => ({ useAppState: () => stateAt(30) }))
vi.mock("../../app/runtime.ts", () => ({ beforeRewindAtom: stopElsewhere, recordAtom: record }))
vi.mock("../feedback/useConfirm.ts", () => ({
  useConfirm: () => confirm,
  useNotice: () => vi.fn()
}))
vi.mock("../feedback/ConfirmDialog.tsx", () => ({
  ConfirmDialog: ({ open, onConfirm }: { open: boolean; onConfirm: () => void }) =>
    open ? createElement("button", { onClick: onConfirm, id: "confirm" }) : null
}))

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

const stateAt = (position: number) => {
  const defaults = new PlaybackSettings.PlaybackSettings({
    speed: 1,
    skipIntro: Units.Seconds.make(0),
    skipOutro: Units.Seconds.make(0),
    volumeBoost: false
  })
  const current = Schema.decodeUnknownSync(Playlist.Playlist)({
    ...playlist,
    cursor: "a",
    entries: [{ episodeId: "a", position, positionAt: local(9, 1) }]
  })
  return State.cloneState(State.initial(defaults), { playlists: [current] })
}

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

it("Redo waits for the other Device again and undoes to its last reported position", async () => {
  stopElsewhere.mockResolvedValueOnce(stateAt(30)).mockResolvedValueOnce(null)
  const host = document.createElement("div")
  const root = createRoot(host)
  try {
    await act(async () => root.render(createElement(PlaylistTimeline, { playlist })))
    await act(async () => host.querySelector("button")!.click())
    await act(async () => host.querySelector<HTMLButtonElement>("#confirm")!.click())
    const [step, redo] = confirm.mock.calls[0]!
    expect(step.undo[0]).toMatchObject({ _tag: "ReportPosition", position: 30 })
    expect(await redo()).toBeNull()
    expect(record).toHaveBeenCalledTimes(1)

    const peer = Promise.withResolvers<State.State>()
    stopElsewhere.mockReturnValueOnce(peer.promise)
    const pending = redo()
    expect(stopElsewhere).toHaveBeenLastCalledWith("default")
    expect(record).toHaveBeenCalledTimes(1)
    peer.resolve(stateAt(75))
    expect((await pending)?.undo[0]).toMatchObject({ _tag: "ReportPosition", position: 75 })
    expect(record).toHaveBeenCalledTimes(2)
    expect(record).toHaveBeenLastCalledWith({
      _tag: "Rewind",
      playlistId: "default",
      to: local(9, 0, 1)
    })
  } finally {
    await act(async () => root.unmount())
  }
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

it("limits History to the newest 500 while the Timeline still shows every recent finish", () => {
  const many = Schema.decodeUnknownSync(Playlist.Playlist)({
    ...playlist,
    history: Array.from({ length: 502 }, (_, index) => ({
      episodeId: "a",
      finishedAt: local(9, 12, -index)
    }))
  })
  const history = renderToStaticMarkup(createElement(PlaylistHistory, { playlist: many }))
  expect(history.match(/<li /g)).toHaveLength(500)
  expect(history).toContain(">12:00</span>")
  expect(history).not.toContain(">03:40</span>")
  const timeline = renderToStaticMarkup(createElement(PlaylistTimeline, { playlist: many }))
  expect(timeline.match(/Finished /g)).toHaveLength(502)
})
