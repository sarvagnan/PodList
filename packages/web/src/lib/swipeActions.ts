export const swipeChoices = {
  play: "Play",
  star: "Star",
  played: "Mark Played",
  add: "Add to Playlist",
  download: "Download",
  none: "None"
} as const

export type SwipeAction = keyof typeof swipeChoices
export type SwipeDirection = "right" | "left"

export const isSwipeAction = (value: string | null): value is SwipeAction =>
  value !== null && Object.hasOwn(swipeChoices, value)

export const hasTouchInput = () => typeof navigator !== "undefined" && navigator.maxTouchPoints > 0
