import { episodeSwipe } from "../../lib/remembered.ts"
import type { SwipeAction, SwipeDirection } from "../../lib/swipeActions.ts"
import { isSwipeBlocked, resolveSwipeCommand, swipeCommands } from "./episodeSwipeCommands.ts"
import { horizontal, intentDistance, type TrackpadScroll, trackpadSwipe } from "./trackpadSwipe.ts"

const commitDistance = 84
const browserEdge = 24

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
    move(offset: number, hasHorizontalIntent = true) {
      const distance = directionOf(offset) === direction ? Math.abs(offset) : 0
      armed = hasHorizontalIntent && distance >= commitDistance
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

/** Swipe offsets never update React state. */
export function listenForEpisodeSwipes(
  root: HTMLElement,
  {
    reveal,
    onTrackpadScroll
  }: {
    reveal: Reveal
    onTrackpadScroll?: (listener: (sample: TrackpadScroll) => void) => () => void
  }
) {
  const listeners = new AbortController()
  const passive = { passive: true, capture: true, signal: listeners.signal }
  let finger: { id: number; row: HTMLElement; x: number; y: number; swipe?: Swipe } | undefined
  let blockTouchClick = false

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
  const hasSelectedText = () => window.getSelection()?.isCollapsed === false
  const trackpad =
    onTrackpadScroll &&
    trackpadSwipe((x, y) => rowFor(document.elementFromPoint(x, y), sharedIgnore), begin)
  const detachTrackpad =
    trackpad &&
    onTrackpadScroll?.((sample) => {
      if (finger || ((sample.phase === "began" || sample.phase === "ended") && hasSelectedText()))
        trackpad.cancel()
      else trackpad.scroll(sample)
    })
  if (trackpad) {
    for (const event of ["blur", "pointerdown", "dragstart", "contextmenu"])
      window.addEventListener(event, trackpad.cancel, passive)
    document.addEventListener(
      "selectionchange",
      () => {
        if (hasSelectedText()) trackpad.cancel()
      },
      passive
    )
  }
  const finishTouch = (commit: boolean) => {
    const active = finger?.swipe
    finger = undefined
    active?.end(commit)
  }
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
      finger = { id: event.pointerId, row, x, y: event.clientY }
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
  window.addEventListener("blur", () => finishTouch(false), passive)
  return () => {
    listeners.abort()
    detachTrackpad?.()
    trackpad?.cancel()
    finishTouch(false)
  }
}
