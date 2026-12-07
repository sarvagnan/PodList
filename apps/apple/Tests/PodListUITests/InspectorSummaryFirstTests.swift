#if os(macOS) && DEBUG
import AppKit
@testable import PodListData
import PodListDomain
import SwiftUI
import Testing
@testable import PodListUI

/// Holds chosen Episodes' detail reads and records when each read has finished.
@MainActor private final class DetailReadGate {
    private var held: Set<String>
    private var waiters: [String: [CheckedContinuation<Void, Never>]] = [:]
    private(set) var arrived: [String] = []
    private(set) var finished: [String] = []

    init(holding ids: Set<String>) { held = ids }

    func hold(_ id: String) async {
        arrived.append(id)
        guard held.contains(id) else { return }
        await withCheckedContinuation { waiters[id, default: []].append($0) }
    }

    func finish(_ id: String) { finished.append(id) }

    func release(_ id: String) {
        held.remove(id)
        for waiter in waiters.removeValue(forKey: id) ?? [] { waiter.resume() }
    }

    func releaseAll() { for id in held { release(id) } }
}

@Observable private final class InspectorProbeSource { var revision = 0 }

/// A stored View with the Inspector hosted the way the Library window hosts it, in a window never ordered in.
@MainActor private struct StoredInspectorFixture {
    let db: LocalDatabase
    let library: LibraryModel
    let window: WindowModel
    let rows: StoreEpisodeRows
    let reader: Task<Void, Never>
    let gate: DetailReadGate
    let host: NSWindow

    static func make(holding held: Set<String>,
                     prepare: (LocalDatabase) async throws -> Void = { _ in }) async throws -> Self {
        let db = try LocalDatabase(path: ":memory:", standalone: true)
        try await db.saveState(fixtureState())
        // No artwork URLs, so nothing in the hosted Inspector reaches the network.
        let podcast = Subscription(id: "s", feedUrl: "https://example.com/s", title: "Science", author: "Author",
                                   description: "", artwork: nil, subscribedAt: 1, unsubscribedAt: nil,
                                   playedThreshold: 20, playbackSettings: .init(speed: 1))
        let episodes = (0..<12).map { (index: Int) -> Episode in
            let published: Int64 = 100_000 - Int64(index) * 1_000
            let duration: Double = 60 * Double(index + 1)
            let chapter = Chapter(start: 0, title: "Opening \(index)", artwork: nil, url: nil)
            return Episode(id: "e\(index)", subscriptionId: "s", guid: "guid-\(index)", title: "Episode \(index)",
                           description: "<p>Notes for Episode \(index)</p>", published: published, duration: duration,
                           audioUrl: "https://example.com/e\(index).mp3", artwork: nil, chapters: [chapter], audioUpdatedAt: 1)
        }
        try await db.upsertLibrary(subscriptions: [podcast], episodes: episodes)
        try await prepare(db)
        let library = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "test", now: 0)
        let window = WindowModel()
        window.navigate(to: .view("all"))
        let view = try #require(library.savedView("all"))
        let rows = StoreEpisodeRows()
        let gate = DetailReadGate(holding: held)
        rows.beforeDetailRead = { await gate.hold($0) }
        rows.afterDetailRead = { gate.finish($0) }
        let reader = Task { await rows.run(.view(view, now: library.now), database: db, window: window) }
        try await waitForInitialStoreOrder(rows)
        _ = await rows.readingRows(0..<rows.count)

        let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false)
        let presentation = PlaylistPresentation()
        let selection = LibraryEpisodeSelection(window: window, library: library, deletedPlaylist: nil,
                                                podcastEpisodes: PodcastEpisodeSelectionSource(), stored: rows)
        struct Content: SwiftUI.View {
            let selection: LibraryEpisodeSelection
            let app: ApplicationModel
            let presentation: PlaylistPresentation
            var body: some SwiftUI.View {
                let resolved = selection.resolve(includingStoredRow: true)
                EpisodeInspector(row: resolved.rows.first, library: selection.library, app: app,
                                 playlistPresentation: presentation, selectedIDs: resolved.inspectorIDs,
                                 podcastPreview: resolved.preview, storedSelection: resolved.stored)
            }
        }
        let host = NSWindow(contentViewController: NSHostingController(
            rootView: Content(selection: selection, app: app, presentation: presentation)))
        host.isReleasedWhenClosed = false
        host.setContentSize(NSSize(width: 300, height: 700))
        return Self(db: db, library: library, window: window, rows: rows, reader: reader, gate: gate, host: host)
    }

    var selection: LibraryEpisodeSelection {
        LibraryEpisodeSelection(window: window, library: library, deletedPlaylist: nil,
                                podcastEpisodes: PodcastEpisodeSelectionSource(), stored: rows)
    }

    var inspectorRow: EpisodeRow? { selection.resolve(includingStoredRow: true).rows.first }

    /// The hosted Inspector's scroll view, which the empty state does not have.
    func layoutScrollView() -> NSScrollView? {
        let root = host.contentView!
        root.layoutSubtreeIfNeeded()
        func descendants(_ view: NSView) -> [NSView] { view.subviews.flatMap { [$0] + descendants($0) } }
        return descendants(root).compactMap { $0 as? NSScrollView }.first
    }

    func until(_ condition: () -> Bool, sourceLocation: SourceLocation = #_sourceLocation) async throws {
        let reached = try await waitForMainActor(budget: .seconds(20), poll: .milliseconds(2), condition)
        try #require(reached, "The stored Inspector did not reach the expected state", sourceLocation: sourceLocation)
    }

    func close() {
        gate.releaseAll()
        reader.cancel()
        host.close()
    }
}

@MainActor @Test func inspectorHeadingRendersFromThePinnedSummaryInTheSelectionTransaction() async throws {
    let fixture = try await StoredInspectorFixture.make(holding: ["e1", "e2"])
    defer { fixture.close() }
    let rows = fixture.rows
    try #require(rows.summary(for: "e1")?.hasStoredChapters == true, "The visible row's summary is pinned")

    rows.select([1])
    // Same transaction as the selection: no store read or task has run yet.
    let row = try #require(fixture.inspectorRow, "The Inspector row must not wait for the detail read")
    #expect(row.id == "e1")
    #expect(row.title == "Episode 1")
    #expect(row.podcast == "Science")
    #expect(row.durationText == "2:00")
    #expect(row.published == 99_000)
    #expect(row.shareURL?.absoluteString == "https://example.com/e1.mp3")
    #expect(row.available)
    #expect(row.hasChapters)
    #expect(row.episode == nil)
    #expect(fixture.gate.finished.isEmpty)
    let scrollView = try #require(fixture.layoutScrollView(), "The Inspector shows the Episode, not its empty state")

    // A selection change updates the mounted Inspector in place rather than passing through the empty state.
    try await fixture.until { fixture.gate.arrived.contains("e1") }
    rows.select([2])
    #expect(fixture.inspectorRow?.title == "Episode 2")
    #expect(fixture.layoutScrollView() === scrollView, "Keep the Inspector scroll view mounted across selections")
}

@MainActor @Test func inspectorFillsShowNotesAndChaptersWhenTheDetailArrives() async throws {
    let fixture = try await StoredInspectorFixture.make(holding: ["e3"])
    defer { fixture.close() }
    let rows = fixture.rows
    rows.select([3])
    let summaryRow = try #require(fixture.inspectorRow)
    let scrollView = try #require(fixture.layoutScrollView())
    try await fixture.until { fixture.gate.arrived.contains("e3") }
    #expect(rows.selection.detail == nil)

    fixture.gate.release("e3")
    try await fixture.until { fixture.gate.finished.contains("e3") && rows.selection.detail != nil }
    let row = try #require(fixture.inspectorRow)
    #expect(row.id == "e3")
    #expect(row.episode?.description == "<p>Notes for Episode 3</p>")
    #expect(row.episode?.chapters.map(\.title) == ["Opening 3"])
    #expect(rows.selection.chapters.map(\.title) == ["Opening 3"])
    // The heading and artwork footprint come from the same values before and after the detail.
    #expect(row.title == summaryRow.title)
    #expect(row.podcast == summaryRow.podcast)
    #expect(row.artworkURL == summaryRow.artworkURL)
    #expect(row.durationText == summaryRow.durationText)
    #expect(row.published == summaryRow.published)
    #expect(row.shareURL == summaryRow.shareURL)
    #expect(row.hasChapters == summaryRow.hasChapters)
    #expect(fixture.layoutScrollView() === scrollView)
}

@MainActor @Test func inspectorReservesNoChaptersForAChaptersURLWithoutStoredChapters() async throws {
    // A feed's <podcast:chapters url=…> before ChapterResolver has fetched anything.
    let fixture = try await StoredInspectorFixture.make(holding: ["e6"]) { db in
        try await db.execute("UPDATE episode SET chapters = '[]', chapters_url = 'https://example.com/e6-chapters.json' WHERE id = 'e6'")
    }
    defer { fixture.close() }
    let rows = fixture.rows
    let summary = try #require(rows.summary(for: "e6"))
    // The lazy chapters menu still offers to resolve the URL.
    #expect(summary.hasChapters)
    #expect(!summary.hasStoredChapters)

    rows.select([6])
    let before = try #require(fixture.inspectorRow)
    #expect(before.episode == nil)
    #expect(!before.hasChapters, "No Chapters section before the detail lands")
    try await fixture.until { fixture.gate.arrived.contains("e6") }

    fixture.gate.release("e6")
    try await fixture.until { fixture.gate.finished.contains("e6") && rows.selection.detail != nil }
    let after = try #require(fixture.inspectorRow)
    #expect(after.episode?.chapters.isEmpty == true)
    #expect(rows.selection.detail?.chaptersURL == "https://example.com/e6-chapters.json")
    #expect(!after.hasChapters, "No Chapters section after the detail lands")
}

@MainActor @Test func inspectorIgnoresADetailReadForAnEarlierSelection() async throws {
    let fixture = try await StoredInspectorFixture.make(holding: ["e4"])
    defer { fixture.close() }
    let rows = fixture.rows
    rows.select([4])
    try await fixture.until { fixture.gate.arrived.contains("e4") }
    rows.select([5])
    try await fixture.until { fixture.gate.finished.contains("e5") && rows.selection.detail != nil }
    #expect(rows.selection.detail?.episode.id == "e5")

    // The earlier read now completes for e4 after e5 is shown.
    fixture.gate.release("e4")
    try await fixture.until { fixture.gate.finished.contains("e4") }
    await rows.waitForSelection()
    #expect(rows.selection.ids == ["e5"])
    #expect(rows.selection.detail?.episode.id == "e5")
    let row = try #require(fixture.inspectorRow)
    #expect(row.id == "e5")
    #expect(row.title == "Episode 5")
    #expect(row.episode?.description == "<p>Notes for Episode 5</p>")

    // The Inspector row also refuses a detail that belongs to another Episode.
    var mismatched = rows.selection
    mismatched.detail = try await fixture.db.episodeStore.detail("e4", generation: rows.generation).value
    try #require(mismatched.detail?.episode.id == "e4")
    let guarded = try #require(LibraryEpisodeSelection.inspectorRow(mismatched, library: fixture.library))
    #expect(guarded.id == "e5")
    #expect(guarded.title == "Episode 5")
    #expect(guarded.episode == nil)
}

/// With the Inspector open, changing the selected Episode re-runs only the window parts that show it: once for the
/// selection and once for its summary, detail and facts together. The pane, its toggles and their bindings stay
/// put, since re-running them lays out the whole window again (pod-ncf.10).
@MainActor @Test func changingTheSelectedEpisodeRerunsOnlyItsReadersOncePerRead() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    var state = State.initial()
    state.views = [.init(id: "all", name: "All Episodes", filter: .init(), sort: .publishedDesc, limit: nil)]
    try await db.saveState(state)
    let podcast = Subscription(id: "s", feedUrl: "https://example.com/s", title: "Science", author: "Author",
                               description: "", artwork: nil, subscribedAt: 1, unsubscribedAt: nil,
                               playedThreshold: 20, playbackSettings: .init(speed: 1))
    let episodes = (0..<12).map { (index: Int) -> Episode in
        Episode(id: "e\(index)", subscriptionId: "s", guid: "guid-\(index)", title: "Episode \(index)",
                description: "<p>Notes for Episode \(index)</p>", published: 100_000 - Int64(index) * 1_000, duration: 600,
                audioUrl: "https://example.com/e\(index).mp3", artwork: nil,
                chapters: [Chapter(start: 0, title: "Opening \(index)", artwork: nil, url: nil)], audioUpdatedAt: 1)
    }
    try await db.upsertLibrary(subscriptions: [podcast], episodes: episodes)
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db })
    await app.startStandalone()
    await app.playback?.settle()

    let model = WindowModel()
    var reads: [WindowModel.SelectionReader: Int] = [:]
    var shown: StoreEpisodeRows.Selection?
    model.selectionReaderEvaluated = { reader, stored in
        reads[reader, default: 0] += 1
        if reader == .commands { shown = stored }
    }
    defer { model.selectionReaderEvaluated = nil }
    let host = NSWindow(contentViewController: NSHostingController(
        rootView: PodListWindow(app: app, initialDestination: .view("all"), window: model).environment(\.scenePhase, .inactive)))
    host.isReleasedWhenClosed = false
    host.setContentSize(NSSize(width: 1400, height: 900))
    defer { host.close() }
    func settle() async throws {
        for _ in 0..<8 {
            host.contentView?.superview?.layoutSubtreeIfNeeded()
            try await Task.sleep(for: .milliseconds(15))
        }
    }
    func loaded(_ id: String) async throws {
        let reached = try await waitForMainActor(budget: .seconds(20), poll: .milliseconds(5), {
            shown?.ids == [id] && shown?.detail?.episode.id == id && shown?.facts != nil
        }, beforeEachCheck: { host.contentView?.superview?.layoutSubtreeIfNeeded() })
        try #require(reached, "The selection's detail and facts reach the commands")
        try await settle()
    }
    try await settle()
    func descendants(_ view: NSView) -> [NSView] { view.subviews.flatMap { [$0] + descendants($0) } }
    let table = try #require(descendants(host.contentView!).compactMap { $0 as? NSTableView }.first { $0.numberOfRows == 12 })
    table.selectRowIndexes([0], byExtendingSelection: false)
    try await loaded("e0")
    try #require(reads[.inspectorContent, default: 0] > 0, "The Inspector is open")

    reads.removeAll()
    table.selectRowIndexes([1], byExtendingSelection: false)
    try await loaded("e1")
    #expect(reads[.inspectorPane, default: 0] == 0)
    #expect(reads[.inspectorToggle, default: 0] == 0)
    #expect(reads[.inspectorFocus, default: 0] == 0)
    // Before pod-ncf.10 the summary, detail and facts reads each published, so these ran three times.
    #expect(reads[.inspectorContent, default: 0] <= 2)
    #expect(reads[.toolbar, default: 0] <= 2)
    #expect(reads[.commands, default: 0] <= 2)
    #expect(!host.isVisible)
    await app.shutdownPlayback()
}

/// Returning to a View restores its selection before the stored list is bound to it again. The Inspector,
/// toolbar and commands must still pick up the selection once the list binds and publishes it.
@MainActor @Test func returningToAViewShowsItsRestoredSelectionInTheInspectorAndCommands() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    var state = State.initial()
    state.views = [.init(id: "all", name: "All Episodes", filter: .init(), sort: .publishedDesc, limit: nil),
                   .init(id: "short", name: "Short", filter: .init(maxDuration: 300), sort: .publishedDesc, limit: nil)]
    try await db.saveState(state)
    let podcast = Subscription(id: "s", feedUrl: "https://example.com/s", title: "Science", author: "Author",
                               description: "", artwork: nil, subscribedAt: 1, unsubscribedAt: nil,
                               playedThreshold: 20, playbackSettings: .init(speed: 1))
    let episodes = (0..<12).map { (index: Int) -> Episode in
        Episode(id: "e\(index)", subscriptionId: "s", guid: "guid-\(index)", title: "Episode \(index)",
                description: "<p>Notes for Episode \(index)</p>", published: 100_000 - Int64(index) * 1_000, duration: 600,
                audioUrl: "https://example.com/e\(index).mp3", artwork: nil, chapters: [], audioUpdatedAt: 1)
    }
    try await db.upsertLibrary(subscriptions: [podcast], episodes: episodes)
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db })
    await app.startStandalone()
    await app.playback?.settle()

    let model = WindowModel()
    var reads: [WindowModel.SelectionReader: Int] = [:]
    var commands: [String] = []
    var inspector: [String] = []
    model.selectionReaderEvaluated = { reader, stored in
        reads[reader, default: 0] += 1
        if reader == .commands { commands = stored?.ids ?? [] }
        if reader == .inspectorContent { inspector = stored?.ids ?? [] }
    }
    defer { model.selectionReaderEvaluated = nil }
    let host = NSWindow(contentViewController: NSHostingController(
        rootView: PodListWindow(app: app, initialDestination: .view("all"), window: model).environment(\.scenePhase, .inactive)))
    host.isReleasedWhenClosed = false
    host.setContentSize(NSSize(width: 1400, height: 900))
    defer { host.close() }
    func settle() async throws {
        for _ in 0..<8 {
            host.contentView?.superview?.layoutSubtreeIfNeeded()
            try await Task.sleep(for: .milliseconds(15))
        }
    }
    func descendants(_ view: NSView) -> [NSView] { view.subviews.flatMap { [$0] + descendants($0) } }
    func allEpisodes() -> NSTableView? {
        descendants(host.contentView!).compactMap { $0 as? NSTableView }.first { $0.numberOfRows == 12 }
    }
    func until(_ condition: () -> Bool) async throws -> Bool {
        try await waitForMainActor(budget: .seconds(10), poll: .milliseconds(5), condition,
                                   beforeEachCheck: { host.contentView?.superview?.layoutSubtreeIfNeeded() })
    }
    try await settle()
    let table = try #require(allEpisodes())
    table.selectRowIndexes([1], byExtendingSelection: false)
    try #require(try await until { commands == ["e1"] && inspector == ["e1"] }, "The first selection reaches its readers")

    model.navigate(to: .view("short"))
    try #require(try await until { allEpisodes() == nil && commands.isEmpty }, "The other View is shown")
    try await settle()
    reads.removeAll()

    model.navigate(to: .view("all"))
    try #require(try await until { allEpisodes()?.selectedRowIndexes == [1] }, "All Episodes restores its selected row")
    let shown = try await until { commands == ["e1"] && inspector == ["e1"] }
    #expect(shown, "Inspector \(inspector), commands \(commands)")
    #expect(reads[.inspectorPane, default: 0] > 0, "The Inspector pane re-runs for the restored selection")
    #expect(!host.isVisible)
    await app.shutdownPlayback()
}
#endif
