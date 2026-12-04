#if os(macOS)
import AppKit
import PodListData
import PodListDomain
import SwiftUI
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
@Test(arguments: [UInt64(3), 17, 53])
func storedEpisodeRowsMatchTheInMemoryLibraryAndViews(seed: UInt64) async throws {
    var random = StoreFixtureRandom(seed: seed)
    let subs = [subscription(), subscription("t", title: "Talk"), subscription("removed", removed: true)]
    let episodes = (0..<96).map { index in
        episode("e\(index)", subscriptionID: subs[random.next(subs.count)].id,
                title: ["Ámber", "Amber Sun", "Beta", "Sea"][random.next(4)],
                published: Int64(random.next(20)), duration: [nil, 20, 100][random.next(3)])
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
    let library = LibraryModel(snapshot: try await db.readLibrary(), deviceID: "test", now: 20)
    let window = WindowModel()
    let source = StoreEpisodeRows()

    let destinations: [Destination] = [.search] + state.views.map { .view($0.id) }
    for destination in destinations {
        window.navigate(to: destination)
        for search in destination == .search ? [""] : ["", "am notes"] {
            window.search = search
            window.selection = []
            let request = try #require(StoreEpisodeRequest.make(database: db, destination: destination, search: search,
                podcastPage: false, textScale: 1, library: library))
            if case .view = destination {
                #expect(StoreEpisodeRequest.make(database: db, destination: destination, search: search,
                    podcastPage: false, textScale: 1, library: library, storeViews: false) == nil)
            }
            let expected = window.episodeList(in: library)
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
                let legacy = EpisodeSelectionSummary(ids: expected.ids, library: library)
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
    let library = LibraryModel(snapshot: try await db.readLibrary(), deviceID: "test", now: 0)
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
@Test func optimisticPlayedRemovesRowsBeforeCommitAndUndoWaitsForRevision() async throws {
    let db = try await fixtureDatabase()
    let library = LibraryModel(snapshot: try await db.readLibrary(), deviceID: "test", now: 0)
    let view = try #require(library.savedView("unplayed"))
    let window = WindowModel()
    window.navigate(to: .view(view.id))
    let rows = StoreEpisodeRows()
    let task = Task { await rows.run(.view(view, now: 0), database: db, window: window) }
    defer { task.cancel() }
    try await until { rows.totalCount == 1 && rows.id(at: 0) == "a" }
    let intent = UUID()
    let openedAt = rows.revision
    rows.begin(intent, edits: ["a": .init(played: true)])
    try await until { rows.id(at: 0) == nil || rows.id(at: 0) == "t1" }
    rows.loadRows(0..<1)
    try await until { rows.id(at: 0) == "t1" }
    #expect(rows.revision == openedAt)
    #expect(try await db.loadState().episodeStates["a"]?.played == nil)

    let receipt = try await db.episodeStore.commit([.markPlayed(episodeId: "a", source: .user)], at: 10)
    rows.finish(intent, receipt: receipt)
    try await until { rows.revision >= receipt }
    rows.loadRows(0..<1)
    try await until { rows.id(at: 0) == "t1" }
    let undo = try await db.reverseEdit([.markUnplayed(episodeId: "a")], at: 11)
    try await until { rows.revision >= undo.revision }
    rows.loadRows(0..<1)
    try await until { rows.id(at: 0) == "a" }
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
    try await db.upsertLibrary(subscriptions: [], episodes: [episode("b")], cursor: 1)
    await app.reloadLocal()
    #expect(app.library?.episode("b") != nil)
    host.contentView?.superview?.layoutSubtreeIfNeeded()
    #expect(table(in: controller.view) === initial)
    #expect(initial.numberOfRows == 1)

    try await db.upsertLibrary(subscriptions: [], episodes: [episode("c")], cursor: 2, catalogueComplete: true)
    await app.reloadLocal()
    try await until { initial.numberOfRows == 3 }
    #expect(table(in: controller.view) === initial)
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
#endif
