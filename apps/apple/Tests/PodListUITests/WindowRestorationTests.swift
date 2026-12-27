import Foundation
import Testing
import PodListData
import PodListDomain
@testable import PodListUI

private func restorationLibrary(ready: Bool = true) -> LibraryModel {
    var state = fixtureState()
    state.playlists[0].history = [.init(episodeId: "past", finishedAt: 900)]
    state.playlists[0].timeline = [.init(at: 800, episodeId: "a", position: 30)]
    return LibraryModel(fixture: .init(state: state, subscriptions: [subscription(), subscription("removed", removed: true)],
                                       episodes: [episode(), episode("b", title: "Beta")], isReady: ready), deviceID: "this", now: 1_000)
}

@Test func windowContextRoundTripsEveryDestinationSectionAndColumnMode() throws {
    let destinations: [Destination?] = [.playlist("default"), .view("all"), .views, .subscriptions,
                                       .subscription("s"), .search, .trash, nil]
    for destination in destinations {
        for tab in PlaylistTab.allCases {
            for columns in [WindowContext.Columns.automatic, .all, .doubleColumn, .detailOnly] {
                let value = WindowContext(libraryID: "https://example.com", destination: destination, search: "science café",
                                          selection: ["a", "b"],
                                          playlistTab: tab, timelineSelection: "listened/a/800", columns: columns,
                                          inspectorVisible: false,
                                          podcastFeed: "https://example.com/feed", subscriptionSelection: ["s"])
                let data = try #require(value.encoded)
                #expect(WindowContext.decode(data) == value)
                #expect(!data.contains(10)) // Compact JSON, without pretty-print whitespace.
            }
        }
    }
}

@Test func narrowLibraryPanesKeepTheLastExplicitlyOpenedPane() {
    let narrow = LibraryPanes.threePaneWidth - 1
    let wide = LibraryPanes.threePaneWidth
    let sidebar = LibraryPanes(sidebar: true, inspector: false)
    let inspector = LibraryPanes(sidebar: false, inspector: true)
    let both = LibraryPanes(sidebar: true, inspector: true)
    let list = LibraryPanes(sidebar: false, inspector: false)

    #expect(sidebar.applying(.inspector(true), width: narrow) == inspector)
    #expect(inspector.applying(.sidebar(true), width: narrow) == sidebar)
    #expect(inspector.applying(.inspector(false), width: narrow) == list)
    #expect(inspector.applying(.layoutChanged, width: wide) == inspector)
    #expect(list.applying(.layoutChanged, width: wide) == list)
    #expect(inspector.applying(.sidebar(true), width: wide) == both)
    #expect(sidebar.applying(.inspector(true), width: wide) == both)
    #expect(both.applying(.layoutChanged, width: narrow) == inspector)
    #expect(both.applying(.layoutChanged, width: wide) == both)
}

@Test func wideInspectorFollowsSelectionWhileEnabled() {
    let width = LibraryPanes.threePaneWidth
    let panes = LibraryPanes(sidebar: true, inspector: false)
    #expect(!panes.presentsInspector(width: width, hasSelection: false, enabled: true))
    #expect(panes.presentsInspector(width: width, hasSelection: true, enabled: true))
    #expect(!panes.presentsInspector(width: width, hasSelection: true, enabled: false))
    let explicit = panes.applying(.inspector(true), width: width)
    #expect(!explicit.presentsInspector(width: width, hasSelection: false, enabled: true))
    #expect(panes.sidebar)
}

@Test func narrowSelectionNeverChangesTheExplicitPaneChoice() {
    let width = LibraryPanes.threePaneWidth - 1
    let sidebar = LibraryPanes(sidebar: true, inspector: false)
    #expect(!sidebar.presentsInspector(width: width, hasSelection: true, enabled: true))
    let explicit = sidebar.applying(.inspector(true), width: width)
    #expect(!explicit.sidebar)
    #expect(explicit.presentsInspector(width: width, hasSelection: false, enabled: true))
    #expect(explicit.presentsInspector(width: width, hasSelection: true, enabled: true))
    #expect(!explicit.presentsInspector(width: width, hasSelection: true, enabled: false))
    #expect(explicit.applying(.sidebar(true), width: width) == sidebar)
    #expect(explicit.applying(.inspector(false), width: width) == .init(sidebar: false, inspector: false))
}

@Test func selectingAnEpisodeOpensInspectorEvenOnNarrowWindow() {
    let narrow = LibraryPanes.threePaneWidth - 1
    let wide = LibraryPanes.threePaneWidth
    let sidebarOnly = LibraryPanes(sidebar: true, inspector: false)

    let openedNarrow = sidebarOnly.applying(.episodeSelected, width: narrow)
    #expect(openedNarrow.inspector)
    #expect(!openedNarrow.sidebar)
    #expect(openedNarrow.presentsInspector(width: narrow, hasSelection: true, enabled: true))

    let openedWide = sidebarOnly.applying(.episodeSelected, width: wide)
    #expect(openedWide.sidebar)
    #expect(openedWide.presentsInspector(width: wide, hasSelection: true, enabled: true))
    #expect(openedWide.applying(.layoutChanged, width: narrow) == sidebarOnly)
}

@Test func windowContextRejectsInvalidOrFutureArchives() {
    #expect(WindowContext.decode(nil) == nil)
    #expect(WindowContext.decode(Data("broken".utf8)) == nil)
    #expect(WindowContext.decode(Data("{}".utf8)) == nil)
    var future = WindowContext()
    future.version = 2
    #expect(WindowContext.decode(future.encoded) == nil)
}

/// Run the same row source as the window so selection and anchor checks include committed membership.
@MainActor
private func restoreEpisodeRows(_ context: WindowContext, in library: LibraryModel,
                                window: WindowModel, query: EpisodeListQuery,
                                settled: @escaping @MainActor () -> Bool) async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.saveState(library.state)
    try await db.upsertLibrary(subscriptions: library.snapshot.subscriptions, episodes: library.fixtureEpisodes)
    window.restore(context.reconciled(in: library))
    let rows = StoreEpisodeRows()
    let task = Task { await rows.run(query, database: db, window: window, ready: library.snapshot.isReady) }
    defer { task.cancel() }
    let deadline = ContinuousClock.now.advanced(by: .seconds(30))
    while (rows.totalCount == nil || !settled()) && ContinuousClock.now < deadline {
        try await Task.sleep(for: .milliseconds(5))
    }
    try #require(rows.totalCount != nil && settled())
}

@Test func missingDestinationsFallBackAndDiscardTheirOldSelection() {
    let library = restorationLibrary()
    for (destination, fallback) in [(Destination.playlist("deleted"), Destination.subscriptions),
                                    (.view("deleted"), .views), (.subscription("deleted"), .subscriptions),
                                    (.subscription("removed"), .subscriptions)] {
        let value = WindowContext(destination: destination, search: "old filter", selection: ["a"],
                                  playlistTab: .history, timelineSelection: "old")
        let reconciled = value.reconciled(in: library)
        #expect(reconciled.destination == fallback)
        #expect(reconciled.selection.isEmpty && reconciled.search.isEmpty)
        #expect(reconciled.playlistTab == .entries && reconciled.timelineSelection == nil)
    }
}

@MainActor @Test func restorationDropsMissingIDsButKeepsEntriesAwaitingMetadata() async throws {
    let library = restorationLibrary()
    let window = WindowModel()
    let value = WindowContext(destination: .playlist("default"), selection: ["a", "pending", "gone"],
                              subscriptionSelection: ["s", "removed", "gone"])
    try await restoreEpisodeRows(value, in: library, window: window, query: .playlist("default")) {
        window.selection == ["a", "pending"]
    }
    #expect(window.destination == value.destination)
    #expect(window.subscriptionSelection == ["s"])
    let filtered = WindowContext(destination: .view("all"), search: "Alpha", selection: ["a", "b", "gone"])
    let view = try #require(library.savedView("all"))
    try await restoreEpisodeRows(filtered, in: library, window: window,
                                 query: .view(view, now: library.now, search: filtered.search)) {
        window.selection == ["a"]
    }
}

@Test func allViewsRestoresOnlyExistingViewSelections() throws {
    let library = restorationLibrary()
    let id = try #require(library.state.views.first?.id)
    let archived = WindowContext(destination: .views, selection: [id, "deleted-view"])
    let restored = try #require(WindowContext.decode(archived.encoded)).reconciled(in: library)
    #expect(restored.destination == .views)
    #expect(restored.selection == [id])
}

@MainActor @Test func historyAndTimelineRestoreAgainstTheirOwnRows() async throws {
    let library = restorationLibrary()
    let window = WindowModel()
    let history = WindowContext(destination: .playlist("default"), selection: ["past", "a", "gone"], playlistTab: .history)
    try await restoreEpisodeRows(history, in: library, window: window, query: .history("default")) {
        window.selection == ["past"]
    }
    #expect(window.playlistTab == .history)
    let events = TimelinePresentation.events(library.state.playlists[0], now: library.now).map(\.id)
    let event = try #require(events.first)
    var timeline = WindowContext(destination: .playlist("default"), playlistTab: .timeline, timelineSelection: event)
    window.restore(timeline.reconciled(in: library))
    window.reconcileTimeline(ids: events)
    #expect(window.timelineSelection == event)
    timeline.timelineSelection = "expired"
    window.restore(timeline.reconciled(in: library))
    window.reconcileTimeline(ids: events)
    #expect(window.timelineSelection == nil)
}

@Test func incompleteLibraryDoesNotPruneRestoredContext() {
    let value = WindowContext(destination: .playlist("not-yet-pulled"), selection: ["not-yet-pulled"],
                              playlistTab: .history, subscriptionSelection: ["not-yet-pulled"])
    #expect(value.reconciled(in: restorationLibrary(ready: false)) == value)
    #expect(value.reconciled(in: restorationLibrary()).destination == .subscriptions)
}

@Test func publisherPageDefersGuidSelectionToItsFeedRead() {
    for value in [WindowContext(destination: .subscription("s"), selection: ["publisher-guid"]),
                  WindowContext(selection: ["publisher-guid"], podcastFeed: "https://example.com/discovered")] {
        #expect(value.reconciled(in: restorationLibrary()) == value)
        #expect(WindowContext.decode(value.encoded) == value)
    }
}

@MainActor @Test func applyingRestorationIsWindowLocalAndProducesNoLibraryEdits() async throws {
    let db = try await fixtureDatabase()
    let before = try await db.readLibraryMetadata()
    let window = WindowModel(), newWindow = WindowModel()
    let value = WindowContext(destination: .playlist("default"), search: "Alpha", selection: ["a"],
                              playlistTab: .history,
                              scrollAnchor: .init(id: "past", index: 0), paneWidths: .init(sidebar: 280, inspector: 390))
    window.restore(try #require(WindowContext.decode(value.encoded)))
    #expect(window.destination == value.destination && window.selection == value.selection && window.search == value.search)
    #expect(newWindow.destination == .subscriptions && newWindow.selection.isEmpty)
    #expect(try await db.readLibraryMetadata() == before)
    #expect(try await db.outbox().isEmpty)
}

@Test func readingPositionAndPaneWidthsRoundTripAndLegacyArchivesStillDecode() throws {
    let original = WindowContext(destination: .playlist("default"), scrollAnchor: .init(id: "pending", index: 2),
                                 paneWidths: .init(sidebar: 281, inspector: 397))
    #expect(WindowContext.decode(original.encoded) == original)
    let data = try #require(original.encoded)
    var legacy = try #require(JSONSerialization.jsonObject(with: data) as? [String: Any])
    legacy.removeValue(forKey: "scrollAnchor"); legacy.removeValue(forKey: "paneWidths")
    let restored = try #require(WindowContext.decode(JSONSerialization.data(withJSONObject: legacy)))
    #expect(restored.destination == original.destination)
    #expect(restored.scrollAnchor == nil && restored.paneWidths == nil)
}

@MainActor @Test func readingAnchorReconcilesInDisplayOrderWithoutChangingSelection() async throws {
    let library = restorationLibrary()
    let value = WindowContext(destination: .playlist("default"), selection: ["a"],
                              scrollAnchor: .init(id: "removed", index: 1), paneWidths: .init(sidebar: 80, inspector: 900))
    let window = WindowModel()
    try await restoreEpisodeRows(value, in: library, window: window, query: .playlist("default")) {
        window.scrollAnchor == RowAnchor(id: "a", index: 1)
    }
    #expect(window.selection == ["a"])
    #expect(window.paneWidths == PaneWidths(sidebar: 180, inspector: 440))
    #expect(value.reconciled(in: restorationLibrary(ready: false)) == value)
    #expect(RowAnchor(id: "gone", index: 99).reconciled(with: ["a", "b"]) == RowAnchor(id: "b", index: 1))
    #expect(RowAnchor(id: "b", index: 0).reconciled(with: ["a", "b"]) == RowAnchor(id: "b", index: 1))
    #expect(RowAnchor(id: "gone", index: -1).reconciled(with: ["a"]) == RowAnchor(id: "a", index: 0))
    #expect(RowAnchor(id: "gone", index: 1).reconciled(with: []) == nil)
    #expect(WindowContext(destination: .playlist("missing"), scrollAnchor: .init(id: "a", index: 0)).reconciled(in: library).scrollAnchor == nil)
}

@MainActor @Test func sidebarFoldsRoundTripWithTheSelectedDestinationAndStayWindowLocal() throws {
    let window = WindowModel()
    let otherWindow = WindowModel()
    #expect(window.collapsedSidebarSections.isEmpty)
    window.navigate(to: .view("all"))
    window.collapsedSidebarSections = ["Views", "Library"]
    otherWindow.collapsedSidebarSections = ["Playlists"]

    let context = window.context(libraryID: "standalone", columns: .all)
    let saved = try #require(WindowContext.decode(context.encoded))
    #expect(saved.collapsedSidebarSections == ["Views", "Library"])

    let relaunched = WindowModel()
    relaunched.restore(saved.reconciled(in: restorationLibrary()))
    #expect(relaunched.collapsedSidebarSections == ["Views", "Library"])
    #expect(relaunched.sidebarSelection == .view("all"))
    #expect(relaunched.destination == .view("all"))
    #expect(otherWindow.collapsedSidebarSections == ["Playlists"])
}

@MainActor @Test func sidebarWidthIsStoredForNextLaunchWithoutChangingTheCurrentIdeal() throws {
    let window = WindowModel()
    window.restore(WindowContext(paneWidths: .init(sidebar: 270, inspector: 360)))
    #expect(window.initialPaneWidths.sidebar == 270)

    let recorder = PaneWidthRecorder()
    recorder.changed = { window.paneWidths.sidebar = $0 }
    recorder.record(305)
    #expect(window.paneWidths.sidebar == 270)
    recorder.flush()
    let context = window.context(libraryID: "standalone", columns: .all)
    let stored = try #require(WindowContext.decode(context.encoded))
    #expect(stored.paneWidths?.sidebar == 305)

    // Reconciliation during a session cannot feed the measured width back into layout.
    window.restore(stored.reconciled(in: restorationLibrary()))
    #expect(window.initialPaneWidths.sidebar == 270)
    #expect(window.paneWidths.sidebar == 305)
    let relaunched = WindowModel()
    relaunched.restore(stored)
    #expect(relaunched.initialPaneWidths.sidebar == 305)
    #expect(relaunched.paneWidths.sidebar == 305)
    #expect(WindowModel().initialPaneWidths.sidebar == 225)
}

@MainActor @Test func inspectorRecordingCoalescesAndKeepsTheLastValidSize() {
    let recorder = PaneWidthRecorder(range: PaneWidths.inspectorMinimum...PaneWidths.inspectorMaximum)
    var values: [Double] = []
    recorder.changed = { values.append($0) }
    for width in [350.0, 369, 389, 0, .infinity, 900] { recorder.record(width) }
    #expect(values.isEmpty)
    recorder.flush()
    recorder.flush()
    #expect(values == [389])
}

@MainActor @Test func sidebarRecordingAcceptsBoundsAndIgnoresCollapsedOrInvalidWidths() {
    let recorder = PaneWidthRecorder()
    var recorded: [Double] = []
    recorder.changed = { recorded.append($0) }
    for width in [180.0, 225, 320] {
        recorder.record(width)
        recorder.flush()
    }
    for invalid in [0.0, 140, 179, 321, 900, .nan, .infinity, -.infinity] {
        recorder.record(invalid)
        recorder.flush()
    }
    #expect(recorded == [180, 225, 320])
}


@MainActor @Test func searchRestorationReusesTheDisplayedMembershipAndAnchorIndex() async throws {
    let db = try await fixtureDatabase()
    let library = restorationLibrary()
    let window = WindowModel()
    let context = WindowContext(destination: .search, search: "Beta", selection: ["a", "b"],
                                scrollAnchor: .init(id: "a", index: 3))
    window.restore(context.reconciled(in: library))
    #expect(window.selection == ["a", "b"] && window.scrollAnchor == context.scrollAnchor)

    let rows = StoreEpisodeRows()
    let query = Task { await rows.run(.search("Beta"), database: db, window: window) }
    defer { query.cancel() }
    let deadline = ContinuousClock.now.advanced(by: .seconds(30))
    while (window.selection != ["b"] || window.scrollAnchor?.id != "b") && ContinuousClock.now < deadline {
        try await Task.sleep(for: .milliseconds(5))
    }
    #expect(window.selection == ["b"])
    #expect(window.scrollAnchor == RowAnchor(id: "b", index: 0))

    let linked = WindowModel()
    let available = try await db.episodeStore.containsInLibrary("a")
    #expect(linked.open(.episode("a"), in: library, episodeAvailable: available))
    #expect(linked.scrollAnchor?.id == "a")
}
