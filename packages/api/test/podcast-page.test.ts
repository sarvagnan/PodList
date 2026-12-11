import { describe, expect, it } from "@effect/vitest"
import { Schema } from "effect"
import { BringEpisodeRequest, BroughtEpisode, SubscribeRequest } from "../src/Subscriptions.ts"

describe("Podcast page contract", () => {
  it("requires a feed address and guid, including an empty publisher guid", () => {
    expect(() => Schema.decodeUnknownSync(SubscribeRequest)({ feedUrl: "" })).toThrow()
    expect(() =>
      Schema.decodeUnknownSync(BringEpisodeRequest)({ feedUrl: "https://test/feed" })
    ).toThrow()
    expect(
      Schema.decodeUnknownSync(BringEpisodeRequest)({ feedUrl: "https://test/feed", guid: "" }).guid
    ).toBe("")
    expect(
      Schema.decodeUnknownSync(BroughtEpisode)({ subscriptionId: "s", episodeId: "e" }).episodeId
    ).toBe("e")
  })
})
