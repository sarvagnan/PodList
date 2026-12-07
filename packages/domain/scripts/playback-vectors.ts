import { PlaybackSession, Protocol } from "../src/index.ts"

export function buildPlaybackVectors() {
  const step = (
    at: number,
    action: string,
    position: number | null = null,
    reports: string[] = []
  ) => ({ at, action, position, reports })
  const report = ["ReportPosition"]
  const pos = (at: number, position: number, reports: string[] = []) =>
    step(at, "position", position, reports)
  const play = step(0, "play")
  const sessions = [
    {
      name: "Cadence from load, pause and subsecond suppression",
      steps: [
        play,
        pos(14999, 34),
        pos(15000, 35, report),
        pos(16000, 36),
        step(16000, "pause", null, report),
        step(17000, "seek", 36.5, [])
      ]
    },
    {
      name: "Seek flushes both boundaries, speed and page exit flush the latest position",
      steps: [
        play,
        pos(2000, 22),
        step(2000, "seek", 30, ["ReportPosition", "ReportPosition"]),
        pos(3000, 31),
        step(3000, "speed", 2, report),
        pos(4000, 33),
        step(4000, "hidden", null, report)
      ]
    },
    {
      name: "Changing Entry flushes the old Entry",
      steps: [play, pos(1000, 21), step(1000, "changeEntry", null, report)]
    },
    ...[false, true].map((sleep) => ({
      endAction: PlaybackSession.atAudioEnd(sleep, true),
      name: sleep ? "Sleep at actual end" : "Advance at actual end",
      steps: [
        play,
        step(100, "cursor"),
        ...(sleep ? [step(200, "sleep")] : []),
        pos(1000, 70, ["ReportPosition", "MarkPlayed"]),
        pos(2000, 71),
        step(2000, "ended", null, ["RecordListening"])
      ]
    }))
  ]
  const host = "https://host.test/audio",
    proxy = "https://server.test/proxy",
    stored = "blob:stored"
  const sources = [
    [stored, host, proxy],
    [null, host, proxy],
    [null, null, proxy],
    [null, host, host]
  ].map(([local, direct, proxyUrl]) => {
    const url = local ?? direct ?? proxyUrl
    if (!url || !proxyUrl) throw new Error("Missing source")
    return {
      stored: local ?? null,
      host: direct ?? null,
      proxy: proxyUrl,
      webWithVolumeBoost: PlaybackSession.sourceCandidates(url, proxyUrl, true),
      expected: PlaybackSession.sourceCandidates(url, proxyUrl, false).map((c) => c.url)
    }
  })
  return {
    protocolVersion: Protocol.version,
    initial: { position: 20, speed: 1.5, duration: 100 },
    reportEveryMillis: PlaybackSession.reportEveryMillis,
    sessions,
    sources
  }
}
