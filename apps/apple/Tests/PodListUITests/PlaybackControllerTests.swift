import Foundation
import Observation
import Synchronization
import Testing
import MediaPlayer
import PodListDomain
import PodListData
@testable import PodListUI
#if os(macOS)
import SwiftUI
#endif

final class FakePlayerClock: Sendable {
    private let value: Mutex<Int64>
    init(now: Int64 = 0) { value = Mutex(now) }
    func advance(_ seconds: Double) { value.withLock { $0 += Int64(seconds * 1000) } }
    var clock: PlayerClock {
        PlayerClock(now: { self.value.withLock { $0 } }, uptime: { self.value.withLock { Double($0) / 1000 } }, offset: { _ in 0 })
    }
}
#if os(macOS) && DEBUG
@MainActor @Test(arguments: [Destination.playlist(defaultPlaylistId), .view("week"), .subscription("field")],
                 [nil, .chapters, .details] as [NowPlayingPresentation.Tab?])
func offscreenPositionReportKeepsLibraryWindowAndCaches(destination: Destination, tab: NowPlayingPresentation.Tab?) async throws {
    struct Counts: Equatable {
        let models: Int
        let caches: Int
        let windowBodies: Int
        let nowPlayingListBodies: Int
    }

    func measure(catalogueRead: Bool) async throws -> Counts {
        let db = try LocalDatabase(path: ":memory:")
        let at = Int64(Date().timeIntervalSince1970 * 1_000)
        let groups = [("field", 5), ("build", 4), ("market", 6)]
        let subscriptions = groups.map { id, _ in
            var item = subscription(id, title: id.capitalized)
            item.playedThreshold = nil
            item.playbackSettings = .init()
            return item
        }
        let episodes = groups.flatMap { id, count in
            (0..<count).map { index in
                var item = episode("\(id)-\(index)", subscriptionID: id, title: "\(id.capitalized) Episode \(index + 1)",
                        published: at - Int64(index) * 3 * 86_400_000, duration: 2_000)
                if item.id == "market-1" {
                    item.chapters = [Chapter(start: 0, title: "Opening", artwork: nil, url: nil),
                                     Chapter(start: 800, title: "Second", artwork: nil, url: nil)]
                }
                return item
            }
        }
        let playlists = [
            (defaultPlaylistId, "Default", ["field-0", "market-1", "build-0", "field-2"], "market-1", 754.0),
            ("commute", "Commute", ["market-0", "market-2", "market-3"], "market-0", 1320.0),
            ("workshop", "Workshop", ["build-1", "build-2"], nil, 0.0),
        ]
        var state = State.initial()
        state.playlists = playlists.map { id, name, ids, cursor, position in
            let entries = ids.map { Entry(episodeId: $0, position: $0 == cursor ? position : 0, positionAt: at) }
            let timeline = cursor.map { [TimelinePoint(at: at, episodeId: $0, position: position)] } ?? []
            return Playlist(id: id, name: name, isDefault: id == defaultPlaylistId, clearOnPlayed: id != "workshop",
                            entries: entries, cursor: cursor, history: [], timeline: timeline)
        }
        state.views = [
            .init(id: "week", name: "New this week", filter: .init(published: .lastDays(days: 7), played: .unplayed), sort: .publishedDesc, limit: nil),
            .init(id: "short", name: "Under 30 minutes", filter: .init(maxDuration: 1800), sort: .durationAsc, limit: nil),
            .init(id: "starred", name: "Starred", filter: .init(starred: true), sort: .publishedDesc, limit: nil),
        ]
        state.episodeStates = [
            "field-1": EpisodeState(episodeId: "field-1", played: Played(at: at, source: .user), starred: false),
            "field-3": EpisodeState(episodeId: "field-3", played: nil, starred: true),
        ]
        try await db.saveState(state)
        try await db.upsertLibrary(subscriptions: subscriptions, episodes: episodes)
        let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db })
        await app.startStandalone()
        await app.playback?.shutdown()

        let audio = FakeAudio(), clock = FakePlayerClock(now: at)
        audio.duration = 2_000
        // Drive the same controller and durable report through both refresh paths.
        let player = PlaybackController(database: db, origin: nil, audio: audio, clock: clock.clock, systemIntegration: false, changed: {
            if catalogueRead { await app.reloadLocal() }
            else { await app.reloadLocalState() }
        })
        app.installPlaybackForTesting(player)
        player.play()
        await player.settle()
        #expect(player.wantsPlayback)

        var bodies = 0
        var listBodies: [ApplicationModel.NowPlayingList: Int] = [:]
        app.libraryWindowBodyEvaluated = { bodies += 1 }
        app.nowPlayingListBodyEvaluated = { listBodies[$0, default: 0] += 1 }
        defer {
            app.libraryWindowBodyEvaluated = nil
            app.nowPlayingListBodyEvaluated = nil
        }
        let model = WindowModel()
        if let tab { model.nowPlaying.open(tab) }
        let host = NSHostingController(rootView: PodListWindow(app: app, initialDestination: destination, window: model)
            .environment(\.scenePhase, .inactive))
        let window = NSWindow(contentViewController: host)
        window.isReleasedWhenClosed = false
        window.setContentSize(NSSize(width: 1180, height: 760))
        defer { window.close() }
        func settleWindow() async throws {
            for _ in 0..<8 {
                window.contentView?.superview?.layoutSubtreeIfNeeded()
                try await Task.sleep(for: .milliseconds(15))
            }
        }
        try await settleWindow()
        try #require(bodies > 0)
        try #require(window.toolbar != nil)
        if tab != nil { try #require(listBodies[.upNext, default: 0] > 0) }
        if tab == .chapters { try #require(listBodies[.chapters, default: 0] > 0) }
        #expect(!window.isVisible)
        let before = try #require(app.library)
        let snapshotCache = before.snapshotIdentity
        let browse = WindowModel()
        browse.navigate(to: .playlist(defaultPlaylistId))
        let list = browse.episodeList(in: before)
        let entries = before.playlistEntries(defaultPlaylistId)
        let groupsCache = before.subscriptionList(search: "")
        bodies = 0
        listBodies.removeAll()

        clock.advance(15)
        audio.tick(769)
        await player.settle()
        try await settleWindow()
        let after = try #require(app.library)
        #expect(after.row("market-1").position == 769)
        #expect(try await db.outbox().count == 1)
        let rebuilt = [
            snapshotCache != after.snapshotIdentity,
            list !== browse.episodeList(in: after),
            entries !== after.playlistEntries(defaultPlaylistId),
            groupsCache !== after.subscriptionList(search: ""),
        ].filter { $0 }.count
        let counts = Counts(models: before === after ? 0 : 1, caches: rebuilt, windowBodies: bodies,
                            nowPlayingListBodies: listBodies.values.reduce(0, +))
        #expect(model.nowPlaying.isOpen == (tab != nil))
        await app.shutdownPlayback()
        return counts
    }

    let catalogue = try await measure(catalogueRead: true)
    let state = try await measure(catalogueRead: false)
    print("Demo-sized playback report, catalogue read: \(catalogue), State read: \(state)")
    #expect(catalogue == Counts(models: 0, caches: 0, windowBodies: 0, nowPlayingListBodies: 0))
    #expect(state == Counts(models: 0, caches: 0, windowBodies: 0, nowPlayingListBodies: 0))
}
#endif
@MainActor final class FakeAudio: PlayerAudio {
    var position = 0.0
    var duration: Double? = 100
    var isPlaying = false
    var event: (@MainActor (PlayerAudioEvent) -> Void)?
    var loads: [(URL, Double, Double, Bool)] = []
    func load(_ url: URL, position: Double, speed: Double, boost: Bool, play: Bool) {
        self.position = position; loads.append((url, position, speed, boost)); isPlaying = play
        if play { event?(.playing) }
    }
    func play(speed: Double) { isPlaying = true; event?(.playing) }
    func pause() { isPlaying = false }
    func seek(_ position: Double) async { self.position = position }
    func stop() { isPlaying = false }
    func tick(_ position: Double) { self.position = position; event?(.tick) }
}
@MainActor private func playbackFixture(clear: Bool = true, intro: Double = 0, outro: Double = 0, chapters: [Chapter] = []) async throws -> (LocalDatabase, PlaybackController, FakeAudio, FakePlayerClock) {
    let db = try LocalDatabase(path: ":memory:")
    var state = State.initial()
    state.playlists[0].clearOnPlayed = clear
    state.playlists[0].entries = [.init(episodeId: "a", position: 0, positionAt: 0), .init(episodeId: "b", position: 10, positionAt: 0)]
    state.playlists[0].cursor = "a"
    state.playbackSettings = .init(speed: 1, skipIntro: intro, skipOutro: outro, volumeBoost: true)
    var sub = subscription(); sub.playedThreshold = nil; sub.playbackSettings = .init()
    try await db.saveState(state)
    var first = episode(duration: 100)
    first.chapters = chapters
    try await db.upsertLibrary(subscriptions: [sub], episodes: [first, episode("b", duration: 100)])
    let audio = FakeAudio(), clock = FakePlayerClock()
    let player = PlaybackController(database: db, origin: URL(string: "https://server")!, audio: audio, clock: clock.clock, systemIntegration: false)
    player.refresh(); await player.settle()
    return (db, player, audio, clock)
}
#if os(macOS)
@MainActor @Test func windowSubtitlesShowPlaybackFailureUntilRetryResumes() async throws {
    let (_, player, audio, _) = try await playbackFixture()
    // Separate windows retain their own list summary; Podcast pages have none.
    let summaries = ["2 Entries · Active Playlist", "3 Subscriptions", ""]
    func subtitles() -> [String] {
        summaries.map { PodListWindow.subtitle(summary: $0, playbackError: player.error) }
    }
    #expect(subtitles() == summaries)
    let changed = Mutex(false)
    withObservationTracking {
        _ = subtitles()
    } onChange: {
        changed.withLock { $0 = true }
    }
    player.play(); await player.settle()
    audio.event?(.failure); await player.settle()
    #expect(player.error == nil && subtitles() == summaries, "Source fallback is still trying playback")
    audio.event?(.failure); await player.settle()
    #expect(player.error != nil && !player.wantsPlayback)
    #expect(changed.withLock { $0 }, "Each window must observe the shared playback error")
    #expect(subtitles() == Array(repeating: "Playback stopped", count: summaries.count))

    changed.withLock { $0 = false }
    withObservationTracking {
        _ = subtitles()
    } onChange: {
        changed.withLock { $0 = true }
    }
    player.play(); await player.settle()
    #expect(player.error == nil && player.display?.playing == true)
    #expect(changed.withLock { $0 })
    #expect(subtitles() == summaries)
    await player.shutdown()
}

@MainActor @Test func chapterRowDoesNotShiftBarHeightInEitherAppearance() async throws {
    let chapters = [Chapter(start: 0, title: "Opening", artwork: nil, url: nil)]
    let (_, player, _, _) = try await playbackFixture(chapters: chapters)
    let (_, other, _, _) = try await playbackFixture()
    try #require(player.chapterRows.count == 1 && other.chapterRows.isEmpty)
    for appearance in [ColorScheme.light, .dark] {
        for scale in [1.0, 2.0] {
            func height(_ controller: PlaybackController) throws -> Int {
                let renderer = ImageRenderer(content: PlayerBar(controller: controller, queue: nil,
                    toggleNowPlaying: {}, openNowPlaying: {}, openChapters: {}, openQueue: {})
                    .environment(\.macTextScale, scale).environment(\.colorScheme, appearance)
                    .frame(width: 760))
                return try #require(renderer.cgImage).height
            }
            #expect(try height(player) == height(other))
        }
    }
    await player.shutdown()
    await other.shutdown()
}

@MainActor @Test func playbackMenuToggleKeepsTheCurrentEpisodeAndPlaylistOrder() async throws {
    let (db, player, audio, clock) = try await playbackFixture()
    let library = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "this")
    let command = PlaybackToggleCommand(controller: player, library: library)
    #expect(command.isEnabled && command.title == "Play")
    command.perform(); await player.settle()
    #expect(command.title == "Pause" && audio.isPlaying)

    // Clear on Played advances the Playlist cursor to b while a is still playing.
    // Even here, the transport must pause/resume a, without Play Now/Play from Here.
    clock.advance(1); audio.tick(70); await player.settle()
    let before = try await db.loadState()
    #expect(before.playlists[0].cursor == "b")
    #expect(player.display?.episodeID == "a")
    command.perform(); await player.settle()
    #expect(command.title == "Play" && !audio.isPlaying && !player.wantsPlayback)
    #expect(player.display?.episodeID == "a")
    command.perform(); await player.settle()
    #expect(command.title == "Pause" && audio.isPlaying && player.wantsPlayback)
    #expect(player.display?.episodeID == "a")
    let after = try await db.loadState()
    #expect(after.playlists[0].cursor == before.playlists[0].cursor)
    #expect(after.playlists[0].entries.map(\.episodeId) == before.playlists[0].entries.map(\.episodeId))
    #expect(audio.loads.count == 1)
    await player.shutdown()
}

@MainActor @Test func playbackMenuStartsTheActivePlaylistWithoutALoadedEpisode() async throws {
    let db = try await fixtureDatabase()
    var state = try await db.loadState()
    state.playlists[0].cursor = nil
    try await db.saveState(state)
    let library = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "this")
    let audio = FakeAudio()
    let player = PlaybackController(database: db, origin: nil, audio: audio, systemIntegration: false)
    let command = PlaybackToggleCommand(controller: player, library: library)
    #expect(player.display == nil && command.isEnabled && command.title == "Play")
    command.perform(); await player.settle()
    #expect(player.display?.episodeID == state.playlists[0].entries.first?.episodeId)
    #expect(player.wantsPlayback && command.title == "Pause")
    #expect(try await db.loadState().playlists[0].entries.map(\.episodeId) == state.playlists[0].entries.map(\.episodeId))
    await player.shutdown()

    state.playlists[0].entries = []
    try await db.saveState(state)
    let empty = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "this")
    let idle = PlaybackController(database: db, origin: nil, audio: FakeAudio(), systemIntegration: false)
    let unavailable = PlaybackToggleCommand(controller: idle, library: empty)
    #expect(!unavailable.isEnabled && unavailable.title == "Play")
    unavailable.perform(); await idle.settle()
    #expect(!idle.wantsPlayback && idle.display == nil)
    #expect(!PlaybackToggleCommand(controller: nil, library: library).isEnabled)
    #expect(!PlaybackToggleCommand(controller: idle, library: nil).isEnabled)
    await idle.shutdown()
}

@MainActor @Test func glassPlayerBarReflowsAtEnlargedTextSizesWithoutAScreen() async throws {
    let (_, player, _, _) = try await playbackFixture()
    #expect(player.metadata != nil)
    for width in [CGFloat(760), 1180] {
        func height(scale: CGFloat) throws -> Int {
            let renderer = ImageRenderer(content: PlayerBar(controller: player, queue: nil, toggleNowPlaying: {}, openNowPlaying: {}, openChapters: {}, openQueue: {})
                .environment(\.macTextScale, scale)
                .frame(width: width))
            let image = try #require(renderer.cgImage)
            #expect(image.width == Int(width))
            return image.height
        }
        let actual = try height(scale: 1)
        #expect(actual > 0)
        #expect(try height(scale: 2) > actual)
    }
    await player.shutdown()
}
#endif
@MainActor @Test func playerThresholdKeepsTailThenAdvancesFromReducedCursor() async throws {
    for clear in [true, false] {
        let (db, player, audio, clock) = try await playbackFixture(clear: clear)
        #expect(audio.loads.isEmpty && player.display?.position == 0)
        player.play(); await player.settle()
        clock.advance(1); audio.tick(70); await player.settle()
        #expect(try await db.loadState().playlists[0].cursor == "b")
        #expect(player.display?.episodeID == "a" && player.wantsPlayback)
        let active = try #require(try await db.loadState().playlists.first)
        let entries = PlaylistEntryLookup(active)
        let first = PlaybackQueueTarget.firstUpcoming(in: active, loaded: player.queueTarget, indexOf: entries.index(of:))
        #expect(active.entries.dropFirst(first).map(\.episodeId) == ["b"])
        #if os(macOS)
        let library = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "test")
        #expect(await PlaybackQueueSummary.prepare(library, loaded: player.queueTarget)?.countText == "1 after current")
        #endif
        player.refresh(); await player.settle()
        #expect(player.display?.episodeID == "a")
        clock.advance(5); audio.tick(75); await player.settle()
        player.pause(); await player.settle()
        #expect(player.display?.episodeID == "a")
        #expect(try await db.outbox().last?.change == .recordListening(amounts: [.init(day: "1970-01-01", subscriptionId: "s", seconds: 5)]))
        player.play(); await player.settle()
        clock.advance(25); audio.position = 100; audio.event?(.ended); await player.settle()
        #expect(player.display?.episodeID == "b" && player.display?.position == 10)
        #expect(audio.loads.count == 2)
        clock.advance(30); audio.tick(75); await player.settle()
        #expect(player.display?.episodeID == "b")
        let finished = try #require(try await db.loadState().playlists.first)
        #expect(finished.cursor == nil)
        let retained = PlaylistEntryLookup(finished)
        let next = PlaybackQueueTarget.firstUpcoming(in: finished, loaded: player.queueTarget, indexOf: retained.index(of:))
        #expect(finished.entries.dropFirst(next).isEmpty)
        await player.shutdown()
    }
}
@MainActor @Test func playerSeekFlushesBothSidesAndSpeedIsTransient() async throws {
    let (db, player, audio, clock) = try await playbackFixture()
    player.play(); await player.settle()
    clock.advance(5); audio.tick(5); await player.settle()
    player.seek(50); await player.settle()
    let reports = try await db.outbox().map(\.change)
    #expect(reports.count == 2)
    if case let .reportPosition(_, _, position, _, amounts) = reports[0] { #expect(position == 5 && amounts?.reduce(0) { $0 + $1.seconds } == 5) }
    if case let .reportPosition(_, _, position, _, amounts) = reports[1] { #expect(position == 50 && amounts == nil) }
    player.setSpeed(2); await player.settle()
    #expect(player.display?.speed == 2)
    #expect(try await db.loadState().playbackSettings.speed == 1)
    player.seek(-20); await player.settle(); #expect(audio.position == 0)
    await player.shutdown()
}
@MainActor @Test func playerFallbackKeepsPositionAndSpeedThenOffersFreshRetry() async throws {
    let (_, player, audio, clock) = try await playbackFixture()
    player.play(); await player.settle()
    player.setSpeed(1.5); await player.settle()
    clock.advance(5); audio.tick(5); await player.settle()
    audio.event?(.failure); await player.settle()
    #expect(audio.loads.count == 2)
    #expect(audio.loads[0].0.host == "example.com" && audio.loads[1].0.host == "server")
    #expect(audio.loads[1].1 == 5 && audio.loads[1].2 == 1.5 && audio.loads[1].3)
    audio.event?(.failure); await player.settle()
    #expect(player.error != nil && !player.wantsPlayback)
    player.play(); await player.settle()
    #expect(audio.loads.count == 3 && audio.loads[2].0.host == "example.com")
    await player.shutdown()
}
@MainActor @Test func playerSleepOutroAndIntroApplyWithoutCountingSkippedTime() async throws {
    let (db, player, audio, clock) = try await playbackFixture(intro: 10, outro: 10)
    player.play(); await player.settle()
    #expect(audio.loads.first?.1 == 10)
    player.setSleep(.episodeEnd); await player.settle()
    clock.advance(1); audio.tick(90); await player.settle()
    #expect(!player.wantsPlayback && player.display?.episodeID == "b")
    #expect(try await db.loadState().playlists[0].history.first?.episodeId == "a")
    #expect(player.display?.sleep == nil)
    await player.shutdown()
}
@MainActor @Test func pausedPlayerFollowsNewerStateWithoutPositionOperations() async throws {
    let (db, player, audio, _) = try await playbackFixture()
    try await db.record(.reportPosition(playlistId: "default", episodeId: "a", position: 45, listenedAt: 1000, listening: nil), at: 1000)
    player.refresh(); await player.settle()
    #expect(player.display?.position == 45 && audio.loads.isEmpty)
    player.flush(); await player.settle()
    #expect(try await db.outbox().count == 1)
    await player.shutdown()
}
@MainActor @Test func pausedPlayerDoesNotRepublishIdenticalDisplay() async throws {
    let (_, player, audio, _) = try await playbackFixture()
    player.play(); await player.settle()
    player.pause(); await player.settle()
    let before = try #require(player.display)
    #expect(!before.playing)
    let changed = Mutex(false)
    withObservationTracking {
        _ = player.display
    } onChange: {
        changed.withLock { $0 = true }
    }
    // Exercise identical publications from refresh, audio callbacks and the real 0.5 s timer.
    player.refresh(); audio.event?(.tick); await player.settle()
    try await Task.sleep(for: .seconds(1.1))
    await player.settle()
    #expect(player.display == before)
    #expect(!changed.withLock { $0 })
    // Prove the observer still sees an actual display change.
    player.seek(5); await player.settle()
    #expect(changed.withLock { $0 })
    #expect(player.display?.position == 5)
    await player.shutdown()
}
@MainActor @Test func playbackPresenceAndMetadataIgnorePositionChanges() async throws {
    let (db, player, _, _) = try await playbackFixture()
    #expect(player.hasDisplay && player.metadata == player.display?.metadata)
    let presenceChanged = Mutex(false), metadataChanged = Mutex(false)
    withObservationTracking {
        _ = player.hasDisplay
    } onChange: {
        presenceChanged.withLock { $0 = true }
    }
    withObservationTracking {
        _ = player.metadata
    } onChange: {
        metadataChanged.withLock { $0 = true }
    }
    player.seek(5); await player.settle()
    #expect(player.display?.position == 5)
    #expect(!presenceChanged.withLock { $0 } && !metadataChanged.withLock { $0 })
    var updated = episode(duration: 100); updated.title = "Updated title"
    try await db.upsertLibrary(subscriptions: [], episodes: [updated])
    player.refresh(); await player.settle()
    #expect(player.metadata?.title == updated.title && metadataChanged.withLock { $0 })
    #expect(!presenceChanged.withLock { $0 })
    var state = try await db.loadState()
    state.playlists[0].entries = []; state.playlists[0].cursor = nil
    try await db.saveState(state)
    player.refresh(); await player.settle()
    #expect(!player.hasDisplay && player.metadata == nil && player.display == nil)
    #expect(presenceChanged.withLock { $0 })
    await player.shutdown()
}
@Test func nowPlayingMapsRateDurationChapterAndUnknownDuration() {
    var value = PlaybackDisplay(episodeID: "e", playlistID: "p", title: "Episode", podcast: "Podcast", position: 65, duration: 100, speed: 1.5,
        playing: true, buffering: false, chapters: [.init(start: 0, title: "One", artwork: nil, url: nil), .init(start: 60, title: "Two", artwork: nil, url: nil)], artwork: nil, sleep: nil)
    let info = NowPlayingMapping.info(value)
    #expect(info[MPNowPlayingInfoPropertyExcludeFromSuggestions] as? Bool == !ActionDonations.isEnabled(
        bundleIdentifier: Bundle.main.bundleIdentifier, environment: ProcessInfo.processInfo.environment))
    for enabled in [false, true] {
        let mapped = NowPlayingMapping.info(value, suggestionsEnabled: enabled)
        #expect(mapped[MPNowPlayingInfoPropertyExcludeFromSuggestions] as? Bool == !enabled)
        #expect(mapped[MPMediaItemPropertyTitle] as? String == "Episode")
        #expect(mapped[MPNowPlayingInfoPropertyPlaybackRate] as? Double == 1.5)
    }
    #expect(info[MPMediaItemPropertyTitle] as? String == "Episode")
    #expect(info[MPMediaItemPropertyArtist] as? String == "Podcast")
    #expect(info[MPNowPlayingInfoPropertyElapsedPlaybackTime] as? Double == 65)
    #expect(info[MPNowPlayingInfoPropertyPlaybackRate] as? Double == 1.5)
    #expect(info[MPNowPlayingInfoPropertyChapterNumber] as? Int == 1)
    #expect(info[MPNowPlayingInfoPropertyChapterCount] as? Int == 2)
    #expect(info[MPMediaItemPropertyComments] as? String == "Two")
    value.buffering = true; value.duration = nil
    #expect(NowPlayingMapping.info(value)[MPNowPlayingInfoPropertyPlaybackRate] as? Double == 0)
    #expect(NowPlayingMapping.info(value)[MPMediaItemPropertyPlaybackDuration] == nil)
}

@MainActor @Test func failedPositionCommitRetainsAmountsAndStableReportForRetry() async throws {
    let (db, player, audio, clock) = try await playbackFixture()
    player.play(); await player.settle()
    clock.advance(5); audio.tick(5); await player.settle()
    try await db.execute("CREATE TRIGGER fail_reports BEFORE INSERT ON outbox BEGIN SELECT RAISE(ABORT, 'disk unavailable'); END")
    var spoken: [String] = []
    player.announcements.post = { message, _ in spoken.append(message) }
    clock.advance(10); audio.tick(15); await player.settle()
    #expect(player.error == FailureOperation.playback.message && !player.wantsPlayback)
    #expect(spoken == [FailureOperation.playback.message])
    #expect(try await db.outbox().isEmpty)
    try await db.execute("DROP TRIGGER fail_reports")
    player.flush(); await player.settle()
    let operations = try await db.outbox()
    #expect(operations.count == 1)
    if case let .reportPosition(_, _, position, at, amounts) = operations[0].change {
        #expect(position == 15 && at == 15_000 && amounts?.reduce(0) { $0 + $1.seconds } == 15)
    } else { Issue.record("Failed report was lost") }
    player.flush(); await player.settle()
    #expect(try await db.outbox() == operations)
    await player.shutdown()
}
@MainActor @Test func shutdownFlushesUnreportedListeningAndExternalPlayedUsesListeningOnly() async throws {
    let (db, player, audio, clock) = try await playbackFixture()
    player.play(); await player.settle()
    clock.advance(5); audio.tick(5); await player.settle()
    try await db.record(.markPlayed(episodeId: "a", source: .user), at: 5000)
    player.refresh(); await player.settle()
    clock.advance(5); audio.tick(10); await player.settle()
    await player.shutdown()
    let changes = try await db.outbox().map(\.change)
    #expect(changes.count == 3)
    #expect(changes.last == .recordListening(amounts: [.init(day: "1970-01-01", subscriptionId: "s", seconds: 5)]))
    #expect(player.display?.episodeID == "a")
}
@MainActor @Test func chapterSleepPausesWithoutPlayingMarkAndDurationSleepWorksWhilePaused() async throws {
    let (db, player, audio, clock) = try await playbackFixture()
    player.play(); await player.settle()
    player.setSleep(.chapterEnd(position: 20)); await player.settle()
    clock.advance(20); audio.tick(20); await player.settle()
    #expect(!player.wantsPlayback && player.display?.sleep == nil)
    #expect(try await db.loadState().episodeStates["a"]?.played == nil)
    player.sleepAfter(minutes: 1); await player.settle()
    clock.advance(60); audio.event?(.tick); await player.settle()
    #expect(player.display?.sleep == nil && !player.wantsPlayback)
    await player.shutdown()
}

@MainActor @Test func playingDeviceHoldsLoadedEntryWhilePausedDeviceAdoptsActiveCursor() async throws {
    let (db, player, audio, _) = try await playbackFixture()
    player.play(); await player.settle()
    try await db.recordAll([
        .createPlaylist(playlistId: "other", name: "Other", clearOnPlayed: false),
        .addEntry(playlistId: "other", episodeId: "b", placement: .last),
        .setCursor(playlistId: "other", episodeId: "b"),
        .reportPosition(playlistId: "other", episodeId: "b", position: 40, listenedAt: 1000, listening: nil),
        .setActivePlaylist(playlistId: "other")
    ], at: 1000)
    player.refresh(); await player.settle()
    #expect(player.display?.episodeID == "a" && player.display?.playlistID == "default")
    player.pause(); await player.settle()
    #expect(player.display?.episodeID == "b" && player.display?.playlistID == "other" && player.display?.position == 40)
    #expect(!player.wantsPlayback && audio.loads.count == 1)
    player.play(); await player.settle()
    #expect(audio.loads.last?.1 == 40)
    await player.shutdown()
}

@MainActor @Test func userEditsFlushPositionBeforeUndoAndKeepUnrelatedAudioLoaded() async throws {
    let (db, player, audio, clock) = try await playbackFixture()
    let defaults = UserDefaults(suiteName: "PodListPlaybackEdits-" + UUID().uuidString)!
    let editing = PlaylistEditingModel(database: db, drafts: PlaylistDrafts(scope: "test", defaults: defaults), player: { player })
    player.play(); await player.settle()
    clock.advance(5); audio.tick(5); await player.settle()
    await editing.setStar(["b"], starred: true)
    #expect(audio.loads.count == 1 && player.wantsPlayback)
    #expect(try await db.loadState().playlists[0].entries[0].position == 5)
    _ = await editing.add(["c"], placement: .next)
    #expect(audio.loads.count == 1 && player.display?.episodeID == "a")
    await editing.remove(["a"], playlistID: "default")
    #expect(player.display?.episodeID == "c" && player.wantsPlayback)
    await editing.reverse()
    #expect(player.display?.episodeID == "a" && player.display?.position == 5 && player.wantsPlayback)
    #expect(try await db.loadState().listeningLog?["1970-01-01"]?["s"] == 5)
    await player.shutdown()
}

@MainActor @Test func inactivePlaylistEditsKeepSpeedAndAudioAndPlayThisCanActivateEmptyPlaylist() async throws {
    let (db, player, audio, _) = try await playbackFixture()
    let defaults = UserDefaults(suiteName: "PodListInactiveEdits-" + UUID().uuidString)!
    let editing = PlaylistEditingModel(database: db, drafts: PlaylistDrafts(scope: "test", defaults: defaults), player: { player })
    player.play(); await player.settle()
    player.setSpeed(1.75); await player.settle()
    let id = try #require(await editing.create(name: "Other"))
    _ = await editing.add(["b"], to: id, placement: .last)
    await editing.remove(["b"], playlistID: id)
    #expect(audio.loads.count == 1 && player.display?.speed == 1.75 && player.wantsPlayback)
    _ = await editing.add(["a"], placement: .now)
    #expect(audio.loads.count == 1 && player.display?.speed == 1.75)
    await editing.playFromHere(playlistID: id, episodeID: nil)
    #expect(try await db.loadState().activePlaylistId == id)
    #expect(player.display == nil && !player.wantsPlayback)
    await editing.reverse()
    #expect(try await db.loadState().activePlaylistId == "default")
    #expect(player.display?.episodeID == "a" && !player.wantsPlayback)
    await player.shutdown()
}

@MainActor @Test func pendingOverridesImmediatelyReachPlaybackAndReopenedSettings() async throws {
    let (db, player, audio, _) = try await playbackFixture()
    player.play(); await player.settle()
    try await db.record(.setSubscriptionOverrides(subscriptionId: "s", playbackSettings: .init(speed: 1.75, skipIntro: 20, skipOutro: 10, volumeBoost: false), playedThreshold: 5), at: 100)
    player.refresh(); await player.settle()
    #expect(player.display?.speed == 1.75)
    #expect(audio.loads.last?.2 == 1.75 && audio.loads.last?.3 == false)
    let reopened = try #require(try await db.readLibraryMetadata().subscriptions.first)
    #expect(reopened.playedThreshold == 5 && reopened.playbackSettings.skipIntro == 20 && reopened.playbackSettings.skipOutro == 10)
    // A fresh catalogue page must not hide the later pending replacement document.
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [])
    #expect(try await db.readLibraryMetadata().subscriptions.first?.playbackSettings == reopened.playbackSettings)
    try await db.record(.setSubscriptionOverrides(subscriptionId: "s", playbackSettings: .init(), playedThreshold: nil), at: 101)
    player.refresh(); await player.settle()
    #expect(player.display?.speed == 1)
    #expect(try await db.readLibraryMetadata().subscriptions.first?.playedThreshold == nil)
    let sent = try await db.outbox(), state = try await db.loadState()
    try await db.commitPull(PullPage(cursor: 1, snapshot: state, operations: []), sent: sent)
    #expect(try await db.outbox().isEmpty)
    #expect(try await db.readLibraryMetadata().subscriptions.first?.playbackSettings == .init())
    await player.shutdown()
}

@MainActor @Test func inspectorMembershipResumeUsesThatEntryPositionAndMakesPlaylistActive() async throws {
    let (db, player, audio, _) = try await playbackFixture()
    var state = try await db.loadState()
    var other = state.playlists[0]; other.id = "other"; other.name = "Commute"; other.isDefault = false
    other.entries[0].position = 45; state.playlists.append(other)
    try await db.saveState(state)
    let model = PlaylistEditingModel(database: db, drafts: PlaylistDrafts(scope: UUID().uuidString), player: { player })
    let library = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "d")
    let membership = try #require(library.memberships("a").first { $0.id == "other" })
    #expect(membership.position == 45)
    await model.playFromHere(playlistID: membership.id, episodeID: "a")
    await player.settle()
    #expect(try await db.loadState().activePlaylistId == "other")
    #expect(player.display?.playlistID == "other" && player.display?.position == 45)
    #expect(audio.loads.last?.1 == 45 && player.wantsPlayback)
    await player.shutdown()
}

@MainActor @Test func delayedAudioEndAfterPauseCannotStartPlayback() async throws {
    let (db, player, audio, _) = try await playbackFixture()
    player.play(); await player.settle()
    player.pause(); await player.settle()
    let before = try await db.loadState(), loads = audio.loads.count
    // An AVFoundation notification can already be queued when Pause is requested.
    audio.event?(.ended); await player.settle()
    #expect(!player.wantsPlayback && !audio.isPlaying)
    #expect(audio.loads.count == loads)
    #expect(try await db.loadState() == before)
    player.play(); await player.settle()
    #expect(player.wantsPlayback && audio.isPlaying)
    await player.shutdown()
}

@MainActor @Test(arguments: [false, true]) func unexpectedAudioPlayingRequiresPlayIntent(previouslyPrepared: Bool) async throws {
    let (_, player, audio, _) = try await playbackFixture()
    if previouslyPrepared {
        player.play(); await player.settle()
        player.pause(); await player.settle()
    }
    audio.isPlaying = true; audio.event?(.playing); await player.settle()
    #expect(!audio.isPlaying && !player.wantsPlayback && player.display?.playing == false)
    await player.shutdown()
}

@MainActor @Test func moveUndoSelectionAndRewindPreviewNeverRequestPlayback() async throws {
    let (db, player, audio, _) = try await playbackFixture()
    var state = try await db.loadState()
    var commute = state.playlists[0]; commute.id = "commute"; commute.name = "Commute"; commute.isDefault = false
    commute.entries.append(.init(episodeId: "c", position: 0, positionAt: 0))
    commute.timeline = [.init(at: Int64(Date().timeIntervalSince1970 * 1000) - 60_000, episodeId: "a", position: 0)]
    state.playlists.append(commute); try await db.saveState(state)
    let editing = PlaylistEditingModel(database: db, drafts: PlaylistDrafts(scope: UUID().uuidString), player: { player })
    await editing.move(["c"], playlistID: "commute", to: 1)
    await editing.reverse()
    let library = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "d")
    let window = WindowModel(); window.navigate(to: .playlist("commute")); window.selection = ["b"]
    #expect(window.rows(in: library).contains { $0.id == "b" })
    window.selection = [] // Switching to Listening Timeline clears the row selection.
    let current = try #require(library.state.playlists.first { $0.id == "commute" })
    let moment = try #require(TimelinePresentation.events(current).first?.moment)
    #expect(TimelinePresentation.preview(library.state, playlistID: "commute", to: moment, at: moment) != nil)
    // Opening and cancelling the sheet have no durable or playback action.
    player.refresh(); player.flush(); await player.settle()
    #expect(!player.wantsPlayback && !audio.isPlaying && audio.loads.isEmpty)
    #expect(player.display?.playlistID == "default")
    await player.shutdown()
}

@MainActor @Test func selectedSleepDurationSurvivesCountdownAndClearsWithOtherChoices() async throws {
    let (_, player, audio, clock) = try await playbackFixture()
    player.play(); await player.settle()
    player.pause(); await player.settle()
    player.sleepAfter(minutes: 15); await player.settle()
    #expect(player.sleepMinutes == 15)
    #expect(player.display?.sleep == .until(uptime: 900))
    clock.advance(60); audio.event?(.tick); await player.settle()
    #expect(player.sleepMinutes == 15) // The menu checks the chosen duration, not remaining minutes.
    player.setSleep(.episodeEnd); await player.settle()
    #expect(player.sleepMinutes == nil && player.display?.sleep == .episodeEnd)
    player.sleepAfter(minutes: 5); await player.settle()
    player.setSleep(nil); await player.settle()
    #expect(player.sleepMinutes == nil && player.display?.sleep == nil)
    player.sleepAfter(minutes: 5); await player.settle()
    clock.advance(300); audio.event?(.tick); await player.settle()
    #expect(player.sleepMinutes == nil && player.display?.sleep == nil)
    await player.shutdown()
}

@MainActor @Test func userTransportDonatesPlayOnceButAutomaticPlaybackDoesNot() async throws {
    let db = try await fixtureDatabase(), audio = FakeAudio()
    var received: [ActionDonation] = []
    let player = PlaybackController(database: db, origin: nil, audio: audio, systemIntegration: false, donate: { received.append($0) })
    player.refresh(); await player.settle()
    #expect(received.isEmpty)
    player.play(); await player.settle()
    #expect(received == [.play])
    player.toggle(); await player.settle()
    player.seek(10); player.refresh(); await player.settle()
    #expect(received == [.play])
    player.toggle(); await player.settle()
    #expect(received == [.play, .play])
    // A shared editing action starts audio internally; its editor donates the Episode action.
    try await player.performUserEdit(reload: true, start: true) {}
    #expect(received == [.play, .play])
    await player.shutdown()
}


@MainActor @Test func playbackRefreshReadsOnlyTheCurrentAndTargetEpisodes() async throws {
    let (db, player, _, _) = try await playbackFixture()
    var changed = episode(title: "Updated title", duration: 100)
    changed.subscriptionId = "s"
    try await db.upsertLibrary(subscriptions: [], episodes: [changed])
    try await db.execute("UPDATE episode SET chapters = 'invalid JSON' WHERE id = 'b'")
    player.refresh()
    await player.settle()
    #expect(player.display?.episodeID == "a")
    #expect(player.display?.title == "Updated title")
    #expect(player.error == nil)
    await player.shutdown()
}

@MainActor @Test func playerBarSpeedCyclesAndStepsWithoutChangingSavedSpeed() async throws {
    let (db, player, _, _) = try await playbackFixture()
    for expected in [1.25, 1.5, 2, 1] {
        player.cycleSpeed(); await player.settle()
        #expect(player.displaySpeed == expected)
    }
    for expected in [0.75, 0.5, 0.5] {
        player.stepSpeed(up: false); await player.settle()
        #expect(player.displaySpeed == expected)
    }
    player.setSpeed(2.5)
    player.stepSpeed(up: true); player.stepSpeed(up: true); player.stepSpeed(up: true)
    await player.settle()
    #expect(player.displaySpeed == 3)
    #expect(try await db.loadState().playbackSettings.speed == 1)
    await player.shutdown()
}

@MainActor @Test func playerBarSleepCyclesAndStepsFromTimeRemaining() async throws {
    let chapters = [Chapter(start: 0, title: "Opening", artwork: nil, url: nil),
                    Chapter(start: 30, title: "Second", artwork: nil, url: nil)]
    let (_, player, _, clock) = try await playbackFixture(chapters: chapters)
    for (minutes, title) in [(15.0, "15:00"), (30, "30:00"), (45, "45:00"), (60, "1:00:00")] {
        player.cycleSleep(); await player.settle()
        #expect(player.sleepMinutes == minutes && player.sleepValue.title == title)
    }
    player.cycleSleep(); await player.settle()
    #expect(player.display?.sleep == .chapterEnd(position: 30))
    player.cycleSleep(); await player.settle()
    #expect(player.display?.sleep == .episodeEnd)
    player.cycleSleep(); await player.settle()
    #expect(player.display?.sleep == nil && !player.sleepValue.active)
    player.stepSleep(up: false); await player.settle()
    #expect(!player.sleepValue.active)
    player.stepSleep(up: true); await player.settle()
    #expect(player.display?.sleep == .until(uptime: 300))
    clock.advance(75)
    player.stepSleep(up: true); await player.settle()
    #expect(player.sleepValue.title == "8:45")
    player.stepSleep(up: false); await player.settle()
    #expect(player.sleepValue.title == "3:45")
    player.stepSleep(up: false); await player.settle()
    #expect(player.display?.sleep == nil)
    await player.shutdown()
}

@MainActor @Test func previousChapterRestartsAfterThreeSecondsAndOtherwiseGoesBack() async throws {
    let chapters = [0.0, 25, 50].map { Chapter(start: $0, title: "Chapter", artwork: nil, url: nil) }
    let (_, player, _, _) = try await playbackFixture(chapters: chapters)
    #expect(!player.chapterNavigation.canGoBack && player.chapterNavigation.canGoForward)
    player.seek(28.1); await player.settle()
    player.chapter(-1); await player.settle()
    #expect(player.display?.position == 25)
    player.seek(28); await player.settle()
    player.chapter(-1); await player.settle()
    #expect(player.display?.position == 0)
    player.seek(4); await player.settle()
    #expect(player.chapterNavigation.canGoBack)
    player.chapter(-1); await player.settle()
    #expect(player.display?.position == 0)
    player.seek(52); await player.settle()
    #expect(!player.chapterNavigation.canGoForward)
    player.chapter(1); await player.settle()
    #expect(player.display?.position == 52)
    await player.shutdown()
}

#if os(macOS)
@Test func nowPlayingShowNotesPreserveWebLinksAndSeekTimestamps() {
    let notes = PlaybackShowNotes.prepare("""
        <p>Start 00:25 and <a href="https://example.org/resource?a=1&amp;b=2">read more</a>.</p>
        <p>At 1:01:02 see https://example.org/next. Ignore 99:00.</p>
        <script>https://example.org/script</script><a href="javascript:alert(1)">Plain text</a>
        """, duration: 4_000)
    let links = notes.runs.compactMap(\.link).map(\.absoluteString)
    #expect(links == [
        "podlist-seek://position/25", "https://example.org/resource?a=1&b=2",
        "podlist-seek://position/3662", "https://example.org/next"
    ])
    #expect(String(notes.characters).contains("Plain text"))
    #expect(!String(notes.characters).contains("example.org/script"))
}
#endif

@MainActor @Test func previousChapterUsesLiveAudioBetweenPositionTicks() async throws {
    let chapters = [0.0, 25].map { Chapter(start: $0, title: "Chapter", artwork: nil, url: nil) }
    let (_, player, audio, clock) = try await playbackFixture(chapters: chapters)
    player.play(); await player.settle()
    clock.advance(1); audio.tick(27.9); await player.settle()
    #expect(player.display?.position == 27.9)
    clock.advance(0.2); audio.position = 28.1
    player.chapter(-1); await player.settle()
    #expect(player.display?.position == 25)
    await player.shutdown()
}

@MainActor @Test(arguments: [false, true])
func expiredSleepTimerDoesNotStopTheNextEpisodeAfterAnEmptyPlaylist(pollBeforeStart: Bool) async throws {
    let (db, player, audio, clock) = try await playbackFixture()
    player.sleepAfter(minutes: 5); await player.settle()
    try await db.recordAll([.removeEntry(playlistId: defaultPlaylistId, episodeId: "a"),
                            .removeEntry(playlistId: defaultPlaylistId, episodeId: "b")], at: 0)
    player.refresh(); await player.settle()
    try #require(player.display == nil)
    clock.advance(301)
    if pollBeforeStart {
        player.pollPlaybackClock(); await player.settle()
        #expect(!player.sleepValue.active)
    }
    player.playNow("b"); await player.settle()
    audio.event?(.tick); await player.settle()
    #expect(player.wantsPlayback && player.display?.episodeID == "b" && !player.sleepValue.active)
    await player.shutdown()
}

@MainActor @Test(arguments: [false, true])
func staleUpNextPlayDoesNotChangePlayback(playlistSwitched: Bool) async throws {
    let (db, player, audio, _) = try await playbackFixture()
    let drafts = PlaylistDrafts(scope: UUID().uuidString, defaults: UserDefaults(suiteName: UUID().uuidString)!)
    let editing = PlaylistEditingModel(database: db, drafts: drafts, player: { player })
    if playlistSwitched {
        try await db.recordAll([.createPlaylist(playlistId: "other", name: "Other", clearOnPlayed: false),
                                .setActivePlaylist(playlistId: "other")], at: 0)
    } else {
        try await db.recordAll([.removeEntry(playlistId: defaultPlaylistId, episodeId: "b")], at: 0)
    }
    let before = try await db.loadState()
    #expect(await editing.playFromQueue(playlistID: defaultPlaylistId, episodeID: "b") == false)
    #expect(try await db.loadState() == before)
    #expect(audio.loads.isEmpty && !player.wantsPlayback)
    #expect(player.userPlaybackRevision == 0)
    await player.shutdown()
}

#if os(macOS) && DEBUG
@MainActor @Test func crossingAChapterReevaluatesOnlyTheOldAndNewRows() async throws {
    let chapters = [0.0, 25, 50].map { Chapter(start: $0, title: "Chapter", artwork: nil, url: nil) }
    let (db, player, audio, clock) = try await playbackFixture(chapters: chapters)
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db })
    var bodies = Set<Int>()
    app.nowPlayingChapterRowEvaluated = { bodies.insert($0) }
    defer { app.nowPlayingChapterRowEvaluated = nil }
    let host = NSHostingController(rootView: NowPlayingChapters(controller: player, app: app))
    let window = NSWindow(contentViewController: host)
    window.isReleasedWhenClosed = false
    window.setContentSize(NSSize(width: 470, height: 400))
    defer { window.close() }

    func wait(for expected: Set<Int>) async throws {
        for _ in 0..<30 {
            window.contentView?.superview?.layoutSubtreeIfNeeded()
            if expected.isSubset(of: bodies) { return }
            try await Task.sleep(for: .milliseconds(15))
        }
    }

    player.play(); await player.settle()
    try await wait(for: [0, 1, 2])
    try #require(bodies == [0, 1, 2])
    bodies.removeAll()
    clock.advance(1); audio.tick(25); await player.settle()
    try await wait(for: [0, 1])
    #expect(bodies == [0, 1])
    await player.shutdown()
}
#endif

#if os(macOS)
@MainActor @Test(arguments: [Placement.next, .last])
func nowPlayingAddPreservesTheCurrentEpisodeAndDetails(placement: Placement) async throws {
    let (db, player, _, _) = try await playbackFixture()
    let editor = PlaylistEditingModel(database: db, drafts: PlaylistDrafts(scope: UUID().uuidString), player: { player })
    let presentation = WindowModel().nowPlaying
    presentation.open(.details)
    #expect(await editor.add(["a"], to: defaultPlaylistId, placement: placement, preserveActiveCursor: true) == defaultPlaylistId)
    #expect(player.display?.episodeID == "a")
    #expect(presentation.isOpen && presentation.tab == .details)
    #expect(try await db.loadState().playlists[0].cursor == "a")
    await player.shutdown()
}
#endif

#if os(macOS) && DEBUG
@MainActor @Test func nowPlayingLayoutTouchesTheSectionsBelowTheToolbarAfterOpening() async throws {
    let (db, player, _, _) = try await playbackFixture()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db })
    await app.startStandalone()
    await app.playback?.shutdown()
    app.installPlaybackForTesting(player)
    let model = WindowModel()
    let host = NSHostingController(rootView: PodListWindow(app: app, initialDestination: .playlist(defaultPlaylistId), window: model)
        .environment(\.scenePhase, .inactive).environment(\.nowPlayingLayoutProbes, true))
    let window = NSWindow(contentViewController: host)
    window.isReleasedWhenClosed = false
    // The VM capture records the window frame, which includes its toolbar.
    window.setFrame(NSRect(origin: window.frame.origin, size: NSSize(width: 1180, height: 760)), display: false)
    defer { window.close() }

    func layout() async throws {
        for _ in 0..<12 {
            window.contentView?.superview?.layoutSubtreeIfNeeded()
            try await Task.sleep(for: .milliseconds(45))
        }
    }

    func probes(in view: NSView) -> [NowPlayingLayoutProbe.Marker] {
        if let marker = view as? NowPlayingLayoutProbe.Marker { return [marker] }
        return view.subviews.flatMap(probes)
    }

    try await layout()
    try #require(window.toolbar != nil)
    let collapsed = probes(in: host.view)
    try #require(collapsed.count == 1)
    let collapsedBar = collapsed[0].layoutFrame
    #expect(abs(window.frame.minY - collapsedBar.minY) <= 1)

    model.nowPlaying.open()
    try await layout()
    let expanded = probes(in: host.view)
    let bars = expanded.filter { $0.accessibilityIdentifier() == "nowPlaying.layout.bar" }
    try #require(bars.count == 1)
    let barProbe = bars[0]
    let sectionsProbe = try #require(expanded.first { $0.accessibilityIdentifier() == "nowPlaying.layout.sections" })

    func measuredFrame(_ probe: NowPlayingLayoutProbe.Marker) throws -> CGRect {
        let value = try #require(probe.accessibilityValue() as? String)
        let numbers = value.split(separator: ",").compactMap { Double($0) }
        try #require(numbers.count == 4)
        let frame = CGRect(x: window.frame.minX + numbers[0], y: window.frame.maxY - numbers[1] - numbers[3],
                           width: numbers[2], height: numbers[3])
        #expect(frame == probe.layoutFrame)
        #expect(probe.accessibilityFrame().size == CGSize(width: 1, height: 1))
        return frame
    }

    let bar = try measuredFrame(barProbe)
    let sections = try measuredFrame(sectionsProbe)
    let contentTop = window.convertToScreen(window.contentLayoutRect).maxY
    #expect(abs(bar.height - collapsedBar.height) <= 1)
    #expect(abs(bar.minY - sections.maxY) <= 1, "Bar \(bar), sections \(sections)")
    #expect(abs(bar.minX - sections.minX) <= 1 && abs(bar.maxX - sections.maxX) <= 1)
    #expect(abs((contentTop - bar.maxY) - 8) <= 1, "Bar \(bar), content top \(contentTop)")
    #expect(abs(window.frame.minY - sections.minY) <= 1)
    await app.shutdownPlayback()
}
#endif

#if os(macOS) && DEBUG
@MainActor @Test func nowPlayingHostedScrollPanesKeepTheirVisibleContentReachable() async throws {
    let (db, player, _, _) = try await playbackFixture()
    var first = episode(duration: 100)
    first.description = "<p><a href='#end'>Jump to timestamp</a></p>"
        + String(repeating: "<p>Show notes with enough text to scroll through the viewport.</p>", count: 70)
        + "<p id='end'>0:42</p>"
    let finalNote = try #require(PlaybackShowNotes.document(first.description, duration: first.duration).sections.last)
    try #require(finalNote.text.runs.contains { $0.link?.lastPathComponent == "42" })
    first.chapters = (0..<40).map { Chapter(start: Double($0 * 2), title: "Chapter \($0 + 1)", artwork: nil, url: nil) }
    let upcoming = (0..<30).map { episode("queue-\($0)", title: "Upcoming \($0)", duration: 100) }
    var state = try await db.loadState()
    state.playlists[0].entries.append(contentsOf: upcoming.map { .init(episodeId: $0.id, position: 0, positionAt: 0) })
    state.playlists.append(Playlist(id: "workshop", name: "Workshop", isDefault: false, clearOnPlayed: false,
                                   entries: [], cursor: nil, history: [], timeline: []))
    try await db.saveState(state)
    try await db.upsertLibrary(subscriptions: [], episodes: [first] + upcoming)
    player.refresh(); await player.settle()

    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db })
    await app.startStandalone()
    await app.playback?.shutdown()
    app.installPlaybackForTesting(player)
    let model = WindowModel()
    let host = NSHostingController(rootView: PodListWindow(app: app, initialDestination: .playlist(defaultPlaylistId), window: model)
        .environment(\.scenePhase, .inactive).environment(\.nowPlayingLayoutProbes, true))
    let window = NSWindow(contentViewController: host)
    window.isReleasedWhenClosed = false
    window.setFrame(NSRect(origin: .zero, size: NSSize(width: 1180, height: 760)), display: false)
    // Build a real window AX tree without displaying the test window.
    HiddenTestWindows.orderIn(window, back: true)
    defer { HiddenTestWindows.close(window) }
    let enhancedAX = NSAccessibility.Attribute(rawValue: "AXEnhancedUserInterface")
    let previouslyEnhanced = NSApp.accessibilityAttributeValue(enhancedAX) as? Bool ?? false
    NSApp.accessibilitySetValue(true, forAttribute: enhancedAX)
    defer { NSApp.accessibilitySetValue(previouslyEnhanced, forAttribute: enhancedAX) }

    func layout() async throws {
        for _ in 0..<12 {
            window.contentView?.superview?.layoutSubtreeIfNeeded()
            try await Task.sleep(for: .milliseconds(45))
        }
    }

    func allViews(_ view: NSView) -> [NSView] { [view] + view.subviews.flatMap(allViews) }
    func marker(_ id: String) throws -> NowPlayingLayoutProbe.Marker {
        try #require(allViews(host.view).compactMap { $0 as? NowPlayingLayoutProbe.Marker }
            .first { $0.accessibilityIdentifier() == id })
    }

    func bounds(of view: NSView) -> CGRect {
        window.convertToScreen(view.convert(view.bounds, to: nil))
    }

    func hit(at point: NSPoint) throws -> NSView {
        let root = try #require(window.contentView)
        let superview = try #require(root.superview)
        let pointInSuperview = superview.convert(window.convertPoint(fromScreen: point), from: nil)
        return try #require(root.hitTest(pointInSuperview))
    }

    func midpoint(_ rect: CGRect) -> NSPoint { NSPoint(x: rect.midX, y: rect.midY) }

    func accessibleElement(in element: AnyObject, where matches: (AnyObject) -> Bool) -> AnyObject? {
        if matches(element) { return element }
        for child in element.accessibilityChildren?() ?? [] {
            if let result = accessibleElement(in: child as AnyObject, where: matches) { return result }
        }
        return nil
    }

    func expectAccessibilityHit(at point: NSPoint, label: String) {
        let hit = window.accessibilityHitTest(point) as AnyObject?
        #expect(hit?.accessibilityLabel?() == label || accessibilityText(hit) == label,
                "Window accessibility hit at \(point) returned \(String(describing: hit))")
    }

    func accessibilityText(_ element: AnyObject?) -> String? {
        guard let element else { return nil }
        let value: Any? = element.accessibilityValue?()
        return value as? String
    }

    func viewports(in pane: CGRect) -> [NSScrollView] {
        allViews(host.view).compactMap { $0 as? NSScrollView }.filter {
            let viewport = bounds(of: $0.contentView)
            return !viewport.isEmpty && pane.insetBy(dx: -1, dy: -1).contains(viewport)
        }
    }

    try await layout()
    try #require(accessibleElement(in: window) { $0 is NSSplitView } != nil)
    try #require(allViews(host.view).contains { $0 is NSOutlineView })
    #expect(model.destination == .playlist(defaultPlaylistId))
    model.nowPlaying.open(.details)
    try await layout()
    #expect(accessibleElement(in: window) { $0 is NSSplitView } == nil,
            "The covered split view and native columns must leave the window's AX tree")
    let sheet = try marker("nowPlaying.layout.sections")
    let sheetBounds = bounds(of: sheet)
    let end = try marker("nowPlaying.layout.lastNote")
    let scrolls = viewports(in: sheetBounds)
    let details = try #require(scrolls.first { bounds(of: $0).midX < sheetBounds.midX })
    let queue = try #require(scrolls.first { bounds(of: $0).midX > sheetBounds.midX })
    let detailsAX = try #require(accessibleElement(in: window) { $0.accessibilityIdentifier?() == "nowPlaying.details" })
    let addAX = try #require(accessibleElement(in: detailsAX) {
        $0.accessibilityLabel?() == "Add to a Playlist" || $0.accessibilityTitle?() == "Add to a Playlist"
    })
    let addFrame = try #require(addAX.accessibilityFrame?())
    #expect(bounds(of: details.contentView).contains(addFrame))
    let addPoint = midpoint(addFrame)
    expectAccessibilityHit(at: addPoint, label: "Add to a Playlist")
    let play = try #require(accessibleElement(in: detailsAX) { $0.accessibilityLabel?() == "Play" })
    expectAccessibilityHit(at: midpoint(try #require(play.accessibilityFrame?())), label: "Play")
    let showNotes = try #require(accessibleElement(in: detailsAX) {
        accessibilityText($0) == "Show Notes" || $0.accessibilityLabel?() == "Show Notes"
    })
    expectAccessibilityHit(at: midpoint(try #require(showNotes.accessibilityFrame?())), label: "Show Notes")
    let picker = try #require(accessibleElement(in: window) { $0.accessibilityIdentifier?() == "nowPlaying.section" })
    let detailsSegment = try #require(accessibleElement(in: picker) { $0.accessibilityLabel?() == "Details" })
    let segmentFrame = try #require(detailsSegment.accessibilityFrame?())
    expectAccessibilityHit(at: midpoint(segmentFrame), label: "Details")
    #expect(sheet.accessibilityHitTest(addPoint) == nil, "The geometry marker must not cover Add in accessibility hit testing")
    #expect(try hit(at: addPoint).isDescendant(of: details))

    func episodeTitle(in root: AnyObject) -> AnyObject? {
        accessibleElement(in: root) { accessibilityText($0) == first.title }
    }
    let barBefore = try #require(accessibleElement(in: window) { $0.accessibilityIdentifier?() == "library.player" })
    try #require(episodeTitle(in: barBefore) != nil)
    let editing = try #require(app.editing)
    let addDraft = "add/" + (try JSONEncoder().encode([first.id])).base64EncodedString()
    let draftFields = ["target", "open", "name"].map { addDraft + "/" + $0 }
    let savedDraft = draftFields.map { editing.drafts[$0] }
    defer {
        for (key, value) in zip(draftFields, savedDraft) {
            if value.isEmpty { editing.drafts.remove(key) } else { editing.drafts[key] = value }
        }
    }
    editing.drafts[addDraft + "/target"] = "workshop"
    editing.drafts[addDraft + "/open"] = "true"
    #expect(addAX.accessibilityPerformPress?() == true)
    try await layout()
    let addSheet = try #require(window.attachedSheet)
    #expect(addSheet.alphaValue == 0, "HiddenTestWindows hides the sheet before AppKit attaches it")
    let submit = try #require(accessibleElement(in: addSheet) {
        $0.accessibilityLabel?() == "Add" || $0.accessibilityTitle?() == "Add"
    })
    #expect(submit.accessibilityPerformPress?() == true)
    try await layout()
    #expect(window.attachedSheet == nil)
    #expect(try await db.loadState().playlists.first { $0.id == "workshop" }?.entries.map(\.episodeId) == [first.id])
    #expect(model.nowPlaying.isOpen && model.nowPlaying.tab == .details)
    let barAfter = try #require(accessibleElement(in: window) { $0.accessibilityIdentifier?() == "library.player" })
    #expect(episodeTitle(in: barAfter) != nil, "The bar keeps its episode title after the Add sheet closes")
    let detailsTitle = try #require(accessibleElement(in: window) { $0.accessibilityIdentifier?() == "nowPlaying.episodeTitle" })
    #expect(accessibilityText(detailsTitle) == first.title)

    #expect(!bounds(of: details.contentView).intersects(bounds(of: end)), "The last show-notes link starts below the fold")
    let jump = try #require(accessibleElement(in: detailsAX) {
        $0.accessibilityRole?() == .link && $0.accessibilityLabel?() == "Jump to timestamp"
    })
    let jumpPoint = midpoint(try #require(jump.accessibilityFrame?()))
    let selectableText = window.accessibilityHitTest(jumpPoint) as AnyObject?
    #expect(accessibilityText(selectableText)?.contains("Jump to timestamp") == true)

    let document = try #require(details.documentView)
    let bottom = document.convert(end.bounds, from: end)
    #expect(document.scrollToVisible(bottom))
    details.reflectScrolledClipView(details.contentView)
    try await layout()
    #expect(bounds(of: details.contentView).contains(bounds(of: end)))
    #expect(try hit(at: midpoint(bounds(of: end))).isDescendant(of: details))
    let timestamp = try #require(accessibleElement(in: detailsAX) {
        $0.accessibilityRole?() == .link && $0.accessibilityLabel?() == "0:42"
    })
    let timestampPoint = midpoint(try #require(timestamp.accessibilityFrame?()))
    let timestampText = window.accessibilityHitTest(timestampPoint) as AnyObject?
    #expect(accessibilityText(timestampText)?.contains("0:42") == true)
    #expect(sheet.accessibilityHitTest(midpoint(bounds(of: end))) == nil)

    let queueViewport = bounds(of: queue.contentView)
    #expect(queue.contentView.documentRect.height > queueViewport.height)
    #expect(try hit(at: midpoint(queueViewport)).isDescendant(of: queue))
    #expect(sheet.accessibilityHitTest(midpoint(queueViewport)) == nil)

    var materialized = Set<Int>()
    app.nowPlayingChapterRowEvaluated = { materialized.insert($0) }
    defer { app.nowPlayingChapterRowEvaluated = nil }
    model.nowPlaying.open(.chapters)
    try await layout()
    let chapters = try #require(viewports(in: sheetBounds).first { bounds(of: $0).midX < sheetBounds.midX })
    let chapterViewport = bounds(of: chapters.contentView)
    #expect(chapters.contentView.documentRect.height > chapterViewport.height)
    #expect(try hit(at: midpoint(chapterViewport)).isDescendant(of: chapters))
    #expect(sheet.accessibilityHitTest(midpoint(chapterViewport)) == nil)
    let chapterButton = try #require(accessibleElement(in: window) { $0.accessibilityLabel?() == "Go to Chapter 2 at 0:02" })
    let chapterPoint = midpoint(try #require(chapterButton.accessibilityFrame?()))
    let chapterHit = try #require(window.accessibilityHitTest(chapterPoint) as AnyObject?)
    #expect(chapterHit.accessibilityLabel?() == "Go to Chapter 2 at 0:02")
    #expect(chapterHit.accessibilityRole?() == .button)
    #expect(materialized.count < first.chapters.count, "Chapter rows should remain lazy")
    let nativeButton = try #require((chapterHit as? NSButtonCell)?.controlView as? NSButton)
    #expect(nativeButton.sendAction(nativeButton.action, to: nativeButton.target))
    try await layout()
    await player.settle()
    #expect(player.display?.position == 2)

    model.nowPlaying.close()
    try await layout()
    #expect(accessibleElement(in: window) { $0 is NSSplitView } != nil)
    await app.shutdownPlayback()
}

@MainActor @Test func hostedNowPlayingDeliversFocusToItsRenderedTargets() async throws {
    let (db, player, _, _) = try await playbackFixture()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db })
    await app.startStandalone()
    await app.playback?.shutdown()
    app.installPlaybackForTesting(player)
    let library = try #require(app.library)
    let presentation = NowPlayingPresentation(), probe = NowPlayingFocusProbe()
    let surface = NowPlayingSurface(presentation: presentation, controller: player, library: library, app: app,
                                    playlistPresentation: PlaylistPresentation(), openPlaylist: {}, barHeightChanged: { _ in })
        .environment(\.nowPlayingFocusProbe, probe)
    let window = NSWindow(contentViewController: NSHostingController(rootView: surface))
    window.isReleasedWhenClosed = false
    window.setContentSize(NSSize(width: 1180, height: 760))
    defer { window.close() }

    func waitForFocusDelivery(_ target: NowPlayingFocusTarget) async throws -> Bool {
        for _ in 0..<50 {
            window.contentView?.superview?.layoutSubtreeIfNeeded()
            if probe.delivered == target { return true }
            try await Task.sleep(for: .milliseconds(20))
        }
        return false
    }

    presentation.open() // The action exported to Controls > Now Playing.
    #expect(try await waitForFocusDelivery(.section))
    presentation.close()
    #expect(try await waitForFocusDelivery(.artwork))
    presentation.open(from: .queue) // The action exported to Up Next.
    #expect(try await waitForFocusDelivery(.upNext))

    // Drive the Escape monitor's key-window decision without activating the test process.
    #expect(!presentation.escape(inKeyWindow: false, hasAttachedSheet: false))
    #expect(presentation.escape(inKeyWindow: true, hasAttachedSheet: window.attachedSheet != nil))
    #expect(try await waitForFocusDelivery(.queue))
    #expect(!window.isVisible)
    await app.shutdownPlayback()
}

#endif

/// pod-i18: a paused load shows stored Chapters only; the lookup runs when playback starts, again
/// at the next play after a failure, and not again after an answer, even none.
@MainActor @Test func chaptersAreLookedUpWhenPlaybackStartsNotOnAPausedLoad() async throws {
    let db = try LocalDatabase(path: ":memory:")
    var state = State.initial()
    state.playlists[0].entries = [.init(episodeId: "a", position: 0, positionAt: 0)]
    state.playlists[0].cursor = "a"
    try await db.saveState(state)
    var first = episode(duration: 100); first.chapters = []
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [first])
    let lookups = Mutex<[String]>([])
    let player = PlaybackController(database: db, origin: nil, audio: FakeAudio(), clock: FakePlayerClock().clock,
                                    systemIntegration: false, chapters: { id, _ in
        let count = lookups.withLock { $0.append(id); return $0.count }
        if count == 1 { throw URLError(.notConnectedToInternet) }
        return []
    })
    player.refresh(); await player.settle()
    try await Task.sleep(for: .milliseconds(30))
    #expect(lookups.withLock { $0 }.isEmpty, "Restoring the paused Entry asks no one")
    for _ in 0..<3 {
        player.play(); await player.settle()
        try await Task.sleep(for: .milliseconds(30))
        player.pause(); await player.settle()
    }
    #expect(lookups.withLock { $0 } == ["a", "a"], "Failed once, then answered none: not asked again")
}

@MainActor @Test func periodicPlaybackReportsPersistEvery15sButThrottleSyncTo60sWhilePauseSeekFlushSyncImmediately() async throws {
    let db = try LocalDatabase(path: ":memory:")
    var state = State.initial()
    state.playlists[0].entries = [.init(episodeId: "a", position: 0, positionAt: 0)]
    state.playlists[0].cursor = "a"
    try await db.saveState(state)
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [episode(duration: 600)])

    let audio = FakeAudio()
    audio.duration = 600
    let clock = FakePlayerClock(now: 1_000_000)
    var localUpdates = 0
    var syncRequests = 0
    let player = PlaybackController(
        database: db, origin: nil, audio: audio, clock: clock.clock, systemIntegration: false,
        changed: { localUpdates += 1 },
        syncRequested: { syncRequests += 1 }
    )

    player.play()
    await player.settle()
    #expect(syncRequests == 0)

    // 15s, 30s, 45s periodic ticks persist locally to SQLite, but do NOT trigger immediate network sync.
    for step in [15.0, 30.0, 45.0] {
        clock.advance(15)
        audio.tick(step)
        await player.settle()
        #expect(try await db.loadState().playlists[0].entries[0].position == step)
        #expect(syncRequests == 0)
    }
    #expect(localUpdates == 3)
    #expect(try await db.outbox().count == 3)

    // 60s periodic tick triggers network sync.
    clock.advance(15)
    audio.tick(60)
    await player.settle()
    #expect(try await db.loadState().playlists[0].entries[0].position == 60)
    #expect(syncRequests == 1)

    // 75s periodic tick defers sync again.
    clock.advance(15)
    audio.tick(75)
    await player.settle()
    #expect(syncRequests == 1)

    // Pause immediately triggers sync even right after a 15s tick.
    clock.advance(0.5)
    audio.position = 75.5
    player.pause()
    await player.settle()
    #expect(syncRequests == 2)

    // Resume, advance 15s (deferred), then flush (app resign) triggers sync immediately.
    player.play(); await player.settle()
    clock.advance(15); audio.tick(90.5); await player.settle()
    #expect(syncRequests == 2)
    player.flush(); await player.settle()
    #expect(syncRequests == 3)

    // Seek triggers sync immediately.
    clock.advance(5)
    player.seek(200); await player.settle()
    #expect(syncRequests == 4)

    await player.shutdown()
}

@MainActor @Test func clockTimerRunsOnlyWhilePlayingOrTimedSleepIsActive() async throws {
    let (_, player, _, _) = try await playbackFixture()
    // Idle / paused without sleep timer: no 500ms timer running.
    #expect(!player.isClockTimerActive)

    // Playing starts the clock timer.
    player.play(); await player.settle()
    #expect(player.wantsPlayback && player.isClockTimerActive)

    // Pausing stops the clock timer.
    player.pause(); await player.settle()
    #expect(!player.wantsPlayback && !player.isClockTimerActive)

    // Timed sleep timer while paused starts the clock timer.
    player.sleepAfter(minutes: 5); await player.settle()
    #expect(!player.wantsPlayback && player.isClockTimerActive)

    // Clearing sleep timer while paused stops the clock timer again.
    player.setSleep(nil); await player.settle()
    #expect(!player.isClockTimerActive)

    // End-of-episode sleep while paused does not need a 500ms polling timer.
    player.setSleep(.episodeEnd); await player.settle()
    #expect(!player.isClockTimerActive)

    await player.shutdown()
    #expect(!player.isClockTimerActive)
}

@MainActor @Test func inspectorAndSleepMenuProjectionsIgnorePositionTicks() async throws {
    let chapters = [
        Chapter(start: 0, title: "Intro", artwork: nil, url: nil),
        Chapter(start: 60, title: "Main", artwork: nil, url: nil),
    ]
    let (_, player, audio, clock) = try await playbackFixture(chapters: chapters)
    player.play(); await player.settle()

    let observedChanged = Mutex(false)
    withObservationTracking {
        _ = player.displayedEpisodeID
        _ = player.queueTarget
        _ = player.chapterIndex
        _ = player.chapterRows
        _ = player.sleepTimer
        _ = player.wantsPlayback
    } onChange: {
        observedChanged.withLock { $0 = true }
    }

    // Multiple position ticks within the same chapter must not invalidate Inspector or SleepMenu projections.
    for sec in [5.0, 10.0, 15.0, 20.0] {
        clock.advance(5)
        audio.tick(sec)
        await player.settle()
    }
    #expect(player.display?.position == 20)
    #expect(!observedChanged.withLock { $0 })

    // Crossing a chapter boundary updates chapterIndex as expected.
    clock.advance(45)
    audio.tick(65)
    await player.settle()
    #expect(player.chapterIndex == 1)
    #expect(observedChanged.withLock { $0 })

    await player.shutdown()
}

@MainActor @Test func inspectorChapterArtworkVerifiesChapterStartsBeforeReusingPlaybackIndex() async throws {
    let playbackChapters = [
        Chapter(start: 0, title: "Intro", artwork: Artwork(url: "https://example.test/p0.jpg"), url: nil),
        Chapter(start: 60, title: "Main", artwork: Artwork(url: "https://example.test/p1.jpg"), url: nil),
    ]
    let (_, player, audio, clock) = try await playbackFixture(chapters: playbackChapters)
    player.play(); await player.settle()
    clock.advance(30)
    audio.tick(30)
    await player.settle()
    #expect(player.chapterIndex == 0)

    // Inspector row has the same chapter count (2), but DIFFERENT start times (0 and 20):
    // at live position 30s, inspector must pick chapter 1 (start 20s), not playback's chapterIndex 0.
    let mismatchedChapters = [
        Chapter(start: 0, title: "A", artwork: Artwork(url: "https://example.test/m0.jpg"), url: nil),
        Chapter(start: 20, title: "B", artwork: Artwork(url: "https://example.test/m1.jpg"), url: nil),
    ]
    let episode = Episode(
        id: "a", subscriptionId: "s1", guid: "a", title: "Episode",
        description: "", published: 0, duration: 100,
        audioUrl: "https://example.test/ep.mp3",
        artwork: Artwork(url: "https://example.test/show.jpg"),
        chapters: mismatchedChapters,
        audioUpdatedAt: nil
    )
    let row = EpisodeRow(
        id: "a", episode: episode, shareURL: nil, title: "Episode", podcast: "Podcast",
        artworkURL: URL(string: "https://example.test/show.jpg"), published: 0, length: 100,
        badge: EpisodeBadge(playlistID: defaultPlaylistId), positionSource: nil, initialPosition: 0,
        isCursor: true, ordinal: 1, available: true, hasChapters: true
    )
    let resolved = InspectorArtwork.resolvedArtworkURL(for: row, playback: player)
    #expect(resolved == URL(string: "https://example.test/m1.jpg"))

    await player.shutdown()
}
