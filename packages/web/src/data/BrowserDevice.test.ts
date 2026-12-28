import { describe, expect, it } from "vitest"
import { BrowserDevice } from "./BrowserDevice.ts"

describe("browser profile identity and sequences", () => {
  it("serializes simultaneous allocations from independent tab connections and survives reopen", async () => {
    const name = `profile-${crypto.randomUUID()}`
    const tabs = await Promise.all(Array.from({ length: 8 }, () => BrowserDevice.open(name)))
    try {
      const identities = await Promise.all(tabs.map((tab) => tab.allocateCount(0)))
      expect(new Set(identities.map((profile) => profile.id)).size).toBe(1)
      const allocated = await Promise.all(
        Array.from({ length: 160 }, (_, i) => tabs[i % tabs.length]!.allocateCount(1))
      )
      expect(
        allocated.map((profile) => profile?.nextSequence).sort((a, b) => (a ?? 0) - (b ?? 0))
      ).toEqual(Array.from({ length: 160 }, (_, i) => i))
      tabs.forEach((tab) => {
        tab.close()
      })
      const reopened = await BrowserDevice.open(name)
      expect(await reopened.allocateCount(1)).toMatchObject({
        id: identities[0]?.id,
        nextSequence: 160
      })
      reopened.close()
    } finally {
      tabs.forEach((tab) => {
        tab.close()
      })
      indexedDB.deleteDatabase(name)
    }
  })

  it("persists device registration keyed by device id and origin across reopens", async () => {
    const name = `profile-reg-${crypto.randomUUID()}`
    const first = await BrowserDevice.open(name)
    try {
      const identity = await first.allocateCount(0)
      expect(await first.isRegistered(identity.id, "https://a.test")).toBe(false)
      await first.markRegistered(identity.id, "https://a.test")
      expect(await first.isRegistered(identity.id, "https://a.test")).toBe(true)
      expect(await first.isRegistered(identity.id, "https://b.test")).toBe(false)
      first.close()

      const reopened = await BrowserDevice.open(name)
      try {
        expect(await reopened.isRegistered(identity.id, "https://a.test")).toBe(true)
        await reopened.clearRegistered(identity.id, "https://a.test")
        expect(await reopened.isRegistered(identity.id, "https://a.test")).toBe(false)
      } finally {
        reopened.close()
      }
    } finally {
      first.close()
      indexedDB.deleteDatabase(name)
    }
  })
})
