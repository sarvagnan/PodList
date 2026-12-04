#if os(macOS)
import Testing
import SwiftUI
import PodListData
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
