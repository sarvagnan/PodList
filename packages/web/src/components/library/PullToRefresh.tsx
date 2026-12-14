import { RegistryContext, useAtomSet } from "@effect/atom-react"
import { useLocation } from "@tanstack/react-router"
import { ArrowDown } from "lucide-react"
import { type ReactNode, type RefObject, useContext, useEffect, useRef } from "react"
import { feedRefreshAtom, refreshFeedsAtom } from "../../app/feedRefresh.ts"
import { listScrollSelector } from "../../lib/listScroll.ts"
import { desktopBuild } from "../shell/DesktopPanes.tsx"
import {
  nextWheelPull,
  touchPullArmed,
  touchPullDistance,
  wheelPullArmed,
  wheelIdleMs
} from "./pullToRefreshGestures.ts"

const areaSelector = "[data-pull-to-refresh]"
const excluded = 'aside, dialog, [role="dialog"], [role="alertdialog"], [role="menu"], [inert]'
const touchExcluded =
  'input, select, textarea, [contenteditable], [draggable="true"], [data-episode-swipe-ignore]'
const maxPullOffset = 60

function listArea(target: EventTarget | null, main: HTMLElement, scroller: Element) {
  if (!(target instanceof Element) || !main.contains(target) || target.closest(excluded)) return
  if (!scroller.contains(target)) return
  // A short list leaves empty page below it; a pull there is for the same list.
  const area =
    target.closest<HTMLElement>(areaSelector) ?? main.querySelector<HTMLElement>(areaSelector)
  if (!area || area.dataset.pullToRefresh !== "") return
  for (
    let node: Element | null = target;
    node && node !== main && node !== scroller;
    node = node.parentElement
  ) {
    if (
      node.scrollHeight > node.clientHeight &&
      /^(auto|scroll)$/.test(getComputedStyle(node).overflowY)
    ) {
      return
    }
  }
  return area
}

/** Place the browser's pull indicator at the top of the content it moves. */
export function PullListContents({ children }: { readonly children: ReactNode }) {
  if (desktopBuild) return children
  return (
    <div data-pull-motion="" className="relative">
      <div className="pointer-events-none absolute inset-x-0 top-0 z-10 h-(--pull-distance) overflow-clip data-pinned:fixed motion-reduce:overflow-visible">
        <div
          data-pull-indicator=""
          hidden
          className="group absolute bottom-1 left-1/2 grid size-8 -translate-x-1/2 place-items-center rounded-full border bg-card text-muted-foreground shadow data-armed:border-primary data-armed:text-primary motion-reduce:fixed motion-reduce:inset-auto motion-reduce:top-(--cue-top) motion-reduce:right-(--cue-right) motion-reduce:flex motion-reduce:h-auto motion-reduce:w-max motion-reduce:translate-x-0 motion-reduce:items-center motion-reduce:gap-1.5 motion-reduce:px-3 motion-reduce:py-1.5 motion-reduce:text-small motion-reduce:font-medium"
        >
          <ArrowDown aria-hidden="true" className="size-4" />
          <span className="hidden motion-reduce:grid" aria-live="polite">
            <span className="col-start-1 row-start-1 group-data-armed:invisible">Keep pulling</span>
            <span className="invisible col-start-1 row-start-1 group-data-armed:visible">
              Release to refresh
            </span>
          </span>
        </div>
      </div>
      <div data-pull-content="">{children}</div>
    </div>
  )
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
  const pathname = useLocation({ select: (location) => (desktopBuild ? "" : location.pathname) })
  useEffect(() => {
    const main = root.current
    if (!main) return
    const listeners = new AbortController()
    const passive = { capture: true, passive: true, signal: listeners.signal } as const
    let finger: Finger | undefined
    let wheel: ReturnType<typeof nextWheelPull> | undefined
    let wheelArea: HTMLElement | undefined
    let wheelTimer: ReturnType<typeof setTimeout> | undefined
    let motion: HTMLElement | undefined
    let browserHint: HTMLElement | undefined
    const scroller = () => main.querySelector(listScrollSelector) ?? document.documentElement

    const atTop = () =>
      scroller().scrollTop <= 0 &&
      // While pinch-zoomed, a drag pans the page and scrollTop can stay 0 below its top.
      (window.visualViewport?.scale ?? 1) <= 1
    const canPull = () =>
      atTop() &&
      registry.get(feedRefreshAtom).kind !== "running" &&
      !registry.get(refreshFeedsAtom).waiting &&
      window.getSelection()?.isCollapsed !== false

    const hidePull = () => {
      const hint = desktopBuild ? indicator.current : browserHint
      if (hint) hint.hidden = true
      motion?.removeAttribute("data-pulling")
      motion?.style.removeProperty("--pull-distance")
      motion?.style.removeProperty("--cue-top")
      motion?.style.removeProperty("--cue-right")
      browserHint?.parentElement?.removeAttribute("data-pinned")
      motion = undefined
      browserHint = undefined
    }
    const showPull = (area: HTMLElement, distance: number, armed: boolean) => {
      if (!desktopBuild && !motion) {
        motion = area.querySelector<HTMLElement>("[data-pull-motion]") ?? undefined
        browserHint = motion?.querySelector<HTMLElement>("[data-pull-indicator]") ?? undefined
        motion?.setAttribute("data-pulling", "")
        if (motion) {
          const scroll = scroller()
          const viewport = document.documentElement
          const stack =
            Number.parseFloat(getComputedStyle(viewport).getPropertyValue("--bottom-stack")) || 0
          const bottom =
            scroll === viewport ? window.innerHeight - stack : scroll.getBoundingClientRect().bottom
          const top = motion.getBoundingClientRect().top
          if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
            // Anchor the reduced-motion cue to the header, even when expanded settings
            // put the list off screen. Measure once, never on each move.
            const header = area.querySelector("header")?.getBoundingClientRect()
            motion.style.setProperty("--cue-top", `${Math.max(8, (header?.bottom ?? top) - 38)}px`)
            motion.style.setProperty(
              "--cue-right",
              `${viewport.clientWidth - (header?.right ?? viewport.clientWidth) + 20}px`
            )
          }
          // Expanded podcast settings can push the Episodes below the visible page.
          browserHint?.parentElement?.toggleAttribute(
            "data-pinned",
            top < 0 || top + maxPullOffset > bottom
          )
        }
      }
      const hint = desktopBuild ? indicator.current : browserHint
      if (!hint) return
      hint.hidden = false
      const moving = motion ?? hint
      moving.style.setProperty("--pull-distance", `${Math.min(distance / 2, maxPullOffset)}px`)
      hint.toggleAttribute("data-armed", armed)
    }
    const commit = (area: HTMLElement) => {
      const { refreshSubscription, refreshTitle } = area.dataset
      refresh(
        refreshSubscription && refreshTitle !== undefined
          ? { subscriptionId: refreshSubscription, title: refreshTitle }
          : "start"
      )
    }
    const cancelTouch = () => {
      if (!finger) return
      finger = undefined
      hidePull()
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
      showPull(finger.area, distance, touchPullArmed(distance))
    }

    // Chrome decides as a finger lands whether the page may hold its scrolling back, so this
    // listener has to be there already. Below the top it is gone and scrolling never waits.
    const watchMoves = (event?: Event) => {
      const scroll = scroller()
      if (event && event.target !== scroll && event.target !== document) return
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
        if (motion) {
          clearTimeout(wheelTimer)
          hidePull()
        }
        if (event.touches.length !== 1 || !(event.target instanceof Element)) return
        const target = event.target
        if (target.closest(touchExcluded)) return
        const area = listArea(target, main, scroller())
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
        const pulled =
          finger &&
          event.touches.length === 0 &&
          touchPullArmed(finger.distance) &&
          sameList(finger) &&
          canPull() &&
          finger.area
        cancelTouch()
        if (pulled) commit(pulled)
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
          const area = listArea(event.target, main, scroller())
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
        if (!wheelArea || finger) return
        if (wheelPullArmed(wheel)) {
          hidePull()
          commit(wheelArea)
        } else if (!desktopBuild) {
          clearTimeout(wheelTimer)
          if (wheel.distance === null) hidePull()
          else {
            showPull(wheelArea, wheel.distance, false)
            wheelTimer = setTimeout(hidePull, wheelIdleMs)
          }
        }
      },
      passive
    )
    return () => {
      cancelTouch()
      clearTimeout(wheelTimer)
      hidePull()
      window.removeEventListener("touchmove", moveTouch, true)
      listeners.abort()
    }
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- A new screen may have a fresh scroller at the top.
  }, [refresh, registry, root, pathname])

  if (!desktopBuild) return null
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
