import { Listening } from "@podlist/domain"
import { Schema } from "effect"
import { expect, it } from "vitest"
import fixture from "../../../domain/protocol/listening-stats.json"

it.each(fixture.cases)("aggregates all stored Episodes on $localNow", ({ localNow, expected }) => {
  const now = new Date(localNow)
  const ids = new Set(fixture.episodes.map((e) => e.id))
  const facts = fixture.facts.map((f) => ({
    episodeId: f.episodeId,
    played: { at: now.getTime() + f.offsetMillis, source: f.source }
  }))
  expect(
    Listening.stats(
      Schema.decodeUnknownSync(Listening.Log)(fixture.log),
      Listening.playedForStoredEpisodes(facts, ids),
      now
    )
  ).toEqual(expected)
})
