import { RegistryContext, useAtomSet } from "@effect/atom-react"
import { ArrowDown } from "lucide-react"
import { type RefObject, useContext, useEffect, useRef } from "react"
import { feedRefreshAtom, refreshFeedsAtom } from "../../app/feedRefresh.ts"
import {
  nextWheelPull,
  touchPullArmed,
  touchPullDistance,
  wheelPullArmed
} from "./pullToRefreshGestures.ts"

const areaSelector = "[data-pull-to-refresh]"
const excluded = 'aside, dialog, [role="dialog"], [role="alertdialog"], [role="menu"], [inert]'
const touchExcluded =
  'input, select, textarea, [contenteditable], [draggable="true"], [data-episode-swipe-ignore]'

function listArea(target: EventTarget | null, main: HTMLElement) {
  if (!(target instanceof Element) || !main.contains(target) || target.closest(excluded)) return
  // A short list leaves empty page below it; a pull there is for the same list.
  const area =
    target.closest<HTMLElement>(areaSelector) ?? main.querySelector<HTMLElement>(areaSelector)
  if (!area || area.dataset.pullToRefresh !== "") return
  for (let node: Element | null = target; node && node !== main; node = node.parentElement) {
    if (
      node.scrollHeight > node.clientHeight &&
      /^(auto|scroll)$/.test(getComputedStyle(node).overflowY)
    ) {
      return
    }
  }
  return area
}

type Finger = {
  readonly id: number
  readonly x: number
  readonly y: number
  readonly started: number
  readonly area: HTMLElement
  readonly target: Element
  distance: number
  peak: number
}

export function PullToRefresh({ root }: { readonly root: RefObject<HTMLElement | null> }) {
  const indicator = useRef<HTMLDivElement>(null)
  const registry = useContext(RegistryContext)
  const refresh = useAtomSet(refreshFeedsAtom)
  useEffect(() => {
    const main = root.current
    const hint = indicator.current
    if (!main || !hint) return
    const listeners = new AbortController()
    const passive = { capture: true, passive: true, signal: listeners.signal } as const
    let finger: Finger | undefined
    let wheel: ReturnType<typeof nextWheelPull> | undefined
    let wheelArea: HTMLElement | undefined

    // In both builds the central list scrolls the page. Other panes scroll independently.
    const atTop = () =>
      (document.scrollingElement?.scrollTop ?? 0) <= 0 &&
      // While pinch-zoomed, a drag pans the page and scrollTop can stay 0 below its top.
      (window.visualViewport?.scale ?? 1) <= 1
    const canPull = () =>
      atTop() &&
      registry.get(feedRefreshAtom).kind !== "running" &&
      !registry.get(refreshFeedsAtom).waiting &&
      window.getSelection()?.isCollapsed !== false

    const cancelTouch = () => {
      if (!finger) return
      finger = undefined
      hint.hidden = true
    }
    const sameList = (active: Finger) =>
      main.contains(active.area) &&
      active.area.dataset.pullToRefresh === "" &&
      !active.target.closest("[data-episode-swipe-active], [data-popup-open], [inert]")

    const moveTouch = (event: TouchEvent) => {
      if (!finger) return
      const touch = event.touches[0]
      if (
        event.touches.length !== 1 ||
        touch?.identifier !== finger.id ||
        !event.cancelable ||
        event.defaultPrevented ||
        !atTop() ||
        !sameList(finger)
      ) {
        cancelTouch()
        return
      }
      const x = touch.clientX - finger.x
      const y = touch.clientY - finger.y
      const distance = touchPullDistance(finger.peak, x, y, event.timeStamp - finger.started)
      if (distance === null) {
        cancelTouch()
        return
      }
      // Chrome keeps the rest of the gesture for itself unless its first move is cancelled,
      // and that move can be too short to have decided the pull.
      if (y > Math.abs(x)) event.preventDefault()
      // A pull during a refresh does nothing, but is still kept from reloading the page.
      if (distance === 0 || !canPull()) return
      finger.distance = distance
      finger.peak = Math.max(finger.peak, distance)
      hint.hidden = false
      hint.style.setProperty("--pull-distance", `${Math.min(distance / 2, 60)}px`)
      hint.toggleAttribute("data-armed", touchPullArmed(distance))
    }

    // Chrome decides as a finger lands whether the page may hold its scrolling back, so this
    // listener has to be there already. Below the top it is gone and scrolling never waits.
    const watchMoves = () => {
      if (atTop())
        window.addEventListener("touchmove", moveTouch, { capture: true, passive: false })
      else window.removeEventListener("touchmove", moveTouch, true)
    }
    watchMoves()
    window.addEventListener("scroll", watchMoves, passive)

    window.addEventListener(
      "touchstart",
      (event) => {
        cancelTouch()
        if (event.touches.length !== 1 || !(event.target instanceof Element)) return
        const target = event.target
        if (target.closest(touchExcluded)) return
        const area = listArea(target, main)
        const touch = event.touches[0]
        if (!area || !touch || !atTop()) return
        finger = {
          id: touch.identifier,
          x: touch.clientX,
          y: touch.clientY,
          started: event.timeStamp,
          area,
          target,
          distance: 0,
          peak: 0
        }
      },
      passive
    )
    window.addEventListener(
      "touchend",
      (event) => {
        const commit =
          finger &&
          event.touches.length === 0 &&
          touchPullArmed(finger.distance) &&
          sameList(finger) &&
          canPull()
        cancelTouch()
        if (commit) refresh("start")
      },
      passive
    )
    for (const event of ["touchcancel", "contextmenu", "dragstart", "blur"])
      window.addEventListener(event, cancelTouch, passive)

    // Observe the start even outside the list so momentum crossing into it cannot qualify.
    window.addEventListener(
      "wheel",
      (event) => {
        wheel = nextWheelPull(wheel, event, (starting) => {
          const area = listArea(event.target, main)
          if (starting) wheelArea = area
          return (
            area !== undefined &&
            area === wheelArea &&
            !finger &&
            canPull() &&
            // A sideways trackpad swipe can pick up vertical movement after it starts.
            (!window.podlistApp?.onTrackpadScroll ||
              !main.querySelector("[data-episode-swipe-active]:not([data-episode-swipe-return])"))
          )
        })
        if (wheelPullArmed(wheel)) refresh("start")
      },
      passive
    )
    return () => {
      cancelTouch()
      window.removeEventListener("touchmove", moveTouch, true)
      listeners.abort()
    }
  }, [refresh, registry, root])

  return (
    <div aria-hidden="true" className="pointer-events-none relative">
      <div
        ref={indicator}
        data-pull-indicator=""
        hidden
        className="absolute top-0 left-1/2 z-10 grid size-9 -translate-x-1/2 translate-y-(--pull-distance) place-items-center rounded-full border bg-card text-muted-foreground shadow data-armed:border-primary data-armed:text-primary motion-reduce:top-3 motion-reduce:translate-y-0"
      >
        <ArrowDown className="size-5" />
      </div>
    </div>
  )
}
