import { createRequire } from "node:module"
import { join } from "node:path"
import { app } from "electron"
import type { TrackpadScroll } from "../../web/src/components/episodes/trackpadSwipe.ts"

type Trackpad = {
  start(
    view: Buffer,
    receive: (phase: TrackpadScroll["phase"], x: number, y: number, dx: number, dy: number) => void
  ): void
  stop(): void
}

export function loadTrackpad(): Trackpad | undefined {
  if (process.platform !== "darwin") return
  try {
    const directory = app.isPackaged ? process.resourcesPath : join(import.meta.dirname, "../build")
    return createRequire(import.meta.url)(join(directory, "podlist-trackpad.node")) as Trackpad
  } catch (error) {
    console.warn("Could not load the PodList trackpad monitor.", error)
  }
}
