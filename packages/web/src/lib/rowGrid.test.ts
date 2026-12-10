import { act, createElement, useRef, useState } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { useRowGrid } from "./rowGrid.ts"

let root: Root
let host: HTMLDivElement

const setVisibleRect = (el: HTMLElement, visible: boolean) => {
  Object.defineProperty(el, "getClientRects", {
    configurable: true,
    value: () => (visible ? [new DOMRect(0, 0, 100, 24)] : [])
  })
}

beforeEach(() => {
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

describe("useRowGrid", () => {
  it("keeps a roving tab stop when a virtualized child list swaps rendered rows without re-rendering the parent", async () => {
    let setRange!: (next: [number, number]) => void

    function VirtualChild() {
      const [range, update] = useState<[number, number]>([0, 3])
      setRange = update
      const rows = []
      for (let i = range[0]; i < range[1]; i++) {
        rows.push(
          createElement(
            "div",
            { key: i, role: "row", "data-row": i },
            createElement(
              "a",
              {
                href: `#ep-${i}`,
                "data-cell": "title",
                tabIndex: -1,
                ref: (el: HTMLElement | null) => {
                  if (el) setVisibleRect(el, true)
                }
              },
              `Episode ${i}`
            )
          )
        )
      }
      return createElement("div", null, ...rows)
    }

    function GridHost() {
      const listRef = useRef<HTMLDivElement>(null)
      const grid = useRowGrid(listRef, {
        count: 50,
        scrollToIndex: vi.fn(),
        titleAt: (i) => `Episode ${i}`
      })
      return createElement(
        "div",
        { ref: listRef, role: "grid", ...grid },
        createElement(VirtualChild)
      )
    }

    await act(async () => {
      root.render(createElement(GridHost))
    })

    const initialTabbable = host.querySelector<HTMLElement>('[data-cell][tabindex="0"]')
    expect(initialTabbable?.textContent).toBe("Episode 0")

    // Wheel-scrolling updates only the virtualized child range; GridHost does not re-render.
    await act(async () => {
      setRange([20, 23])
    })

    await vi.waitFor(() => {
      const afterScroll = host.querySelectorAll<HTMLElement>('[data-cell][tabindex="0"]')
      expect(afterScroll).toHaveLength(1)
      expect(afterScroll[0]?.textContent).toBe("Episode 20")
    })
  })

  it("resyncs the roving tab stop when the tracked cell is hidden by CSS", async () => {
    let setHidden!: (hidden: boolean) => void
    let hiddenCell: HTMLElement | null = null
    let fallbackCell: HTMLElement | null = null

    function GridWithConditionalCell() {
      const [hidden, updateHidden] = useState(false)
      setHidden = updateHidden
      const listRef = useRef<HTMLDivElement>(null)
      const grid = useRowGrid(listRef, {
        count: 1,
        scrollToIndex: vi.fn(),
        titleAt: () => "Episode 0"
      })
      return createElement(
        "div",
        { ref: listRef, role: "grid", ...grid },
        createElement(
          "div",
          { role: "row", "data-row": 0 },
          createElement(
            "a",
            {
              href: "#ep-0",
              "data-cell": "title",
              tabIndex: -1,
              ref: (el: HTMLElement | null) => {
                fallbackCell = el
              }
            },
            "Episode 0"
          ),
          createElement(
            "button",
            {
              type: "button",
              "data-cell": "",
              tabIndex: -1,
              style: hidden ? { display: "none" } : undefined,
              ref: (el: HTMLElement | null) => {
                hiddenCell = el
              }
            },
            "Remove"
          )
        )
      )
    }

    await act(async () => {
      root.render(createElement(GridWithConditionalCell))
    })

    // Focus the secondary button so it becomes the tracked tabbable cell.
    await act(async () => {
      hiddenCell!.focus()
    })
    expect(hiddenCell!.tabIndex).toBe(0)
    expect(fallbackCell!.tabIndex).toBe(-1)

    // Hide the active cell with CSS (like a container query hiding a column).
    await act(async () => {
      setHidden(true)
    })

    expect(hiddenCell!.tabIndex).toBe(-1)
    expect(fallbackCell!.tabIndex).toBe(0)
  })
})
