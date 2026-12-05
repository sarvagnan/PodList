#if PODLIST_STATE_BENCH && os(macOS)
import Darwin
import Foundation
@testable import PodListData
import PodListDomain
import Testing
@testable import PodListUI

private func seconds(_ duration: Duration) -> Double {
    let parts = duration.components
    return Double(parts.seconds) + Double(parts.attoseconds) / 1e18
}

private func episodeID(_ index: Int) -> String { "state-\(index)" }

private struct StateFixture: Sendable {
    let episodes: Int
    let played: Int
    let stars = 3_000
    let playlists = 24
    let entriesPerPlaylist = 2_000
    let logDays = 1_000
    let feeds = 40
    var playbackIndex: Int { played + 501 }

    /// Build the same persisted State and catalogue tables without timing fixture creation.
    func seed(_ path: String) async throws {
        let db = try LocalDatabase(path: path, standalone: true)
        var state = State.initial()
        state.playlists = (0..<playlists).map { index in
            let start = playbackIndex + index * entriesPerPlaylist
            let entries = (start..<start + entriesPerPlaylist).map {
                Entry(episodeId: episodeID($0 % episodes), position: 0, positionAt: 0)
            }
            return Playlist(id: index == 0 ? defaultPlaylistId : "playlist-\(index)",
                            name: "Playlist \(index)", isDefault: index == 0, clearOnPlayed: index.isMultiple(of: 2),
                            entries: entries, cursor: index == 0 ? entries.first?.episodeId : nil, history: [], timeline: [])
        }
        state.views = [.init(id: "bench", name: "Unplayed", filter: .init(played: .unplayed), sort: .publishedDesc, limit: nil)]
        let dates = ISO8601DateFormatter()
        dates.formatOptions = [.withFullDate]
        let day = 86_400.0
        let subscriptions = Dictionary(uniqueKeysWithValues: (0..<feeds).map { ("feed-\($0)", 120.0) })
        state.listeningLog = Dictionary(uniqueKeysWithValues: (0..<logDays).map {
            (dates.string(from: Date(timeIntervalSince1970: 1_700_000_000 - Double($0) * day)), subscriptions)
        })
        try await db.saveState(state)
        try await db.execute("""
            WITH RECURSIVE ids(n) AS (SELECT 0 UNION ALL SELECT n + 1 FROM ids WHERE n + 1 < ?)
            INSERT INTO subscription (id, feed_url, title, subscribed_at)
            SELECT 'feed-' || n, 'https://example.test/feed/' || n, 'Podcast ' || n, 0 FROM ids
            """, [.integer(Int64(feeds))])
        for start in stride(from: 0, to: episodes, by: 5_000) {
            try await db.execute("""
                WITH RECURSIVE ids(n) AS (SELECT ? UNION ALL SELECT n + 1 FROM ids WHERE n + 1 < ?)
                INSERT INTO episode (id, subscription_id, guid, title, title_folded, description, published, duration, audio_url)
                SELECT 'state-' || n, 'feed-' || (n % ?), 'guid-' || n, 'Episode ' || n, 'episode ' || n,
                       '', n, 3600, 'https://example.test/audio/' || n FROM ids
                """, [.integer(Int64(start)), .integer(Int64(min(start + 5_000, episodes))), .integer(Int64(feeds))])
        }
        try await db.execute("""
            WITH RECURSIVE ids(n) AS (SELECT 0 UNION ALL SELECT n + 1 FROM ids WHERE n + 1 < ?)
            INSERT INTO episode_state (episode_id, played_at, played_source, starred)
            SELECT 'state-' || n, 1, ?, n < ? FROM ids
            """, [.integer(Int64(played)), .text(try ProtocolJSON.encode(Played(at: 1, source: .user))), .integer(Int64(stars))])
        try await db.setMeta("macGettingStartedSeeded", "true")
        try await db.truncateCheckpoint()
    }
}

private struct StateMeasurement: Encodable {
    let path: String
    let commitSeconds: Double?
    let editToVisibleSeconds: Double?
    let settledSeconds: Double
    let mainThreadCPUSeconds: Double
    let longestMainStallSeconds: Double
    let peakRSSBytes: UInt64
    let recordAllSeconds: Double
    let recordAllCalls: Int
    let reloadSeconds: Double
    let metadataReadSeconds: Double
    let timedOut: Bool
}

private func threadCPU(_ thread: thread_act_t) -> Double {
    var info = thread_basic_info_data_t()
    var count = mach_msg_type_number_t(MemoryLayout<thread_basic_info_data_t>.size / MemoryLayout<integer_t>.size)
    let status = withUnsafeMutablePointer(to: &info) {
        $0.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
            thread_info(thread, thread_flavor_t(THREAD_BASIC_INFO), $0, &count)
        }
    }
    precondition(status == KERN_SUCCESS)
    return Double(info.user_time.seconds + info.system_time.seconds) +
        Double(info.user_time.microseconds + info.system_time.microseconds) / 1_000_000
}

private func residentBytes() -> UInt64 {
    var info = mach_task_basic_info_data_t()
    var count = mach_msg_type_number_t(MemoryLayout<mach_task_basic_info_data_t>.size / MemoryLayout<integer_t>.size)
    let status = withUnsafeMutablePointer(to: &info) {
        $0.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
            task_info(mach_task_self_, task_flavor_t(MACH_TASK_BASIC_INFO), $0, &count)
        }
    }
    precondition(status == KERN_SUCCESS)
    return info.resident_size
}

@MainActor
private func measureState(_ path: String, budget: Duration?, action: () async throws -> Bool) async throws -> StateMeasurement {
    let trace = StateBenchmarkTrace(budget: budget)
    let heartbeat = monitorSyncResponsiveness()
    let initialRSS = residentBytes()
    let memory = Task.detached {
        var peak = initialRSS
        while !Task.isCancelled {
            peak = max(peak, residentBytes())
            try? await Task.sleep(for: .milliseconds(5))
        }
        return peak
    }
    defer { heartbeat.cancel(); memory.cancel() }
    await Task.yield()
    let thread = mach_thread_self()
    defer { mach_port_deallocate(mach_task_self_, thread) }
    let cpuBefore = threadCPU(thread)
    let start = ContinuousClock.now
    let succeeded = try await StateBenchmarkTrace.$current.withValue(trace) { try await action() }
    let end = ContinuousClock.now
    let cpu = threadCPU(thread) - cpuBefore
    let sample = trace.sample
    try #require(succeeded || sample.timedOut, "\(path) failed")
    heartbeat.cancel()
    memory.cancel()
    return await StateMeasurement(path: path, commitSeconds: sample.committed.map { seconds(start.duration(to: $0)) },
        editToVisibleSeconds: succeeded ? seconds(start.duration(to: sample.visible ?? end)) : nil,
        settledSeconds: seconds(start.duration(to: end)), mainThreadCPUSeconds: cpu,
        longestMainStallSeconds: heartbeat.value, peakRSSBytes: max(residentBytes(), memory.value),
        recordAllSeconds: seconds(sample.phases["recordAll", default: .zero]), recordAllCalls: sample.recordCalls,
        reloadSeconds: seconds(sample.phases["reload", default: .zero]),
        metadataReadSeconds: seconds(sample.phases["metadataRead", default: .zero]), timedOut: sample.timedOut)
}

@Test(.enabled(if: ProcessInfo.processInfo.environment["PODLIST_STATE_BENCH_COUNT"] != nil))
@MainActor
func headlessStateBenchmark() async throws {
    let env = ProcessInfo.processInfo.environment
    let count = try #require(env["PODLIST_STATE_BENCH_COUNT"].flatMap(Int.init))
    let percent = try #require(env["PODLIST_STATE_BENCH_PLAYED"].flatMap(Int.init))
    let output = try #require(env["PODLIST_SYNC_BENCH_OUTPUT"])
    let budget = (env["PODLIST_STATE_BENCH_BUDGET_SECONDS"].flatMap(Int.init) ?? 30)
    let fixture = StateFixture(episodes: count, played: count * percent / 100)
    let directory = FileManager.default.temporaryDirectory.appendingPathComponent("podlist-state-\(UUID())")
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false)
    defer { try? FileManager.default.removeItem(at: directory) }
    let path = directory.appendingPathComponent("library.sqlite").path
    try await fixture.seed(path)

    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false,
                               databaseFactory: { _ in try LocalDatabase(path: path, standalone: true) })
    var samples: [StateMeasurement] = []
    func run(_ name: String, _ action: () async throws -> Bool) async throws {
        let result = try await measureState(name, budget: budget > 0 ? .seconds(budget) : nil, action: action)
        samples.append(result)
        print("State benchmark \(name): \(result.settledSeconds)s\(result.timedOut ? " (budget exceeded)" : "")")
    }
    try await run("launch") {
        await app.startStandalone()
        return app.library != nil && app.connectionError == nil
    }
    let library = try #require(app.library)
    let editor = try #require(app.editing)
    let db = try #require(app.database)
    await app.playback?.shutdown()
    let audio = FakeAudio()
    audio.duration = 3600
    let clock = FakePlayerClock(now: Int64(Date().timeIntervalSince1970 * 1000))
    let player = PlaybackController(database: db, origin: nil, audio: audio, clock: clock.clock, systemIntegration: false,
                                    changed: { await app.reloadLocalState() })
    app.installPlaybackForTesting(player)
    player.play()
    await player.settle()
    try #require(player.wantsPlayback)

    // The editor sends these intents to the visible store's overlay before committing.
    let observer = editor.observeEpisodeFacts { _, edits, _ in
        if !edits.isEmpty { StateBenchmarkTrace.current?.visible() }
    }
    defer { editor.stopObservingEpisodeFacts(observer) }

    let unplayed = episodeID(fixture.played)
    let played = episodeID(fixture.stars)
    try await run("played-1") {
        await editor.markPlayed([unplayed], played: true) && library.state.episodeStates[unplayed]?.played != nil
    }
    try await run("undo") {
        await editor.reverse()
        return editor.error == nil && library.state.episodeStates[unplayed]?.played == nil
    }
    try await run("unplayed-1") {
        await editor.markPlayed([played], played: false) && library.state.episodeStates[played]?.played == nil
    }
    let unplayedBatch = (fixture.played + 1...fixture.played + 500).map(episodeID)
    let playedBatch = (fixture.stars + 1...fixture.stars + 500).map(episodeID)
    try await run("played-500") {
        await editor.markPlayed(unplayedBatch, played: true) &&
            unplayedBatch.allSatisfy { library.state.episodeStates[$0]?.played != nil }
    }
    try await run("unplayed-500") {
        await editor.markPlayed(playedBatch, played: false) &&
            playedBatch.allSatisfy { library.state.episodeStates[$0]?.played == nil }
    }
    try await run("star") {
        await editor.setStar([unplayed], starred: true) && library.state.episodeStates[unplayed]?.starred == true
    }
    try await run("position") {
        clock.advance(6)
        audio.tick(6)
        player.flush()
        await player.settle()
        return library.playlist(defaultPlaylistId)?.entries.first?.position == 6
    }
    try await run("playlist-add") {
        await editor.add([unplayed], to: "playlist-1", placement: .last) != nil &&
            library.playlist("playlist-1")?.entries.last?.episodeId == unplayed
    }
    try await run("playlist-reorder") {
        await editor.move([unplayed], playlistID: "playlist-1", to: 0)
        return editor.error == nil && library.playlist("playlist-1")?.entries.first?.episodeId == unplayed
    }
    try await run("playlist-play-from-here") {
        await editor.playFromHere(playlistID: "playlist-1", episodeID: unplayed) &&
            library.playlist("playlist-1")?.cursor == unplayed
    }
    let next = try #require(library.playlist("playlist-1")?.entries.dropFirst().first?.episodeId)
    try await run("playlist-remove-up-next") {
        await editor.removeFromQueue(playlistID: "playlist-1", episodeID: next)
        return editor.error == nil && library.playlist("playlist-1")?.entries.contains { $0.episodeId == next } == false
    }

    let badgeIndex = fixture.playbackIndex + 2
    let badgeID = episodeID(badgeIndex)
    try await db.record(.reportPosition(playlistId: defaultPlaylistId, episodeId: badgeID, position: 13, listenedAt: 1), at: 1)
    let mark = Change.markPlayed(episodeId: badgeID, source: .user)
    let badgeUndo = try await db.reversibleEditWithRevision(at: 2, changes: [mark]) { _ in [mark] }
    await app.reloadLocalState()

    let feed = "feed-\(badgeIndex % fixture.feeds)"
    let catalogue = try await db.episodeStore.podcastCatalogue(feed).value
    let target = try #require(catalogue.first { $0.episode.id == badgeID })
    let visibleCatalogue = [target] + Array(catalogue.lazy.filter { $0.episode.id != badgeID }.prefix(4_999))
    let header = await PodcastPageHeader.prepare(.init(subscription: library.subscription(feed), publisher: nil))
    var publisher: PodcastPageRows?
    try await run("publisher-badge-prepare") {
        publisher = await PodcastPageRows.publisherRows(nil, catalogue: visibleCatalogue, subscribed: true,
                                                        search: "", header: header, library: library)
        return publisher?.episodes.count == visibleCatalogue.count
    }
    let badge = try #require(publisher?.episodes.first { $0.localID == badgeID })
    try await run("publisher-badge-star-publish") {
        await editor.setStar([badgeID], starred: true) && badge.stateText == "Played · Starred"
    }
    try await run("publisher-badge-undo-publish") {
        _ = try await db.reverseEdit(badgeUndo.inverse, at: 3)
        await app.reloadLocalState()
        return library.memberships(badgeID).first?.position == 13 && library.episodeFact(badgeID)?.played == nil
    }
    let badgeAfterUndo = badge.stateText
    withExtendedLifetime(publisher) {}
    await player.shutdown()

    struct Report: Encodable {
        let episodes: Int
        let played: Int
        let starred: Int
        let playlists: Int
        let entriesPerPlaylist: Int
        let listeningBuckets: Int
        let batchBudgetSeconds: Int
        let publisherRows: Int
        let publisherBadgeAfterUndo: String
        let measurements: [StateMeasurement]
    }
    let report = Report(episodes: fixture.episodes, played: fixture.played, starred: fixture.stars, playlists: fixture.playlists,
                        entriesPerPlaylist: fixture.entriesPerPlaylist, listeningBuckets: fixture.logDays * fixture.feeds,
                        batchBudgetSeconds: budget, publisherRows: visibleCatalogue.count,
                        publisherBadgeAfterUndo: badgeAfterUndo, measurements: samples)
    let encoder = JSONEncoder()
    encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
    try encoder.encode(report).write(to: URL(fileURLWithPath: output), options: .atomic)
}
#endif
