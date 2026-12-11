import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"

const library = vi.hoisted(() => ({
  ready: false,
  stateReady: true,
  path: "/views/v",
  wide: true,
  subscriptions: null as unknown,
  waiting: false
}))
vi.mock("@effect/atom-react", () => ({
  useAtomValue: () =>
    library.waiting
      ? AsyncResult.waiting(AsyncResult.success(library.subscriptions))
      : AsyncResult.success(library.subscriptions),
  useAtomSet: () => () => {}
}))
vi.mock("@tanstack/react-router", () => ({ useRouterState: () => library.path }))
vi.mock("../../app/data.ts", () => ({ subscriptionsAtom: {} }))
vi.mock("../../app/hooks.ts", () => ({
  useLibraryReady: () => library.ready,
  useAppState: () =>
    library.stateReady
      ? { views: [{ id: "v" }], playlists: [{ entries: [{ episodeId: "e" }] }] }
      : null
}))
vi.mock("../../lib/useWide.ts", () => ({ useMinWidth: () => library.wide }))
vi.mock("../../app/runtime.ts", () => ({ recordAtom: {} }))
vi.mock("../library/AddPodcastSheet.tsx", () => ({
  AddPodcastSheet: ({ onOpenChange }: { onOpenChange: (open: boolean) => void }) =>
    createElement(
      "div",
      { role: "dialog" },
      createElement("input", { defaultValue: "unfinished feed" }),
      createElement("button", { type: "button", onClick: () => onOpenChange(false) }, "Close")
    )
}))

import { AsyncResult } from "effect/reactivity"
import { firstRunDone } from "../../lib/remembered.ts"
import { FirstRun } from "./FirstRun.tsx"

let root: Root
let host: HTMLDivElement
const card = () => host.querySelector("section")
const render = () => act(async () => root.render(createElement(FirstRun)))
beforeEach(() => {
  firstRunDone.clear()
  library.ready = true
  library.stateReady = true
  library.path = "/views/v"
  library.wide = true
  library.waiting = false
  library.subscriptions = []
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  firstRunDone.clear()
})

it("does not flash during initial load or a Library re-read", async () => {
  library.ready = false
  await render()
  expect(card()).toBeNull()
  library.ready = true
  library.stateReady = false
  await render()
  expect(card()).toBeNull()
  library.stateReady = true
  library.waiting = true
  await render()
  expect(card()).toBeNull()
  library.waiting = false
  await render()
  expect(card()).not.toBeNull()
  library.waiting = true
  await render()
  expect(card()).not.toBeNull()
  library.subscriptions = [{ id: "s" }]
  library.waiting = false
  await render()
  expect(card()).toBeNull()
  library.subscriptions = []
  library.waiting = true
  await render()
  expect(card()).toBeNull()
})
