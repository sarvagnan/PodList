// The setup page gets the connect bridge. The web app gets the server's address, so a
// link it shares opens on the phone too (app:// opens nowhere), and names the steps
// Edit › Undo and Redo act on.
const { contextBridge, ipcRenderer } = require("electron")

if (location.protocol === "file:") {
  /** @type {Window["podlist"]} */
  const setupBridge = {
    connect: (address) => ipcRenderer.invoke("podlist:connect", address),
    setup: () => ipcRenderer.invoke("podlist:setup"),
    startStandalone: () => ipcRenderer.invoke("podlist:start-standalone"),
    cancel: () => ipcRenderer.invoke("podlist:cancel")
  }
  contextBridge.exposeInMainWorld("podlist", setupBridge)
} else if (location.protocol === "app:") {
  contextBridge.exposeInMainWorld("podlistApp", {
    server: () => ipcRenderer.invoke("podlist:server"),
    links: {
      take: () => ipcRenderer.invoke("podlist:take-links"),
      /** @param {() => void} listener */
      onAvailable: (listener) => {
        const handle = () => listener()
        ipcRenderer.on("podlist:links-available", handle)
        return () => ipcRenderer.removeListener("podlist:links-available", handle)
      }
    },
    opml: {
      take: () => ipcRenderer.invoke("podlist:take-opml"),
      /** @param {() => void} listener */
      onAvailable: (listener) => {
        const handle = () => listener()
        ipcRenderer.on("podlist:opml-available", handle)
        return () => ipcRenderer.removeListener("podlist:opml-available", handle)
      }
    },
    standalone: process.argv.includes("--podlist-standalone"),
    ...(process.argv.includes("--podlist-trackpad")
      ? {
          /** @param {(sample: import("../../web/src/components/episodes/trackpadSwipe.ts").TrackpadScroll) => void} listener */
          onTrackpadScroll: (listener) => {
            /** @param {import("electron").IpcRendererEvent} _event
             * @param {import("../../web/src/components/episodes/trackpadSwipe.ts").TrackpadScroll} sample */
            const handle = (_event, sample) => listener(sample)
            ipcRenderer.on("podlist:trackpad-scroll", handle)
            return () => ipcRenderer.removeListener("podlist:trackpad-scroll", handle)
          }
        }
      : {}),
    bringOverSource: process.argv.includes("--podlist-bring-over-source"),
    bringOver: {
      offer: () => ipcRenderer.invoke("podlist:bring-over-offer"),
      dismissOffer: () => ipcRenderer.invoke("podlist:dismiss-bring-over-offer"),
      snapshot: () => ipcRenderer.invoke("podlist:bring-over-snapshot"),
      closeSource: () => ipcRenderer.invoke("podlist:close-bring-over-source")
    },
    appearance: {
      get: () => ipcRenderer.invoke("podlist:appearance"),
      /** @param {"system" | "light" | "dark"} appearance */
      set: (appearance) => ipcRenderer.invoke("podlist:set-appearance", appearance)
    },
    connection: {
      settings: () => ipcRenderer.invoke("podlist:connection-settings"),
      changeServer: () => ipcRenderer.invoke("podlist:change-server"),
      disconnect: () => ipcRenderer.invoke("podlist:disconnect")
    },
    automation: {
      status: () => ipcRenderer.invoke("podlist:automation-status"),
      /** @param {boolean} enabled */
      setEnabled: (enabled) => ipcRenderer.invoke("podlist:automation-enabled", enabled),
      /** @param {(name: string, args: Record<string, unknown>) => Promise<unknown>} call */
      onCall: (call) => {
        /**
         * @param {import("electron").IpcRendererEvent} _event
         * @param {number} id
         * @param {string} name
         * @param {Record<string, unknown>} args
         */
        const listener = async (_event, id, name, args) => {
          try {
            ipcRenderer.send("podlist:automation-reply", id, await call(name, args), null)
          } catch (error) {
            ipcRenderer.send(
              "podlist:automation-reply",
              id,
              null,
              error instanceof Error ? error.message : String(error)
            )
          }
        }
        ipcRenderer.on("podlist:automation-call", listener)
        ipcRenderer.send("podlist:automation-ready", true)
        return () => {
          ipcRenderer.removeListener("podlist:automation-call", listener)
          ipcRenderer.send("podlist:automation-ready", false)
        }
      }
    },
    /** @param {boolean} running */
    setFeedRefreshMenu: (running) => ipcRenderer.send("podlist:feed-refresh", running),
    /** @param {boolean} available */
    setCreatedView: (available) => ipcRenderer.send("podlist:created-view", available),
    /** @param {boolean} available */
    setRestoredEntries: (available) => ipcRenderer.send("podlist:restored-entries", available),
    /**
     * @param {boolean} sidebar
     * @param {boolean} inspector
     * @param {boolean} canToggle
     */
    setPaneMenu: (sidebar, inspector, canToggle) =>
      ipcRenderer.send("podlist:pane-menu", sidebar, inspector, canToggle),
    /**
     * @param {string | null} undo
     * @param {string | null} redo
     * @param {boolean} editing
     */
    setUndoRedo: (undo, redo, editing) => ipcRenderer.send("podlist:undo-redo", undo, redo, editing)
  })
}
