import { Schema } from "effect"
import { Listening, Protocol } from "../src/index.ts"

export function buildStatsVectors() {
  const log = Schema.decodeUnknownSync(Listening.Log)({
    "2026-10-31": { former: 5 },
    "2026-11-08": { current: 7 },
    "2026-11-09": { former: 11 },
    "2026-11-11": { current: 43 }
  })
  const episodes = [
    { id: "old", subscription: "former" },
    { id: "manual", subscription: "current" },
    { id: "future", subscription: "current" }
  ]
  const subscriptions = [
    { id: "former", unsubscribed: true },
    { id: "current", unsubscribed: false }
  ]
  const playback = { _tag: "Playback", playlistId: "default" }
  const facts = [
    { episodeId: "old", offsetMillis: -1000, source: playback },
    { episodeId: "manual", offsetMillis: -1000, source: { _tag: "User" } },
    { episodeId: "missing", offsetMillis: -1000, source: playback },
    { episodeId: "future", offsetMillis: 1000, source: playback }
  ]
  const cases = ["2026-11-09T12:00:00", "2026-11-10T12:00:00"].map((localNow) => {
    const now = new Date(localNow)
    const played = Listening.playedForStoredEpisodes(
      facts.map((f) => ({
        ...f,
        played: { at: now.getTime() + f.offsetMillis, source: f.source }
      })),
      new Set(episodes.map((e) => e.id))
    )
    return { localNow, expected: Listening.stats(log, played, now) }
  })
  return { protocolVersion: Protocol.version, subscriptions, episodes, log, facts, cases }
}
