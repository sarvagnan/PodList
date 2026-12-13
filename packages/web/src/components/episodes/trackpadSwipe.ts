export type TrackpadScroll = {
  readonly phase: "began" | "changed" | "ended" | "cancelled"
  readonly x: number
  readonly y: number
  readonly dx: number
  readonly dy: number
}

export const intentDistance = 10
export const horizontal = (x: number, y: number) => Math.abs(x) > Math.abs(y) * 1.2

type Swipe = {
  move: (offset: number, hasHorizontalIntent: boolean) => void
  end: (commit: boolean) => void
}

export function trackpadSwipe<Row>(
  rowAt: (x: number, y: number) => Row | undefined,
  begin: (row: Row, offset: number) => Swipe | undefined
) {
  let gesture: { row: Row; x: number; y: number; swipe?: Swipe } | undefined

  const end = (commit: boolean) => {
    const active = gesture?.swipe
    gesture = undefined
    active?.end(commit)
  }

  return {
    cancel: () => end(false),
    scroll({ phase, x, y, dx, dy }: TrackpadScroll) {
      if (phase === "ended" || phase === "cancelled") {
        end(phase === "ended")
        return
      }
      if (phase === "began") {
        end(false)
        const row = rowAt(x, y)
        if (row !== undefined) gesture = { row, x: 0, y: 0 }
      }
      if (!gesture) return
      // Cocoa deltas follow the content, like the offset of the row.
      gesture.x += dx
      gesture.y += dy
      const hasHorizontalIntent = horizontal(gesture.x, gesture.y)
      if (!gesture.swipe) {
        if (Math.max(Math.abs(gesture.x), Math.abs(gesture.y)) < intentDistance) return
        const swipe = hasHorizontalIntent ? begin(gesture.row, gesture.x) : undefined
        if (!swipe) {
          end(false)
          return
        }
        gesture.swipe = swipe
      }
      gesture.swipe.move(gesture.x, hasHorizontalIntent)
    }
  }
}
