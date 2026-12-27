#if os(macOS)
import AppKit
import Foundation
import class SwiftUI.NSHostingController
import Testing
import PodListData
import PodListDomain
@testable import PodListUI

@Test func nowPlayingSwipeKeepsMomentumOutOfTheLibrary() {
    var policy = NowPlayingScrollGesturePolicy()
    #expect(policy.handle(deltaX: 0, deltaY: 40, isDirectionInvertedFromDevice: true,
                          hasPreciseDeltas: true, isMomentum: false, isGestureStart: true,
                          isGestureEnd: false, isOpen: true, canCloseFromLocation: true) == .close)
    #expect(policy.consumesTail(phase: .changed, momentum: [], precise: true) == true)
    #expect(policy.consumesTail(phase: .ended, momentum: [], precise: true) == true)
    #expect(policy.consumesTail(phase: [], momentum: .began, precise: true) == true)
    #expect(policy.consumesTail(phase: [], momentum: .ended, precise: true) == true)
    #expect(policy.consumesTail(phase: .began, momentum: [], precise: true) == false)
    #expect(policy.consumesTail(phase: .changed, momentum: [], precise: true) == false)
}

#if DEBUG
@MainActor @Test func nowPlayingFloatingFrameSurvivesReversalAndNarrowWindows() async throws {
    let db = try LocalDatabase(path: ":memory:")
    var state = State.initial()
    state.playlists[0].entries = [Entry(episodeId: "a", position: 0, positionAt: 0)]
    state.playlists[0].cursor = "a"
    try await db.saveState(state)
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [episode(duration: 100)])
    let player = PlaybackController(database: db, origin: URL(string: "https://example.com")!,
                                    audio: FakeAudio(), clock: FakePlayerClock().clock, systemIntegration: false)
    player.refresh()
    await player.settle()
    let library = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "this")
    let presentation = WindowModel().nowPlaying
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false)
    var insets: [CGFloat] = []
    let surface = NowPlayingSurface(presentation: presentation, controller: player, library: library,
                                    app: app, playlistPresentation: PlaylistPresentation(), openPlaylist: {},
                                    barHeightChanged: { insets.append($0) })
        .environment(\.nowPlayingLayoutProbes, true)
    let host = NSHostingController(rootView: surface)
    let window = NSWindow(contentViewController: host)
    window.isReleasedWhenClosed = false
    HiddenTestWindows.orderIn(window)
    defer { HiddenTestWindows.close(window) }
    func marker(_ id: String, in view: NSView) -> NSView? {
        if view is NowPlayingLayoutProbe.Marker, view.accessibilityIdentifier() == id { return view }
        for child in view.subviews {
            if let match = marker(id, in: child) { return match }
        }
        return nil
    }
    func frame(_ name: String) -> NSRect? {
        host.view.layoutSubtreeIfNeeded()
        guard let view = marker("nowPlaying.layout." + name, in: host.view) else { return nil }
        return view.convert(view.bounds, to: nil)
    }
    // Under the whole suite the main actor can be busy well past a nominal
    // animation duration. Observe the actual NSView geometry, not a fixed delay.
    func settled(_ predicate: () -> Bool) async throws {
        let reached = try await waitForMainActor(budget: .seconds(3), poll: .milliseconds(20), predicate)
        try #require(reached)
    }
    for width in [640, 760, 772, 960, 1180, 1200] {
        window.setContentSize(NSSize(width: width, height: 640))
        try await settled { frame("bar")?.width == CGFloat(width - 28) && frame("bar")?.minY == 12 }
        let closed = try #require(frame("bar"))
        #expect(abs(closed.minY - 12) < 1)
        insets.removeAll()
        presentation.open()
        try await settled { frame("sections")?.minY == closed.minY && frame("bar")?.maxY == 632 }
        let opened = try #require(frame("bar"))
        let sections = try #require(frame("sections"))
        let close = try #require(frame("close"))
        let queue = try #require(frame("queue"))
        #expect(!close.intersects(queue))
        #expect(opened.size == closed.size)
        #expect(abs(sections.minY - closed.minY) < 1)
        #expect(abs(sections.maxY - opened.minY) < 1)
        presentation.close()
        try await Task.sleep(for: .milliseconds(50))
        presentation.open()
        try await settled { frame("bar") == opened && frame("sections") == sections }
        #expect(frame("bar") == opened)
        #expect(frame("sections") == sections)
        presentation.close()
        try await settled { frame("bar") == closed && frame("sections") == nil }
        #expect(frame("bar") == closed)
        #expect(frame("sections") == nil)
        #expect(insets.isEmpty)
    }
}
#endif

@MainActor @Test func nowPlayingPresentationBelongsToItsLibraryWindow() {
    let first = WindowModel(), second = WindowModel()
    first.nowPlaying.open(.details)
    #expect(first.nowPlaying.isOpen && first.nowPlaying.tab == .details)
    #expect(!second.nowPlaying.isOpen && second.nowPlaying.tab == .chapters)
    second.nowPlaying.toggle()
    first.nowPlaying.open(.chapters)
    #expect(first.nowPlaying.isOpen && first.nowPlaying.tab == .chapters)
    first.nowPlaying.toggle()
    #expect(!first.nowPlaying.isOpen && second.nowPlaying.isOpen)
}

@MainActor @Test func switchPlaylistCommandTargetsOnlyItsLibraryAndRestoresFocus() {
    let first = WindowModel().nowPlaying, second = WindowModel().nowPlaying
    first.showPlaylistChooser()
    #expect(first.isOpen && first.choosingPlaylist)
    #expect(first.focusRequest?.target == .upNext)
    #expect(!second.isOpen && !second.choosingPlaylist)
    first.close()
    #expect(!first.choosingPlaylist && first.focusRequest?.target == .queue)

    first.open(.details)
    #expect(!first.choosingPlaylist)
    first.showPlaylistChooser()
    #expect(first.choosingPlaylist && first.tab == .details)
    first.close()
    #expect(first.focusRequest?.target == .artwork)
}

@MainActor @Test func escapeClosesOnlyTheOpenNowPlayingSheetInTheKeyLibrary() {
    let first = WindowModel().nowPlaying, second = WindowModel().nowPlaying
    first.open(); second.open()
    #expect(!first.escape(inKeyWindow: false, hasAttachedSheet: false))
    #expect(!first.escape(inKeyWindow: true, hasAttachedSheet: true))
    #expect(first.isOpen)
    #expect(first.escape(inKeyWindow: true, hasAttachedSheet: false))
    #expect(!first.isOpen && second.isOpen)
    #expect(!first.escape(inKeyWindow: true, hasAttachedSheet: false))
}

@MainActor @Test func nowPlayingAddRetainsTheDetailsTabAndPresentation() {
    let window = WindowModel(), presentation = PlaylistPresentation()
    window.nowPlaying.open(.details)
    presentation.present(.add(["episode"], true), from: nil)
    guard case let .add(ids, preferNew) = presentation.sheet else {
        Issue.record("The chooser must be presented by the Library window")
        return
    }
    #expect(ids == ["episode"] && preferNew)
    #expect(window.nowPlaying.isOpen && window.nowPlaying.tab == .details)
}

@MainActor @Test func episodeCommandsUseTheSelectedUpcomingEntryInsteadOfTheCoveredSelection() async throws {
    let db = try await fixtureDatabase()
    var state = State.initial()
    state.playlists[0].entries = ["a", "b", "c"].map { Entry(episodeId: $0, position: 0, positionAt: 0) }
    state.playlists[0].cursor = "a"
    try await db.saveState(state)
    let drafts = PlaylistDrafts(scope: UUID().uuidString, defaults: UserDefaults(suiteName: UUID().uuidString)!)
    let editor = PlaylistEditingModel(database: db, drafts: drafts)
    let window = WindowModel()
    window.selection = ["a"]
    window.nowPlaying.open()
    var coveredActionCount = 0
    let queue = NowPlayingQueueCommand(playlistID: defaultPlaylistId, episodeID: "b", canMoveUp: false, canMoveDown: true,
                                       loaded: .init(playlistID: defaultPlaylistId, episodeID: "a"), origin: nil)
    let open = NowPlayingQueueCommandScope(isOpen: window.nowPlaying.isOpen, librarySelection: { coveredActionCount += 1 },
                                          queueSelection: queue)
    #expect(open.visibleLibrarySelection == nil)
    let command = try #require(open.visibleQueueSelection)
    await command.play(editor)?.value
    #expect(try await db.loadState().playlists[0].cursor == "b")
    await command.remove(editor)?.value
    #expect(try await db.loadState().playlists[0].entries.map(\.episodeId) == ["a", "c"])
    #expect(window.selection == ["a"] && coveredActionCount == 0)
    let unselected = NowPlayingQueueCommandScope(isOpen: true, librarySelection: { coveredActionCount += 1 }, queueSelection: nil)
    #expect(unselected.visibleLibrarySelection == nil && unselected.visibleQueueSelection == nil)
}

@MainActor @Test func reviewUpcomingEpisodeMenuUsesItsOwnShareURLAndChapters() async throws {
    let library = try await fixtureModel()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false)
    let presentation = PlaylistPresentation()
    func metadata(_ id: String, start: Double) -> EpisodeCommandMetadata {
        .init(id: id, shareURL: URL(string: "https://example.test/\(id)"),
              chapters: ChapterRow.rows([.init(start: start, title: "Chapter \(id)", artwork: nil, url: nil)]))
    }
    let playing = NowPlayingEpisodeContext(id: "a", library: library, presentation: presentation, metadata: metadata("a", start: 10))
    let queue = NowPlayingQueueCommand(playlistID: defaultPlaylistId, episodeID: "b", canMoveUp: false,
        canMoveDown: false, loaded: nil, origin: nil, metadata: metadata("b", start: 20))
    let scope = NowPlayingQueueCommandScope(isOpen: true, librarySelection: nil, queueSelection: queue)
    let target = scope.episodeTarget(library: nil, playing: playing)
    #expect(target.ids == ["b"])
    #expect(target.metadata?.chapters.first?.chapter.start == 20)
    let items = EpisodeMenuActions(ids: target.ids, library: library, editing: nil, presentation: presentation,
                                   app: app, origin: nil, commandMetadata: target.metadata).items
    #expect(items.contains {
        if case let .share(url) = $0 { return url?.absoluteString == "https://example.test/b" }
        return false
    })
    #expect(items.contains {
        if case let .submenu("Play Chapter", true, chapters) = $0 {
            return chapters.contains { if case .button("Chapter b", _, _, _) = $0 { true } else { false } }
        }
        return false
    })
    let unresolved = NowPlayingQueueCommand(playlistID: defaultPlaylistId, episodeID: "b", canMoveUp: false,
        canMoveDown: false, loaded: nil, origin: nil)
    let loading = NowPlayingQueueCommandScope(isOpen: true, librarySelection: nil, queueSelection: unresolved)
    #expect(loading.episodeTarget(library: nil, playing: playing).metadata == nil)
}

@Test func showNotesActivateFragmentsAndResourcesInsideDetails() throws {
    let base = try #require(URL(string: "https://example.org/episode"))
    let document = PlaybackShowNotes.document("""
        <p><a href="#resources">Skip to resources</a></p>
        <h2 id="resources">Resources</h2><a href="/guide">Guide</a>
        """, duration: 60, base: base)
    let links = document.sections.flatMap { $0.text.runs.compactMap(\.link) }
    try #require(links.count == 2)
    var scrolled = [String](), resources = [URL]()
    #expect(document.activate(links[0], seek: { _ in Issue.record("Expected a document anchor") },
                              scroll: { scrolled.append($0) }, resource: { resources.append($0) }))
    #expect(scrolled == ["resources"] && resources.isEmpty)
    #expect(document.sections.contains { $0.id == "resources" && String($0.text.characters).contains("Resources") })
    #expect(document.activate(links[1], seek: { _ in Issue.record("Expected a linked resource") },
                              scroll: { scrolled.append($0) }, resource: { resources.append($0) }))
    #expect(resources.map(\.absoluteString) == ["https://example.org/guide"])
}

@MainActor @Test func discoveryOpensPodcastInLastLibraryOrQueuesItForReopenedLibrary() {
    let navigation = LibraryNavigation()
    let window = WindowModel(), presentation = PlaylistPresentation()
    var opened: [String] = []
    #expect(!navigation.perform(.podcast("https://example.com/feed")))
    navigation.attach(window: window, activate: { true }, openPodcast: { opened.append($0) })
    #expect(opened == ["https://example.com/feed"])
    #expect(navigation.perform(.podcast("https://example.com/another")))
    #expect(opened == ["https://example.com/feed", "https://example.com/another"])
    #expect(presentation.sheet == nil)
}

@MainActor @Test func discoveryDraftRestorationKeepsSearchAndSelectionWhenReopened() async throws {
    let db = try await fixtureDatabase()
    let defaults = UserDefaults(suiteName: UUID().uuidString)!
    let editor = LibraryEditingModel(database: db, source: PodcastLibrary(database: db), scope: "discovery", defaults: defaults)
    editor.setDraft("Podcasts", field: "addPodcasts")
    let state = editor.podcastDiscovery
    state.restoreDraft(from: editor)
    #expect(state.query == "Podcasts")
    state.query = "Current search"; state.searched = true; state.selectedFeed = "https://example.com/feed"
    state.results = try JSONDecoder().decode([DirectoryPodcast].self, from: Data(#"[{"title":"Found","feedUrl":"https://example.com/feed"}]"#.utf8))
    state.restoreDraft(from: editor)
    #expect(state === editor.podcastDiscovery)
    #expect(state.query == "Current search" && state.searched && state.selectedFeed == "https://example.com/feed")
    #expect(state.results.map(\.title) == ["Found"])
    #expect(state.selectedResult?.title == "Found")
    #expect(state.keyboardRows.map(\.title) == ["Found"])
    #expect(state.physicalIDs == ["https://example.com/feed"])
    state.results = []
    #expect(state.selectedResult == nil && state.keyboardRows.isEmpty && state.physicalIDs.isEmpty)
}
#endif
