import ProtocolTestSupport
import Foundation
import Testing
import PodListDomain
@testable import PodListData

private func subscription(_ n: Int) -> Subscription {
    Subscription(id: "s\(n)", feedUrl: "https://example.test/feed/\(n)", title: n == 0 ? "Ámber Podcast" : "Blue Podcast",
                 author: nil, description: nil, artwork: .init(url: "https://example.test/art"), subscribedAt: 0,
                 unsubscribedAt: n == 2 ? 1 : nil, playedThreshold: nil, playbackSettings: .init())
}

private func episode(_ n: Int, subscription: Int = 0, title: String = "Amber", notes: String = "", published: Int64 = 0,
                     duration: Double? = nil) -> Episode {
    Episode(id: "e\(n)", subscriptionId: "s\(subscription)", guid: "g\(n)", title: title, description: notes,
            published: published, duration: duration, audioUrl: "https://example.test/audio/\(n)", artwork: nil,
            chapters: [], audioUpdatedAt: nil)
}

private struct FixtureRandom {
    var state: UInt64

    mutating func next(_ upper: Int) -> Int {
        state = state &* 6_364_136_223_846_793_005 &+ 1
        return Int((state >> 32) % UInt64(upper))
    }
}

private func containsWords(_ text: String, fields: [String]) -> Bool {
    let folded = fields.map(Mentions.fold)
    return Mentions.words(text).allSatisfy { word in folded.contains { $0.contains(word) } }
}

@Test(arguments: [UInt64(3), 17, 31, 53])
func randomizedStoreMatchesViewRulesAndPlaylistSearch(seed: UInt64) async throws {
    var random = FixtureRandom(state: seed)
    let subs = (0..<3).map(subscription)
    let episodes = (0..<64).map {
        episode($0, subscription: random.next(3), title: ["Ámber", "Beta", "A 50% update", "Waves"][random.next(4)],
                notes: ["", "Sea garden", "Ebb and flow", "Waves 50%"][random.next(4)],
                published: Int64(random.next(9)) - ($0 % 4 == 0 ? 86_400_000 : 0),
                duration: [nil, 10, 20, 30][random.next(4)])
    }
    let byID = Dictionary(uniqueKeysWithValues: episodes.map { ($0.id, $0) })
    var state = State.initial()
    var other = state.playlists[0]
    other.id = "other"
    other.isDefault = false
    other.name = "Other"
    state.playlists.append(other)
    for episode in episodes {
        let played = random.next(4) == 0 ? Played(at: 1, source: .user) : nil
        let starred = random.next(4) == 0
        state.episodeStates[episode.id] = EpisodeState(episodeId: episode.id, played: played, starred: starred)
        for i in state.playlists.indices where random.next(4) == 0 {
            state.playlists[i].entries.append(.init(episodeId: episode.id, position: Double(random.next(3)), positionAt: 0))
        }
    }
    state.playlists[0].entries.insert(.init(episodeId: "missing", position: 2, positionAt: 0), at: 0)
    let db = try LocalDatabase(path: ":memory:")
    try await db.upsertLibrary(subscriptions: subs, episodes: episodes)
    try await db.saveState(state)
    let store = db.episodeStore
    // Exercise both the pending-row fallback and the indexed path.
    for indexed in [false, true] {
        if indexed { while try await db.indexPendingEpisodes() != 0 {} }
        for attempt in 0..<36 {
            let played = ([nil] + PlayedFilter.allCases.map(Optional.some))[attempt % 4]
            let filter = ViewFilter(
                published: [nil, .between(from: 2, to: 5), .lastDays(days: 1)][random.next(3)],
                podcasts: [nil, .init(mode: .include, subscriptionIds: ["s0", "s2"]),
                           .init(mode: .exclude, subscriptionIds: ["s1"])][random.next(3)],
                text: [nil, "garden", "WAVES BLUE", "50%", "am"][random.next(5)], played: played,
                starred: [nil, nil, true, false][random.next(4)], notInAnyPlaylist: [nil, true][random.next(2)],
                minDuration: [nil, nil, 10][random.next(3)], maxDuration: [nil, nil, 20][random.next(3)])
            let view = View(id: "fixture", name: "Fixture", filter: filter, sort: ViewSort.allCases[attempt / 4 % 4],
                            limit: [nil, -1, 0, 4, 16][random.next(5)])
            let expected = ViewRules.evaluate(view, subscriptions: subs, episodes: episodes, state: state, now: 6)
            let list = EpisodeListQuery.view(view, now: 6)
            #expect(try await store.selectAll(list, generation: 1).value == expected.map(\.id))
            let legacyCount = ViewRules.count(view, subscriptions: subs, episodes: episodes, state: state, now: 6)
            #expect(try await store.count(list, generation: 1).value == legacyCount)
            let query = "amber sea"
            let searched = expected.filter { episode in
                containsWords(query, fields: [episode.title, episode.description,
                    subs.first { $0.id == episode.subscriptionId }!.title])
            }
            let within = EpisodeListQuery.view(view, now: 6, search: query)
            #expect(try await store.selectAll(within, generation: 2).value == searched.map(\.id))
            #expect(try await store.count(within, generation: 2).value == searched.count)
        }
        let playlist = state.playlists[0]
        for query in ["", "garden", "blue waves", "pending", "50%"] {
            let expected = playlist.entries.map(\.episodeId).filter { id in
                guard let ep = byID[id] else {
                    return containsWords(query, fields: ["Episode details pending sync", "Podcast details pending sync"])
                }
                return containsWords(query, fields: [ep.title, ep.description, subs.first { $0.id == ep.subscriptionId }!.title])
            }
            let list = EpisodeListQuery.playlist(playlist.id, search: query)
            #expect(try await store.selectAll(list, generation: 1).value == expected)
            #expect(try await store.count(list, generation: 1).value == expected.count)
        }
    }
}

@Test func viewportPositionsSelectionAndPinnedSummaries() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let a = episode(1, title: "Ámber", notes: "Show notes", published: 3, duration: 30)
    let b = episode(2, title: "Beta", published: 2, duration: 20)
    let c = episode(3, title: "A32", published: 1)
    try await db.upsertLibrary(subscriptions: [subscription(0)], episodes: [c, b, a])
    let list = EpisodeListQuery.view(.init(id: "v", name: "View", filter: .init(), sort: .publishedDesc, limit: nil), now: 3)
    let store = db.episodeStore
    let viewport = try await store.firstScreen(list, size: 2, generation: 7)
    #expect(viewport.value.map(\.id) == [a.id, b.id])
    #expect(viewport.value.first?.artworkURL == "https://example.test/art")
    #expect(viewport.value.first?.shareURL == a.audioUrl)
    let order = try await store.order(list, generation: 7)
    #expect(viewport.value.map(\.rowID) == Array(order.value.prefix(2)))
    #expect(try await store.rows(list, range: 1..<5, generation: 7).value.map(\.id) == [b.id, c.id])
    #expect(try await store.position(of: c.id, in: list, generation: 7).value == 2)
    #expect(try await store.position(of: "unknown", in: list, generation: 7).value == nil)
    #expect(try await store.restorationAnchor(id: b.id, fallback: 10, in: list, generation: 7).value == .init(id: b.id, position: 1))
    #expect(try await store.restorationAnchor(id: "missing", fallback: 10, in: list, generation: 7).value == .init(id: c.id, position: 2))
    #expect(try await store.restorationAnchor(id: "missing", fallback: 0, in: list, generation: 7).value == .init(id: a.id, position: 0))
    #expect(try await store.selectionSummary([a.id, c.id, "unknown"], in: list, generation: 7).value == .init(count: 2, duration: 30, knownLengths: 1, available: 2, starred: 0, played: 0))
    #expect(try await store.selectionSummary(nil, in: list, generation: 7).value == .init(count: 3, duration: 50, knownLengths: 2, available: 3, starred: 0, played: 0))
    #expect(try await store.detail(a.id).value?.episode.description == "Show notes")
    #expect(try await store.chapters(for: a.id, generation: 7).value.isEmpty)
    #expect(try await store.nextTitle(prefix: "a", after: nil, in: list, generation: 7).value == 0)
    #expect(try await store.nextTitle(prefix: "A", after: 0, in: list, generation: 7).value == 2)
    #expect(try await store.nextTitle(prefix: "a", after: 2, in: list, generation: 7).value == 0)

    var cache = EpisodeSummaryCache()
    cache.pin([a.id, b.id], for: .visible)
    cache.pin([b.id], for: .playing)
    cache.fill(viewport, generation: 7)
    cache.pin([], for: .visible)
    #expect(cache[a.id] == nil)
    #expect(cache[b.id]?.title == "Beta")
    cache.invalidate(ids: [b.id], through: viewport.revision + 1)
    cache.fill(viewport, generation: 7)
    #expect(cache[b.id] == nil)
}

@Test func committedChangeFeedReportsActualWritesAndResetsLaggingReaders() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.ensureState()
    let store = db.episodeStore
    let list = EpisodeListQuery.view(.init(id: "v", name: "View", filter: .init(), sort: .publishedDesc, limit: 1), now: 0)
    let initial = try await store.snapshotAndSubscribe(list, firstScreenSize: 1, generation: 1)
    var updates = initial.subscription.updates.makeAsyncIterator()
    let e = episode(1)
    try await db.upsertLibrary(subscriptions: [subscription(0)], episodes: [e])
    #expect(await updates.next() != nil)
    let inserted = try #require(try await store.firstScreen(list, size: 1, generation: 1).value.first)
    try await db.upsertLibrary(subscriptions: [subscription(0)], episodes: [e])
    var changed = e
    changed.description = "Only the notes changed"
    try await db.upsertLibrary(subscriptions: [subscription(0)], episodes: [changed], cursor: 2, catalogueComplete: true)
    let batch = await db.libraryChanges(since: initial.snapshot.revision)
    guard case let .changes(through: latest, changes) = batch else { Issue.record("Expected the committed changes"); return }
    #expect(changes.count == 3)
    #expect(changes[0].insertedEpisodes == [inserted.rowID])
    #expect(changes[0].subscriptions.count == 1)
    #expect(changes[1].insertedEpisodes.isEmpty && changes[1].updatedEpisodes.isEmpty && changes[1].subscriptions.isEmpty)
    #expect(changes[2].updatedEpisodes == [inserted.rowID])
    #expect(changes[2].catalogueComplete)
    #expect(!initial.snapshot.isCurrent(generation: 1, since: latest))
    #expect(!initial.snapshot.isCurrent(generation: 2, since: initial.snapshot.revision))

    let invalid = episode(2, subscription: 8)
    await #expect(throws: DatabaseFailure.self) {
        try await db.upsertLibrary(subscriptions: [], episodes: [episode(3), invalid])
    }
    #expect(await db.libraryRevision() == latest)
    #expect(try await store.detail("e3").value == nil)
    for _ in 0..<65 { try await db.upsertLibrary(subscriptions: [], episodes: []) }
    guard case let .reset(to: reset) = await db.libraryChanges(since: latest) else {
        Issue.record("Expected a reset when the change history no longer covered the reader"); return
    }
    #expect(reset == latest + 65)
}

@Test func optimisticStateReconcilesAtCommitRevisionAndUndoRestoresMembership() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.ensureState()
    let e = episode(1)
    try await db.upsertLibrary(subscriptions: [subscription(0)], episodes: [e])
    let store = db.episodeStore
    let unplayed = EpisodeListQuery.view(.init(id: "v", name: "Unplayed", filter: .init(played: .unplayed), sort: .publishedDesc, limit: 1), now: 0)
    #expect(try await store.count(unplayed, generation: 1).value == 1)
    let before = try await store.state(generation: 1)
    var overlay = OptimisticLibraryState(snapshot: before)
    let changes: [Change] = [.markPlayed(episodeId: e.id, source: .user)]
    let id = overlay.apply(changes, at: 1)
    #expect(overlay.state.episodeStates[e.id]?.played?.at == 1)
    let revision = try await store.commit(changes, at: 1)
    overlay.committed(id, revision: revision)
    overlay.reconcile(before)
    #expect(overlay.state.episodeStates[e.id]?.played?.at == 1)
    overlay.reconcile(try await store.state(generation: 1))
    #expect(try await store.count(unplayed, generation: 1).value == 0)
    let undo = try await db.reverseEdit([.markUnplayed(episodeId: e.id)], at: 2)
    let after = try await store.state(generation: 1)
    #expect(after.revision >= undo.revision)
    overlay.reconcile(after)
    #expect(overlay.state.episodeStates[e.id]?.played == nil)
    #expect(try await store.count(unplayed, generation: 1).value == 1)
}

@Test func replacingStateReportsTablesThatBecomeEmpty() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    var state = State.initial()
    state.views = [.init(id: "view", name: "Saved", filter: .init(), sort: .publishedDesc, limit: nil)]
    state.downloadRules = [.init(subscriptionId: "s0", deviceId: "d", mode: .onEntry, keepAtMost: nil, since: nil)]
    try await db.saveState(state)
    let before = await db.libraryRevision()
    try await db.saveState(.initial())
    guard case let .changes(_, changes) = await db.libraryChanges(since: before) else {
        Issue.record("Expected an incremental change batch"); return
    }
    #expect(changes.count == 1)
    #expect(changes.first?.stateParts.isSuperset(of: ["view", "download_rule"]) == true)
}

@Test func rawSQLWithCommentsAndCTEsJoinsTheJournal() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.upsertLibrary(subscriptions: [subscription(0)], episodes: [episode(1)])
    let before = await db.libraryRevision()
    try await db.execute("-- from the publisher\nWITH label(value) AS (VALUES ('New')) UPDATE episode SET title = (SELECT value FROM label)")
    let rows = try await db.query("/* another write */ UPDATE episode SET title = 'Returned' RETURNING title")
    #expect(rows.first?["title"] == .text("Returned"))
    guard case let .changes(_, changes) = await db.libraryChanges(since: before) else {
        Issue.record("Expected a change batch"); return
    }
    #expect(changes.count == 2 && changes.allSatisfy { $0.updatedEpisodes.count == 1 })
}

@Test func earlyCommittedSnapshotDoesNotDoubleListening() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.ensureState()
    let store = db.episodeStore
    let initial = try await store.state()
    var overlay = OptimisticLibraryState(snapshot: initial)
    let changes: [Change] = [
        .addEntry(playlistId: defaultPlaylistId, episodeId: "e", placement: .last),
        .reportPosition(playlistId: defaultPlaylistId, episodeId: "e", position: 5, listenedAt: 5,
                        listening: [.init(day: "2026-01-01", subscriptionId: "s0", seconds: 5)])
    ]
    let id = overlay.apply(changes, at: 5)
    let optimistic = overlay.state
    let revision = try await store.commit(changes, at: 5)
    let committed = try await store.state()
    #expect(committed.value.listeningLog?["2026-01-01"]?["s0"] == 5)
    overlay.reconcile(committed)
    #expect(overlay.state == optimistic)
    overlay.committed(id, revision: revision)
    #expect(overlay.state == committed.value)
}

@Test func summaryInvalidationTracksEachIDAndShareURLFallsBackToAudio() async throws {
    let db = try LocalDatabase(path: ":memory:")
    var a = episode(1)
    a.websiteUrl = "file:///private/example"
    let b = episode(2)
    try await db.upsertLibrary(subscriptions: [subscription(0)], episodes: [a, b])
    let store = db.episodeStore
    let first = try await store.summaries(ids: [a.id, b.id], generation: 1)
    #expect(first.value.first(where: { $0.id == a.id })?.shareURL == a.audioUrl)
    var cache = EpisodeSummaryCache()
    cache.pin([a.id, b.id], for: .visible)
    cache.fill(first, generation: 1)
    a.title = "Changed"
    try await db.upsertLibrary(subscriptions: [], episodes: [a])
    let invalidate = await db.libraryRevision()
    var nextB = b
    nextB.title = "New B"
    try await db.upsertLibrary(subscriptions: [], episodes: [nextB])
    cache.fill(try await store.summaries(ids: [b.id], generation: 1), generation: 1)
    cache.invalidate(ids: [a.id], through: invalidate)
    cache.fill(first, generation: 1)
    #expect(cache[a.id] == nil)
    #expect(cache[b.id]?.title == "New B")
}

@Test(.timeLimit(.minutes(1)))
func singleWriterAndExternalCommitWakeAndResetSubscriber() async throws {
    let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false)
    defer { try? FileManager.default.removeItem(at: directory) }
    let path = directory.appendingPathComponent("library.sqlite").path
    let db = try LocalDatabase.open(path: path)
    let alias = directory.appendingPathComponent("alias.sqlite")
    try FileManager.default.createSymbolicLink(at: alias, withDestinationURL: URL(fileURLWithPath: path))
    #expect(try LocalDatabase.open(path: alias.path) === db)
    #expect(throws: DatabaseFailure.self) { try LocalDatabase(path: path) }
    try await db.upsertLibrary(subscriptions: [subscription(0)], episodes: [episode(1)])
    let subscription = await db.subscribeToLibraryChanges()
    let external = try SQLite(path: path)
    try external.execute("UPDATE episode SET title = 'External' WHERE id = 'e1'")
    var updates = subscription.updates.makeAsyncIterator()
    let start = ContinuousClock.now
    #expect(await updates.next() != nil)
    #expect(start.duration(to: .now) < .seconds(10))
    guard case let .reset(to: revision) = await db.libraryChanges(since: subscription.revision) else {
        Issue.record("Expected a reset after another SQLite connection committed"); return
    }
    #expect(revision > subscription.revision)
    #expect(try await db.episodeStore.detail("e1").value?.episode.title == "External")
}

@Test func legacyCatalogueBatchesWakeOnceAndStoreReflectsUpdatesAndDeletes() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.ensureState()
    let subscriptionHandle = await db.subscribeToLibraryChanges()
    try await db.commitCataloguePage(subscriptions: [subscription(0)], episodes: [episode(1, published: 3)],
                                     cursor: nil, complete: false, reset: nil)
    try await db.commitCataloguePage(subscriptions: [], episodes: [episode(2, published: 1)],
                                     cursor: 2, complete: false, reset: nil)
    #expect(await db.changeWakeupCount() == 0)
    var changed = episode(1, notes: "new notes", published: 0)
    changed.websiteUrl = "https://example.test/page"
    try await db.commitCataloguePage(subscriptions: [], episodes: [changed, episode(3, published: 2)],
                                     cursor: 3, complete: true, reset: nil)
    #expect(await db.changeWakeupCount() == 1)
    guard case let .changes(_, changes) = await db.libraryChanges(since: subscriptionHandle.revision) else {
        Issue.record("Expected legacy and final pages in the change batch"); return
    }
    #expect(changes.count == 3 && changes.allSatisfy(\.cataloguePage))
    let store = db.episodeStore
    #expect(try await store.selectAll(.search(""), generation: 0).value == ["e3", "e2", "e1"])
    #expect(try await store.detail("e1").value?.episode.description == "new notes")
    #expect(try await store.detail("e1").value?.websiteURL == changed.websiteUrl)
    try await db.execute("DELETE FROM episode WHERE id = 'e2'")
    #expect(try await store.selectAll(.search(""), generation: 0).value == ["e3", "e1"])
}

@Test func failedFinalCataloguePageRollsBackAllRowsAndReadiness() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.ensureState()
    try await db.upsertLibrary(subscriptions: [], episodes: [], cursor: 1)
    let validEpisodes = (0..<250).map { episode($0) }
    let revision = await db.libraryRevision()
    await #expect(throws: DatabaseFailure.self) {
        try await db.commitCataloguePage(subscriptions: [subscription(0)], episodes: validEpisodes + [episode(250, subscription: 1)],
                                         cursor: 2, complete: true, reset: nil)
    }
    #expect(try await db.query("SELECT id FROM episode").isEmpty)
    #expect(try await db.query("SELECT id FROM subscription").isEmpty)
    #expect(await db.libraryRevision() == revision)
    #expect(try await db.catalogueProgress().cursor == 1)
    #expect(try await db.initialCatalogueComplete() == false)

    let commit = try await db.commitCataloguePage(subscriptions: [subscription(0)], episodes: validEpisodes + [episode(250)],
                                                  cursor: 2, complete: true, reset: nil)
    #expect(commit.writerHold > .zero)
    #expect(commit.phases.isEmpty)
    #expect(try await db.episodeStore.order(.search(""), generation: 0).value.count == 251)
    #expect(try await db.catalogueProgress().cursor == 2)
    #expect(try await db.initialCatalogueComplete())
}

@Test func catalogueStatisticsRetryAnInterruptedPassWithoutRecordingSuccess() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.upsertLibrary(subscriptions: [subscription(0)], episodes: [episode(1)])
    _ = try await db.refreshCatalogueStatistics(reset: nil, now: 1_000, budgetMilliseconds: 0)
    #expect(try await db.getMeta("lastCatalogueOptimizeAttempt") == "1000")
    #expect(try await db.getMeta("lastCatalogueOptimize") == nil)
    let pending = try #require(try await db.getMeta("catalogueStatisticsPending"))
    #expect(pending.contains("episode_published"))

    _ = try await db.refreshCatalogueStatistics(reset: nil, now: 1_300, budgetMilliseconds: 500)
    #expect(try await db.getMeta("catalogueStatisticsPending") == nil)
    #expect(try await db.getMeta("lastCatalogueOptimize") == "1300")
    let counts = try await db.query("SELECT stat FROM sqlite_stat1 WHERE idx = 'episode_published'")
    #expect(counts.first?["stat"]?.string?.hasPrefix("1 ") == true)
}

@Test func pendingStatisticsDoNotDelayDailyAnalysisOrIdleRetry() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.upsertLibrary(subscriptions: [subscription(0)], episodes: [episode(1)])
    _ = try await db.refreshCatalogueStatistics(reset: nil, now: 1_000, budgetMilliseconds: 500)
    try await db.upsertLibrary(subscriptions: [], episodes: [episode(2)])
    try await db.setMeta("catalogueStatisticsPending", "[\"episode_published\"]")
    try await db.setMeta("lastCatalogueOptimizeAttempt", "87399")

    _ = try await db.refreshCatalogueStatistics(reset: nil, now: 87_400, budgetMilliseconds: 500)
    let daily = try await db.query("SELECT stat FROM sqlite_stat1 WHERE idx = 'episode_duration_asc'")
    #expect(daily.first?["stat"]?.string?.hasPrefix("2 ") == true)

    try await db.setMeta("catalogueStatisticsPending", "[\"episode_published\"]")
    await db.beginCatalogueChanges()
    _ = try await db.refreshCatalogueStatistics(reset: nil, now: 87_401, budgetMilliseconds: 500, whileIdle: { true })
    await db.finishCatalogueChanges()
    #expect(try await db.getMeta("lastCatalogueOptimizeIdleAttempt") == nil)
    _ = try await db.refreshCatalogueStatistics(reset: nil, now: 87_402, budgetMilliseconds: 500, whileIdle: { false })
    #expect(try await db.getMeta("catalogueStatisticsPending") != nil)
    _ = try await db.refreshCatalogueStatistics(reset: nil, now: 87_403, budgetMilliseconds: 500, whileIdle: { true })
    #expect(try await db.getMeta("lastCatalogueOptimizeIdleAttempt") == "87403")
    #expect(try await db.getMeta("catalogueStatisticsPending") == nil)
}

@Test func undoReceiptCapturesOnlyEntriesRestoredInItsTransaction() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.ensureState()
    let undo = try await db.reverseEdit([.addEntry(playlistId: defaultPlaylistId, episodeId: "restored", placement: .last)], at: 1)
    try await db.record(.addEntry(playlistId: defaultPlaylistId, episodeId: "from-sync", placement: .last), at: 2)
    #expect(undo.restoredEntries.flatMap(\.episodeIDs) == ["restored"])
    #expect(await db.libraryRevision() > undo.revision)
}


@Test func podcastRefreshSkipsUnchangedChapterURLStatements() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    let item = ParsedEpisode(guid: "item", title: "Episode", description: "", published: 0, duration: nil,
        audioUrl: "https://example.test/audio", artworkUrl: nil, chaptersUrl: "https://example.test/chapters", link: nil)
    let feed = ParsedFeed(title: "Podcast", author: nil, description: nil, artworkUrl: nil, episodes: [item], link: nil)
    let address = "https://example.test/feed"
    _ = try await db.storePodcast(address, parsed: feed, subscribe: true, guid: nil)
    await db.startStatementTiming()
    _ = try await db.storePodcast(address, parsed: feed, subscribe: true, guid: nil)
    let timings = await db.finishStatementTiming()
    #expect(!timings.keys.contains { $0.hasPrefix("UPDATE episode SET chapters_url") })
}

@Test func downloadScopeUsesMembershipChangesAndDeduplicatesEntriesAcrossPlaylists() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    var state = State.initial()
    var other = state.playlists[0]
    other.id = "other"
    other.isDefault = false
    other.name = "Other"
    state.playlists.append(other)
    try await db.saveState(state)
    try await db.upsertLibrary(subscriptions: [subscription(0), subscription(1)], episodes: [episode(1), episode(2, subscription: 1)])
    try await db.recordAll([
        .setDownloadRule(rule: .init(subscriptionId: "s0", deviceId: "device", mode: .onEntry, keepAtMost: nil, since: nil)),
        .setDownloadRule(rule: .init(subscriptionId: "s1", deviceId: "device", mode: .onEntry, keepAtMost: nil, since: nil))
    ], at: 1)
    let beforeEntry = await db.libraryRevision()
    try await db.recordAll([
        .addEntry(playlistId: defaultPlaylistId, episodeId: "e1", placement: .last),
        .addEntry(playlistId: "other", episodeId: "e1", placement: .last)
    ], at: 2)
    let scope = try await db.downloadScope(since: beforeEntry)
    #expect(scope.subscriptions == ["s0"])
    let plan = try await db.episodeStore.downloadRows(deviceID: "device", storedIDs: [],
        subscriptions: scope.subscriptions, legacySince: [:], now: 2)
    #expect(plan.batches.map(\.subscriptionID) == ["s0"])
    #expect(plan.batches.flatMap(\.episodes).map(\.id) == ["e1"])
    try await db.record(.reportPosition(playlistId: defaultPlaylistId, episodeId: "e1", position: 10, listenedAt: 3), at: 3)
    #expect(try await db.downloadScope(since: scope.revision).subscriptions == [])
}
