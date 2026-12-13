const intentDistance = 10
const longPressMs = 350
const touchThreshold = 72
const wheelThreshold = 80
export const wheelIdleMs = 180

export function touchPullDistance(peak: number, x: number, y: number, elapsed: number) {
  if (peak === 0) {
    if (elapsed >= longPressMs) return null
    if (Math.max(Math.abs(x), Math.abs(y)) < intentDistance) return 0
    if (y <= Math.abs(x) * 1.2) return null
  }
  // Allow a little jitter while holding, but cancel a deliberate move back up.
  return y <= 0 || y < peak - intentDistance ? null : y
}

export const touchPullArmed = (distance: number) => distance >= touchThreshold

type WheelPull = { readonly timeStamp: number; readonly distance: number | null }
type WheelSample = Pick<WheelEvent, "timeStamp" | "deltaMode" | "deltaX" | "deltaY" | "ctrlKey"> & {
  readonly wheelDeltaY?: number
}

export function nextWheelPull(
  previous: WheelPull | undefined,
  { timeStamp, deltaMode, deltaX, deltaY, ctrlKey, wheelDeltaY = 0 }: WheelSample,
  canPull: (starting: boolean) => boolean
): WheelPull {
  const starting = previous === undefined || timeStamp - previous.timeStamp >= wheelIdleMs
  const distance = starting ? 0 : previous.distance
  if (
    distance === null ||
    distance >= wheelThreshold ||
    ctrlKey ||
    deltaMode !== 0 ||
    -deltaY <= Math.abs(deltaX) ||
    // A trackpad's whole wheelDeltaY is three times its deltaY, which can have a fraction.
    Math.abs(wheelDeltaY + 3 * deltaY) >= 3 ||
    // A mouse wheel moves in whole notches of 120, which can match the trackpad ratio.
    (starting && wheelDeltaY % 120 === 0) ||
    !canPull(starting)
  ) {
    return { timeStamp, distance: null }
  }
  return { timeStamp, distance: distance - deltaY }
}

export const wheelPullArmed = (pull: WheelPull) =>
  pull.distance !== null && pull.distance >= wheelThreshold
