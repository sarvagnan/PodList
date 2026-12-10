import { Layer } from "effect"
import { desktopStandalone } from "../lib/desktopSession.ts"
import { Player } from "../platform/Player.ts"
import { type LiveCursors, LiveSync, type LiveSyncHandle } from "../sync/SyncEngine.ts"
import { LiveConnection } from "./LiveConnection.ts"
import { localClientLayer } from "./LocalClient.ts"

export { TabGate as ClientGate } from "../app/TabGate.tsx"
export const localClient = true
export const playerLayer = Player.layerWeb

const isValidCursors = (value: unknown): value is LiveCursors =>
  typeof value === "object" &&
  value !== null &&
  "state" in value &&
  "library" in value &&
  Number.isSafeInteger(value.state) &&
  (value.state as number) >= 0 &&
  Number.isSafeInteger(value.library) &&
  (value.library as number) >= 0

const fetchCursors = async (origin: string): Promise<LiveCursors> => {
  const response = await fetch(new URL("/api/live/cursors", origin).href)
  if (!response.ok) throw new Error(`HTTP ${response.status}`)
  const body: unknown = await response.json()
  if (!isValidCursors(body)) throw new Error("Invalid live cursors")
  return body
}

/**
 * Wires WebSocket cursor notifications via LiveConnection for HTTP(S) origins, and falls
 * back to lightweight `/api/live/cursors` checks for Electron's `app://` protocol proxy.
 */
export const desktopLiveSync = (origin: string): LiveSyncHandle => {
  const checkCursors = () => fetchCursors(origin)
  let supportsWebSocket = false
  try {
    supportsWebSocket = /^https?:$/i.test(new URL(origin).protocol)
  } catch {
    supportsWebSocket = false
  }
  if (!supportsWebSocket) return { checkCursors }

  return {
    checkCursors,
    start: (getCursors, listener) => {
      let wsConnected = false
      let fromPoll = false
      const live = new LiveConnection(
        origin,
        getCursors,
        (cursors, reset) => {
          if (fromPoll) {
            fromPoll = false
            if (wsConnected) {
              wsConnected = false
              listener.onConnectionChange(false)
            }
            listener.onCursors(cursors, { reset: false, connected: false })
            return
          }
          if (!wsConnected) {
            wsConnected = true
            listener.onConnectionChange(true)
          }
          listener.onCursors(cursors, { reset, connected: true })
        },
        async () => {
          if (wsConnected) {
            wsConnected = false
            listener.onConnectionChange(false)
          }
          const cursors = await checkCursors()
          fromPoll = true
          return cursors
        },
        () => {
          if (wsConnected) {
            wsConnected = false
            listener.onConnectionChange(false)
          }
        }
      )
      live.start()
      return () => live.stop()
    }
  }
}

export const clientLayer = (options: Parameters<typeof localClientLayer>[0]) =>
  desktopStandalone
    ? localClientLayer(options)
    : localClientLayer(options).pipe(
        Layer.provide(Layer.succeed(LiveSync, desktopLiveSync(options.origin)))
      )
