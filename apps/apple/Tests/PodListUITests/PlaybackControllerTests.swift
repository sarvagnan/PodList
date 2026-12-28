import Foundation
import Synchronization
import Testing
import MediaPlayer
#if os(macOS)
import SwiftUI
#endif
import PodListDomain
import PodListData
@testable import PodListUI

final class FakePlayerClock: Sendable {
    private let value: Mutex<Int64>
    init(now: Int64 = 0) { value = Mutex(now) }
    func advance(_ seconds: Double) { value.withLock { $0 += Int64(seconds * 1000) } }
    var clock: PlayerClock {
        PlayerClock(now: { self.value.withLock { $0 } }, uptime: { self.value.withLock { Double($0) / 1000 } }, offset: { _ in 0 })
    }
}
@MainActor final class FakeAudio: PlayerAudio {
    var position = 0.0
    var duration: Double? = 100
    var isPlaying = false
    var event: (@MainActor (PlayerAudioEvent) -> Void)?
    var loads: [(URL, Double, Double, Bool)] = []
    var effects: ResolvedAudio?
    var seekHook: ((Double) async -> Void)?
    var cancelPendingSeekCount = 0
    var ready = true
    func getReady(within limit: Duration) async -> Bool { ready }
    func configure(_ value: ResolvedAudio) { effects = value }
    func load(_ url: URL, position: Double, speed: Double, boost: Bool, play: Bool) {
        self.position = position; loads.append((url, position, speed, boost)); isPlaying = play
        if play { event?(.playing) }
    }
    func play(speed: Double) { isPlaying = true; event?(.playing) }
    func pause() { isPlaying = false }
    func seek(_ position: Double) async {
        if let seekHook { await seekHook(position) }
        self.position = position
    }
    func cancelPendingSeek() { cancelPendingSeekCount += 1 }
    func stop() { isPlaying = false }
    func tick(_ position: Double) { self.position = position; event?(.tick) }
}
@MainActor private func playbackFixture(clear: Bool = true, intro: Double = 0, outro: Double = 0, chapters: [Chapter] = [], title: String = "Alpha") async throws -> (LocalDatabase, PlaybackController, FakeAudio, FakePlayerClock) {
    let db = try LocalDatabase(path: ":memory:")
    try await db.setMeta("serverProtocolVersion", String(SyncProtocol.version))
    var state = State.initial()
    state.playlists[0].clearOnPlayed = clear
    state.playlists[0].entries = [.init(episodeId: "a", position: 0, positionAt: 0), .init(episodeId: "b", position: 10, positionAt: 0)]
    state.playlists[0].cursor = "a"
    state.playbackSettings = .init(speed: 1, skipIntro: intro, skipOutro: outro, volumeBoost: true)
    var sub = subscription(); sub.playedThreshold = nil; sub.playbackSettings = .init()
    try await db.saveState(state)
    var first = episode(title: title, duration: 100)
    first.chapters = chapters
    try await db.upsertLibrary(subscriptions: [sub], episodes: [first, episode("b", duration: 100)])
    let audio = FakeAudio(), clock = FakePlayerClock()
    let player = PlaybackController(database: db, origin: URL(string: "https://server")!, audio: audio, clock: clock.clock, systemIntegration: false)
    player.refresh(); await player.settle()
    return (db, player, audio, clock)
}
#if os(macOS)
@MainActor @Test func playerBarFitsByAvailableWidthRegardlessOfTitleLength() async throws {
    for title in ["Short", String(repeating: "This episode has a very long title. ", count: 8)] {
        let (_, player, _, _) = try await playbackFixture(title: title)
        #expect(player.metadata?.title == title)
        let bar = PlayerBar(controller: player, queue: nil, toggleNowPlaying: {}, openNowPlaying: {},
                            openChapters: {}, openQueue: {})
        func height(_ width: CGFloat, scale: CGFloat = 1) -> CGFloat {
            NSHostingView(rootView: bar.environment(\.macTextScale, scale).frame(width: width)).fittingSize.height
        }
        #expect(height(1320) == PlayerBar.barHeight)
        #expect(height(900) == PlayerBar.barHeight)
        // The smallest Library window is 760 pt with 14 pt player margins.
        #expect(height(732) == PlayerBar.barHeight)
        #expect(height(732, scale: 1.2) > PlayerBar.barHeight * 1.2)
        #expect(height(680) > PlayerBar.barHeight)
        #expect(height(900, scale: 1.4) > PlayerBar.barHeight * 1.4)
        await player.shutdown()
    }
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
        let summary = await PlaybackQueueSummary.prepare(library, loaded: player.queueTarget)
        #expect(summary?.currentID == (clear ? nil : "a"))
        #expect(summary?.countText == (clear ? "1 episode" : "Episode 1 of 2"))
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
        #expect(finished.entries.map(\.episodeId) == (clear ? [] : ["a", "b"]))
        #if os(macOS)
        let last = PlaybackQueueSummary(retained, loaded: player.queueTarget)
        #expect(last.currentID == (clear ? nil : "b"))
        #expect(last.countText == (clear ? "0 episodes" : "Episode 2 of 2"))
        #endif
        #expect(finished.entries.dropFirst(next).isEmpty)
        await player.shutdown()
    }
}
@MainActor @Test func playerSeekFlushesBothSidesAndSpeedIsSaved() async throws {
    let (db, player, audio, clock) = try await playbackFixture()
    player.play(); await player.settle()
    clock.advance(5); audio.tick(5); await player.settle()
    player.seek(50); await player.settle()
    let reports = try await db.outbox().map(\.change)
    #expect(reports.count == 2)
    if case let .reportPosition(_, _, position, _, amounts) = reports[0] { #expect(position == 5 && amounts?.reduce(0) { $0 + $1.seconds } == 5) }
    if case let .reportPosition(_, _, position, _, amounts) = reports[1] { #expect(position == 50 && amounts == nil) }
    player.setSpeed(2); await player.settle()
    #expect(player.display?.speed == 2 && audio.loads.count == 1)
    #expect(try await db.loadState().playbackSettings.speed == 2)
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
@MainActor @Test func aPausedPlayerClearsWhenAnotherDeviceFinishesTheLastEntry() async throws {
    let (db, player, audio, _) = try await playbackFixture()
    try await db.recordAll([
        .markPlayed(episodeId: "a", source: .playback(playlistId: "default")),
        .markPlayed(episodeId: "b", source: .playback(playlistId: "default"))
    ], at: 1_000)
    let changes = try await db.outbox()
    player.refresh(); await player.settle()
    #expect(player.display == nil && !player.wantsPlayback && audio.loads.isEmpty)
    #expect(try await db.outbox() == changes)
    await player.shutdown()
}

@MainActor @Test func aRemotePlayedMarkDoesNotCutOffLocalAudio() async throws {
    let (db, player, audio, _) = try await playbackFixture()
    player.play(); await player.settle()
    try await db.record(.markPlayed(episodeId: "a", source: .playback(playlistId: "default")), at: 1_000)
    player.refresh(); await player.settle()
    #expect(player.display?.episodeID == "a" && audio.isPlaying)
    player.pause(); await player.settle()
    #expect(player.display?.episodeID == "b" && !audio.isPlaying)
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

#if os(macOS)
@MainActor @Test(arguments: [false, true])
func phoneEpisodePlayLoadsTheChosenEpisodeWhenTheStoredCursorIsAlreadyThere(inPlaylist: Bool) async throws {
    let (db, player, audio, _) = try await playbackFixture()
    let editor = PlaylistEditingModel(database: db, drafts: PlaylistDrafts(scope: UUID().uuidString), player: { player })
    let commands = PhoneEpisodeCommands(editing: editor, playback: player)
    let target = BrowseEpisode(id: "b", title: "Beta", detail: "", artworkURL: nil, played: false, starred: false,
                               playlistID: inPlaylist ? defaultPlaylistId : nil)

    player.play(); await player.settle()
    try await db.record(.setCursor(playlistId: defaultPlaylistId, episodeId: "b"), at: 1000)
    player.refresh(); await player.settle()
    #expect(player.display?.episodeID == "a" && audio.isPlaying)
    #expect(try await db.readPlayback().entry?.episodeId == "b")

    #expect(await commands.perform(.play, for: target) == .handled)
    await player.settle()
    #expect(player.display?.episodeID == "b" && audio.isPlaying)
    #expect(audio.loads.map { $0.0.lastPathComponent } == ["a.mp3", "b.mp3"])
    if inPlaylist {
        try await db.record(.removeEntry(playlistId: defaultPlaylistId, episodeId: "b"), at: 2000)
        let outcome = await commands.perform(.play, for: target)
        #expect(outcome == .unavailable("The Episode action could not be completed. Choose the Episode again."))
        #expect(audio.loads.count == 2)
    }
    await player.shutdown()
}
#endif

@MainActor @Test(arguments: [false, true])
func undoPlayNowRestoresPlaybackIntentAndPosition(paused: Bool) async throws {
    let (db, player, audio, clock) = try await playbackFixture()
    let defaults = UserDefaults(suiteName: "PodListUndoPlayNow-" + UUID().uuidString)!
    let editing = PlaylistEditingModel(database: db, drafts: PlaylistDrafts(scope: "test", defaults: defaults), player: { player })
    player.play(); await player.settle()
    clock.advance(12); audio.tick(12); await player.settle()
    if paused { player.pause() } // The queued pause must take effect before capturing the inverse.
    _ = await editing.add(["b"], placement: .now)
    #expect(player.display?.episodeID == "b" && audio.isPlaying)
    for _ in 0..<2 {
        let loadCount = audio.loads.count
        await editing.reverse()
        #expect(player.display?.episodeID == "a" && player.display?.position == 12)
        #expect(player.wantsPlayback == !paused)
        #expect(audio.isPlaying == !paused)
        if paused { #expect(audio.loads.count == loadCount) }
        await editing.reverse(redo: true)
        #expect(player.display?.episodeID == "b" && audio.isPlaying)
    }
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

@MainActor @Test(arguments: [true, false])
func switchPlaylistRespectsCursorAndUndoesWithoutStartingPlayback(hasCursor: Bool) async throws {
    let (db, player, audio, _) = try await playbackFixture()
    var state = try await db.loadState()
    var other = state.playlists[0]
    other.id = "other"
    other.name = "Other"
    other.isDefault = false
    other.cursor = hasCursor ? "b" : nil
    state.playlists.append(other)
    try await db.saveState(state)
    let editing = PlaylistEditingModel(database: db, drafts: PlaylistDrafts(scope: UUID().uuidString), player: { player })
    #expect(await editing.switchPlaylist("other"))
    let switched = try await db.loadState()
    #expect(switched.activePlaylistId == "other")
    #expect(switched.playlists.first { $0.id == "other" }?.cursor == (hasCursor ? "b" : "a"))
    #expect(player.display?.playlistID == "other")
    #expect(!player.wantsPlayback && !audio.isPlaying && audio.loads.isEmpty)
    #expect(editing.undoTitle == "Undo Switch Playlist")
    await editing.reverse()
    let restored = try await db.loadState()
    #expect(restored.activePlaylistId == defaultPlaylistId)
    #expect(restored.playlists.first { $0.id == "other" }?.cursor == other.cursor)
    #expect(!player.wantsPlayback && !audio.isPlaying && audio.loads.isEmpty)
    #expect(player.userPlaybackRevision == 0)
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

@MainActor @Test func playerBarSpeedCyclesAndStepsAndSaves() async throws {
    let (db, player, _, _) = try await playbackFixture()
    for expected in [1.25, 1.5, 2, 1] {
        player.cycleSpeed(); await player.settle()
        #expect(player.displaySpeed == expected)
    }
    for expected in [0.75, 0.5, 0.5] {
        player.stepSpeed(up: false); await player.settle()
        #expect(player.displaySpeed == expected)
    }
    player.setSpeed(2)
    player.stepSpeed(up: true); await player.settle()
    #expect(player.displaySpeed == 2.25)
    player.setSpeed(2.5)
    player.stepSpeed(up: true); player.stepSpeed(up: true); player.stepSpeed(up: true)
    await player.settle()
    #expect(player.displaySpeed == 3)
    #expect(try await db.loadState().playbackSettings.speed == 3)
    await player.shutdown()
}

/// As on Android: for all podcasts, unless this podcast has its own or is asked to.
@MainActor @Test func aSpeedIsSavedForAllPodcastsOrForThisOne() async throws {
    let (db, player, audio, _) = try await playbackFixture()
    var said: [String] = []
    player.notify = { said.append($0) }
    func own() async throws -> Double? { try await db.readCatalogueFixture().subscriptions.first?.playbackSettings.speed }
    player.play(); await player.settle()
    player.setSpeed(1.5, for: .thisPodcast); await player.settle()
    #expect(try await own() == 1.5)
    #expect(try await db.loadState().playbackSettings.speed == 1)
    #expect(player.displaySpeed == 1.5 && player.speeds == SpeedChoice(all: 1, podcast: "Science", own: 1.5))
    // The bar's own steps go to where this podcast's speed is.
    player.stepSpeed(up: true); await player.settle()
    #expect(try await own() == 1.75)
    #expect(said.isEmpty)
    // For all podcasts: this one keeps its own, and that is said.
    player.setSpeed(2, for: .allPodcasts); await player.settle()
    #expect(player.displaySpeed == 1.75)
    #expect(try await db.loadState().playbackSettings.speed == 2)
    #expect(said == ["Saved for all podcasts. “Science” keeps its own speed, 1.75×."])
    player.clearPodcastSpeed(); await player.settle()
    #expect(try await own() == nil)
    #expect(player.displaySpeed == 2 && audio.loads.count == 1)
    // The same as for all podcasts isn't an own speed.
    player.setSpeed(2, for: .thisPodcast); await player.settle()
    #expect(try await own() == nil)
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
    player.sleepAfter(minutes: 15); await player.settle()
    clock.advance(163)
    player.pollPlaybackClock(); await player.settle()
    #expect(player.sleepValue.title == "12:17")
    player.stepSleep(up: true); await player.settle()
    #expect(player.sleepValue.title == "17:17")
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

#if os(macOS)
@MainActor @Test(arguments: [Placement.next, .last])
func nowPlayingAddPreservesTheCurrentEpisode(placement: Placement) async throws {
    let (db, player, _, _) = try await playbackFixture()
    let editor = PlaylistEditingModel(database: db, drafts: PlaylistDrafts(scope: UUID().uuidString), player: { player })
    #expect(await editor.add(["a"], to: defaultPlaylistId, placement: placement, preserveActiveCursor: true) == defaultPlaylistId)
    #expect(player.display?.episodeID == "a")
    #expect(try await db.loadState().playlists[0].cursor == "a")
    await player.shutdown()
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

    player.play(); await player.settle()
    #expect(player.wantsPlayback && player.isClockTimerActive)

    player.pause(); await player.settle()
    #expect(!player.wantsPlayback && !player.isClockTimerActive)

    player.sleepAfter(minutes: 5); await player.settle()
    #expect(!player.wantsPlayback && player.isClockTimerActive)

    player.setSleep(nil); await player.settle()
    #expect(!player.isClockTimerActive)

    // End-of-episode sleep while paused does not need a 500ms polling timer.
    player.setSleep(.episodeEnd); await player.settle()
    #expect(!player.isClockTimerActive)

    await player.shutdown()
    #expect(!player.isClockTimerActive)
}

@MainActor @Test(arguments: [false, true])
func phoneQueueEditsPreserveBothPlaylistsAndLoadedAudio(paused: Bool) async throws {
    let (database, player, audio, clock) = try await playbackFixture()
    let editor = PlaylistEditingModel(database: database, drafts: PlaylistDrafts(scope: UUID().uuidString), player: { player })
    player.play(); await player.settle()
    clock.advance(12); audio.tick(12); await player.settle()
    if paused { player.pause(); await player.settle() }
    let id = try #require(await editor.add(["b"], newName: "Workshop", placement: .last, preserveTargetCursor: true))
    _ = await editor.add(["c"], to: id, placement: .last, preserveTargetCursor: true)
    _ = await editor.add(["a"], to: id, placement: .last, preserveTargetCursor: true)
    let timestamp = Int64(Date().timeIntervalSince1970 * 1000) + 1
    try await database.record(.reportPosition(playlistId: id, episodeId: "a", position: 39, listenedAt: timestamp), at: timestamp)
    let seeded = try await database.loadState()
    #expect(seeded.playlists.first { $0.id == id }?.entries.last?.position == 39)
    _ = await editor.add(["a"], to: id, placement: .next, preserveTargetCursor: true)
    let before = try await database.loadState()
    let workshop = try #require(before.playlists.first { $0.id == id })
    #expect(workshop.entries.map(\.episodeId) == ["b", "a", "c"])
    #expect(workshop.entries[1].position == 39)
    #expect(workshop.cursor == "b")
    // Attempting to queue the current Entry again must not move it or consume an Undo.
    _ = await editor.add(["b"], to: id, placement: .last, preserveTargetCursor: true)
    #expect(try await database.loadState().playlists == before.playlists)
    await editor.reverse()
    let undone = try await database.loadState()
    #expect(undone.playlists.first { $0.id == id }?.entries.map(\.episodeId) == ["b", "c", "a"])
    await editor.reverse(redo: true)
    let after = try await database.loadState()
    #expect(after.playlists.first { $0.id == id }?.entries == workshop.entries)
    #expect(after.activePlaylistId == defaultPlaylistId)
    #expect(player.display?.episodeID == "a" && player.display?.position == 12)
    #expect(audio.isPlaying == !paused && audio.loads.count == 1)
    await player.shutdown()
}

@MainActor @Test func routeLossImmediatelySilencesPlaybackAndRejectsQueuedRestarts() async throws {
    let (_, player, audio, clock) = try await playbackFixture()
    player.play()
    await player.settle()
    clock.advance(5)
    audio.tick(5)
    await player.settle()
    #expect(audio.isPlaying)
    player.play()
    player.pauseForOutputChange()
    #expect(!audio.isPlaying && !player.wantsPlayback)
    audio.event?(.playing)
    audio.event?(.ended)
    await player.settle()
    #expect(!audio.isPlaying && !player.wantsPlayback)
    #expect(player.display?.episodeID == "a" && player.display?.position == 5)
    player.play()
    await player.settle()
    #expect(audio.isPlaying)
}

@MainActor @Test func effectsFollowTheLoadedSubscriptionWithoutRestartingPlayback() async throws {
    let (db, player, audio, _) = try await playbackFixture()
    try await db.setMeta("serverProtocolVersion", "12")
    player.play(); await player.settle()
    audio.tick(15); await player.settle()
    let loads = audio.loads.count
    try await db.record(.setAudioSettings(subscriptionId: nil, settings: .init(
        normalizeVolume: true, enhanceSpeech: .strong, monoAudio: true)), at: 100)
    player.refresh(); await player.settle()
    #expect(audio.effects?.normalizeVolume == true && audio.effects?.volumeBoost == false)
    #expect(audio.effects?.monoAudio == true)
    try await db.record(.setAudioSettings(subscriptionId: "s", settings: .init(
        normalizeVolume: false, monoAudio: false)), at: 200)
    player.refresh(); await player.settle()
    #expect(audio.effects?.normalizeVolume == false && audio.effects?.volumeBoost == true)
    #expect(audio.effects?.monoAudio == false && audio.effects?.enhanceSpeech == .strong)
    #expect(audio.loads.count == loads && audio.position == 15 && audio.isPlaying)
    await player.shutdown()
}

#if os(macOS)
@MainActor @Test func contextReplayIsLocalAndAnExplicitSeekWins() async throws {
    let (db, player, audio, clock) = try await playbackFixture(intro: 10)
    player.resumeWithContext = { true }
    player.play(); await player.settle()
    clock.advance(20); audio.tick(30); await player.settle()
    player.pause(); await player.settle()
    clock.advance(65)
    player.play(); await player.settle()
    #expect(audio.position == 25)
    let saved = try await db.loadState()
    #expect(saved.playlists[0].entries.first?.position == 30)
    clock.advance(1); audio.tick(26); await player.settle()
    player.pause(); await player.settle()
    clock.advance(65)
    player.play(); await player.settle()
    #expect(audio.position == 26)
    clock.advance(9); audio.tick(35); await player.settle()
    player.pause(); await player.settle()
    player.seek(45); await player.settle()
    clock.advance(65)
    player.play(); await player.settle()
    #expect(audio.position == 45)
    await player.shutdown()
}
#endif

@MainActor @Test func playerSeekUpdatesDisplaySynchronouslyAndNeverSnapsBackDuringPendingSeek() async throws {
    let (_, player, audio, clock) = try await playbackFixture()
    player.play(); await player.settle()
    clock.advance(10); audio.tick(10); await player.settle()
    #expect(player.display?.position == 10)

    var firstSeekStarted: CheckedContinuation<Void, Never>?
    var releaseFirstSeek: CheckedContinuation<Void, Never>?
    audio.seekHook = { target in
        guard target == 60 else { return }
        firstSeekStarted?.resume()
        firstSeekStarted = nil
        await withCheckedContinuation { continuation in
            releaseFirstSeek = continuation
        }
    }

    let enteredSeek = Task { @MainActor in
        await withCheckedContinuation { continuation in
            firstSeekStarted = continuation
        }
    }

    player.seek(60)
    // Display updates synchronously before the async seek finishes — zero snap-back.
    #expect(player.display?.position == 60)

    await enteredSeek.value
    // A stale tick arriving while audio.seek is in flight must not pull the bar back.
    clock.advance(1); audio.tick(11)
    #expect(player.display?.position == 60)

    // A second seek supersedes the in-flight seek, cancels it, and updates display immediately.
    player.seek(80)
    #expect(player.display?.position == 80)
    #expect(audio.cancelPendingSeekCount == 1)

    releaseFirstSeek?.resume()
    releaseFirstSeek = nil
    await player.settle()
    #expect(player.display?.position == 80)
    #expect(audio.position == 80)

    // Consecutive skips accumulate smoothly from the optimistic target.
    player.skip(10)
    player.skip(5)
    #expect(player.display?.position == 95)
    await player.settle()
    #expect(player.display?.position == 95)
    #expect(audio.position == 95)
    await player.shutdown()
}
