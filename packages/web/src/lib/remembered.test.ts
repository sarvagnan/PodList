import { expect, it } from "vitest"
import { playlistPlay, playPlacement } from "./remembered.ts"

it("Play goes before the current Episode until the person chooses the top", () => {
  localStorage.clear()
  expect(playPlacement.get()).toBe("beforeCurrent")
  playPlacement.set("top")
  expect(playPlacement.get()).toBe("top")
  localStorage.setItem("podlist:play-placement", "sideways")
  expect(playPlacement.get()).toBe("beforeCurrent")
  playPlacement.set("beforeCurrent")
  expect(localStorage.getItem("podlist:play-placement")).toBeNull()
})

it("Playing from a Playlist keeps the order until the person chooses a move", () => {
  localStorage.clear()
  expect(playlistPlay.get()).toBe("keep")
  playlistPlay.set("top")
  expect(playlistPlay.get()).toBe("top")
  localStorage.setItem("podlist:playlist-play", "sideways")
  expect(playlistPlay.get()).toBe("keep")
  playlistPlay.set("keep")
  expect(localStorage.getItem("podlist:playlist-play")).toBeNull()
})
