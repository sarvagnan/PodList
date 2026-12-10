import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"

const loaders = vi.hoisted(() => ({
  newPlaylist: vi.fn(),
  addPodcast: vi.fn()
}))

vi.mock("../../lib/backLayers.ts", () => ({
  useBackLayers: () => {}
}))

vi.mock("../playlists/NewPlaylistDialog.tsx", () => ({
  NewPlaylistDialog: ({ open, onOpenChange }: { open: boolean; onOpenChange: () => void }) => {
    loaders.newPlaylist()
    return open
      ? createElement(
          "div",
          { role: "dialog", "aria-label": "New Playlist" },
          createElement("button", { type: "button", onClick: onOpenChange }, "Close")
        )
      : null
  }
}))

vi.mock("../library/AddPodcastSheet.tsx", () => ({
  AddPodcastSheet: ({ open, onOpenChange }: { open: boolean; onOpenChange: () => void }) => {
    loaders.addPodcast()
    return open
      ? createElement(
          "div",
          { role: "dialog", "aria-label": "Add podcasts" },
          createElement("button", { type: "button", onClick: onOpenChange }, "Close")
        )
      : null
  }
}))

import { openShortcuts, Shortcuts } from "../feedback/Shortcuts.tsx"
import { RestoreDialog } from "./RestoreDialog.tsx"

const draftStorageKey = "podlist:dialog-draft"

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  loaders.newPlaylist.mockClear()
  loaders.addPodcast.mockClear()
  localStorage.removeItem(draftStorageKey)
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  localStorage.removeItem(draftStorageKey)
})

describe("lazy shell controls", () => {
  it("supports controlled Shortcuts state and closes cleanly via onOpenChange", async () => {
    const onOpenChange = vi.fn()
    await act(async () => {
      root.render(createElement(Shortcuts, { open: true, onOpenChange }))
    })
    const dialog = document.querySelector('[role="dialog"]')
    expect(dialog).not.toBeNull()
    expect(dialog?.textContent).toContain("Keyboard shortcuts")
    expect(dialog?.textContent).toContain("Play or pause")
    const close = dialog?.querySelector<HTMLButtonElement>('button[aria-label="Close"]')
    expect(close).not.toBeNull()
    await act(async () => close?.click())
    expect(onOpenChange).toHaveBeenCalledWith(false)
  })

  it("still opens uncontrolled Shortcuts via podlist:shortcuts event and Cmd/Ctrl-/", async () => {
    await act(async () => {
      root.render(createElement(Shortcuts))
    })
    expect(document.querySelector('[role="dialog"]')).toBeNull()
    await act(async () => {
      openShortcuts()
    })
    expect(document.querySelector('[role="dialog"]')?.textContent).toContain("Keyboard shortcuts")
  })

  it("mounts no lazy dialogs in RestoreDialog when no draft is saved", async () => {
    await act(async () => {
      root.render(createElement(RestoreDialog))
    })
    expect(host.innerHTML).toBe("")
    expect(loaders.newPlaylist).not.toHaveBeenCalled()
    expect(loaders.addPodcast).not.toHaveBeenCalled()
  })

  it("lazily restores only the matching dialog when a saved draft exists", async () => {
    localStorage.setItem(
      draftStorageKey,
      JSON.stringify({ kind: "playlist", name: "Commute", clearOnPlayed: false })
    )
    await act(async () => {
      root.render(createElement(RestoreDialog))
    })
    await vi.waitFor(() => {
      expect(host.querySelector('[role="dialog"][aria-label="New Playlist"]')).not.toBeNull()
    })
    expect(loaders.newPlaylist).toHaveBeenCalled()
    expect(loaders.addPodcast).not.toHaveBeenCalled()
  })
})
