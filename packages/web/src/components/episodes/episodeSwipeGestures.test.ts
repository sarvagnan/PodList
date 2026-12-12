import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { episodeSwipe } from "../../lib/remembered.ts"
import {
  episodeSwipeRef,
  episodeToggleCommands,
  resolveSwipeCommand
} from "./episodeSwipeCommands.ts"
import { listenForEpisodeSwipes } from "./episodeSwipeGestures.ts"

beforeEach(() => {
  localStorage.removeItem("podlist:swipe-right")
  localStorage.removeItem("podlist:swipe-left")
})

const cleanups: Array<() => void> = []
afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup()
  vi.useRealTimers()
})

function fixture(trackpad = false) {
  const list = document.createElement("div")
  const row = document.createElement("div")
  const play = vi.fn()
  const star = vi.fn()
  const move = vi.fn()
  const reveal = vi.fn(() => ({ move, close: vi.fn() }))
  const { ref, ...attrs } = episodeSwipeRef(() => [
    { label: "Play Now", swipe: "play", run: play },
    { label: "Star", swipe: "star", run: star }
  ])
  for (const [attr, value] of Object.entries(attrs)) row.setAttribute(attr, value)
  const unregister = ref(row)
  list.append(row)
  document.body.append(list)
  const detach = listenForEpisodeSwipes(list, { touch: true, trackpad, reveal })
  cleanups.push(() => {
    detach()
    unregister?.()
    list.remove()
  })
  const pointer = (type: string, clientX: number, clientY = 50, pointerType = "touch") =>
    row.dispatchEvent(
      new PointerEvent(`pointer${type}`, {
        bubbles: true,
        isPrimary: true,
        pointerId: 1,
        pointerType,
        clientX,
        clientY
      })
    )
  const wheelSequence = () => {
    // Chromium makes later updates non-cancelable once a native scroll starts.
    let cancelable = true
    return (deltaX: number, deltaY = 0) => {
      const native = row.dispatchEvent(
        new WheelEvent("wheel", { bubbles: true, cancelable, deltaX, deltaY })
      )
      if (native) cancelable = false
      return native
    }
  }
  return { list, play, star, move, reveal, pointer, wheelSequence }
}

describe("Episode swipes", () => {
  it("defaults to Play right and Star left, and remembers each direction independently", () => {
    expect(episodeSwipe.get("right")).toBe("play")
    expect(episodeSwipe.get("left")).toBe("star")
    episodeSwipe.set("right", "played")
    expect(localStorage.getItem("podlist:swipe-right")).toBe("played")
    expect(episodeSwipe.get("right")).toBe("played")
    expect(episodeSwipe.get("left")).toBe("star")
  })

  it("uses the menu wording and icons for the outcome of a toggle", () => {
    const run = vi.fn(async () => {})
    const commands = episodeToggleCommands("episode", false, false, run)
    const star = resolveSwipeCommand(commands, "star")
    const played = resolveSwipeCommand(commands, "played")
    expect(star?.label).toBe("Star")
    expect(played?.label).toBe("Mark Played")
    const toggled = episodeToggleCommands("episode", true, true, run)
    const unstar = resolveSwipeCommand(toggled, "star")
    const unplayed = resolveSwipeCommand(toggled, "played")
    expect(unstar?.label).toBe("Unstar")
    expect(unstar?.Icon).not.toBe(star?.Icon)
    expect(unplayed?.label).toBe("Mark Unplayed")
    expect(unplayed?.Icon).not.toBe(played?.Icon)
    unstar?.run()
    unplayed?.run()
    expect(run.mock.calls).toEqual([
      [{ _tag: "Star", episodeId: "episode", starred: false }],
      [{ _tag: "Played", episodeId: "episode", played: false }]
    ])
  })

  it("commits once on release, and cancels if the finger comes back below the threshold", () => {
    const { pointer, star, move } = fixture()
    pointer("down", 230)
    pointer("move", 125)
    expect(move).toHaveBeenLastCalledWith(-105, true)
    expect(star).not.toHaveBeenCalled()
    pointer("move", 200)
    pointer("up", 200)
    expect(star).not.toHaveBeenCalled()

    pointer("down", 230)
    pointer("move", 125)
    pointer("up", 125)
    pointer("up", 125)
    expect(star).toHaveBeenCalledTimes(1)
  })

  it("leaves vertical intent, edge gestures, and mouse drags alone", () => {
    const { pointer, wheelSequence, reveal } = fixture()
    pointer("down", 230)
    pointer("move", 225, 80)
    pointer("move", 100, 85)
    pointer("up", 100, 85)
    pointer("down", 15)
    pointer("move", 140)
    pointer("up", 140)
    pointer("down", 230, 50, "mouse")
    pointer("move", 125, 50, "mouse")
    pointer("up", 125, 50, "mouse")
    expect(wheelSequence()(100)).toBe(true)
    expect(reveal).not.toHaveBeenCalled()
  })

  it("does not reveal unavailable choices or None, and cancels if selection starts", () => {
    const { list, pointer, reveal, star } = fixture()
    episodeSwipe.set("right", "none")
    episodeSwipe.set("left", "add")
    pointer("down", 230)
    pointer("move", 340)
    pointer("up", 340)
    pointer("down", 230)
    pointer("move", 125)
    pointer("up", 125)
    expect(reveal).not.toHaveBeenCalled()

    episodeSwipe.set("left", "star")
    pointer("down", 230)
    pointer("move", 125)
    list.setAttribute("data-episode-swipe-disabled", "")
    pointer("up", 125)
    expect(reveal).toHaveBeenCalledTimes(1)
    expect(star).not.toHaveBeenCalled()
    pointer("down", 230)
    pointer("move", 125)
    pointer("up", 125)
    expect(reveal).toHaveBeenCalledTimes(1)
  })

  it("runs one action for a captured wheel burst and leaves a vertical burst native", () => {
    vi.useFakeTimers()
    const { play, star, wheelSequence, reveal } = fixture(true)
    const vertical = wheelSequence()
    expect(vertical(1, 25)).toBe(true)
    expect(vertical(2, 25)).toBe(true)
    expect(vertical(110)).toBe(true)
    vi.advanceTimersByTime(200)
    expect(reveal).not.toHaveBeenCalled()

    const wheel = wheelSequence()
    expect(wheel(-50)).toBe(false)
    expect(wheel(-45)).toBe(false)
    for (const delta of [-32, -20, -9, -2]) {
      vi.advanceTimersByTime(60)
      expect(wheel(delta)).toBe(false)
      expect(play).not.toHaveBeenCalled()
    }
    vi.advanceTimersByTime(200)
    expect(play).toHaveBeenCalledTimes(1)
    expect(star).not.toHaveBeenCalled()
  })
})
