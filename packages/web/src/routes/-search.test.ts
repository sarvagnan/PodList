import {
  createMemoryHistory,
  createRootRoute,
  createRouter,
  RouterProvider
} from "@tanstack/react-router"
import { AsyncResult } from "effect/reactivity"
import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type { ViewData } from "../lib/viewEdit.ts"
import { Route } from "./search.tsx"

const rice = { id: "rice", title: "Who sets the price of rice?" }
const market = { id: "market", title: "The long life of a shipping container" }
const matches: Record<string, ReadonlyArray<typeof rice>> = {
  rice: [rice],
  market: [rice, market]
}

vi.mock("../app/hooks.ts", () => ({ useCanEdit: () => true }))
vi.mock("../app/data.ts", () => ({
  subscriptionsAtom: "subscriptions",
  filterEpisodesAtom: (query: string) => query
}))
vi.mock("@effect/atom-react", () => ({
  useAtomValue: (query: string) => {
    if (query === "subscriptions")
      return AsyncResult.success([{ id: "daily", title: "Café Daily" }])
    if (query === "") return AsyncResult.success([])
    const { filter } = JSON.parse(query) as Pick<ViewData, "filter">
    return AsyncResult.success(matches[filter.text ?? ""] ?? [])
  }
}))
vi.mock("../components/episodes/BulkBar.tsx", () => ({
  BulkBar: ({ selected }: { selected: ReadonlyArray<string> }) =>
    createElement("div", { role: "toolbar" }, selected.join(","))
}))
vi.mock("../components/episodes/EpisodeDetail.tsx", () => ({ EpisodeDetail: () => null }))
vi.mock("../components/episodes/EpisodeList.tsx", () => ({
  EpisodeList: ({
    episodes,
    checked,
    setChecked
  }: {
    episodes: ReadonlyArray<typeof rice>
    checked: ReadonlySet<string>
    setChecked: (update: (ids: ReadonlySet<string>) => ReadonlySet<string>) => void
  }) =>
    createElement(
      "ul",
      null,
      episodes.map(({ id, title }) =>
        createElement(
          "li",
          { key: id },
          createElement("input", {
            type: "checkbox",
            "aria-label": title,
            checked: checked.has(id),
            onChange: () => setChecked((ids) => new Set(ids).add(id))
          }),
          title
        )
      )
    )
}))
vi.mock("../components/views/ViewForm.tsx", () => ({ ViewFormFields: () => null }))
vi.mock("../components/views/SaveSearchDialog.tsx", () => ({
  SaveSearchDialog: ({ view }: { view: ViewData }) =>
    createElement("output", null, JSON.stringify(view.filter))
}))

let host: HTMLDivElement
let root: Root

const render = async (...initialEntries: string[]) => {
  const history = createMemoryHistory({ initialEntries })
  const rootRoute = createRootRoute()
  const options = {
    ...Route.options,
    id: "/search",
    path: "/search",
    getParentRoute: () => rootRoute
  }
  const searchRoute = Route.update(options)
  const router = createRouter({ routeTree: rootRoute.addChildren([searchRoute]), history })
  await act(async () => root.render(createElement(RouterProvider, { router })))
  return history
}

const field = () => {
  const input = host.querySelector<HTMLInputElement>('input[type="search"]')
  if (!input) throw new Error("Search field is missing")
  return input
}
const saveButton = () => {
  const button = [...host.querySelectorAll("button")].find(
    (button) => button.textContent === "Save as View"
  )
  if (!button) throw new Error("Save as View button is missing")
  return button
}
const titles = () => [...host.querySelectorAll("li")].map((row) => row.textContent)
const type = (value: string) =>
  act(async () => {
    const input = field()
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(input, value)
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
const advance = (ms: number) => act(async () => vi.advanceTimersByTime(ms))

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] })
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  vi.useRealTimers()
})

it("links directly to a matching show with no matching episodes", async () => {
  await render("/search?q=cafe")
  const link = host.querySelector('a[href="/library/daily"]')
  expect(link?.textContent).toBe("Café Daily")
  expect(host.textContent).not.toContain("Nothing matches")
})

it("limits bulk edits to the current search, in result order", async () => {
  await render("/search?q=market")
  const check = (title: string) =>
    act(async () => {
      host.querySelector<HTMLInputElement>(`input[aria-label="${title}"]`)!.click()
    })
  const toolbar = () => host.querySelector('[role="toolbar"]')
  await check(market.title)
  await check(rice.title)
  expect(toolbar()?.textContent).toBe("rice,market")
  // A refreshed result can drop a row without changing the trimmed query.
  matches.market = [rice]
  try {
    await type("market ")
    expect(titles()).toEqual([rice.title])
    expect(toolbar()?.textContent).toBe("rice")
  } finally {
    matches.market = [rice, market]
  }
  await type("missing")
  expect(toolbar()).toBeNull()
  await advance(250)
  expect(host.textContent).toContain("Nothing matches")
  expect(toolbar()).toBeNull()
  await type("market")
  expect(toolbar()).toBeNull()
  await check(rice.title)
  await type("rice")
  await advance(250)
  expect(titles()).toEqual([rice.title])
  expect(toolbar()).toBeNull()
})

it("restores the address on Back and clears the results before removing q", async () => {
  const history = await render("/search?q=rice", "/search?q=market")
  expect(field().value).toBe("market")
  expect(titles()).toEqual([rice.title, market.title])
  await type("missing")
  await advance(250)
  expect(host.textContent).toContain("Nothing matches")
  await act(async () => history.back())
  expect(field().value).toBe("rice")
  expect(titles()).toEqual([rice.title])
  await advance(300)
  expect(history.location.search).toBe("?q=rice")
  await type(" ")
  expect(host.textContent).toContain("Search your Library")
  expect(saveButton().disabled).toBe(true)
  expect(history.location.search).toBe("?q=rice")
  await advance(300)
  expect(history.location.search).toBe("")
})
