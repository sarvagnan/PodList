import {
  AudioSettings,
  Mentions,
  Opml,
  PlaybackSettings,
  Protocol,
  State,
  Units,
  ViewQuery
} from "@podlist/domain"
import { describe, expect, it } from "vitest"
import { initCoreWasm } from "./CoreWasm.ts"

describe("CoreWasm (podlist-core compiled to wasm32-unknown-unknown)", () => {
  it("loads core.wasm and matches @podlist/domain across core operations", async () => {
    const core = await initCoreWasm()

    expect(core.version().protocolVersion).toBe(Protocol.version)

    // Mentions Unicode 17.0.0 folding parity
    for (const sample of ["Café Résumé", "Straße", "PODLIST 2026"]) {
      expect(core.foldMentions(sample)).toBe(Mentions.fold(sample))
    }

    // PodList links
    expect(core.parsePodListLink("podlist://playlist/morning")).toEqual({
      kind: "playlist",
      id: "morning"
    })
    expect(core.parsePodListLink("https://example.com")).toBeNull()

    // State reducer + inverse undo roundtrip
    const initial = State.initial(
      new PlaybackSettings.PlaybackSettings({
        speed: 1,
        skipIntro: Units.Seconds.make(0),
        skipOutro: Units.Seconds.make(0),
        volumeBoost: false
      })
    )
    const starChange = { _tag: "SetStar", episodeId: "ep-42", starred: true }
    const afterStar = core.applyChange(initial, starChange, 1_700_000_000_000)
    expect(afterStar.episodeStates["ep-42"]?.starred).toBe(true)

    const inverse = core.inverseChanges(initial, starChange, 1_700_000_000_000)
    expect(inverse).toHaveLength(1)
    const undone = core.applyChange(afterStar, inverse[0], 1_700_000_000_001)
    expect(undone.episodeStates["ep-42"]?.starred ?? false).toBe(false)

    // View query compilation parity
    const now = Units.EpochMillis.make(1_700_000_000_000)
    const compiledRust = core.compileView({
      filter: { starred: true, text: "galaxy" },
      sort: "publishedDesc",
      limit: 50,
      now,
      useFts5: false,
      allSubscribed: true
    })
    const compiledTs = ViewQuery.compile(
      { filter: { starred: true, text: "galaxy" }, sort: "publishedDesc", limit: 50 },
      now,
      { allSubscribed: true }
    )
    expect(compiledRust.sql).toBe(compiledTs.sql)
    expect(compiledRust.params).toEqual(compiledTs.params)

    // OPML roundtrip parity
    const xml = core.writeOpml([{ feedUrl: "https://example.com/feed.xml", title: "Deep Field" }])
    const parsedOpml = core.parseOpml(new TextEncoder().encode(xml))
    expect(parsedOpml).toEqual([{ feedUrl: "https://example.com/feed.xml", title: "Deep Field" }])
    const tsOpml = Opml.read(xml)
    expect("podcasts" in tsOpml && tsOpml.podcasts).toEqual(parsedOpml)

    // Audio settings resolution parity
    const audioSettings = {
      defaults: { trimSilence: "balanced", normalizeVolume: true, enhanceSpeech: "light" },
      subscriptions: {}
    } as const
    expect(core.resolveAudioSettings(audioSettings, "sub-1", true)).toEqual(
      AudioSettings.resolve(audioSettings, "sub-1", true)
    )

    // Protocol version rules
    expect(core.minimumProtocolVersion("FinishEntry")).toBe(14)
    expect(core.minimumProtocolVersion("SetAudioSettings")).toBe(12)
    expect(core.minimumProtocolVersion("UnknownOp")).toBeNull()
    expect(core.requiredProtocolVersion(["SetAudioSettings"])).toBe(12)
    expect(core.unknownOperations([{ change: { _tag: "FutureThing" } }])).toEqual(["FutureThing"])
    expect(core.isFinished(95, 100, 10)).toBe(true)
    expect(core.isFinished(50, 100, 10)).toBe(false)

    // Playback, listening, chapters, show notes & feed polling
    expect(core.playbackShouldReport(12, 10, false, false)).toBe(true)
    expect(core.playbackHoldLoaded(false, true, false)).toBe(true)
    expect(core.playbackAtAudioEnd(false, true)).toBe("advance")
    expect(core.playbackSourceCandidates("https://a.test/1.mp3", "/api/proxy", true)).toEqual([
      { url: "/api/proxy", boost: true },
      { url: "https://a.test/1.mp3", boost: false }
    ])
    expect(core.foldMentionsBatch(["Café", "Straße"])).toEqual(["cafe", "strasse"])
    expect(core.plainShowNotes("<p>Hello <b>world</b></p>")).toBe("Hello world")
    expect(core.parseJsonChapters('{"chapters":[{"startTime":0,"title":"Intro"}]}')).toEqual([
      { start: 0, title: "Intro", artwork: null, url: null }
    ])
    expect(
      core.feedPollDecision({
        checkedAt: 1_000,
        failures: 0,
        now: 1_000 + 3_600_000,
        intervalMillis: 3_600_000
      }).due
    ).toBe(true)
  })
})
