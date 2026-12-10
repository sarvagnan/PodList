import { Toast } from "@base-ui/react/toast"
import { act, type ComponentType, createElement, useState } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"

vi.mock("#client", () => ({ localClient: true }))
vi.mock("../../app/runtime.ts", () => ({
  downloadsAtom: {}
}))

import { useAnyMenuOpen } from "../../lib/menuLayer.ts"
import { DownloadButton } from "../episodes/DownloadButton.tsx"
import { Tip } from "../feedback/Tip.tsx"
import { MoreMenu } from "./MoreMenu.tsx"
import { RowMenu } from "./RowMenu.tsx"

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  host = document.createElement("div")
  // Keep test triggers away from Chromium's default (0, 0) pointer so Floating UI
  // repositioning a portal off (0, 0) cannot fire a spurious pointerenter on the trigger.
  host.style.margin = "80px"
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

function MenuOpenProbe() {
  const open = useAnyMenuOpen()
  return createElement("span", { "data-menu-open": String(open) })
}

describe("lazy menus and tooltips", () => {
  it("releases menuLayer when RowMenu narrows past 64rem while open", async () => {
    let setWide!: (wide: boolean) => void

    function Harness() {
      const [wide, updateWide] = useState(true)
      setWide = updateWide
      return createElement(
        Toast.Provider,
        null,
        createElement(MenuOpenProbe),
        createElement(
          RowMenu as ComponentType<Omit<Parameters<typeof RowMenu>[0], "children">>,
          {
            commands: [{ label: "Star", run: () => {} }],
            canEdit: true,
            wide,
            render: createElement("div", { "data-test-row": "" })
          },
          "Row content"
        )
      )
    }

    await act(async () => {
      root.render(createElement(Harness))
    })

    const row = host.querySelector<HTMLElement>("[data-test-row]")!
    await act(async () => {
      row.dispatchEvent(
        new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 20, clientY: 20 })
      )
    })
    expect(host.querySelector("[data-menu-open]")?.getAttribute("data-menu-open")).toBe("true")

    await act(async () => {
      setWide(false)
    })
    expect(host.querySelector("[data-menu-open]")?.getAttribute("data-menu-open")).toBe("false")
  })

  it("releases menuLayer when DownloadButton removes a stored download while open", async () => {
    let setStored!: (stored: boolean) => void

    function Harness() {
      const [stored, updateStored] = useState(true)
      setStored = updateStored
      return createElement(
        "div",
        null,
        createElement(MenuOpenProbe),
        createElement(DownloadButton, {
          episodeId: "ep-1",
          status: stored ? { _tag: "Stored", bytes: 5_000_000, manual: true } : undefined,
          run: () => updateStored(false),
          renderButton: ({ label, onClick, buttonProps }) =>
            createElement(
              "button",
              { type: "button", "aria-label": label, onClick, ...buttonProps },
              label
            )
        })
      )
    }

    await act(async () => {
      root.render(createElement(Harness))
    })

    const trigger = host.querySelector<HTMLButtonElement>('button[aria-label="Downloaded"]')!
    await act(async () => {
      trigger.click()
    })
    await vi.waitFor(() => {
      expect(host.querySelector("[data-menu-open]")?.getAttribute("data-menu-open")).toBe("true")
    })

    await act(async () => {
      setStored(false)
    })
    expect(host.querySelector("[data-menu-open]")?.getAttribute("data-menu-open")).toBe("false")
  })

  it("opens MoreMenu on ArrowDown/ArrowUp without letting a parent grid hijack the key", async () => {
    const parentKeyDown = vi.fn()
    await act(async () => {
      root.render(
        createElement(
          Toast.Provider,
          null,
          createElement(
            "div",
            { onKeyDown: parentKeyDown },
            createElement(MoreMenu, {
              commands: [
                { label: "First action", run: () => {} },
                { label: "Last action", run: () => {} }
              ],
              canEdit: true,
              label: "Episode 1"
            })
          )
        )
      )
    })

    const button = host.querySelector<HTMLButtonElement>(
      'button[aria-label="More actions for Episode 1"]'
    )!
    expect(button.getAttribute("aria-haspopup")).toBe("menu")
    expect(button.getAttribute("aria-expanded")).toBe("false")
    expect(button.getAttribute("aria-controls")).toBeNull()

    await act(async () => {
      button.dispatchEvent(
        new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true, cancelable: true })
      )
    })

    expect(parentKeyDown).not.toHaveBeenCalled()
    expect(button.getAttribute("aria-expanded")).toBe("true")
    const controlsId = button.getAttribute("aria-controls")
    expect(controlsId).toBeTruthy()
    await vi.waitFor(() => {
      expect(document.activeElement?.textContent).toBe("First action")
    })

    // Close and open with ArrowUp -> focuses last item.
    await act(async () => {
      button.click()
    })
    await act(async () => {
      button.dispatchEvent(
        new KeyboardEvent("keydown", { key: "ArrowUp", bubbles: true, cancelable: true })
      )
    })
    await vi.waitFor(() => {
      expect(document.activeElement?.textContent).toBe("Last action")
    })
  })

  it("keeps Tip open across trigger-to-popup pointer travel and on pointer leave while focus-visible", async () => {
    await act(async () => {
      root.render(
        createElement(
          Tip as ComponentType<Omit<Parameters<typeof Tip>[0], "children">>,
          { label: "Helpful tip" },
          createElement("button", { type: "button" }, "Icon")
        )
      )
    })

    const button = host.querySelector<HTMLButtonElement>("button")!
    await act(async () => {
      button.dispatchEvent(new PointerEvent("pointerover", { pointerType: "mouse", bubbles: true }))
    })
    const popup = document.querySelector<HTMLElement>('[role="tooltip"]')
    expect(popup?.textContent).toBe("Helpful tip")

    // Leaving trigger starts grace timer; entering popup cancels close.
    await act(async () => {
      button.dispatchEvent(
        new PointerEvent("pointerout", {
          pointerType: "mouse",
          bubbles: true,
          relatedTarget: popup
        })
      )
    })
    expect(document.querySelector('[role="tooltip"]')).not.toBeNull()
    await act(async () => {
      popup!.dispatchEvent(
        new PointerEvent("pointerover", {
          pointerType: "mouse",
          bubbles: true,
          relatedTarget: button
        })
      )
    })
    await new Promise((r) => setTimeout(r, 200))
    expect(document.querySelector('[role="tooltip"]')).not.toBeNull()

    // Leaving popup closes after grace timer.
    await act(async () => {
      popup!.dispatchEvent(
        new PointerEvent("pointerout", {
          pointerType: "mouse",
          bubbles: true,
          relatedTarget: document.body
        })
      )
    })
    await vi.waitFor(
      () => {
        expect(document.querySelector('[role="tooltip"]')).toBeNull()
      },
      { timeout: 2000 }
    )
  })
})
