import type { Operation, PlayChoices } from "@podlist/domain"
import { Deferred, Effect, Fiber, SubscriptionRef } from "effect"
import { beforeEach, expect, it, vi } from "vitest"
import type { DataLayer } from "../data/DataLayer.ts"

let pages = 0
/** The module keeps what it knows for as long as a page is open, so each page has its own. */
const opened = async (choices: PlayChoices.PlayChoices | undefined) => {
  const module = `./playChoices.ts?page=${++pages}`
  const { keepPlayChoices, playChoices } = (await import(
    /* @vite-ignore */ module
  )) as typeof import("./playChoices.ts")
  const recorded: Array<Operation.Change> = []
  const offline = { now: false }
  const replaced: Array<string> = []
  const version = Effect.runSync(Deferred.make<number>())
  const state = Effect.runSync(
    SubscriptionRef.make<{ playChoices: PlayChoices.PlayChoices | undefined }>({
      playChoices: choices
    })
  )
  const status = Effect.runSync(SubscriptionRef.make({ ready: true, pending: 0, error: null }))
  // Only what the choices use.
  const data = {
    state,
    status,
    serverVersion: Deferred.await(version),
    record: (change: Operation.Change) =>
      Effect.gen(function* () {
        if (offline.now) return yield* Effect.die(new Error("New edits need a connection."))
        recorded.push(change)
        if (change._tag !== "SetPlayChoices") return
        yield* SubscriptionRef.update(state, (now) => ({
          playChoices: { ...now.playChoices, ...change.choices }
        }))
      })
  } as unknown as DataLayer["Service"]
  const following = Effect.runFork(
    keepPlayChoices(data, (all) => replaced.push(...all.map((one) => one.setting)))
  )
  const hears = async (number: number) => {
    Effect.runSync(Deferred.succeed(version, number))
    await new Promise((done) => setTimeout(done, 20))
  }
  return {
    playChoices,
    recorded,
    replaced,
    offline,
    /** Something changed: the connection, or the State. */
    wake: () => Effect.runPromise(SubscriptionRef.update(status, (now) => ({ ...now }))),
    /** The server says which version it is. */
    answers: async (number: number) => {
      await hears(number)
      expect(playChoices.shared()).toBe(number >= 13)
    },
    hears,
    close: () => Effect.runPromise(Fiber.interrupt(following))
  }
}

beforeEach(() => {
  localStorage.clear()
})

it("a choice made before the server said its version is a choice like any other", async () => {
  const page = await opened({ playPlacement: "top" })
  // The default, which a Device doesn't keep for itself.
  expect(page.playChoices.set({ playPlacement: "beforeCurrent" })).toBeNull()
  await page.answers(13)
  expect(page.recorded).toEqual([
    { _tag: "SetPlayChoices", choices: { playPlacement: "beforeCurrent" }, ifUnset: false }
  ])
  expect(page.playChoices.now().playPlacement).toBe("beforeCurrent")
  expect(page.replaced).toEqual([])
  await page.close()
})

it("a choice from an earlier time gives way to the shared one", async () => {
  localStorage.setItem("podlist:playlist-play", "top")
  const page = await opened({ playlistPlay: "keep" })
  await page.answers(13)
  expect(page.recorded).toEqual([])
  expect(page.replaced).toEqual(["playlistPlay"])
  expect(page.playChoices.now().playlistPlay).toBe("keep")
  await page.close()
})

it("with an older server a choice stays on this Device", async () => {
  const page = await opened(undefined)
  page.playChoices.set({ playPlacement: "top" })
  await page.answers(12)
  expect(page.recorded).toEqual([])
  expect(page.playChoices.now().playPlacement).toBe("top")
  expect(localStorage.getItem("podlist:play-placement")).toBe("top")
  await page.close()
})

it("a choice whose record fails is recorded once there is a connection again", async () => {
  const page = await opened({ playPlacement: "top" })
  page.playChoices.set({ playPlacement: "beforeCurrent" })
  page.offline.now = true
  await page.hears(13)
  expect(page.playChoices.shared()).toBe(false)
  expect(page.playChoices.now().playPlacement).toBe("beforeCurrent")
  page.offline.now = false
  await page.wake()
  await vi.waitFor(() => {
    expect(page.recorded).toEqual([
      { _tag: "SetPlayChoices", choices: { playPlacement: "beforeCurrent" }, ifUnset: false }
    ])
  })
  expect(page.playChoices.now().playPlacement).toBe("beforeCurrent")
  expect(page.replaced).toEqual([])
  await page.close()
})
