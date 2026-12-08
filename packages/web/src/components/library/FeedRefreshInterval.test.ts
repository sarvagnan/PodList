import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { FeedRefreshInterval } from "./FeedRefreshInterval.tsx"

let root: Root
let host: HTMLDivElement
const onChange = vi.fn()
const render = (minutes: 30 | 60 | 120 | 360 | 720 | 1440) =>
  act(async () => root.render(createElement(FeedRefreshInterval, { minutes, onChange })))
const select = () => host.querySelector("select") as HTMLSelectElement

beforeEach(() => {
  onChange.mockClear()
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

it("offers only the synced choices, never shorter than 30 minutes", async () => {
  await render(30)
  expect([...select().options].map((o) => [o.value, o.text])).toEqual([
    ["30", "Every 30 minutes"],
    ["60", "Every hour"],
    ["120", "Every 2 hours"],
    ["360", "Every 6 hours"],
    ["720", "Every 12 hours"],
    ["1440", "Once a day"]
  ])
  expect(select().value).toBe("30")
  expect(host.querySelector("label")?.textContent).toContain("Check feeds")
})

it("shows the Library's setting and reports a new choice as minutes", async () => {
  await render(360)
  expect(select().value).toBe("360")
  await act(async () => {
    select().value = "1440"
    select().dispatchEvent(new Event("change", { bubbles: true }))
  })
  expect(onChange).toHaveBeenCalledWith(1440)
})
