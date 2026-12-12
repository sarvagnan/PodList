import { describe, expect, test } from "vitest"
import {
  nextWheelPull,
  touchPullArmed,
  touchPullDistance,
  wheelPullArmed
} from "./pullToRefreshGestures.ts"

describe("touch pull", () => {
  test("waits for intent and only accepts a clear downward movement", () => {
    expect(touchPullDistance(0, 4, 8, 30)).toBe(0)
    expect(touchPullDistance(0, 16, 12, 40)).toBeNull()
    expect(touchPullDistance(0, 0, -20, 40)).toBeNull()
    expect(touchPullDistance(0, 3, 20, 40)).toBe(20)
    expect(touchPullDistance(0, 3, 20, 500)).toBeNull()
  })

  test("arms after a long pull and cancels a reversal", () => {
    expect(touchPullArmed(36)).toBe(false)
    expect(touchPullArmed(90)).toBe(true)
    expect(touchPullDistance(90, 0, 88, 500)).toBe(88)
    expect(touchPullDistance(90, 0, 74, 500)).toBeNull()
  })
})

const wheel = (timeStamp: number, distance: number) => ({
  timeStamp,
  deltaMode: 0,
  deltaX: 0,
  deltaY: -distance,
  ctrlKey: false,
  wheelDeltaY: 3 * distance
})
const allowed = () => true

describe("trackpad pull", () => {
  test("does not arm when an ongoing gesture reaches the top or enters the list", () => {
    const away = nextWheelPull(undefined, wheel(0, 50), () => false)
    const atTop = nextWheelPull(away, wheel(30, 100), allowed)
    expect(wheelPullArmed(atTop)).toBe(false)
    expect(wheelPullArmed(nextWheelPull(atTop, wheel(300, 100), allowed))).toBe(true)
  })

  test("accumulates upward movement and triggers only once per idle gap", () => {
    const start = nextWheelPull(undefined, wheel(0, 50), allowed)
    expect(wheelPullArmed(start)).toBe(false)
    const armed = nextWheelPull(start, wheel(30, 35), allowed)
    expect(wheelPullArmed(armed)).toBe(true)
    const sameGesture = nextWheelPull(armed, wheel(190, 100), allowed)
    expect(wheelPullArmed(sameGesture)).toBe(false)
    expect(wheelPullArmed(nextWheelPull(sameGesture, wheel(450, 100), allowed))).toBe(true)
  })

  test("accepts the fractional movement Chromium can report", () => {
    const start = nextWheelPull(undefined, { ...wheel(0, 50.4), wheelDeltaY: 151 }, allowed)
    const armed = nextWheelPull(start, { ...wheel(30, 35.7), wheelDeltaY: 107 }, allowed)
    expect(wheelPullArmed(armed)).toBe(true)
  })

  test.each([
    { wheelDeltaY: 120 },
    { deltaY: -40, wheelDeltaY: 120 },
    { deltaMode: 1 },
    { deltaX: -110 },
    { ctrlKey: true },
    { deltaY: 100, wheelDeltaY: -300 }
  ])("ignores mouse wheels, horizontal or downward scroll, and zoom (%j)", (overrides) => {
    const ignored = nextWheelPull(undefined, { ...wheel(0, 100), ...overrides }, allowed)
    expect(wheelPullArmed(ignored)).toBe(false)
    expect(wheelPullArmed(nextWheelPull(ignored, wheel(30, 100), allowed))).toBe(false)
  })
})
