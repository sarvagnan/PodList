import { expect, it } from "vitest"
import { playChoices } from "./playChoices.ts"
import { ownPlayChoices } from "./remembered.ts"

const now = (key: "playPlacement" | "playlistPlay") => ownPlayChoices.get()[key]

it("Play goes before the current Episode until the person chooses the top", () => {
  localStorage.clear()
  expect(now("playPlacement")).toBeUndefined()
  playChoices.set({ playPlacement: "top" })
  expect(now("playPlacement")).toBe("top")
  localStorage.setItem("podlist:play-placement", "sideways")
  expect(now("playPlacement")).toBeUndefined()
  playChoices.set({ playPlacement: "beforeCurrent" })
  expect(localStorage.getItem("podlist:play-placement")).toBeNull()
})

it("Playing from a Playlist keeps the order until the person chooses a move", () => {
  localStorage.clear()
  expect(now("playlistPlay")).toBeUndefined()
  playChoices.set({ playlistPlay: "top" })
  expect(now("playlistPlay")).toBe("top")
  localStorage.setItem("podlist:playlist-play", "sideways")
  expect(now("playlistPlay")).toBeUndefined()
  playChoices.set({ playlistPlay: "keep" })
  expect(localStorage.getItem("podlist:playlist-play")).toBeNull()
})
