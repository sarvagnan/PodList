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
