import { useRouter } from "@tanstack/react-router"
import { useEffect, useLayoutEffect, useRef } from "react"
import { deferredWrite } from "./deferredWrite.ts"
import { scrollEntry } from "./overlayScroll.ts"

// Back, Forward and reload return a list to where it was scrolled (BROWSER-01, DATA-06).
// Lists fill in from the local database after the screen renders, so the position is
// restored once the list says it is ready, which the router's own restoration can't wait
// for. Positions are kept per history entry, for this tab only.

const storageKey = (entry: string) => `podlist:scroll:${entry}`

const scrollPosition = (target: Window | HTMLElement) =>
  target instanceof HTMLElement ? target.scrollTop : target.scrollY

export function useScrollMemory(ready: boolean, target: Window | HTMLElement | null = window) {
  const router = useRouter()
  const { history } = router
  const entry = scrollEntry(history.location.state)

  // Until this entry's position is back, scrolls are the router's and the list's own
  // (to the top, as the page fills in), not the reader's: they mustn't overwrite it.
  const settled = useRef(false)
  // Before the restore below (layout effects run in order), for each entry.
  useLayoutEffect(() => {
    settled.current = false
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- a new entry is what resets it.
  }, [entry, target])
  useEffect(() => {
    if (!target) return
    const write = (position: number) => {
      try {
        sessionStorage.setItem(storageKey(entry), String(position))
      } catch {
        // Not remembered.
      }
    }
    const storage = deferredWrite(write)
    let lastSaved = -1
    const save = () => {
      if (!settled.current) return
      // Leaving this screen resets the scroll; that isn't this entry's position.
      if (scrollEntry(history.location.state) !== entry) return
      const position = Math.round(scrollPosition(target))
      if (position === lastSaved) return
      lastSaved = position
      storage.set(position)
    }
    const onHide = () => {
      if (document.visibilityState === "hidden") storage.flush()
    }
    target.addEventListener("scroll", save, { passive: true })
    window.addEventListener("pagehide", storage.flush)
    document.addEventListener("visibilitychange", onHide)
    const leave = router.subscribe("onBeforeNavigate", storage.flush)
    return () => {
      leave()
      target.removeEventListener("scroll", save)
      window.removeEventListener("pagehide", storage.flush)
      document.removeEventListener("visibilitychange", onHide)
      storage.flush()
    }
  }, [entry, history, router, target])

  // Restore once the list is ready, and again if the router renders this entry later:
  // it scrolls to the top when it does, which would undo a restore made before then.
  const restored = useRef<{ entry: string; target: Window | HTMLElement } | null>(null)
  const readyNow = useRef(ready)
  readyNow.current = ready
  useLayoutEffect(() => {
    if (
      !ready ||
      !target ||
      (restored.current?.entry === entry && restored.current.target === target)
    )
      return
    restored.current = { entry, target }
    return restore(entry, target, () => {
      settled.current = true
    })
  }, [ready, entry, target])
  useEffect(() => {
    if (!target) return
    let cancel: (() => void) | undefined
    const unsubscribe = router.subscribe("onRendered", (event) => {
      cancel?.()
      const policy = router.options.scrollRestoration
      if (typeof policy === "function" && !policy({ location: event.toLocation })) return
      const key = scrollEntry(event.toLocation.state)
      if (key === entry && readyNow.current) cancel = restore(entry, target, () => {})
    })
    return () => {
      unsubscribe()
      cancel?.()
    }
  }, [router, entry, target])
}

/** Scrolls back to the entry's saved position, trying for half a second while the list
 * grows to its full height, and stopping if the reader scrolls first; `settled` is told
 * when it's done (or there was nothing to restore). */
const restore = (entry: string, target: Window | HTMLElement, settled: () => void) => {
  let saved = 0
  try {
    saved = Number(sessionStorage.getItem(storageKey(entry)) ?? 0)
  } catch {
    settled()
    return
  }
  if (!(saved > 0)) {
    settled()
    return
  }
  // Phone lists first paint with estimated row heights. The virtualizer can
  // shift the window when ResizeObserver reports the real heights after paint.
  const waitForMeasurement = target === window && import.meta.env.MODE !== "desktop"
  let attempts = 0
  let frame = 0
  const stop = () => {
    settled()
    cancelAnimationFrame(frame)
    window.removeEventListener("wheel", stop)
    window.removeEventListener("pointerdown", stop)
    window.removeEventListener("touchstart", stop)
    window.removeEventListener("keydown", stop)
  }
  const attempt = () => {
    target.scrollTo(0, saved)
    attempts++
    const measured = !waitForMeasurement || attempts >= 3
    if ((measured && Math.abs(scrollPosition(target) - saved) < 2) || attempts >= 30) stop()
    else frame = requestAnimationFrame(attempt)
  }
  window.addEventListener("wheel", stop, { passive: true })
  window.addEventListener("pointerdown", stop, { passive: true })
  window.addEventListener("touchstart", stop, { passive: true })
  window.addEventListener("keydown", stop)
  attempt()
  return stop
}
