import { type RefObject, useEffect, useState, useSyncExternalStore } from "react"

const widthQueries = new Map<string, ReturnType<typeof makeWidthQuery>>()

function makeWidthQuery(width: string) {
  const list = window.matchMedia(`(min-width: ${width})`)
  const listeners = new Set<() => void>()
  const notify = () => {
    for (const listener of listeners) listener()
  }
  return {
    subscribe: (listener: () => void) => {
      if (listeners.size === 0) list.addEventListener("change", notify)
      listeners.add(listener)
      return () => {
        listeners.delete(listener)
        if (listeners.size === 0) list.removeEventListener("change", notify)
      }
    },
    getSnapshot: () => list.matches
  }
}

/** Whether the window is at least this wide (a CSS length), kept up to date. */
export function useMinWidth(width: string) {
  let query = widthQueries.get(width)
  if (query === undefined) {
    query = makeWidthQuery(width)
    widthQueries.set(width, query)
  }
  return useSyncExternalStore(query.subscribe, query.getSnapshot)
}

/**
 * An element's width in rem at the page's current text size, kept up to date. Media
 * queries measure rem at the browser's default size, so they can't tell when enlarged
 * text no longer fits a layout; this can.
 */
export function useWidthInRem(ref: RefObject<HTMLElement | null>) {
  const [width, setWidth] = useState(Number.POSITIVE_INFINITY)
  useEffect(() => {
    const element = ref.current
    if (element === null) return
    const measure = () => {
      const rem = Number.parseFloat(getComputedStyle(document.documentElement).fontSize) || 16
      setWidth(element.clientWidth / rem)
    }
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(element)
    observer.observe(document.documentElement)
    return () => observer.disconnect()
  }, [ref])
  return width
}
