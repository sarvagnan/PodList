import { describe, expect, it, vi } from "vitest"
import { type TrackpadScroll, trackpadSwipe } from "./trackpadSwipe.ts"

function fixture() {
  const move = vi.fn()
  const end = vi.fn()
  const begin = vi.fn(() => ({ move, end }))
  const rowAt = vi.fn((x: number) => (x === 100 ? "episode" : undefined))
  const trackpad = trackpadSwipe(rowAt, begin)
  const scroll = (phase: TrackpadScroll["phase"], dx = 0, dy = 0, x = 100) =>
    trackpad.scroll({ phase, x, y: 200, dx, dy })
  return { begin, move, end, rowAt, scroll, cancel: trackpad.cancel }
}

describe("trackpad Episode swipes", () => {
  it.each([-1, 1])("accumulates slow movement in direction %s and ends once on lift", (sign) => {
    const { begin, move, end, rowAt, scroll } = fixture()
    scroll("began")
    for (let i = 0; i < 9; i++) scroll("changed", sign, 0, 300)
    expect(begin).not.toHaveBeenCalled()
    scroll("changed", sign, 0, 300)
    expect(begin).toHaveBeenCalledExactlyOnceWith("episode", 10 * sign)
    scroll("changed", 90 * sign, 2, 300)
    expect(move).toHaveBeenLastCalledWith(100 * sign, true)
    expect(end).not.toHaveBeenCalled()
    scroll("ended")
    scroll("changed", 200 * sign)
    scroll("ended")
    expect(end).toHaveBeenCalledExactlyOnceWith(true)
    expect(rowAt).toHaveBeenCalledExactlyOnceWith(100, 200)
  })

  it("keeps the axis and row chosen at the start", () => {
    const { begin, scroll } = fixture()
    scroll("changed", 120)
    scroll("ended")
    scroll("began", 0, 0, 300)
    scroll("changed", 120)
    scroll("ended")
    scroll("began", 2, 6)
    scroll("changed", 2, 6)
    scroll("changed", 120)
    scroll("ended")
    expect(begin).not.toHaveBeenCalled()
  })

  it("forwards reversal and cancels on interruption or a fresh start", () => {
    const { scroll, move, end, cancel } = fixture()
    scroll("began", -40)
    scroll("changed", -60)
    scroll("changed", 95)
    expect(move).toHaveBeenLastCalledWith(-5, true)
    scroll("cancelled")
    scroll("ended")
    scroll("began", 100)
    cancel()
    scroll("began", 120)
    scroll("began", 0, 0, 300)
    scroll("ended")
    expect(end.mock.calls).toEqual([[false], [false], [false]])
  })

  it("updates horizontal intent as the same swipe changes direction", () => {
    const { scroll, move, end } = fixture()
    scroll("began", 100)
    scroll("changed", 10, 120)
    scroll("changed", 0, -120)
    expect(move.mock.calls).toEqual([
      [100, true],
      [110, false],
      [110, true]
    ])
    scroll("ended")
    expect(end).toHaveBeenCalledExactlyOnceWith(true)
  })
})
