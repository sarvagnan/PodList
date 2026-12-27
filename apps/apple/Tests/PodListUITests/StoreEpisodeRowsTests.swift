#if os(macOS)
import AppKit
import Observation
import Synchronization
@testable import PodListData
import PodListDomain
import Testing
@testable import PodListUI

@MainActor private func until(_ condition: () -> Bool, timeout: Duration = .seconds(20),
                              sourceLocation: SourceLocation = #_sourceLocation) async throws {
    let reached = try await waitForMainActor(budget: timeout, poll: .milliseconds(2), condition)
    try #require(reached, "Store Episode rows did not reach the expected state", sourceLocation: sourceLocation)
}

@MainActor @Test func displayOrderSortsOnlyTheEpisodesAdmittedByTheSavedView() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [
        episode("old", title: "Report", published: 1, duration: 5),
        episode("short", title: "Report", published: 2, duration: 10),
        episode("long", title: "Report", published: 3, duration: 90),
        episode("unknown", title: "Brief", published: 4, duration: nil)
    ])
    let store = db.episodeStore
    let view = PodListDomain.View(id: "demo", name: "Demo", filter: .init(), sort: .publishedDesc, limit: 3)
    func ids(_ order: ViewSort?, search: String = "", limit: Int64? = 3) async throws -> [String] {
        var saved = view
        saved.limit = limit
        let request = StoreEpisodeRequest(database: db, view: saved, search: search, displaySort: order)
        let rows = try await store.order(request.query(now: 5), generation: 1).value
        let identities = try await store.identities(rowIDs: rows, generation: 1).value
        let byRow = Dictionary(uniqueKeysWithValues: identities.map { ($0.rowID, $0.id) })
        return rows.compactMap { byRow[$0] }
    }
    #expect(try await ids(nil) == ["unknown", "long", "short"])
    #expect(try await ids(.durationAsc) == ["short", "long", "unknown"])
    #expect(try await ids(.durationDesc) == ["long", "short", "unknown"])
    #expect(try await ids(.publishedAsc, search: "Report") == ["short", "long"])
    #expect(try await ids(.durationAsc, limit: nil) == ["old", "short", "long", "unknown"])
    #expect(try await ids(.durationAsc, limit: 0).isEmpty)
    #expect(try await ids(nil) == ["unknown", "long", "short"])
}

@MainActor @Test func switchingPlaylistTabsInvalidatesTheLoadingView() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    var state = State.initial()
    let id = state.playlists[0].id
    state.playlists[0].entries = [Entry(episodeId: "a", position: 0, positionAt: 0)]
    state.playlists[0].history = [.init(episodeId: "a", finishedAt: 100)]
    try await db.saveState(state)
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [episode("a")])
    let window = WindowModel()
    window.navigate(to: .playlist(id))
    let rows = StoreEpisodeRows()
    for tab in [PlaylistTab.entries, .history, .entries] {
        window.showPlaylistTab(tab)
        // SwiftUI can render the new tab before its row task starts. The count stays at one.
        let changed = Mutex(false)
        let loading = withObservationTracking {
            !rows.matches(window) || !rows.loaded
        } onChange: {
            changed.withLock { $0 = true }
        }
        #expect(loading)
        let query: EpisodeListQuery = tab == .history ? .history(id) : .playlist(id)
        let task = Task { await rows.run(query, database: db, window: window) }
        defer { task.cancel() }
        try await until { rows.matches(window) && rows.loaded && rows.displayedCount == 1 }
        #expect(changed.withLock { $0 }, "Loading must be invalidated for \(tab)")
    }
}

@MainActor @Test func replacingAnEntryFilterKeepsOnlyTheInspectorUntilSelectionResolves() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    var state = State.initial()
    let id = state.playlists[0].id
    state.playlists[0].entries = ["a", "b"].map { Entry(episodeId: $0, position: 0, positionAt: 0) }
    try await db.saveState(state)
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [
        episode("a", title: "Inflation"), episode("b", title: "Currency")
    ])
    let window = WindowModel()
    window.navigate(to: .playlist(id))
    window.search = "Inflation"
    window.selection = ["a"]
    let rows = StoreEpisodeRows()
    let first = Task { await rows.run(.playlist(id, search: "Inflation"), database: db, window: window) }
    defer { first.cancel() }
    try await until { rows.selection.ids == ["a"] }
    first.cancel()
    window.search = ""
    window.selection = ["b"]
    #expect(rows.keepsInspectorDuringFilterChange(in: window))
    var sawPending = false
    rows.beforeSelectionRead = {
        sawPending = true
        #expect(rows.hasInspectorSelection)
        #expect(rows.selection.ids.isEmpty)
        #expect(!rows.hasSelectionCommand)
    }
    let second = Task { await rows.run(.playlist(id), database: db, window: window) }
    defer { second.cancel() }
    try await until { rows.selection.ids == ["b"] }
    #expect(sawPending)
    #expect(rows.hasInspectorSelection && rows.hasSelectionCommand)
    second.cancel()
    rows.beforeSelectionRead = nil
    window.search = "Inflation"
    let third = Task { await rows.run(.playlist(id, search: "Inflation"), database: db, window: window) }
    defer { third.cancel() }
    try await until { rows.matches(window) && rows.loaded && !rows.hasInspectorSelection }
    #expect(rows.selection.ids.isEmpty && !rows.hasSelectionCommand)
}

private struct StoreFixtureRandom {
    var seed: UInt64
    mutating func next(_ count: Int) -> Int {
        seed = seed &* 6_364_136_223_846_793_005 &+ 1
        return Int((seed >> 32) % UInt64(count))
    }
}

@MainActor
@Test(arguments: [UInt64(7), 19, 73])
func playlistStoreParity(seed: UInt64) async throws {
    var random = StoreFixtureRandom(seed: seed)
    let episodes = (0..<85).map { index in
        episode("e-\(index)", title: ["Night", "Rain", "Ámber", "👩🏽‍💻"][random.next(4)],
                published: Int64(random.next(10)), duration: [nil, 80, 150][random.next(3)])
    }
    var state = State.initial()
    var entries = (0..<100).map { Entry(episodeId: "e-\($0)", position: Double(random.next(40)), positionAt: 0) }
    for index in entries.indices { entries.swapAt(index, index + random.next(entries.count - index)) }
    state.playlists[0].entries = entries
    state.playlists[0].cursor = entries[3].episodeId
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.saveState(state)
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: episodes)
    let library = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "test", now: 0)
    let id = state.playlists[0].id
    for search in ["", "rain", "pending sync", "absent", "👩", "👩🏽‍💻"] {
        let expected = library.rows(for: .playlist(id), search: search)
        let store = db.episodeStore
        let query = EpisodeListQuery.playlist(id, search: search)
        let result = try await store.rows(query, range: 0..<100, generation: 1)
        #expect(result.value.map(\.id) == expected.map(\.id))
        #expect(result.value.map(\.title) == expected.map(\.title))
        #expect(result.value.map(\.entryOrdinal) == expected.map(\.ordinal))
        #expect(result.value.map(\.entryPosition) == expected.map(\.position))
        #expect(result.value.map(\.isCursor) == expected.map(\.isCursor))
        #expect(result.value.map(\.isPlaceholder) == expected.map { $0.episode == nil })
        #expect(try await store.count(query, generation: 1).value == expected.count)

        let window = WindowModel()
        window.navigate(to: .playlist(id))
        window.search = search
        let rows = StoreEpisodeRows()
        let task = Task { await rows.run(query, database: db, window: window) }
        defer { task.cancel() }
        try await until { rows.totalCount == expected.count }
        rows.selectAll()
        await rows.waitForSelection()
        #expect(rows.selection.ids == expected.map(\.id))
        #expect(window.selection == Set(expected.map(\.id)))
    }
}

@MainActor
@Test(arguments: [UInt64(3), 17, 53])
func storedEpisodeRowsMatchTheInMemoryLibraryAndViews(seed: UInt64) async throws {
    var random = StoreFixtureRandom(seed: seed)
    let subs = [subscription(), subscription("t", title: "Talk"), subscription("removed", removed: true)]
    let episodes = (0..<96).map { index in
        var result = episode("e\(index)", subscriptionID: subs[random.next(subs.count)].id,
                title: ["Ámber", "Amber Sun", "Beta", "Sea"][random.next(4)],
                published: Int64(random.next(20)), duration: [nil, 20, 100][random.next(3)])
        result.description = ["Notes about waves", "Craft", "50% _ \\", "Sea Change"][random.next(4)]
        return result
    }
    var state = State.initial()
    for episode in episodes {
        state.episodeStates[episode.id] = .init(episodeId: episode.id,
            played: random.next(4) == 0 ? .init(at: 0, source: .user) : nil, starred: random.next(4) == 0)
        if random.next(4) == 0 { state.playlists[0].entries.append(.init(episodeId: episode.id, position: 43, positionAt: 1)) }
    }
    for index in 0..<18 {
        let filter = ViewFilter(
            published: [nil, .between(from: 6, to: 18)][random.next(2)],
            podcasts: [nil, .init(mode: .exclude, subscriptionIds: ["t"])][random.next(2)],
            text: [nil, nil, "notes"][random.next(3)], played: ([nil] + PlayedFilter.allCases.map(Optional.some))[index % 4],
            starred: [nil, nil, false, true][random.next(4)], notInAnyPlaylist: [nil, true][random.next(2)],
            maxDuration: [nil, 100][random.next(2)])
        state.views.append(.init(id: "v\(index)", name: "View \(index)", filter: filter,
                                 sort: ViewSort.allCases[index / 4 % 4], limit: [nil, -1, 0, 8, 60][random.next(5)]))
    }
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.saveState(state)
    try await db.upsertLibrary(subscriptions: subs, episodes: episodes)
    let library = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "test", now: 20)
    let window = WindowModel()
    let source = StoreEpisodeRows()

    let destinations: [Destination] = [.search] + state.views.map { .view($0.id) }
    while try await db.indexPendingEpisodes() != 0 {}
    var pending = episodes[0]
    pending.description += " midnight waves"
    try await db.upsertLibrary(subscriptions: [], episodes: [pending])
    let searchLibrary = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "test", now: 20)
    for destination in destinations {
        window.navigate(to: destination)
        for search in destination == .search ? ["", "am notes", "midnight waves", "50%", "_ \\", "a", "WÁVES", "  \u{feff}  "] : ["", "am notes"] {
            window.search = search
            window.selection = []
            let request = try #require(StoreEpisodeRequest.make(database: db, destination: destination, search: search,
                podcastPage: false, library: library))
            let expected = window.episodeList(in: searchLibrary)
            if destination == .search {
                let screen = try await db.episodeStore.firstScreen(request.query(now: library.now), size: 8, generation: 1)
                #expect(screen.value.map(\.id) == Array(expected.ids.prefix(8)))
            }
            let previousGeneration = source.generation
            let task = Task { await source.run(request.query(now: library.now), database: db, window: window) }
            defer { task.cancel() }
            try await until { source.generation != previousGeneration && source.totalCount != nil }
            #expect(source.totalCount == expected.rows.count)
            #expect(source.count == expected.rows.count)

            source.selectAll()
            await source.waitForSelection()
            #expect(source.selection.ids == expected.ids)
            #expect(window.selection == expected.idSet)
            if !expected.ids.isEmpty {
                let legacy = EpisodeSelectionSummary(ids: expected.ids, library: searchLibrary)
                let facts = try #require(source.selection.facts)
                #expect(facts.count == expected.ids.count)
                #expect(facts.duration == legacy.knownLength)
                #expect(expected.ids.count - facts.knownLengths == legacy.unknownLengths)
            }

            if let last = expected.rows.indices.last {
                source.loadRows(last..<last + 1)
                try await until { source.episode(at: last).id == expected.rows[last].id }
                let actual = source.episode(at: last)
                let projected = expected.rows[last]
                #expect(actual.title == projected.title)
                #expect(actual.tablePublished == projected.tablePublished)
                #expect(actual.durationText == projected.durationText)
                #expect(actual.badge.text == projected.badge.text)
                #expect(source.podcastName(at: last) == projected.podcast)
                #expect(source.summary(for: projected.id)?.shareURL == library.episodeShareURL(projected.id)?.absoluteString)
            }
        }
    }
}

@MainActor
@Test func storeCoordinatorFillsPlaceholdersKeepsSelectionAndRestoresAnchor() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.saveState(.initial())
    let episodes = (0..<84).map { episode("e\($0)", published: Int64(84 - $0)) }
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: episodes)
    let query = EpisodeListQuery.view(.init(id: "v", name: "All", filter: .init(), sort: .publishedDesc, limit: nil), now: 0)
    let window = WindowModel()
    window.navigate(to: .view("v"))
    window.selection = ["e52"]
    window.scrollAnchor = .init(id: "e52", index: 52)
    let rows = StoreEpisodeRows()
    var rowChanges: [EpisodeRowChange?] = []
    let observer = rows.observe { if case let .order(change) = $0 { rowChanges.append(change) } }
    let task = Task { await rows.run(query, database: db, window: window) }
    defer { task.cancel() }
    try await until { rows.totalCount == 84 && rows.selection.ids == ["e52"] }
    #expect(rowChanges.contains { $0 == nil })
    #expect(rows.episode(at: 75).title == "Loading Episode…")

    rows.stopObserving(observer)
    let coordinator = NativeEpisodeTable.Coordinator()
    let scroll = NativeEpisodeScrollView(podcast: false)
    let host = NSWindow(contentRect: CGRect(x: 0, y: 0, width: 685, height: 350),
                        styleMask: .titled, backing: .buffered, defer: false)
    host.isReleasedWhenClosed = false
    host.contentView = scroll
    defer { coordinator.detach(); host.close() }
    coordinator.attach(to: scroll)
    coordinator.apply(.init(rows: rows, layout: EpisodeTableLayout(width: 685), selection: window.listBinding(\.selection),
                            anchor: window.listBinding(\.scrollAnchor), activate: { _ in }, contextMenu: { _ in nil },
                            rowAction: { _, _ in }), to: scroll)
    scroll.layoutSubtreeIfNeeded()
    try await until { rows.episode(at: 52).id == "e52" }
    #expect(scroll.table.numberOfRows == 84)
    #expect(scroll.table.selectedRowIndexes == [52])

    try await db.upsertLibrary(subscriptions: [], episodes: [episode("new", published: 200)])
    try await until { scroll.table.numberOfRows == 85 && scroll.table.selectedRowIndexes == [53] }
    #expect(window.selection == ["e52"])
    #expect(window.scrollAnchor?.id == "e52")
    #expect(rows.index(of: "e52") == 53)
    #expect(EpisodeRowChange.between([1, 2, 3], [4, 1, 3]) == .init(removed: [1], inserted: [0]))

    let reordered = episodes.prefix(40).enumerated().map { index, episode in
        var changed = episode
        changed.published = -Int64(index + 1)
        return changed
    }
    try await db.upsertLibrary(subscriptions: [], episodes: reordered)
    try await until { scroll.table.selectedRowIndexes == [13] }
    #expect(window.scrollAnchor?.id == "e52")
    #expect(rows.index(of: "e52") == 13)
    #expect(EpisodeRowChange.between(Array(0..<50), Array((0..<50).reversed())) == nil)
}

@MainActor
@Test func storedRowsDropOldGenerationsAndCyclePrefixInDisplayOrder() async throws {
    let db = try await fixtureDatabase()
    let library = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "test", now: 0)
    let window = WindowModel()
    window.navigate(to: .view("all"))
    let saved = try #require(library.savedView("all"))
    let rows = StoreEpisodeRows()
    let first = Task { await rows.run(.view(saved, now: 0), database: db, window: window) }
    defer { first.cancel() }
    try await until { rows.generation == 1 }
    window.search = "alpha"
    let second = Task { await rows.run(.view(saved, now: 0, search: "alpha"), database: db, window: window) }
    defer { second.cancel() }
    try await until { rows.generation == 2 && rows.totalCount == 2 }
    #expect(rows.order.count == 2)
    #expect(await rows.revealTitle("á", fallback: "á", cycling: false)?.position == 0)
    rows.select([0])
    await rows.waitForSelection()
    #expect(await rows.revealTitle("a", fallback: "a", cycling: true)?.position == 1)
    rows.select([1])
    await rows.waitForSelection()
    #expect(await rows.revealTitle("a", fallback: "a", cycling: true)?.position == 0)
    #expect(await rows.revealTitle("za", fallback: "a", cycling: false)?.usedFallback == true)
}

#if DEBUG
private func reviewFixtureView(_ filter: ViewFilter = .init()) -> PodListDomain.View {
    .init(id: "review", name: "Review", filter: filter, sort: .publishedDesc, limit: nil)
}

@MainActor
@Test func globalSearchMatchesTheDocumentedFoldedSubstringsInPendingAndIndexedRows() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.saveState(.initial())
    var indexed = episode("indexed", title: "abc 🧑🏾", published: 2)
    indexed.description = "abc が"
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [indexed])
    while try await db.indexPendingEpisodes() != 0 {}
    var pending = episode("pending", title: "abc 🧑🏾", published: 1)
    pending.description = "abc か\u{3099}"
    try await db.upsertLibrary(subscriptions: [], episodes: [pending])
    let library = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "test", now: 0)
    let expected = ["indexed", "pending"]
    for query in ["🧑", "か", "abc 🧑", "abc か"] {
        let legacy = library.rows(for: .search, search: query).map(\.id)
        let store = try await db.episodeStore.selectAll(.search(query), generation: 0).value
        let first = try await db.episodeStore.firstScreen(.search(query), size: 2, generation: 0).value
        #expect(store == expected)
        #expect(legacy == store)
        #expect(first.map(\.id) == expected)
    }
}

@MainActor
@Test func catalogueCompletionKeepsArchivedSelectionUntilStateRetrySucceeds() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.saveState(.initial())
    let view = reviewFixtureView(.init(starred: true))
    let window = WindowModel()
    window.navigate(to: .view(view.id))
    window.selection = ["a"]
    window.scrollAnchor = .init(id: "a", index: 0)
    let rows = StoreEpisodeRows()
    let initial = try await db.readLibraryMetadata()
    #expect(!initial.isReady)
    let task = Task { await rows.run(.view(view, now: 0), database: db, window: window, ready: initial.isReady) }
    defer { task.cancel() }
    try await until { rows.totalCount == 0 }

    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [episode()], cursor: 1, catalogueComplete: true)
    let catalogue = try await db.readLibraryMetadata()
    let revision = await db.libraryRevision()
    try await until { rows.revision >= revision }
    await rows.waitForSelection()
    #expect(!catalogue.isReady)
    try #require(window.selection == ["a"])
    try #require(window.scrollAnchor?.id == "a")

    var state = State.initial()
    state.episodeStates["a"] = .init(episodeId: "a", played: nil, starred: true)
    try await db.commitPull(.init(cursor: 1, snapshot: state, operations: []), sent: [])
    let ready = try await db.readLibraryMetadata()
    #expect(ready.isReady)
    let library = LibraryModel(snapshot: catalogue, deviceID: "test", now: 0)
    #expect(library.applyLocalState(ready, at: 0))
    #expect(library.snapshot.isReady)
    rows.setReady(ready.isReady)
    try await until { rows.selection.ids == ["a"] }
    #expect(window.scrollAnchor?.id == "a")
}
#endif
#endif
