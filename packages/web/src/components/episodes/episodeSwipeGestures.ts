import { episodeSwipe } from "../../lib/remembered.ts"
import type { SwipeAction, SwipeDirection } from "../../lib/swipeActions.ts"
import { isSwipeBlocked, resolveSwipeCommand, swipeCommands } from "./episodeSwipeCommands.ts"

const intentDistance = 10
const commitDistance = 84
const browserEdge = 24
const wheelIntentDistance = 4
// WheelEvent has no finger-up or momentum phase. Treat a continuous burst, including
// its inertial tail, as one gesture and release only after a pause in the events.
const wheelQuietTime = 180

type Command = NonNullable<ReturnType<typeof resolveSwipeCommand>>
type Reveal = (
  row: HTMLElement,
  direction: SwipeDirection,
  command: Command
) => {
  move: (offset: number, armed: boolean) => void
  close: () => void
}

type Swipe = ReturnType<typeof startSwipe>

const directionOf = (offset: number): SwipeDirection => (offset > 0 ? "right" : "left")
const horizontal = (x: number, y: number) => Math.abs(x) > Math.abs(y) * 1.2

function startSwipe(
  row: HTMLElement,
  direction: SwipeDirection,
  choice: SwipeAction,
  command: Command,
  reveal: Reveal
) {
  const visual = reveal(row, direction, command)
  let armed = false
  return {
    move(offset: number) {
      const distance = directionOf(offset) === direction ? Math.abs(offset) : 0
      armed = distance >= commitDistance
      visual.move(Math.min(distance, 140) * (direction === "right" ? 1 : -1), armed)
    },
    end(commit: boolean) {
      visual.close()
      if (!commit || !armed || !row.isConnected || episodeSwipe.get(direction) !== choice) return
      const latest = resolveSwipeCommand(swipeCommands(row), choice)
      // If another edit changed the action (e.g. Star became Unstar), cancel the old preview.
      if (latest?.label === command.label && latest.Icon === command.Icon) latest.run()
    }
  }
}

/** One handler for the rows in the main pane. Swipe offsets never update React state. */
export function listenForEpisodeSwipes(
  root: HTMLElement,
  { touch, trackpad, reveal }: { touch: boolean; trackpad: boolean; reveal: Reveal }
) {
  const listeners = new AbortController()
  const passive = { passive: true, capture: true, signal: listeners.signal }
  let finger: { id: number; row: HTMLElement; x: number; y: number; swipe?: Swipe } | undefined
  let blockTouchClick = false
  let wheel: { swipe?: Swipe; offset: number } | undefined
  let wheelTimer: ReturnType<typeof setTimeout> | undefined

  const rowFor = (target: EventTarget | null, ignored: string) => {
    if (!(target instanceof Element) || target.closest(ignored)) return
    const row = target.closest<HTMLElement>("[data-episode-swipe-row]")
    if (row && root.contains(row) && !isSwipeBlocked(row)) return row
  }
  const begin = (row: HTMLElement, offset: number) => {
    if (!root.contains(row)) return
    const direction = directionOf(offset)
    const choice = episodeSwipe.get(direction)
    if (choice === "none") return
    const command = resolveSwipeCommand(swipeCommands(row), choice)
    if (command) return startSwipe(row, direction, choice, command, reveal)
  }

  const sharedIgnore = "input, select, textarea, [contenteditable], [data-episode-swipe-ignore]"
  // The non-passive listener exists only during a candidate touch. It claims horizontal
  // movement after intent locks and leaves ordinary vertical, pinch and edge gestures native.
  const stopNativePan = (event: TouchEvent) => {
    if (finger?.swipe && event.touches.length === 1 && event.cancelable) event.preventDefault()
  }
  const finishTouch = (commit: boolean) => {
    const active = finger?.swipe
    finger = undefined
    window.removeEventListener("touchmove", stopNativePan, true)
    active?.end(commit)
  }
  const finishWheel = (commit: boolean) => {
    const active = wheel?.swipe
    wheel = undefined
    clearTimeout(wheelTimer)
    active?.end(commit)
  }
  const cancel = () => {
    finishTouch(false)
    finishWheel(false)
  }

  if (touch) {
    window.addEventListener(
      "pointerdown",
      (event) => {
        blockTouchClick = false
        finishTouch(false)
        if (event.pointerType !== "touch" || !event.isPrimary) return
        const x = event.clientX
        if (x < browserEdge || x > window.innerWidth - browserEdge) return
        const row = rowFor(event.target, `${sharedIgnore}, button, label`)
        if (row === undefined) return
        finishWheel(false)
        finger = { id: event.pointerId, row, x, y: event.clientY }
        window.addEventListener("touchmove", stopNativePan, { capture: true, passive: false })
      },
      passive
    )
    window.addEventListener(
      "pointermove",
      (event) => {
        if (!finger || finger.id !== event.pointerId) return
        const x = event.clientX - finger.x
        const y = event.clientY - finger.y
        if (!finger.swipe) {
          if (Math.max(Math.abs(x), Math.abs(y)) < intentDistance) return
          const swipe = horizontal(x, y) ? begin(finger.row, x) : undefined
          if (swipe === undefined) {
            finishTouch(false)
            return
          }
          finger.swipe = swipe
          blockTouchClick = true
        }
        finger.swipe.move(x)
      },
      passive
    )
    window.addEventListener(
      "pointerup",
      (event) => {
        if (event.pointerId === finger?.id) finishTouch(true)
      },
      passive
    )
    window.addEventListener(
      "pointercancel",
      (event) => {
        if (event.pointerId === finger?.id) finishTouch(false)
      },
      passive
    )
    root.addEventListener(
      "click",
      (event) => {
        if (!blockTouchClick || event.detail === 0) return
        blockTouchClick = false
        event.preventDefault()
        event.stopPropagation()
      },
      { capture: true, signal: listeners.signal }
    )
    root.addEventListener("contextmenu", () => finishTouch(false), passive)
  }

  if (trackpad)
    root.addEventListener(
      "wheel",
      (event) => {
        if (event.ctrlKey || event.metaKey || event.altKey || event.shiftKey || finger) {
          finishWheel(false)
          return
        }
        if (event.deltaMode !== WheelEvent.DOM_DELTA_PIXEL) return
        // Scroll deltas describe the viewport movement. Move the row with the content.
        const x = -event.deltaX
        if (!wheel) {
          if (Math.max(Math.abs(x), Math.abs(event.deltaY)) < wheelIntentDistance) return
          const row = rowFor(event.target, sharedIgnore)
          const swipe =
            row && event.cancelable && horizontal(x, event.deltaY) ? begin(row, x) : undefined
          // Even a vertical or unavailable gesture owns its axis until the burst ends.
          wheel = swipe ? { offset: 0, swipe } : { offset: 0 }
        }
        clearTimeout(wheelTimer)
        wheelTimer = setTimeout(() => finishWheel(true), wheelQuietTime)
        if (!wheel.swipe) return
        event.preventDefault()
        wheel.offset += x
        wheel.swipe.move(wheel.offset)
      },
      { passive: false, signal: listeners.signal }
    )
  window.addEventListener("blur", cancel, passive)
  return () => {
    listeners.abort()
    cancel()
  }
}
