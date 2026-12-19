#if os(macOS) && DEBUG
import AVFoundation
import Foundation
import PodListDomain
import Testing
@testable import PodListUI

// Opt-in, muted loopback test using scripts/audio/transport/stream.py.
@MainActor @Test(.enabled(if: ProcessInfo.processInfo.environment["PODLIST_PROBE_URL"] != nil))
func streamingBufferProbe() async throws {
    let address = try #require(ProcessInfo.processInfo.environment["PODLIST_PROBE_URL"])
    let base = try #require(URL(string: address))
    try #require(base.host == "127.0.0.1")
    let change = Change.setAudioSettings(subscriptionId: nil, settings: .init(normalizeVolume: true))
    let state = StateRules.apply(.initial(), change: change, at: 0)
    let options = try #require(state.audioSettings?.resolve("show", legacyBoost: false))
    for index in 1...4 {
        let player = AVPlayer()
        player.isMuted = true
        defer { player.pause(); player.replaceCurrentItem(with: nil) }
        let timeline = PauseTimeline(0)
        let start = ProcessInfo.processInfo.systemUptime
        let item = AVPlayerItem(url: base.appendingPathComponent("\(index).mp3"))
        await AudioProcessing.attach(to: item, effects: options, timeline: timeline)
        try #require(item.audioMix != nil)
        player.replaceCurrentItem(with: item)
        player.playImmediately(atRate: 1)
        func until(_ target: Double) async throws -> Double {
            let deadline = ProcessInfo.processInfo.systemUptime + 12
            while ProcessInfo.processInfo.systemUptime < deadline {
                if let error = item.error { throw error }
                let position = player.currentTime().seconds
                if position >= target + 0.05 && position < target + 0.5 {
                    return ProcessInfo.processInfo.systemUptime
                }
                try await Task.sleep(for: .milliseconds(5))
            }
            throw CocoaError(.fileReadUnknown)
        }
        let startup = try await until(0) - start
        var lead = -Double.infinity
        while player.currentTime().seconds < 1.5 && ProcessInfo.processInfo.systemUptime < start + 15 {
            let position = player.currentTime().seconds
            if position > 0.3 { lead = max(lead, timeline.decodedThrough - position) }
            try await Task.sleep(for: .milliseconds(10))
        }
        print("stream-mac", index, "startup", startup, "lead", lead, "through", timeline.decodedThrough)
        #expect(timeline.decodedThrough > 0)
        #expect(lead.isFinite)
        for target in [3.0, 20.0] {
            let ranges = item.loadedTimeRanges.map { $0.timeRangeValue }
            let hit = ranges.contains { $0.containsTime(CMTime(seconds: target, preferredTimescale: 600)) }
            let t = ProcessInfo.processInfo.systemUptime
            await player.seek(to: CMTime(seconds: target, preferredTimescale: 600),
                              toleranceBefore: .zero, toleranceAfter: .zero)
            player.playImmediately(atRate: 1)
            let elapsed = try await until(target) - t
            print("stream-mac", index, "target", target, "hit", hit, "loadedThrough",
                  ranges.map { $0.end.seconds }.max() ?? 0, "elapsed", elapsed)
        }
    }
}
#endif
