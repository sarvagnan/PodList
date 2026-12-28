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

@Test func pendingStarredOrderUsesIndexAndAppliesEditsBeforeLimit() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.upsertLibrary(subscriptions: [subscription(0), subscription(2)], episodes: [
        episode(1, published: 5), episode(2, published: 4),
        episode(3, subscription: 2, published: 3), episode(4, published: 3), episode(5, published: 6)
    ])
    var state = State.initial()
    for id in ["e1", "e2", "e4"] {
        state.episodeStates[id] = EpisodeState(episodeId: id, played: nil, starred: true)
    }
    try await db.saveState(state)
    let edits: [String: EpisodeListFactEdit] = [
        "e1": .init(starred: false), "e2": .init(played: true),
        "e3": .init(starred: true), "e4": .init(starred: true), "e5": .init(played: true)
    ]
    let encoded = try ProtocolJSON.encode(edits)
    func order(_ filter: ViewFilter, limit: Int64? = nil) async throws -> [String] {
        let view = View(id: "v", name: "Starred", filter: filter, sort: .publishedDesc, limit: limit)
        let list = EpisodeListQuery.view(view, now: 6)
        let ids = try await db.episodeStore.order(list, generation: 1, edits: edits).value
        return try await db.episodeStore.summaries(list, rowIDs: ids, generation: 1).value.map(\.id)
    }
    let starred = ViewFilter(starred: true)
    #expect(try await order(starred) == ["e2", "e3", "e4"])
    #expect(try await order(starred, limit: 2) == ["e2", "e3"])
    #expect(try await order(.init(played: .unplayed, starred: true)) == ["e3", "e4"])
    #expect(try await order(.init(starred: false)) == ["e5", "e1"])

    let count = ViewQuery.compile(filter: starred, sort: .publishedDesc, limit: 2, now: 6, mode: .count, edits: encoded)
    #expect(try await db.query(count.sql, count.params).first?["count"]?.int == 2)
    let query = ViewQuery.compile(filter: starred, sort: .publishedDesc, limit: nil, now: 6, mode: .ids, edits: encoded)
    let plan = try await db.query("EXPLAIN QUERY PLAN " + query.sql, query.params).compactMap { $0["detail"]?.string }
    #expect(plan.contains { $0.contains("episode_starred") }, "\(plan)")
    #expect(!plan.contains { $0 == "SCAN e" || $0.hasPrefix("SCAN e ") }, "\(plan)")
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
    #expect(try await store.nextTitle(prefix: "a", fallback: "a", after: nil,
                                      rowIDs: order.value, list: list, generation: 7).value?.position == 0)
    #expect(try await store.nextTitle(prefix: "A", fallback: "A", after: 0,
                                      rowIDs: order.value, list: list, generation: 7).value?.position == 2)
    #expect(try await store.nextTitle(prefix: "a", fallback: "a", after: 2,
                                      rowIDs: order.value, list: list, generation: 7).value?.position == 0)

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

@Test func pendingProgressOrderUsesPositiveEntriesAcrossPlaylists() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.upsertLibrary(subscriptions: [subscription(0), subscription(2)], episodes: [
        episode(1, subscription: 2, published: 8), episode(2, subscription: 2, published: 6, duration: 10),
        episode(3, subscription: 2, published: 6, duration: 20), episode(4, published: 7),
        episode(5, published: 9), episode(6, published: 10), episode(7, published: 11)
    ])
    var state = State.initial()
    var keep = state.playlists[0]
    keep.id = "keep"
    keep.isDefault = false
    keep.clearOnPlayed = false
    keep.entries = ["e2", "e3", "e7"].map { Entry(episodeId: $0, position: 5, positionAt: 0) }
    state.playlists.append(keep)
    state.playlists[0].entries = ["e1", "e3", "e4", "e5", "missing"].map {
        Entry(episodeId: $0, position: $0 == "e5" ? 0 : 1, positionAt: 0)
    }
    state.episodeStates["e2"] = .init(episodeId: "e2", played: .init(at: 1, source: .user), starred: false)
    state.episodeStates["e3"] = .init(episodeId: "e3", played: nil, starred: true)
    try await db.saveState(state)
    let edits: [String: EpisodeListFactEdit] = [
        "e1": .init(played: true), "e2": .init(played: false), "e3": .init(starred: false),
        "e4": .init(starred: true), "e6": .init(starred: true), "e7": .init(played: true)
    ]
    func order(_ sort: ViewSort, limit: Int64? = nil, starred: Bool? = nil, search: String? = nil) async throws -> [String] {
        let view = View(id: "v", name: "Progress", filter: .init(played: .inProgress, starred: starred), sort: sort, limit: limit)
        let list = EpisodeListQuery.view(view, now: 11, search: search)
        let ids = try await db.episodeStore.order(list, generation: 1, edits: edits).value
        return try await db.episodeStore.summaries(list, rowIDs: ids, generation: 1).value.map(\.id)
    }
    #expect(try await order(.publishedDesc) == ["e4", "e2", "e3"])
    #expect(try await order(.publishedAsc) == ["e2", "e3", "e4"])
    #expect(try await order(.durationAsc) == ["e2", "e3", "e4"])
    #expect(try await order(.durationDesc) == ["e3", "e2", "e4"])
    #expect(try await order(.publishedDesc, limit: 2) == ["e4", "e2"])
    #expect(try await order(.publishedDesc, limit: 2, search: "blue") == ["e2"])
    #expect(try await order(.publishedDesc, starred: true) == ["e4"])
}

@Test(arguments: [20, 500])
func pendingProgressOnlyCollectsSmallCandidateSets(entries: Int) async throws {
    let db = try LocalDatabase(path: ":memory:")
    let episodes = (1...entries).map { episode($0, published: Int64($0)) }
    try await db.upsertLibrary(subscriptions: [subscription(0)], episodes: episodes)
    var state = State.initial()
    state.playlists[0].entries = episodes.map { Entry(episodeId: $0.id, position: 1, positionAt: 0) }
    try await db.saveState(state)
    let view = View(id: "v", name: "Progress", filter: .init(played: .inProgress), sort: .publishedDesc, limit: 2)
    let list = EpisodeListQuery.view(view, now: 0)
    let edits = ["e\(entries)": EpisodeListFactEdit(played: true)]
    let ids = try await db.episodeStore.order(list, generation: 1, edits: edits).value
    let rows = try await db.episodeStore.summaries(list, rowIDs: ids, generation: 1).value
    #expect(rows.map(\.id) == ["e\(entries - 1)", "e\(entries - 2)"])

    func query(in db: isolated LocalDatabase) throws -> CompiledQuery {
        try db.storage.orderQuery(list, edits: ProtocolJSON.encode(edits))
    }
    let compiled = try await query(in: db)
    let plan = try await db.query("EXPLAIN QUERY PLAN " + compiled.sql, compiled.params).compactMap { $0["detail"]?.string }
    if entries == 20 {
        #expect(plan.contains { $0.contains("entry_in_progress") }, "\(plan)")
        #expect(!plan.contains { $0 == "SCAN e" || $0.hasPrefix("SCAN e ") }, "\(plan)")
    } else {
        #expect(!compiled.sql.contains(ViewQuery.progressIDs))
    }
}

@Test func committedChangeFeedReportsActualWritesAndResetsLaggingReaders() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.ensureState()
    let store = db.episodeStore
    let list = EpisodeListQuery.view(.init(id: "v", name: "View", filter: .init(), sort: .publishedDesc, limit: 1), now: 0)
    let subscribed = await db.subscribeToLibraryChanges()
    let initial = try await store.firstScreen(list, size: 1, generation: 1)
    var updates = subscribed.updates.makeAsyncIterator()
    let e = episode(1)
    try await db.upsertLibrary(subscriptions: [subscription(0)], episodes: [e])
    #expect(await updates.next() != nil)
    let inserted = try #require(try await store.firstScreen(list, size: 1, generation: 1).value.first)
    try await db.upsertLibrary(subscriptions: [subscription(0)], episodes: [e])
    var changed = e
    changed.description = "Only the notes changed"
    try await db.upsertLibrary(subscriptions: [subscription(0)], episodes: [changed], cursor: 2, catalogueComplete: true)
    let batch = await db.libraryChanges(since: initial.revision)
    guard case let .changes(through: latest, changes) = batch else { Issue.record("Expected the committed changes"); return }
    #expect(changes.count == 3)
    #expect(changes[0].insertedEpisodes == [inserted.rowID])
    #expect(changes[0].subscriptions.count == 1)
    #expect(changes[1].insertedEpisodes.isEmpty && changes[1].updatedEpisodes.isEmpty && changes[1].subscriptions.isEmpty)
    #expect(changes[2].updatedEpisodes == [inserted.rowID])
    #expect(changes[2].catalogueComplete)
    #expect(!initial.isCurrent(generation: 1, since: latest))
    #expect(!initial.isCurrent(generation: 2, since: initial.revision))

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

@Test(.timeLimit(.minutes(3)))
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
    // The time limit ends a wait for a wake that never comes. How long one takes depends on the other tests.
    #expect(await updates.next() != nil)
    guard case let .reset(to: revision) = await db.libraryChanges(since: subscription.revision) else {
        Issue.record("Expected a reset after another SQLite connection committed"); return
    }
    #expect(revision > subscription.revision)
    #expect(try await db.episodeStore.detail("e1").value?.episode.title == "External")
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

@Test func historyShowsTheLatest500WhileRewindUsesEveryFinishInTheLast30Days() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    var state = State.initial()
    let id = state.activePlaylistId
    state.playlists[0].clearOnPlayed = true
    state.playlists[0].entries = (0..<502).map { Entry(episodeId: "e\($0)", position: 0, positionAt: 0) }
    state.playlists[0].cursor = "e0"
    state.playlists[0].timeline = [.init(at: 1, episodeId: "e0", position: 5)]
    try await db.saveState(state)
    let changes = state.playlists[0].entries.map { Change.finishEntry(episodeId: $0.episodeId, playlistId: id) }
    let now = TimelineRules.retentionMillis + 1
    try await db.recordAll(changes, at: now)
    let store = db.episodeStore
    #expect(try await store.count(.history(id), generation: 0).value == 500)
    let rows = try await store.rows(.history(id), range: 0..<502, generation: 0).value
    #expect(rows.map(\.id) == (2..<502).map { "e\($0)" })
    let edge = try await store.summaries(.history(id), rowIDs: [499, 500], generation: 0).value
    #expect(edge.map(\.id) == ["e2"])
    let rewind = try await store.rewind(playlistID: id, target: 1, now: now).value
    #expect(rewind?.preview.unplayed.count == 502)
    #expect(rewind?.preview.restored == state.playlists[0].entries.map(\.episodeId))
    try await db.record(.rewind(playlistId: id, to: 1), at: now)
    let after = try await db.loadState()
    #expect(after.episodeStates.isEmpty)
    #expect(after.playlists[0].rewindHistory == true)
    #expect(after.playlists[0].entries.map(\.episodeId) == state.playlists[0].entries.map(\.episodeId))
}

@Test func undoRewindRestoresRepeatedFinishesInOrderAtTheirOriginalTimes() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.setMeta("serverProtocolVersion", "14")
    var state = State.initial()
    let id = state.activePlaylistId
    state.playlists[0].entries = ["z", "a"].map { Entry(episodeId: $0, position: 0, positionAt: 0) }
    state.playlists[0].timeline = [.init(at: 1, episodeId: "z", position: 5)]
    try await db.saveState(state)
    try await db.record(.finishEntry(episodeId: "z", playlistId: id), at: 2)
    try await db.record(.finishEntry(episodeId: "a", playlistId: id), at: 3)
    try await db.record(.addEntry(playlistId: id, episodeId: "z", placement: .last), at: 4)
    try await db.record(.finishEntry(episodeId: "z", playlistId: id), at: 5)
    try await db.record(.markPlayed(episodeId: "a", source: .user), at: 6)
    let before = try await db.loadState()
    let undo = try await db.reversibleEdit(at: 7) { _ in [.rewind(playlistId: id, to: 1)] }
    let redo = try await db.reverseEdit(undo, at: 8)
    let restored = try await db.loadState()
    #expect(restored.playlists[0].history == before.playlists[0].history)
    #expect(restored.playlists[0].entries.isEmpty)
    #expect(restored.episodeStates == before.episodeStates)
    let finishes = try await db.outbox().dropFirst(6).compactMap { operation -> Int64? in
        if case .finishEntry = operation.change { return operation.recordedAt }
        return nil
    }
    #expect(finishes == [2, 3, 5])
    _ = try await db.reverseEdit(redo.inverse, at: 9)
    #expect(try await db.loadState().playlists[0].history.isEmpty)
}
