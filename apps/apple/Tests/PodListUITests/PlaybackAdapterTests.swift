import AVFoundation
import Foundation
import Testing
import PodListDomain
import PodListData
@testable import PodListUI

/// Playback through the shared contract, the real store and a scripted player, or a muted AVPlayer.
/// `PlaybackContractFixtureTests` covers the decisions themselves.
@MainActor private struct Adapter {
    let db: LocalDatabase
    let player: PlaybackController
    let audio = FakeAudio()
    let clock: FakePlayerClock

    init(path: String = ":memory:", seeded: Bool = false, now: Int64 = 0, threshold: Double? = nil,
         outro: Double = 0, chapters: [Double] = [], origin: URL? = nil, downloads: DownloadStore? = nil) async throws {
        db = try LocalDatabase(path: path)
        try await db.setMeta("serverProtocolVersion", String(SyncProtocol.version))
        clock = FakePlayerClock(now: now)
        if !seeded {
            var state = State.initial()
            state.playlists[0].entries = [.init(episodeId: "a", position: 0, positionAt: 0), .init(episodeId: "b", position: 10, positionAt: 0)]
            state.playlists[0].cursor = "a"
            state.playbackSettings = .init(speed: 1, skipIntro: 0, skipOutro: outro, volumeBoost: false)
            var podcast = subscription(); podcast.playedThreshold = threshold; podcast.playbackSettings = .init()
            try await db.saveState(state)
            var first = episode(duration: 100)
            first.chapters = chapters.map { Chapter(start: $0, title: "Chapter", artwork: nil, url: nil) }
            try await db.upsertLibrary(subscriptions: [podcast], episodes: [first, episode("b", duration: 100)])
        }
        player = PlaybackController(database: db, origin: origin, downloads: downloads, audio: audio, clock: clock.clock,
                                    systemIntegration: false, chapters: { _, _ in [] })
        player.refresh(); await player.settle()
    }

    func play() async { player.play(); await player.settle() }
    func listen(_ seconds: Double, to position: Double) async {
        clock.advance(seconds); audio.tick(position); await player.settle()
    }
    func end(at position: Double = 100) { audio.position = position; audio.event?(.ended) }
    func changes() async throws -> [Change] { try await db.outbox().map(\.change) }
    func played() async throws -> [String] {
        try await changes().compactMap { if case let .finishEntry(id, _) = $0 { id } else { nil } }
    }
    func positions() async throws -> [Double] {
        try await changes().compactMap { if case let .reportPosition(_, _, position, _, _) = $0 { position } else { nil } }
    }
    func blockStore(_ blocked: Bool) async throws {
        try await db.execute(blocked
            ? "CREATE TRIGGER fail_reports BEFORE INSERT ON outbox BEGIN SELECT RAISE(ABORT, 'disk unavailable'); END"
            : "DROP TRIGGER fail_reports")
    }
}

/// Holds a seek until it is let go, as a slow host does.
@MainActor private final class Gate {
    private(set) var waiting = 0
    private var held: [CheckedContinuation<Void, Never>] = []
    func wait() async { waiting += 1; await withCheckedContinuation { held.append($0) } }
    func open() { held.forEach { $0.resume() }; held = [] }
    func entered() async throws {
        for _ in 0..<1000 where waiting == 0 { try await Task.sleep(for: .milliseconds(2)) }
        try #require(waiting > 0)
    }
}

@MainActor @Suite("Apple playback adapter", .timeLimit(.minutes(2)))
struct PlaybackAdapterTests {
    @Test("Played is stored before the next Entry loads, also when the first try fails")
    func storesBeforeAdvancing() async throws {
        let it = try await Adapter()
        await it.play()
        await it.listen(5, to: 5)
        try await it.blockStore(true)
        it.end(); await it.player.settle()
        #expect(it.audio.loads.count == 1 && it.player.display?.episodeID == "a")
        #expect(it.player.error != nil && !it.player.wantsPlayback)
        #expect(try await it.played().isEmpty)

        // Still failing: nothing may be skipped or played over.
        await it.play()
        #expect(it.audio.loads.count == 1 && !it.audio.isPlaying && it.player.error != nil)

        try await it.blockStore(false)
        await it.play()
        #expect(try await it.played() == ["a"])
        #expect(it.player.display?.episodeID == "b" && it.player.display?.position == 10)
        #expect(it.audio.loads.count == 2 && it.audio.isPlaying && it.player.error == nil)
        #expect(try await it.db.loadState().playlists[0].history.map(\.episodeId) == ["a"])
        await it.player.shutdown()
    }

    @Test("A cached v13 server version is refreshed before retrying the same finish")
    func refreshBeforeFinishing() async throws {
        let it = try await Adapter()
        try await it.db.setMeta("serverProtocolVersion", "13")
        it.player.checkServerVersion = { [db = it.db] minimum in
            #expect(minimum == 14)
            #expect(try await db.outbox().isEmpty)
            try await db.setMeta("serverProtocolVersion", "14")
        }
        await it.play()
        it.end()
        await it.player.settle()
        #expect(try await it.played() == ["a"])
        #expect(it.player.display?.episodeID == "b" && it.player.error == nil)
        await it.player.shutdown()
    }

    @Test("A v13 server pauses playback before the unsupported finish, then a retry advances exactly once")
    func finishAfterUpgrade() async throws {
        let it = try await Adapter()
        try await it.db.setMeta("serverProtocolVersion", "13")
        await it.play()
        it.end()
        await it.player.settle()
        #expect(it.player.error == "Update the PodList server to save this change.")
        #expect(it.player.display?.episodeID == "a")
        #expect(try await it.db.outbox().isEmpty)
        try await it.db.setMeta("serverProtocolVersion", "14")
        await it.play()
        #expect(try await it.played() == ["a"])
        #expect(it.player.display?.episodeID == "b" && it.player.error == nil)
        await it.player.shutdown()
    }

    @Test("Ends and samples of an item that was replaced change nothing")
    func duplicateEnds() async throws {
        let it = try await Adapter()
        await it.play()
        // All of these are queued before the first is dealt with.
        it.end(); it.end(); it.audio.tick(100)
        await it.player.settle()
        #expect(it.player.display?.episodeID == "b" && it.player.display?.position == 10 && it.audio.isPlaying)
        #expect(it.audio.loads.count == 2)
        #expect(try await it.played() == ["a"])
        await it.player.shutdown()
    }

    @Test("An end from before a seek doesn't finish the Episode")
    func endBeforeSeek() async throws {
        let it = try await Adapter(), gate = Gate()
        await it.play()
        await it.listen(5, to: 5)
        it.audio.seekHook = { _ in await gate.wait() }
        it.player.seek(20)
        try await gate.entered()
        it.end()
        gate.open(); await it.player.settle()
        #expect(it.player.display?.episodeID == "a" && it.player.display?.position == 20 && it.audio.isPlaying)
        #expect(try await it.played().isEmpty)
        // After it landed, an end is an end.
        it.end(); await it.player.settle()
        #expect(try await it.played() == ["a"] && it.player.display?.episodeID == "b")
        await it.player.shutdown()
    }

    @Test("An end that crosses a pause is Played, and the next Entry waits")
    func endCrossesPause() async throws {
        let it = try await Adapter()
        await it.play()
        it.player.pause()
        it.end()
        await it.player.settle()
        #expect(try await it.played() == ["a"])
        #expect(it.player.display?.episodeID == "b" && !it.player.wantsPlayback && !it.audio.isPlaying)
        #expect(it.audio.loads.count == 1)
        await it.play()
        #expect(it.audio.isPlaying && it.audio.loads.last?.1 == 10)
        await it.player.shutdown()
    }

    @Test("An interruption during a slow seek is stored at once, at the place asked for")
    func interruptionDuringSeek() async throws {
        let it = try await Adapter(), gate = Gate()
        await it.play()
        await it.listen(5, to: 5)
        it.audio.seekHook = { _ in await gate.wait() }
        it.player.seek(60)
        try await gate.entered()
        it.player.pauseForOutputChange()
        #expect(!it.audio.isPlaying && !it.player.wantsPlayback)
        var stored = 0.0
        for _ in 0..<1000 where stored != 60 {
            stored = try await it.db.loadState().playlists[0].entries[0].position
            try await Task.sleep(for: .milliseconds(2))
        }
        #expect(stored == 60 && it.audio.position == 5, "Stored while the seek was still waiting")
        gate.open(); await it.player.settle()
        #expect(!it.audio.isPlaying && it.player.display?.playing == false && it.player.display?.position == 60)
        it.audio.seekHook = nil
        await it.play()
        #expect(it.audio.isPlaying && it.audio.position == 60 && it.audio.loads.count == 1)
        await it.player.shutdown()
    }

    @Test("Losing the output keeps the last second, and a new app resumes there")
    func durableResume() async throws {
        let path = FileManager.default.temporaryDirectory.appending(path: "podlist-adapter-\(UUID().uuidString).sqlite").path
        defer { for suffix in ["", "-wal", "-shm"] { try? FileManager.default.removeItem(atPath: path + suffix) } }
        weak var first: LocalDatabase?
        do {
            let it = try await Adapter(path: path)
            first = it.db
            await it.play()
            await it.listen(5, to: 5)
            // Nothing was said since, and the app gets no chance to shut down.
            it.clock.advance(1); it.audio.position = 6
            it.player.pauseForOutputChange()
            #expect(!it.audio.isPlaying)
            await it.player.settle()
            #expect(try await it.changes() == [.reportPosition(playlistId: defaultPlaylistId, episodeId: "a", position: 6, listenedAt: 6000,
                                                               listening: [.init(day: "1970-01-01", subscriptionId: "s", seconds: 6)])])
        }
        for _ in 0..<1000 where first != nil { try await Task.sleep(for: .milliseconds(2)) }
        try #require(first == nil, "Nothing keeps a player that was let go")
        let again = try await Adapter(path: path, seeded: true, now: 60_000)
        #expect(again.player.display?.position == 6 && again.audio.loads.isEmpty && !again.player.wantsPlayback)
        await again.play()
        #expect(again.audio.loads.first?.1 == 6)
        #expect(try await again.changes().count == 1, "Resuming reports nothing")
        await again.player.shutdown()
    }

    @Test("Trying again after Played finishes the tail without a second Played")
    func retryAfterPlayed() async throws {
        let it = try await Adapter()
        await it.play()
        await it.listen(5, to: 75)
        #expect(try await it.played() == ["a"])
        it.audio.event?(.failure); await it.player.settle()
        #expect(it.player.error != nil && !it.player.wantsPlayback && it.player.display?.playing == false)
        await it.play()
        #expect(it.player.display?.episodeID == "a" && it.audio.loads.last?.1 == 75 && it.player.error == nil)
        it.end(); await it.player.settle()
        #expect(try await it.played() == ["a"] && it.player.display?.episodeID == "b")
        await it.player.shutdown()
    }

    @Test("A failure during a seek opens the other source at the place asked for")
    func fallbackDuringSeek() async throws {
        let it = try await Adapter(origin: URL(string: "https://server")!), gate = Gate()
        await it.play()
        await it.listen(5, to: 5)
        it.audio.seekHook = { _ in await gate.wait() }
        it.player.seek(60)
        try await gate.entered()
        it.audio.event?(.failure)
        for _ in 0..<1000 where it.audio.loads.count < 2 { try await Task.sleep(for: .milliseconds(2)) }
        #expect(it.audio.loads.last?.0.host == "server" && it.audio.loads.last?.1 == 60)
        gate.open(); await it.player.settle()
        #expect(it.player.display?.position == 60 && it.player.wantsPlayback && it.player.error == nil)
        #expect(try await it.positions() == [5, 60])
        await it.player.shutdown()
    }

    @Test("Another Played threshold applies without touching the audio or the Sleep timer")
    func thresholdWhilePlaying() async throws {
        let it = try await Adapter(threshold: 5, chapters: [0, 50])
        await it.play()
        it.player.sleepAtChapterEnd()
        await it.listen(10, to: 10)
        try await it.db.record(.setSubscriptionOverrides(subscriptionId: "s", playbackSettings: .init(), playedThreshold: 60), at: 10_000)
        it.player.refresh(); await it.player.settle()
        #expect(it.audio.loads.count == 1 && it.audio.isPlaying && it.player.wantsPlayback)
        #expect(it.player.display?.sleep == .chapterEnd(position: 50) && it.player.display?.buffering == false)
        await it.listen(20, to: 30)
        #expect(try await it.played().isEmpty)
        await it.listen(12, to: 42)
        #expect(try await it.played() == ["a"])
        #expect(try await it.db.loadState().listeningLog?["1970-01-01"]?["s"] == 42)
        await it.player.shutdown()
    }

    @Test("A flush between ticks counts every second and touches neither the audio nor the Sleep timer")
    func flushBetweenSamples() async throws {
        let it = try await Adapter(chapters: [0, 50])
        await it.play()
        it.player.sleepAtChapterEnd()
        await it.listen(4, to: 4)
        // The player went on since and hasn't said so yet.
        it.clock.advance(3); it.audio.position = 7
        it.player.flush(); it.player.flush(); await it.player.settle()
        #expect(try await it.positions() == [7])
        await it.listen(3, to: 10)
        it.player.flush(); await it.player.settle()
        #expect(try await it.positions() == [7, 10])
        #expect(try await it.db.loadState().listeningLog?["1970-01-01"]?["s"] == 10)
        #expect(it.audio.loads.count == 1 && it.audio.isPlaying && it.player.wantsPlayback)
        #expect(it.player.display?.sleep == .chapterEnd(position: 50) && it.player.display?.speed == 1)
        await it.player.shutdown()
    }

    @Test("A later listen on another Device moves the paused player, reports nothing and keeps Sleep")
    func adoptsRemotePosition() async throws {
        let it = try await Adapter(chapters: [0, 20, 50])
        await it.play()
        it.player.sleepAtChapterEnd()
        await it.listen(5, to: 5)
        it.player.pause(); await it.player.settle()
        try await it.db.record(.reportPosition(playlistId: defaultPlaylistId, episodeId: "a", position: 30, listenedAt: 9_000, listening: nil), at: 9_000)
        let reports = try await it.changes().count
        it.player.refresh(); await it.player.settle()
        it.player.flush(); await it.player.settle()
        #expect(it.player.display?.position == 30 && it.audio.position == 30 && !it.audio.isPlaying)
        #expect(it.player.display?.sleep == .chapterEnd(position: 50))
        #expect(try await it.changes().count == reports)
        await it.play()
        #expect(it.audio.isPlaying && it.audio.loads.count == 1 && it.audio.position == 30)
        await it.listen(5, to: 35)
        it.player.pause(); await it.player.settle()
        #expect(try await it.positions().last == 35)
        await it.player.shutdown()
    }

    @Test("Sleep at the end of a Chapter follows seeks, and the last Chapter ends with the Episode")
    func chapterSleep() async throws {
        let it = try await Adapter(chapters: [0, 20, 50])
        await it.play()
        it.player.sleepAtChapterEnd(); await it.player.settle()
        #expect(it.player.display?.sleep == .chapterEnd(position: 20))
        it.player.seek(30); await it.player.settle()
        #expect(it.player.wantsPlayback && it.player.display?.sleep == .chapterEnd(position: 50))
        it.player.seek(60); await it.player.settle()
        #expect(it.player.sleepValue.title == "End of Chapter")
        it.end(); await it.player.settle()
        #expect(!it.player.wantsPlayback && it.player.display?.sleep == nil)
        #expect(it.player.display?.episodeID == "b" && it.audio.loads.count == 1)
        await it.player.shutdown()
    }

    @Test("A timed Sleep goes on into the next Episode, and one due at the end stops there", arguments: [false, true])
    func timedSleep(dueAtEnd: Bool) async throws {
        let it = try await Adapter()
        await it.play()
        it.player.sleepAfter(minutes: 1); await it.player.settle()
        it.clock.advance(dueAtEnd ? 60 : 40)
        it.audio.isPlaying = false
        it.audio.event?(.paused)
        it.end(); await it.player.settle()
        #expect(try await it.played() == ["a"] && it.player.display?.episodeID == "b")
        #expect(it.player.wantsPlayback == !dueAtEnd && it.audio.loads.count == (dueAtEnd ? 1 : 2))
        #expect(it.player.display?.sleep == (dueAtEnd ? nil : .until(uptime: 60)))
        if !dueAtEnd {
            await it.listen(20, to: 30)
            #expect(!it.audio.isPlaying && !it.player.wantsPlayback && it.player.display?.sleep == nil)
        }
        await it.player.shutdown()
    }

    @Test("Skip outro ends once, also when the player goes on for a moment")
    func outro() async throws {
        let it = try await Adapter(outro: 10)
        await it.play()
        it.clock.advance(1); it.audio.tick(91); it.audio.tick(91.5)
        await it.player.settle()
        #expect(try await it.played() == ["a"])
        #expect(it.player.display?.episodeID == "b" && it.player.display?.position == 10 && it.audio.isPlaying)
        await it.player.shutdown()
    }

    @Test("A player that stops by itself shows as paused, and may go on by itself")
    func playerStopsByItself() async throws {
        let it = try await Adapter()
        await it.play()
        await it.listen(5, to: 5)
        it.audio.isPlaying = false; it.audio.event?(.paused)
        it.player.pollPlaybackClock(); await it.player.settle()
        #expect(it.player.wantsPlayback, "Changing outputs can stop it for an instant")
        it.clock.advance(1)
        it.player.pollPlaybackClock(); await it.player.settle()
        #expect(!it.player.wantsPlayback && it.player.display?.playing == false)
        #expect(try await it.db.loadState().playlists[0].entries[0].position == 5)
        it.audio.isPlaying = true; it.audio.event?(.playing); await it.player.settle()
        #expect(it.player.wantsPlayback && it.audio.isPlaying)
        // After the listener's own pause it may not.
        it.player.pause(); await it.player.settle()
        it.audio.isPlaying = true; it.audio.event?(.playing); await it.player.settle()
        #expect(!it.player.wantsPlayback && !it.audio.isPlaying)
        await it.player.shutdown()
    }

    #if os(macOS)
    @Test("Resume with Context shows where it went, and reports only what is heard after it", arguments: [false, true])
    func contextReplay(fails: Bool) async throws {
        let it = try await Adapter()
        it.player.resumeWithContext = { true }
        await it.play()
        await it.listen(20, to: 30)
        it.player.pause(); await it.player.settle()
        it.clock.advance(65)
        await it.play()
        #expect(it.audio.position == 25 && it.player.display?.position == 25 && it.player.display?.playing == true)
        #expect(try await it.positions().last == 30)
        if fails {
            it.audio.event?(.failure); await it.player.settle()
            #expect(it.player.error != nil && it.player.display?.position == 30)
            #expect(try await it.positions().last == 30)
        } else {
            await it.listen(1, to: 26)
            #expect(it.player.display?.position == 26)
            #expect(try await it.positions().last == 26)
        }
        await it.player.shutdown()
    }
    #endif

    @Test("Listening across midnight is divided between both days")
    func midnight() async throws {
        let it = try await Adapter(now: 86_400_000 - 5_000)
        await it.play()
        await it.listen(12, to: 12)
        it.player.pause(); await it.player.settle()
        let log = try await it.db.loadState().listeningLog
        #expect(log?["1970-01-01"]?["s"] == 5 && log?["1970-01-02"]?["s"] == 7)
        await it.player.shutdown()
    }

    @Test("A finished download takes over from the stream at once, where it is", arguments: [true, false])
    func downloadTakesOver(playing: Bool) async throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: "podlist-adapter-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        let downloads = try DownloadStore(directory: folder.appending(path: "audio"), identifier: UUID().uuidString)
        let source = folder.appending(path: "source.mp3")
        try Data([1, 2, 3]).write(to: source)
        let it = try await Adapter(origin: URL(string: "https://server")!, downloads: downloads)
        await it.play()
        it.player.setSpeed(1.5); await it.player.settle()
        await it.listen(4, to: 6)
        if !playing { it.player.pause(); await it.player.settle() }
        let before = try await it.changes().count

        // Another Episode's download, and a notice without a file, change nothing.
        try await downloads.importStored(source, id: "b", bytes: 3)
        it.player.downloadLanded("b"); it.player.downloadLanded("a"); await it.player.settle()
        #expect(it.audio.loads.count == 1)

        try await downloads.importStored(source, id: "a", bytes: 3)
        it.player.downloadLanded("a"); it.player.downloadLanded("a"); await it.player.settle()
        #expect(it.audio.loads.count == 2)
        let load = try #require(it.audio.loads.last)
        #expect(load.0 == (await downloads.stored("a")) && load.1 == 6 && load.2 == 1.5)
        #expect(it.audio.isPlaying == playing && it.player.wantsPlayback == playing && it.player.error == nil)
        #expect(it.player.display?.position == 6)
        #expect(try await it.changes().count == before)

        if !playing { await it.play() }
        await it.listen(2, to: 9)
        it.player.pause(); await it.player.settle()
        #expect(it.audio.loads.count == 2)
        #expect(try await it.positions().last == 9)
        // All six seconds heard, before and after the change of source, and no more.
        let log = try await it.db.loadState().listeningLog ?? [:]
        #expect(log.values.flatMap(\.values).reduce(0, +) == 6)
        await it.player.shutdown()
    }

    @Test("A muted AVPlayer plays, seeks, pauses, ends and goes on to the next Entry")
    func realPlayer() async throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: "podlist-adapter-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let db = try await localPlaybackDatabase(in: folder, fileExtension: "wav", write: writeSilence)
        let output = AVPlayer(); output.isMuted = true
        let player = PlaybackController(database: db, origin: nil, audio: AVPlayerAudio(player: output),
                                        systemIntegration: false, chapters: { _, _ in [] })
        func wait(_ what: Comment, until done: () -> Bool) async throws {
            let start = ContinuousClock.now
            while !done(), ContinuousClock.now - start < .seconds(20) { try await Task.sleep(for: .milliseconds(20)) }
            try #require(done(), what)
        }
        player.play()
        try await wait("plays") { (player.display?.position ?? 0) > 0.3 && player.display?.buffering == false }
        player.pause(); await player.settle()
        let paused = try #require(player.display?.position)
        #expect(output.rate == 0)
        #expect(try await db.loadState().playlists[0].entries[0].position == paused)
        player.seek(1); player.seek(3); await player.settle()
        #expect(player.display?.position == 3 && abs(output.currentTime().seconds - 3) < 0.05 && output.rate == 0)
        player.play()
        try await wait("goes on") { (player.display?.position ?? 0) > 3.3 }
        player.seek(5)
        try await wait("advances") { player.display?.episodeID == "b" && (player.display?.position ?? 0) > 0.3 }
        #expect(player.wantsPlayback && output.rate > 0 && player.error == nil)
        let played = try await db.outbox().filter { if case .finishEntry = $0.change { true } else { false } }
        #expect(played.count == 1)
        #expect(try await db.loadState().playlists[0].history.map(\.episodeId) == ["a"])
        await player.shutdown()
        #expect(output.currentItem == nil)
    }
}

@MainActor
func localPlaybackDatabase(in folder: URL, fileExtension: String, write: (Double, URL) throws -> Void) async throws -> LocalDatabase {
    let db = try LocalDatabase(path: ":memory:")
    try await db.setMeta("serverProtocolVersion", String(SyncProtocol.version))
    var state = State.initial()
    state.playlists[0].entries = ["a", "b"].map { .init(episodeId: $0, position: 0, positionAt: 0) }
    state.playlists[0].cursor = "a"
    var podcast = subscription(); podcast.playedThreshold = 0; podcast.playbackSettings = .init()
    try await db.saveState(state)
    var episodes: [Episode] = []
    for (id, seconds) in [("a", 6.0), ("b", 20.0)] {
        let file = folder.appending(path: id).appendingPathExtension(fileExtension)
        try write(seconds, file)
        var item = episode(id, duration: seconds); item.audioUrl = file.absoluteString; item.chapters = []
        episodes.append(item)
    }
    try await db.upsertLibrary(subscriptions: [podcast], episodes: episodes)
    return db
}

private func writeSilence(_ seconds: Double, to file: URL) throws {
    let format = try #require(AVAudioFormat(standardFormatWithSampleRate: 22050, channels: 1))
    let writer = try AVAudioFile(forWriting: file, settings: format.settings)
    let buffer = try #require(AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(seconds * 22050)))
    buffer.frameLength = buffer.frameCapacity
    try #require(buffer.floatChannelData)[0].update(repeating: 0, count: Int(buffer.frameLength))
    try writer.write(from: buffer)
}
