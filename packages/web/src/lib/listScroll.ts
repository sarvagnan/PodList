import { type RefObject, useEffect } from "react"
import { useMinWidth } from "./useWide.ts"

export const listScrollSelector = "[data-list-scroll]"

/** The browser's list column takes over scrolling when the sidebar is visible. */
export function useListScroll() {
  const wide = useMinWidth("44rem")
  return import.meta.env.MODE !== "desktop" && wide
}

const scrollKeys = new Set(["ArrowUp", "ArrowDown", "PageUp", "PageDown", "Home", "End", " "])
const keyboardControls =
  'input, select, textarea, [contenteditable], [role="combobox"], [role="listbox"], [role="slider"], [role="spinbutton"], [role="tablist"], [role="menu"], dialog, [role="dialog"], [role="alertdialog"], [inert]'

/** Let the central list take the document's scroll keys without moving keyboard focus. */
export function useListScrollKeys(main: RefObject<HTMLElement | null>) {
  useEffect(() => {
    if (import.meta.env.MODE === "desktop") return
    const onKey = (event: KeyboardEvent) => {
      const { key, target } = event
      if (
        !scrollKeys.has(key) ||
        event.defaultPrevented ||
        event.altKey ||
        event.ctrlKey ||
        event.metaKey ||
        (event.shiftKey && key !== " ") ||
        !(target instanceof HTMLElement) ||
        target.closest(keyboardControls) ||
        (key === " " && target.closest('button, summary, [role="button"]'))
      )
        return

      const list = main.current?.querySelector<HTMLElement>(listScrollSelector)
      if (!list || list.clientHeight >= list.scrollHeight) return
      for (
        let node: HTMLElement | null = target;
        node && node !== list;
        node = node.parentElement
      ) {
        if (/^(auto|scroll)$/.test(getComputedStyle(node).overflowY)) return
      }

      event.preventDefault()
      const page = Math.max(1, list.clientHeight - 40)
      switch (key) {
        case "Home":
          list.scrollTop = 0
          break
        case "End":
          list.scrollTop = list.scrollHeight
          break
        case "ArrowUp":
          list.scrollTop -= 40
          break
        case "ArrowDown":
          list.scrollTop += 40
          break
        case "PageUp":
          list.scrollTop -= page
          break
        default:
          list.scrollTop += event.shiftKey ? -page : page
      }
    }
    document.addEventListener("keydown", onKey)
    return () => document.removeEventListener("keydown", onKey)
  }, [main])
}
