// Links to share: the page on the PodList server. In the Mac app the page's own
// address is app://podlist, which opens nowhere else, so it asks the shell for the server.

import { type PodListLink, podListLinkForPath } from "./podListLink.ts"

export type DesktopAppearance = "system" | "light" | "dark"

declare global {
  interface Window {
    podlistBringOverSource?: {
      readonly snapshot: () => Promise<unknown>
      readonly audioInfo: (id: string) => Promise<{ bytes: number; type: string }>
      readonly audioChunk: (id: string, offset: number, length: number) => Promise<ArrayBuffer>
    }
    podlistFlushPlayback?: () => Promise<void>
    readonly podlistApp?: {
      readonly onTrackpadScroll?: (
        listener: (sample: import("../components/episodes/trackpadSwipe.ts").TrackpadScroll) => void
      ) => () => void
      readonly links?: {
        readonly take: () => Promise<ReadonlyArray<PodListLink>>
        readonly onAvailable: (listener: () => void) => () => void
      }
      readonly opml?: {
        readonly take: () => Promise<
          ReadonlyArray<{ name: string; bytes: Uint8Array } | { name: string; error: string }>
        >
        readonly onAvailable: (listener: () => void) => () => void
      }
      readonly standalone?: boolean
      readonly bringOverSource?: boolean
      readonly bringOver?: {
        readonly offer: () => Promise<{
          readonly address: string
          readonly automatic: boolean
        } | null>
        readonly dismissOffer: () => Promise<void>
        readonly snapshot: () => Promise<unknown>
        readonly closeSource: () => Promise<void>
      }
      readonly automation?: {
        readonly status: () => Promise<
          import("../automation/AutomationSettings.tsx").AutomationStatus
        >
        readonly setEnabled: (
          enabled: boolean
        ) => Promise<import("../automation/AutomationSettings.tsx").AutomationStatus>
        readonly onCall: (
          call: (name: string, args: Record<string, unknown>) => Promise<unknown>
        ) => () => void
      }
      readonly server: () => Promise<string | null>
      readonly appearance?: {
        readonly get: () => Promise<DesktopAppearance>
        readonly set: (appearance: DesktopAppearance) => Promise<void>
      }
      readonly connection?: {
        readonly settings: () => Promise<{
          readonly address: string | null
          readonly managed: boolean
        }>
        readonly changeServer: () => Promise<void>
        readonly disconnect: () => Promise<void>
      }
      readonly setFeedRefreshMenu?: (running: boolean) => void
      readonly setCreatedView?: (available: boolean) => void
      readonly setRestoredEntries?: (available: boolean) => void
      readonly setPaneMenu?: (sidebar: boolean, inspector: boolean, canToggle: boolean) => void
      /** Names the steps Edit › Undo and Redo will act on, in the Mac app's menu. */
      readonly setUndoRedo?: (undo: string | null, redo: string | null, editing: boolean) => void
    }
  }
}

/** The Mac app (Electron), whose right-click menus are native. */
export const inMacApp = typeof navigator !== "undefined" && navigator.userAgent.includes("Electron")

const origin = async () => (await window.podlistApp?.server()) ?? window.location.origin

/** A page of the app as a link that opens anywhere: on the PodList server. */
export const shareLink = async (path: string) =>
  (import.meta.env.MODE === "desktop" ? podListLinkForPath(path) : null) ??
  new URL(path, await origin()).href

export const episodeLink = (episodeId: string) =>
  shareLink(`/episodes/${encodeURIComponent(episodeId)}`)
