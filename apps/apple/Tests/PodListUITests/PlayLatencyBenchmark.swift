import Foundation
import PodListCore
import PodListData
import PodListDomain
@testable import PodListUI
import Testing

/// How long a press of Play takes until the player is told to make sound, on the shared engine and a
/// file, as in the app. Run with `PODLIST_PLAY_LATENCY=1`; it prints, and fails only if Play fails.
@MainActor @Suite("Play latency", .enabled(if: ProcessInfo.processInfo.environment["PODLIST_PLAY_LATENCY"] == "1"))
struct PlayLatencyBenchmark {
    /// Remembers when it was told to make sound.
    private final class StopwatchAudio: PlayerAudio {
        var position = 0.0
        var duration: Double? = 3600
        var isPlaying = false
        var event: (@MainActor (PlayerAudioEvent) -> Void)?
        var heard: ContinuousClock.Instant?
        func load(_ url: URL, position: Double, speed: Double, boost: Bool, play: Bool) {
            self.position = position; isPlaying = play
            if play { heard = heard ?? .now; event?(.playing) }
        }
        func play(speed: Double) { heard = heard ?? .now; isPlaying = true; event?(.playing) }
        func pause() { isPlaying = false }
        func seek(_ position: Double) async { self.position = position }
        func stop() { isPlaying = false }
    }

    /// Another connection keeps the Library from being lent, so this one ends before that.
    private static func seed(_ folder: URL, _ ids: [String]) async throws {
        let db = try await ApplicationModel.openDatabase("standalone", in: folder, rehearsing: false, sharing: false)
        var state = State.initial()
        state.playlists[0].entries = ids.map { .init(episodeId: $0, position: 0, positionAt: 0) }
        state.playlists[0].cursor = ids[0]
        try await db.saveState(state)
        try await db.upsertLibrary(subscriptions: [subscription()], episodes: ids.map { episode($0, duration: 3600) },
                                   catalogueComplete: true)
    }

    @Test func pressToSound() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("PodListLatency-" + UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: folder) }
        let ids = (0..<200).map { "e\($0)" }
        try await Self.seed(folder, ids)
        let db = try await ApplicationModel.openDatabase("standalone", in: folder, rehearsing: false, sharing: true, secrets: NoKeychain())
        #expect(db.isShared)

        let audio = StopwatchAudio()
        let player = PlaybackController(database: db, origin: nil, audio: audio, systemIntegration: false)
        let editing = PlaylistEditingModel(database: db, drafts: PlaylistDrafts(scope: folder.path, defaults: UserDefaults(suiteName: folder.path)!),
                                           player: { player })
        player.refresh(); await player.settle()
        // `PODLIST_PLAY_ALONE=1` is playback that knows of no other Devices, as before protocol 13.
        if ProcessInfo.processInfo.environment["PODLIST_PLAY_ALONE"] != "1" {
            let server = try ServerAddress(ProcessInfo.processInfo.environment["PODLIST_PLAY_SERVER"] ?? "http://127.0.0.1:9", allowInsecureLocalhost: true)
            player.join(try PlayingDevice(database: { db }) { try db.playing(with: server, host: $0) })
            player.playing?.onScreen(true)
            try await Task.sleep(for: .seconds(1))
        }

        func measure(_ name: String, rounds: Int = 40, before: () async throws -> Void = {}, _ press: () -> Void) async throws {
            var times: [Double] = []
            for _ in 0..<rounds {
                player.pause()
                repeat { await Task.yield(); await player.settle() } while player.playsHere
                try await before()
                audio.heard = nil
                let start = ContinuousClock.now
                press()
                while audio.heard == nil, start.duration(to: .now) < .seconds(5) { await Task.yield() }
                let heard = try #require(audio.heard)
                times.append(Double(start.duration(to: heard).components.attoseconds) / 1e15)
                await player.settle()
                while editing.busy { await Task.yield() }
            }
            times.sort()
            print(String(format: "LATENCY %@: median %.2f ms, p95 %.2f ms, max %.2f ms", name, times[rounds / 2], times[rounds * 95 / 100], times[rounds - 1]))
        }
        try await measure("resume") { player.toggle() }
        try await measure("open and play", before: { player.stop(); await player.settle() }) { player.toggle() }
        var next = 0
        try await measure("row outside a Playlist") { next += 1; let id = ids[next]; Task { _ = await editing.add([id], placement: .now) } }
        next = 100
        try await measure("row of a Playlist") { next += 1; let id = ids[next]; Task { _ = await editing.playRow([id], playlistID: "default") } }
        await player.shutdown()
    }
}
