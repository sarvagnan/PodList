import Testing
@testable import PodListUI

#if os(macOS)
import Foundation
import PodListDomain
import PodListData

@MainActor @Test func reviewListeningStatsObserveALateEpisodeAndItsDeletion() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    var state = State.initial()
    state.episodeStates["a"] = EpisodeState(episodeId: "a", played: .init(at: 1, source: .playback(playlistId: "default")), starred: false)
    try await db.saveState(state)
    try await db.upsertLibrary(subscriptions: [subscription(removed: true)], episodes: [])
    var total: String?
    let read = Task { await observeListeningStats(in: db) { total = $0.totals.last?.value } }
    defer { read.cancel() }
    func expectFinished(_ text: String) async throws {
        let deadline = ContinuousClock.now + .seconds(15)
        while total?.hasSuffix(text) != true && ContinuousClock.now < deadline {
            try await Task.sleep(for: .milliseconds(5))
        }
        #expect(total?.hasSuffix(text) == true)
    }
    try await expectFinished("0 Episodes finished")
    try await db.upsertLibrary(subscriptions: [], episodes: [episode()])
    try await expectFinished("1 Episode finished")
    try await db.execute("DELETE FROM episode WHERE id = 'a'")
    try await expectFinished("0 Episodes finished")
    #expect(try await db.loadState().episodeStates["a"]?.played != nil)
}

@MainActor @Test(arguments: [false, true])
func statsPlaylistActionUsesTheActivePlaylistInAnOpenOrReopenedLibrary(hasListeningTime: Bool) async throws {
    let db = try await fixtureDatabase()
    var state = fixtureState()
    let amounts = hasListeningTime ? [ListeningAmount(day: "2026-11-23", subscriptionId: "s", seconds: 42)] : []
    state.listeningLog = Listening.add([:], amounts: amounts)
    try await db.saveState(state)
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db })
    var reopenCount = 0
    #expect(app.activePlaylistLinkAction { reopenCount += 1 } == nil)
    await app.startStandalone()
    let library = try #require(app.library)
    #expect(ListeningStats(log: library.state.listeningLog ?? [:], played: []).isEmpty == !hasListeningTime)
    let action = try #require(app.activePlaylistLinkAction { reopenCount += 1 })

    let open = WindowModel()
    let destination = PodListLink.playlist(library.state.activePlaylistId)
    var links: [PodListLink] = []
    var visible = true
    app.libraryNavigation.attach(window: open, activate: { visible }, openLink: { links.append($0) })
    action()
    #expect(links == [destination] && reopenCount == 0)

    visible = false
    action()
    #expect(links == [destination] && reopenCount == 1)
    let reopened = WindowModel()
    app.libraryNavigation.attach(window: reopened, activate: { true },
                                    openLink: { links.append($0) })
    #expect(links == [destination, destination])
}
#endif

@Test func shortListeningSessionsHaveNonzeroDurationsAndASecondsAxis() {
    #expect(ListeningStatsPresentation.time(0) == "0 seconds")
    #expect(ListeningStatsPresentation.time(0.01) == "0.1 seconds")
    #expect(ListeningStatsPresentation.time(0.6) == "0.6 seconds")
    #expect(ListeningStatsPresentation.time(1) == "1 second")
    #expect(ListeningStatsPresentation.time(45.3) == "45.3 seconds")
    #expect(ListeningStatsPresentation.time(60) == "1:00")
    #expect(ListeningStatsPresentation.usesSeconds([0, 0.6]))
    #expect(ListeningStatsPresentation.usesSeconds([0, 59.9]))
    #expect(!ListeningStatsPresentation.usesSeconds([0, 60]))
    #expect(!ListeningStatsPresentation.usesSeconds([0.6, 3600]))
}
