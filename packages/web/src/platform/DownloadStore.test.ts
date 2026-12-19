import { describe, expect, it } from "@effect/vitest"
import { Effect } from "effect"
import { DownloadStore } from "./DownloadStore.ts"

describe("DownloadStore (OPFS)", () => {
  it.effect("saves, lists, plays from and removes a download", () =>
    Effect.gen(function* () {
      const store = yield* DownloadStore
      const bytes = new Uint8Array(200_000).map((_, i) => i % 251)
      const source = URL.createObjectURL(new Blob([bytes], { type: "audio/mpeg" }))
      const progress: Array<number> = []

      const saved = yield* store.save("ep/1", source, (received) => progress.push(received))
      expect(saved).toEqual({ episodeId: "ep/1", bytes: 200_000 })
      expect(progress.at(-1)).toBe(200_000)
      expect(yield* store.has("ep/1")).toBe(true)
      expect(yield* store.list).toContainEqual({ episodeId: "ep/1", bytes: 200_000 })

      expect(yield* store.readPrefix("ep/1", 1024)).toEqual(bytes.slice(0, 1024))

      const url = yield* store.playableUrl("ep/1")
      const response = yield* Effect.promise(() => fetch(url ?? ""))
      // Typed, or Chrome's media player stalls on a file from OPFS.
      expect(response.headers.get("content-type")).toBe("audio/mpeg")
      const roundTrip = new Uint8Array(yield* Effect.promise(() => response.arrayBuffer()))
      expect(roundTrip).toEqual(bytes)

      yield* store.remove("ep/1")
      expect(yield* store.has("ep/1")).toBe(false)
      expect(yield* store.playableUrl("ep/1")).toBeNull()
      expect(yield* store.readPrefix("ep/1", 1024)).toBeNull()
    }).pipe(Effect.provide(DownloadStore.layerWeb))
  )

  it.effect("keeps nothing when a download fails", () =>
    Effect.gen(function* () {
      const store = yield* DownloadStore
      const error = yield* store.save("ep/2", "http://127.0.0.1:9/nothing-here").pipe(Effect.flip)
      expect(error._tag).toBe("DownloadError")
      expect(yield* store.has("ep/2")).toBe(false)
    }).pipe(Effect.provide(DownloadStore.layerWeb))
  )
})

function wave(level: number) {
  const pcm = new Int16Array(44100 + 22)
  const view = new DataView(pcm.buffer)
  const tag = (index: number, name: string) =>
    new Uint8Array(pcm.buffer, index, 4).set(new TextEncoder().encode(name))
  tag(0, "RIFF")
  view.setUint32(4, pcm.byteLength - 8, true)
  tag(8, "WAVE")
  tag(12, "fmt ")
  view.setUint32(16, 16, true)
  view.setUint16(20, 1, true)
  view.setUint16(22, 1, true)
  view.setUint32(24, 44100, true)
  view.setUint32(28, 88200, true)
  view.setUint16(32, 2, true)
  view.setUint16(34, 16, true)
  tag(36, "data")
  view.setUint32(40, pcm.byteLength - 44, true)
  for (let i = 22; i < pcm.length; i++) pcm[i] = level * Math.sin(i * 0.1)
  return URL.createObjectURL(new Blob([pcm], { type: "audio/wav" }))
}

it.effect(
  "analyzes a completed file, replaces its gain table and removes it with the file",
  () =>
    Effect.gen(function* () {
      const { downloadGain } = yield* Effect.promise(() => import("./DownloadAnalysis.ts"))
      const store = yield* DownloadStore
      const folder = yield* Effect.promise(async () =>
        (await navigator.storage.getDirectory()).getDirectoryHandle("downloads")
      )
      const load = (url: string) => Effect.promise(async () => downloadGain(url))
      const quiet = wave(1200)
      const loud = wave(19000)
      yield* store.save("testgain", quiet)
      const url = yield* store.playableUrl("testgain")
      const gain = yield* load(url!)
      expect(gain?.length).toBe(10)
      expect(yield* load(url!)).toEqual(gain)
      const cache = "testgain.audio.gain"
      // A correctly checksummed table from the previous gain planner is stale.
      const handle = yield* Effect.promise(() => folder.getFileHandle(cache))
      const readCache = () => Effect.promise(async () => (await handle.getFile()).arrayBuffer())
      const original = yield* readCache()
      expect(new Float64Array(original, 32, 1)[0]).toBe(2)
      yield* Effect.promise(async () => {
        const old = original.slice(0)
        new Float64Array(old, 32, 1)[0] = 1
        new Uint8Array(old).set(
          new Uint8Array(await crypto.subtle.digest("SHA-256", old.slice(32)))
        )
        const writer = await handle.createWritable()
        await writer.write(old)
        await writer.close()
      })
      expect(yield* load(url!)).toEqual(gain)
      expect(new Uint8Array(yield* readCache())).toEqual(new Uint8Array(original))
      yield* Effect.promise(async () => {
        const writer = await (await folder.getFileHandle(cache)).createWritable()
        await writer.write("broken")
        await writer.close()
      })
      expect(yield* load(url!)).toEqual(gain)
      yield* store.save("testgain", loud)
      expect(downloadGain(url!)).toBeUndefined()
      const second = yield* store.playableUrl("testgain")
      const other = yield* load(second!)
      expect(other![4]!).toBeLessThan(gain![4]!)
      yield* store.remove("testgain")
      expect(downloadGain(second!)).toBeUndefined()
      expect(
        yield* Effect.promise(() =>
          folder.getFileHandle(cache).then(
            () => true,
            () => false
          )
        )
      ).toBe(false)
      URL.revokeObjectURL(quiet)
      URL.revokeObjectURL(loud)
    }).pipe(Effect.provide(DownloadStore.layerWeb)),
  20000
)
