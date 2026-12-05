#if os(macOS)
import AppKit
@testable import PodListData
import PodListDomain
import SQLite3
import SwiftUI
import UniformTypeIdentifiers
import Testing
@testable import PodListUI

@MainActor private func until(_ condition: () -> Bool, timeout: Duration = .seconds(20),
                              sourceLocation: SourceLocation = #_sourceLocation) async throws {
    let deadline = ContinuousClock.now + timeout
    while !condition(), ContinuousClock.now < deadline {
        try await Task.sleep(for: .milliseconds(2))
    }
    try #require(condition(), "Store Episode rows did not reach the expected state", sourceLocation: sourceLocation)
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

@MainActor
@Test func storeRowsCoalesceCataloguePagesAndIgnorePositionTicksWithinProgress() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    var state = State.initial()
    state.playlists[0].entries = [.init(episodeId: "a", position: 10, positionAt: 1)]
    state.playlists[0].cursor = "a"
    try await db.saveState(state)
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [episode()])
    let window = WindowModel()
    let rows = StoreEpisodeRows()
    let view = PodListDomain.View(id: "all", name: "All", filter: .init(), sort: .publishedDesc, limit: nil)
    let task = Task { await rows.run(.view(view, now: 0), database: db, window: window) }
    defer { task.cancel() }
    try await until { rows.totalCount == 1 }
    let openedAt = rows.revision
    try await db.record(.reportPosition(playlistId: state.activePlaylistId, episodeId: "a", position: 24, listenedAt: 2), at: 2)
    try await db.upsertLibrary(subscriptions: [], episodes: [episode("b")], cursor: 1)
    try await Task.sleep(for: .milliseconds(30))
    #expect(rows.revision == openedAt)
    #expect(rows.count == 1)
    try await db.upsertLibrary(subscriptions: [], episodes: [episode("c")], cursor: 2, catalogueComplete: true)
    try await until { rows.totalCount == 3 }
}

@MainActor
@Test func windowKeepsTheStoreTableThroughPartialCataloguePublication() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.saveState(fixtureState())
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [episode()])
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db })
    await app.startStandalone()
    await app.playback?.settle()
    let controller = NSHostingController(rootView: PodListWindow(app: app, initialDestination: .view("all"))
        .environment(\.scenePhase, .inactive))
    let host = NSWindow(contentViewController: controller)
    host.isReleasedWhenClosed = false
    host.setContentSize(NSSize(width: 1180, height: 760))
    defer { host.close() }

    func table(in view: NSView) -> NativeEpisodeNSTableView? {
        if let table = view as? NativeEpisodeNSTableView { return table }
        for subview in view.subviews {
            if let table = table(in: subview) { return table }
        }
        return nil
    }
    try await until {
        host.contentView?.superview?.layoutSubtreeIfNeeded()
        return table(in: controller.view)?.numberOfRows == 1
    }
    let initial = try #require(table(in: controller.view))
    #expect(initial.accessibilityLabel() == "Episodes, resizable columns")
    try await db.upsertLibrary(subscriptions: [], episodes: [episode("b")], cursor: 1)
    await app.reloadLocal()
    #expect(try await db.hasEpisode(id: "b"))
    host.contentView?.superview?.layoutSubtreeIfNeeded()
    #expect(table(in: controller.view) === initial)
    #expect(initial.numberOfRows == 1)

    try await db.upsertLibrary(subscriptions: [], episodes: [episode("c")], cursor: 2, catalogueComplete: true)
    await app.reloadLocal()
    try await until { initial.numberOfRows == 3 }
    #expect(table(in: controller.view) === initial)
    #expect(initial.accessibilityLabel() == "Episodes, resizable columns")
    #expect(!host.isVisible)
    await app.shutdownPlayback()
}

@MainActor
@Test func headlessStoreListOpeningBenchmark() async throws {
    guard ProcessInfo.processInfo.environment["PODLIST_BENCH_EPISODE_LISTS"] == "1" else { return }
    let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: directory) }
    let db = try LocalDatabase(path: directory.appendingPathComponent("library.sqlite").path, standalone: true)
    let subscriptions = (0..<300).map { subscription("s\($0)") }
    try await db.saveState(.initial())
    try await db.upsertLibrary(subscriptions: subscriptions, episodes: [])
    for start in stride(from: 0, to: 90_000, by: 500) {
        let page = (start..<start + 500).map { id in
            episode("e\(id)", subscriptionID: "s\(id % 300)", title: "Episode \(id)", published: Int64(id),
                    duration: Double(id % 8_000))
        }
        try await db.upsertLibrary(subscriptions: [], episodes: page)
    }
    let window = WindowModel()
    let library = PodListDomain.View(id: "library", name: "Library", filter: .init(), sort: .publishedDesc, limit: nil)
    let unplayed = PodListDomain.View(id: "unplayed", name: "Unplayed View", filter: .init(played: .unplayed),
                                      sort: .durationDesc, limit: nil)
    for view in [library, unplayed] {
        for attempt in 1...3 {
            let rows = StoreEpisodeRows()
            let started = ContinuousClock.now
            var first: Duration?
            var complete: Duration?
            let observer = rows.observe { update in
                guard case .order = update, rows.count != 0 else { return }
                if first == nil { first = started.duration(to: .now) }
                if rows.totalCount != nil { complete = started.duration(to: .now) }
            }
            let task = Task { await rows.run(.view(view, now: 90_000), database: db, window: window) }
            defer { task.cancel(); rows.stopObserving(observer) }
            try await until({ complete != nil }, timeout: .seconds(30))
            #expect(rows.count == 90_000)
            print("Stage 4a \(view.name) sample \(attempt): first 40 = \(first!), full 90,000 rowids = \(complete!)")
            #expect(first! < .milliseconds(100))
        }
    }
}

#if DEBUG
private func reviewFixtureView(_ filter: ViewFilter = .init()) -> PodListDomain.View {
    .init(id: "review", name: "Review", filter: filter, sort: .publishedDesc, limit: nil)
}

private func reviewEpisodes() -> [Episode] {
    (0..<84).map { episode("row-\($0)", title: "Title \($0)", published: Int64(84 - $0)) }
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
@Test func searchOpeningCompletesWhenTheUnpublishedPageFlushes() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.saveState(.initial())
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: reviewEpisodes())
    let window = WindowModel()
    window.navigate(to: .search)
    window.search = "title"
    let rows = StoreEpisodeRows()
    let registration = StoreReadBarrier()
    let order = StoreReadBarrier()
    rows.beforeChangeSubscription = registration.hold
    rows.beforeOrderRead = order.hold
    let subscribed = StoreTestSignal()
    rows.changeSubscriptionReady = subscribed.send
    let task = Task { await rows.run(.search("title"), database: db, window: window) }
    defer { task.cancel(); registration.release(); order.release() }
    try await registration.waitForEntries()
    try await order.waitForEntries()
    try #require(rows.count == 40)
    try await db.upsertLibrary(subscriptions: [], episodes: [episode("extra", title: "Title Extra", published: 90)], cursor: 1)
    let pageRevision = await db.libraryRevision()
    #expect(db.episodeStore.publishedRevision == rows.revision)
    #expect(pageRevision > rows.revision)
    registration.release()
    try await subscribed.wait("the change subscription")
    order.release()
    await rows.waitForOrder()
    #expect(rows.totalCount == nil)
    // Cancellation and network failure flush the final partial page without another commit.
    await db.finishCatalogueChanges()
    try await waitForStoreOrder(rows) { rows.revision == pageRevision && rows.totalCount != nil }
    #expect(rows.totalCount == 85)
}

@MainActor
@Test func narrowingSearchKeepsThePendingPhysicalSelection() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.saveState(.initial())
    var episodes = reviewEpisodes()
    for index in [0] + Array(50..<60) { episodes[index].title += " Keep" }
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: episodes)
    let window = WindowModel()
    window.navigate(to: .search)
    window.search = "title"
    let rows = StoreEpisodeRows()
    let first = Task { await rows.run(.search("title"), database: db, window: window) }
    defer { first.cancel() }
    try await waitForInitialStoreOrder(rows)
    try #require(rows.totalCount == 84)
    rows.select([0])
    await rows.waitForSelection()
    try #require(window.selection == ["row-0"])

    let barrier = StoreReadBarrier()
    rows.beforeSelectionRead = barrier.hold
    defer { barrier.release() }
    rows.select(IndexSet(integersIn: 45..<65))
    try await barrier.waitForEntries()
    window.search = "keep"
    first.cancel()
    let previousGeneration = rows.generation
    let narrowed = Task { await rows.run(.search("keep"), database: db, window: window) }
    defer { narrowed.cancel() }
    try await waitForStoreOrder(rows) { rows.generation != previousGeneration && rows.totalCount != nil }
    try #require(rows.totalCount == 11)
    barrier.release()
    await rows.waitForSelection()
    let expected = (50..<60).map { "row-\($0)" }
    #expect(rows.selection.ids == expected)
    #expect(window.selection == Set(expected))
    #expect(rows.selectedIndexes == IndexSet(integersIn: 1..<11))
}

@MainActor
@Test func searchCopyFinishesAgainstTheCapturedOrderAfterTheQueryChanges() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.saveState(.initial())
    let episodes = reviewEpisodes()
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: episodes)
    let window = WindowModel()
    window.navigate(to: .search)
    window.search = "title"
    let rows = StoreEpisodeRows()
    let first = Task { await rows.run(.search("title"), database: db, window: window) }
    defer { first.cancel() }
    try await waitForInitialStoreOrder(rows)
    try #require(rows.totalCount == 84)
    let scroll = NativeEpisodeScrollView(podcast: false)
    let coordinator = NativeEpisodeTable.Coordinator()
    coordinator.attach(to: scroll)
    defer { coordinator.detach() }
    var copied: [String]?
    var activated: [String]?
    coordinator.apply(.init(rows: rows, layout: .init(width: 685), selection: window.listBinding(\.selection),
        anchor: .constant(nil), activate: { _ in }, contextMenu: { _ in nil }, rowAction: { _, _ in },
        copyStoredRows: { copied = $0 }, activateStoredRows: { activated = $0 }), to: scroll)

    let commands = StoreReadBarrier()
    coordinator.beforeSelectionCommandRead = commands.hold
    var commandTasks: [Task<Void, Never>] = []
    coordinator.selectionCommandStarted = { commandTasks.append($0) }
    defer { commands.release() }
    let range = 35..<80
    scroll.table.selectRowIndexes(IndexSet(integersIn: range), byExtendingSelection: false)
    coordinator.copy(in: scroll.table)
    coordinator.activateSelection(in: scroll.table)
    try #require(commandTasks.count == 2)
    try await commands.waitForEntries(2)
    window.search = "title 5"
    first.cancel()
    let previousGeneration = rows.generation
    let narrowed = Task { await rows.run(.search("title 5"), database: db, window: window) }
    defer { narrowed.cancel() }
    try await waitForStoreOrder(rows) { rows.generation != previousGeneration && rows.totalCount != nil }
    try #require(rows.totalCount == episodes.filter { $0.title.contains("5") }.count)
    commands.release()
    for task in commandTasks { await task.value }
    #expect(copied == episodes[range].map(\.id))
    #expect(activated == nil)
}

@MainActor
@Test func pendingSingleSelectionBuildsTheMenuForTheClickedEpisode() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.saveState(.initial())
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [episode(), episode("b", title: "Beta")])
    let library = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "test", now: 0)
    let window = WindowModel()
    window.navigate(to: .search)
    let rows = StoreEpisodeRows()
    let task = Task { await rows.run(.view(reviewFixtureView(), now: 0), database: db, window: window) }
    defer { task.cancel() }
    try await until { rows.totalCount == 2 && rows.id(at: 0) == "a" }
    rows.select([0])
    await rows.waitForSelection()
    try #require(rows.selection.ids == ["a"])

    let barrier = StoreReadBarrier()
    rows.beforeSelectionRead = barrier.hold
    defer { barrier.release() }
    try #require(window.open(.episode("b"), in: library, episodeAvailable: try await db.episodeStore.containsInLibrary("b")))
    rows.syncSelection(window.selection)
    try await barrier.waitForEntries()
    #expect(rows.selection.ids == ["a"])
    let clicked = try #require(rows.id(at: 1))
    let targets = rows.menuIDs(clicked: clicked, row: 1, selected: [1])
    #expect(rows.menuSelection(targets).ids == ["b"])
    #expect(rows.menuSelection(["b"]).summary?.title == "Beta")
    barrier.release()
    await rows.waitForSelection()
    #expect(rows.selection.ids == ["b"])
}

@MainActor
@Test(arguments: [false, true])
func pendingNativeSelectionSurvivesListPublication(inserting: Bool) async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.saveState(.initial())
    let episodes = reviewEpisodes()
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: episodes)
    let window = WindowModel()
    let rows = StoreEpisodeRows()
    let task = Task { await rows.run(.view(reviewFixtureView(), now: 0), database: db, window: window) }
    defer { task.cancel() }
    try await until { rows.totalCount == 84 }
    rows.select([0])
    await rows.waitForSelection()

    let barrier = StoreReadBarrier()
    rows.beforeSelectionRead = barrier.hold
    defer { barrier.release() }
    if inserting { rows.select(IndexSet(integersIn: 50..<60)) }
    else { rows.selectAll() }
    try await barrier.waitForEntries()
    let previous = rows.revision
    if inserting {
        try await db.upsertLibrary(subscriptions: [], episodes: [episode("inserted", published: 500)])
    } else {
        try await db.record(.setStar(episodeId: "row-0", starred: true), at: 1)
    }
    try await until { rows.revision > previous }
    barrier.release()
    await rows.waitForSelection()
    let expected = inserting ? Array(episodes[50..<60]) : episodes
    #expect(rows.selection.ids == expected.map(\.id))
    #expect(window.selection == Set(expected.map(\.id)))
    #expect(rows.selectedIndexes == (inserting ? IndexSet(integersIn: 51..<61) : IndexSet(integersIn: 0..<84)))
}

private func reviewDatabaseDirectory() throws -> URL {
    let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
    return directory
}

@MainActor
@Test func nativeCopyDragAndReturnCaptureAnUnresolvedRange() async throws {
    let directory = try reviewDatabaseDirectory()
    defer { try? FileManager.default.removeItem(at: directory) }
    let db = try LocalDatabase(path: directory.appendingPathComponent("library.sqlite").path, standalone: true)
    try await db.saveState(.initial())
    let episodes = reviewEpisodes()
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: episodes)
    let library = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "test", now: 0)
    let window = WindowModel()
    let rows = StoreEpisodeRows()
    let task = Task { await rows.run(.view(reviewFixtureView(), now: 0), database: db, window: window) }
    defer { task.cancel() }
    try await until { rows.totalCount == 84 }
    rows.select([0])
    await rows.waitForSelection()
    try #require(rows.selection.ids == ["row-0"])

    let scroll = NativeEpisodeScrollView(podcast: false)
    let coordinator = NativeEpisodeTable.Coordinator()
    coordinator.attach(to: scroll)
    defer { coordinator.detach() }
    var copied: [String] = []
    var activated: [String] = []
    var dragProvider: EpisodePasteboardProvider?
    coordinator.apply(.init(rows: rows, layout: .init(width: 685), selection: window.listBinding(\.selection),
        anchor: .constant(nil), activate: { _ in }, contextMenu: { _ in nil }, rowAction: { _, _ in },
        copyStoredRows: { copied = $0 }, dragStoredRow: { source in
            dragProvider = EpisodePasteboardProvider.dragProvider(source)
            return EpisodePasteboardProvider.drag(source)
        }, activateStoredRows: { activated = $0 }), to: scroll)

    let barrier = StoreReadBarrier()
    rows.beforeSelectionRead = barrier.hold
    defer { barrier.release() }
    scroll.table.selectRowIndexes(IndexSet(integersIn: 35..<60), byExtendingSelection: false)
    try await barrier.waitForEntries()
    #expect(rows.selection.ids == ["row-0"])
    #expect(rows.id(at: 55) == nil)

    coordinator.copy(in: scroll.table)
    coordinator.activateSelection(in: scroll.table)
    let writer = coordinator.tableView(scroll.table, pasteboardWriterForRow: 55)
    try #require(writer != nil)
    let promised = NSPasteboardItem()
    let type = NSPasteboard.PasteboardType(UTType.podListEpisode.identifier)
    try #require(dragProvider).pasteboard(nil, item: promised, provideDataForType: type)
    let transfer = try EpisodeTransfer.decoded(#require(promised.data(forType: type)))
    #expect(transfer.episodes.first?.episodeID == "row-55")
    #expect(transfer.title == "Title 55")
    let expected = episodes[35..<60].map(\.id)
    try await until { copied == expected && activated == expected }
    #expect(rows.selection.ids == ["row-0"])
}

@MainActor
@Test func rowWakeAndViewportReadsExcludeAnUnpublishedCatalogueWrite() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.saveState(.initial())
    let a = episode("a", title: "Original", published: 1)
    let b = episode("b", title: "Newer", published: 2)
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [a, b])
    let window = WindowModel()
    let rows = StoreEpisodeRows()
    let task = Task { await rows.run(.view(reviewFixtureView(), now: 0), database: db, window: window) }
    defer { task.cancel() }
    try await until { rows.totalCount == 2 }
    let opened = rows.revision
    let order = rows.order
    let barrier = StoreReadBarrier()
    rows.beforeOrderRead = barrier.hold
    defer { barrier.release() }
    try await db.record(.setStar(episodeId: "a", starred: true), at: 1)
    try await barrier.waitForEntries()

    let viewportBarrier = StoreReadBarrier()
    rows.beforeViewportRead = viewportBarrier.hold
    defer { viewportBarrier.release() }
    rows.loadRows(0..<2)
    try await viewportBarrier.waitForEntries()
    var renamed = a
    renamed.title = "Unpublished Title"
    renamed.published = 3
    try await db.upsertLibrary(subscriptions: [], episodes: [renamed], cursor: 1)
    viewportBarrier.release()
    await rows.waitForViewport()
    #expect(rows.episode(at: 1).title == "Original")
    barrier.release()
    await rows.waitForOrder()
    #expect(rows.order == order)
    #expect(rows.revision == opened)

    try await db.upsertLibrary(subscriptions: [], episodes: [], cursor: 2, catalogueComplete: true)
    try await until { rows.order == Array(order.reversed()) }
    rows.loadRows(0..<2)
    await rows.waitForViewport()
    #expect(rows.episode(at: 0).title == "Unpublished Title")
}

@MainActor
@Test(arguments: [false, true])
func viewPublishesLocalRemovalBeforeItsOrderRead(removeAnchor: Bool) async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.saveState(.initial())
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: reviewEpisodes())
    let view = reviewFixtureView(.init(played: .unplayed))
    let window = WindowModel()
    window.navigate(to: .view(view.id))
    window.selection = ["row-0", "row-1"]
    window.scrollAnchor = removeAnchor ? RowAnchor(id: "row-0", index: 0) : RowAnchor(id: "row-2", index: 2)
    let rows = StoreEpisodeRows()
    let run = Task { await rows.run(.view(view, now: 0), database: db, window: window) }
    defer { run.cancel() }
    try await waitForInitialStoreOrder(rows)
    await rows.waitForSelection()
    #expect(rows.totalCount == 84)
    #expect(rows.selection.ids == ["row-0", "row-1"])

    let barrier = StoreReadBarrier()
    rows.beforeOrderRead = barrier.hold
    defer { barrier.release() }
    let pages = ReadingEpisodePages()
    let page = pages.page(0)
    pages.show(0, page: page, rows: rows)
    await page.task?.value
    let second = pages.page(40)
    pages.show(40, page: second, rows: rows)
    await second.task?.value
    let third = pages.page(80)
    pages.show(80, page: third, rows: rows)
    await third.task?.value
    #expect(page.values[0]?.id == "row-0")
    #expect(third.values[80]?.title == "Title 80")
    var changes: [EpisodeRowChange?] = []
    let boundaryChanged = StoreTestSignal()
    let observer = rows.observe { update in
        if case let .order(change) = update { changes.append(change) }
        pages.apply(update, rows: rows)
        if case let .cells(indexes) = update, indexes.contains(40) { boundaryChanged.send() }
    }
    defer { rows.stopObserving(observer) }

    let originalRevision = rows.revision
    let intent = UUID()
    rows.begin(intent, edits: ["row-0": .init(played: true)])
    try await waitForStoreOrder(rows) { rows.count == 83 }
    let projectedAnchor = removeAnchor ? RowAnchor(id: "row-1", index: 0) : RowAnchor(id: "row-2", index: 1)
    #expect(changes == [EpisodeRowChange(removed: [0], inserted: [])])
    #expect(rows.revision == originalRevision)
    #expect(rows.totalCount == 83)
    #expect(rows.selectedIndexes == [0])
    #expect(rows.selection.ids == ["row-1"])
    #expect(window.scrollAnchor == projectedAnchor)
    #expect(page.values[0]?.title == "Title 1")
    #expect(second.values[79]?.title == "Title 80")
    #expect(rows.index(of: "row-80") == 79)
    #expect(rows.summary(for: "row-80")?.title == "Title 80")

    try await db.record(.markPlayed(episodeId: "row-0", source: .user), at: 1)
    let receipt = await db.libraryRevision()
    pages.show(0, page: page, rows: rows, refresh: true)
    await page.task?.value
    rows.finish(intent, receipt: receipt)
    try await barrier.waitForEntries()
    #expect(rows.count == 83)
    #expect(page.values[0]?.title == "Title 1")
    #expect(page.values[38]?.title == "Title 39")
    barrier.release()
    try await waitForStoreOrder(rows) { rows.revision >= receipt }
    await rows.waitForSelection()
    await page.task?.value
    #expect(window.selection == ["row-1"])
    #expect(changes.dropFirst().allSatisfy { $0 == EpisodeRowChange(removed: [], inserted: []) })
    #expect(window.scrollAnchor == projectedAnchor)
    #expect(page.values[0]?.id == "row-1")
    #expect(page.values[39]?.title == "Title 40")

    var renamed = reviewEpisodes()[80]
    renamed.title = "Renamed across page boundary"
    try await db.upsertLibrary(subscriptions: [], episodes: [renamed])
    try await boundaryChanged.wait("metadata refresh for the destination reading page")
    await second.task?.value
    #expect(second.values[79]?.title == renamed.title)

    try await db.record(.markUnplayed(episodeId: "row-0"), at: 2)
    try await waitForStoreOrder(rows) { rows.count == 84 }
    await rows.waitForSelection()
    #expect(rows.selectedIndexes == [1])
    #expect(window.scrollAnchor == RowAnchor(id: projectedAnchor.id, index: projectedAnchor.index + 1))
    #expect(window.selection == ["row-1"])
}

@MainActor
@Test(arguments: [false, true])
func reconcilingLocalRemovalKeepsReadingSurvivorsVisible(commit: Bool) async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.ensureState()
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: reviewEpisodes())
    let view = reviewFixtureView(.init(played: .unplayed))
    let window = WindowModel()
    window.navigate(to: .view(view.id))
    let rows = StoreEpisodeRows()
    let run = Task { await rows.run(.view(view, now: 0), database: db, window: window) }
    defer { run.cancel() }
    try await waitForInitialStoreOrder(rows)
    let pages = ReadingEpisodePages()
    let first = pages.page(0)
    pages.show(0, page: first, rows: rows)
    await first.task?.value

    var titleAtReconciliation: String?
    let observer = rows.observe { update in
        pages.apply(update, rows: rows)
        if case .order = update, rows.count == 84 { titleAtReconciliation = first.values[1]?.title }
    }
    defer { rows.stopObserving(observer) }
    let intent = UUID()
    rows.begin(intent, edits: ["row-0": .init(played: true)])
    try await waitForStoreOrder(rows) { rows.count == 83 }
    #expect(first.values[0]?.title == "Title 1")
    if commit {
        try await db.record(.markPlayed(episodeId: "row-0", source: .user), at: 1)
        try await db.upsertLibrary(subscriptions: [], episodes: [episode("new", title: "New arrival", published: 1000)])
        rows.finish(intent, receipt: await db.libraryRevision())
    } else {
        rows.finish(intent, receipt: nil)
    }
    try await waitForStoreOrder(rows) { rows.count == 84 }
    #expect(titleAtReconciliation == "Title 1")
    await first.task?.value
    #expect(first.values[0]?.title == (commit ? "New arrival" : "Title 0"))
}

@MainActor
@Test func limitedViewKeepsItsSlotUntilTheReplacementIsReady() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.ensureState()
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: reviewEpisodes())
    let view = PodListDomain.View(id: "review", name: "Review", filter: .init(played: .unplayed), sort: .publishedDesc, limit: 1)
    let window = WindowModel()
    window.navigate(to: .view(view.id))
    window.scrollAnchor = RowAnchor(id: "row-0", index: 0)
    let rows = StoreEpisodeRows()
    let run = Task { await rows.run(.view(view, now: 0), database: db, window: window) }
    defer { run.cancel() }
    try await waitForInitialStoreOrder(rows)
    let barrier = StoreReadBarrier()
    rows.beforeOrderRead = barrier.hold
    defer { barrier.release() }

    let edit = UUID()
    rows.begin(edit, edits: ["row-0": .init(played: true)])
    try await barrier.waitForEntries()
    #expect(rows.totalCount == 1)
    #expect(window.scrollAnchor == RowAnchor(id: "row-0", index: 0))
    try await db.record(.markPlayed(episodeId: "row-0", source: .user), at: 1)
    let receipt = await db.libraryRevision()
    rows.finish(edit, receipt: receipt)
    barrier.release()
    try await waitForStoreOrder(rows) { rows.revision >= receipt }
    #expect(rows.totalCount == 1)
    #expect(window.scrollAnchor == RowAnchor(id: "row-1", index: 0))
}

@MainActor
@Test func startupViewObservesTheLateEditorAndUndoWaitsForTheWriter() async throws {
    let directory = try reviewDatabaseDirectory()
    defer { try? FileManager.default.removeItem(at: directory) }
    let path = directory.appendingPathComponent("library.sqlite").path
    let db = try LocalDatabase(path: path, standalone: true)
    var state = State.initial()
    state.views = [reviewFixtureView(.init(played: .unplayed))]
    try await db.saveState(state)
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [episode(), episode("b", published: 90)])
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db })
    let editorBarrier = StoreReadBarrier()
    app.beforeInstallingEditor = editorBarrier.hold
    let startup = Task { await app.startStandalone() }
    defer { editorBarrier.release(); startup.cancel() }
    try await editorBarrier.waitForEntries()
    #expect(app.editing == nil)

    let controller = NSHostingController(rootView: PodListWindow(app: app, initialDestination: .view("review"))
        .environment(\.scenePhase, .inactive))
    let host = NSWindow(contentViewController: controller)
    host.isReleasedWhenClosed = false
    host.setContentSize(NSSize(width: 1180, height: 760))
    defer { host.close() }

    func findTable(_ view: NSView) -> NativeEpisodeNSTableView? {
        if let table = view as? NativeEpisodeNSTableView { return table }
        for child in view.subviews {
            if let table = findTable(child) { return table }
        }
        return nil
    }
    try await until {
        host.contentView?.superview?.layoutSubtreeIfNeeded()
        return findTable(controller.view)?.numberOfRows == 2
    }
    editorBarrier.release()
    await startup.value
    await app.playback?.settle()
    let editor = try #require(app.editing)
    let initialTable = try #require(findTable(controller.view))
    // Let SwiftUI deliver the editor identity change while keeping the same query.
    for _ in 0..<4 {
        host.contentView?.superview?.layoutSubtreeIfNeeded()
        try await Task.sleep(for: .milliseconds(10))
    }
    #expect(findTable(controller.view) === initialTable)

    var writer: OpaquePointer?
    try #require(sqlite3_open_v2(path, &writer, SQLITE_OPEN_READWRITE, nil) == SQLITE_OK)
    defer { sqlite3_close(writer) }
    defer { sqlite3_exec(writer, "ROLLBACK", nil, nil, nil) }
    try #require(sqlite3_exec(writer, "BEGIN IMMEDIATE", nil, nil, nil) == SQLITE_OK)
    var committed = false
    let edit = Task {
        let result = await editor.markPlayed(["a"], played: true)
        committed = result
        return result
    }
    try await until({ initialTable.numberOfRows == 1 }, timeout: .seconds(2))
    #expect(!committed)
    try #require(sqlite3_exec(writer, "ROLLBACK", nil, nil, nil) == SQLITE_OK)
    #expect(await edit.value)
    #expect(try await db.loadState().episodeStates["a"]?.played != nil)

    try #require(sqlite3_exec(writer, "BEGIN IMMEDIATE", nil, nil, nil) == SQLITE_OK)
    let undo = Task { await editor.reverse() }
    try await until { editor.busy }
    #expect(initialTable.numberOfRows == 1)
    try #require(sqlite3_exec(writer, "ROLLBACK", nil, nil, nil) == SQLITE_OK)
    await undo.value
    try await until { initialTable.numberOfRows == 2 }
    #expect(try await db.loadState().episodeStates["a"]?.played == nil)
    #expect(!host.isVisible)
    await app.shutdownPlayback()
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

@MainActor
@Test func placeholderReloadsEvenWhenItsPlayingSummaryIsAlreadyPinned() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.saveState(.initial())
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: reviewEpisodes())
    let window = WindowModel()
    let rows = StoreEpisodeRows()
    let task = Task { await rows.run(.view(reviewFixtureView(), now: 0), database: db, window: window) }
    defer { task.cancel() }
    try await until { rows.totalCount == 84 }
    rows.pinPlaying("row-76")
    try await until { rows.summary(for: "row-76") != nil }

    // Simulate a cell which already rendered its placeholder. Only a cells
    // event for its index makes the coordinator ask for the title again.
    var renderedTitle = rows.episode(at: 76).title
    #expect(renderedTitle == "Loading Episode…")
    let observation = rows.observe {
        if case let .cells(indexes) = $0, indexes.contains(76) { renderedTitle = rows.episode(at: 76).title }
    }
    defer { rows.stopObserving(observation) }
    rows.loadRows(76..<77)
    await rows.waitForViewport()
    #expect(renderedTitle == "Title 76")
}

@MainActor
@Test func reviewRelativeViewRejectsAnExpiredBackfillWithUnchangedMetadata() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    let day: Int64 = 86_400_000
    let january8 = 7 * day
    let january10 = 9 * day
    let view = reviewFixtureView(.init(published: .lastDays(days: 7)))
    var state = State.initial()
    state.views = [view]
    try await db.saveState(state)
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [])
    let snapshot = try await db.readLibraryMetadata()
    let library = LibraryModel(snapshot: snapshot, deviceID: "test", now: january8)
    let window = WindowModel()
    let rows = StoreEpisodeRows()
    let clock = CountTestClock(january8)
    let run = Task { await rows.run(.view(view, now: january8), database: db, window: window, clock: clock.clock) }
    defer { run.cancel() }
    try await until { rows.totalCount == 0 }

    clock.advance(to: january10)
    try await db.upsertLibrary(subscriptions: [], episodes: [episode("expired", published: day)])
    let metadata = try await db.readLibraryMetadata()
    #expect(!library.applyLocalState(metadata, at: january10))
    try await db.upsertLibrary(subscriptions: [], episodes: [episode("recent", published: 8 * day)])
    let recent = try await db.episodeStore.identities(ids: ["recent"], generation: 0).value.first
    let recentRowID = try #require(recent?.rowID)
    try await until { rows.order.contains(recentRowID) }
    #expect(rows.totalCount == 1)
}

@MainActor
@Test func relativeDateExpiryRefreshesWhenSyncEndsWithoutAnotherClockUpdate() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.saveState(.initial())
    let stamp: Int64 = 86_400_100
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [episode(published: 110)])
    let window = WindowModel()
    let rows = StoreEpisodeRows()
    let view = reviewFixtureView(.init(published: .lastDays(days: 1)))
    let clock = CountTestClock(stamp)
    let task = Task {
        await rows.run(.view(view, now: stamp), database: db, window: window, clock: clock.clock)
    }
    defer { task.cancel() }
    try await until { rows.totalCount == 1 }
    try await until { clock.scheduled.withLock { $0.contains(stamp + 11) } }
    rows.syncActivityChanged(true)
    clock.advance(to: stamp + 11)
    #expect(rows.totalCount == 1)
    rows.syncActivityChanged(false)
    try await until { rows.totalCount == 0 }
}

@Test func savedViewDescriptionTracksOnlyItsReferencedSubscriptionNames() throws {
    let view = reviewFixtureView(.init(podcasts: .init(mode: .include, subscriptionIds: ["target"])))
    var state = State.initial()
    state.views = [view]
    func input(_ subscriptions: [Subscription]) throws -> ViewDescription.Input {
        let library = LibraryModel(fixture: .init(state: state, subscriptions: subscriptions, episodes: []),
                                   deviceID: "test", now: 0)
        return try #require(library.viewDescription(view.id))
    }
    let missing = try input([])
    #expect(ViewDescription.text(missing).contains("Subscription pending sync"))
    #expect(try input([subscription("unrelated")]) == missing)
    let available = try input([subscription("target", title: "Arrived Podcast")])
    #expect(available.view == missing.view)
    #expect(available != missing)
    #expect(ViewDescription.text(available).contains("Arrived Podcast"))
}
#endif
#endif
