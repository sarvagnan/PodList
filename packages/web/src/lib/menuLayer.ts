import { useCallback, useEffect, useRef, useSyncExternalStore } from "react"

// Lightweight open-menu counter for useBackLayers (BROWSER-01), replacing a
// document.body subtree MutationObserver that ran on every virtual row mount/unmount.
let openCount = 0
const listeners = new Set<() => void>()

const notify = () => {
  for (const listener of listeners) listener()
}

export function setMenuOpen(open: boolean) {
  openCount = Math.max(0, openCount + (open ? 1 : -1))
  notify()
}

/** Tracks an individual popup menu's open state, releasing cleanly on unmount. */
export function useMenuOpenTracker() {
  const isOpen = useRef(false)
  useEffect(
    () => () => {
      if (isOpen.current) {
        isOpen.current = false
        setMenuOpen(false)
      }
    },
    []
  )
  return useCallback((open: boolean) => {
    if (isOpen.current === open) return
    isOpen.current = open
    setMenuOpen(open)
  }, [])
}

const subscribe = (listener: () => void) => {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

const getSnapshot = () => openCount > 0

export function useAnyMenuOpen() {
  return useSyncExternalStore(subscribe, getSnapshot)
}

export const focusMenuItem = (popupId: string, which: "first" | "last" | "checked") => {
  const pick = () => {
    const popupEl = document.getElementById(popupId)
    if (!popupEl) return false
    if (which === "checked") {
      const checked = popupEl.querySelector<HTMLElement>(
        '[role="menuitemradio"][aria-checked="true"]:not([aria-disabled="true"]):not([data-scope])'
      )
      if (checked) {
        checked.focus()
        return true
      }
    }
    const items = [
      ...popupEl.querySelectorAll<HTMLElement>(
        '[role="menuitem"]:not([aria-disabled="true"]), [role="menuitemcheckbox"]:not([aria-disabled="true"]), [role="menuitemradio"]:not([aria-disabled="true"])'
      )
    ]
    const target = which === "last" ? items.at(-1) : items[0]
    if (!target) return false
    target.focus()
    return true
  }
  requestAnimationFrame(() => {
    if (!pick()) requestAnimationFrame(() => void pick())
  })
}
