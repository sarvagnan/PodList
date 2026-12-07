#if os(macOS)
import Testing
import SwiftUI
import PodListData
import PodListDomain
@testable import PodListUI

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

@MainActor @Test func collapsedPlayerEscapeHostPassesThroughSidebarAndEpisodeRowClicks() {
    let root = NSView(frame: NSRect(x: 0, y: 0, width: 760, height: 500))
    let sidebar = NSButton(frame: NSRect(x: 15, y: 390, width: 130, height: 30))
    let row = NSButton(frame: NSRect(x: 200, y: 350, width: 480, height: 30))
    root.addSubview(sidebar)
    root.addSubview(row)
    let escape = NowPlayingEscapeHost.Host(presentation: NowPlayingPresentation())
    escape.frame = root.bounds
    root.addSubview(escape)
    for target in [sidebar, row] {
        let hit = root.hitTest(NSPoint(x: target.frame.midX, y: target.frame.midY))
        #expect(hit === target || hit?.isDescendant(of: target) == true)
    }
}

@MainActor @Test func twoLibraryWindowsRouteFocusToTheSectionAndBackToTheirOwnOpener() {
    let first = WindowModel().nowPlaying, second = WindowModel().nowPlaying
    first.open() // Controls
    #expect(first.focusRequest?.target == .section && second.focusRequest == nil)
    second.open(from: .queue)
    #expect(second.focusRequest?.target == .upNext)
    first.open(.details)
    first.close()
    #expect(first.focusRequest?.target == .artwork && second.isOpen)
    #expect(second.escape(inKeyWindow: true, hasAttachedSheet: false))
    #expect(second.focusRequest?.target == .queue)
    first.open(.chapters, from: .chapter)
    first.close()
    #expect(first.focusRequest?.target == .chapter)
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

// Hold the writer across the first read and commit before any queued subscription.
private extension LocalDatabase {
    func commitAfterHoldingWriter(_ episode: Episode, started: AsyncStream<Void>.Continuation,
                                  release: DispatchSemaphore) throws {
        started.yield()
        started.finish()
        guard release.wait(timeout: .now() + 10) == .success else { throw CocoaError(.userCancelled) }
        try upsertLibrary(subscriptions: [], episodes: [episode])
    }
}

@MainActor @Test func reviewNowPlayingReadsBeforeWriterSubscriptionAndCatchesThePublisherLink() async throws {
    let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: directory) }
    let db = try LocalDatabase(path: directory.appendingPathComponent("library.sqlite").path, standalone: true)
    try await db.saveState(.initial())
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [episode()])
    var updated = episode(title: "Updated Alpha")
    updated.websiteUrl = "https://publisher.test/alpha"
    let (started, signal) = AsyncStream<Void>.makeStream(bufferingPolicy: .bufferingNewest(1))
    let release = DispatchSemaphore(value: 0)
    let writer = Task { try await db.commitAfterHoldingWriter(updated, started: signal, release: release) }
    var released = false
    defer { if !released { release.signal() } }
    for await _ in started { break }

    var details: NowPlayingEpisodeMetadata?
    var queue: EpisodeSummary?
    let detailRead = Task { await observeNowPlayingEpisode("a", in: db) { details = $0 } }
    let queueRead = Task {
        await observeLibraryResults(in: db, affects: { $0.affectsEpisodeMetadata }) { minimum, _ in
            guard let result = try? await db.episodeStore.summaries(ids: ["a"], generation: 0),
                  result.revision >= minimum else { return nil }
            queue = result.value.first
            return (result.revision, nil)
        }
    }
    defer { detailRead.cancel(); queueRead.cancel() }
    let firstDeadline = ContinuousClock.now + .seconds(5)
    while (details == nil || queue == nil) && ContinuousClock.now < firstDeadline {
        try await Task.sleep(for: .milliseconds(5))
    }
    #expect(details?.shareURL?.absoluteString == episode().audioUrl)
    #expect(queue?.title == episode().title)
    release.signal()
    released = true
    try await writer.value
    let secondDeadline = ContinuousClock.now + .seconds(10)
    while (details?.shareURL?.absoluteString != updated.websiteUrl || queue?.title != updated.title) &&
            ContinuousClock.now < secondDeadline {
        try await Task.sleep(for: .milliseconds(5))
    }
    #expect(details?.shareURL?.absoluteString == updated.websiteUrl)
    #expect(details?.detail?.websiteURL == updated.websiteUrl)
    #expect(queue?.title == updated.title)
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

@MainActor @Test func playlistToolbarKeepsOneRowAcrossSectionsAndAppearancesWithoutAScreen() throws {
    // The toolbar uses window width, independently of the detail and Inspector panes.
    for width in [CGFloat(500), 640, 760, 960, 1180] {
        for textScale in [1.0, 2.0] {
            var heights: [Int] = []
            for appearance in [ColorScheme.light, .dark] {
                for section in PlaylistTab.allCases {
                    let renderer = ImageRenderer(content: PlaylistToolbar(selection: .constant(section))
                        .macContentFont(.body)
                        .environment(\.macTextScale, textScale)
                        .environment(\.colorScheme, appearance)
                        .frame(width: width))
                    let image = try #require(renderer.cgImage)
                    #expect(image.width == Int(width))
                    #expect(image.height > 0 && image.height < 80)
                    heights.append(image.height)
                }
            }
            #expect(Set(heights).count == 1)
        }
    }
}
#endif

#if os(macOS)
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
