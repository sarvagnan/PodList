#if os(macOS)
import AppKit
import SwiftUI
import Testing
import UniformTypeIdentifiers
@testable import PodListUI

@MainActor @Test func episodeMenuTargetsOnlyTheCurrentActiveSubscription() async throws {
    let library = try await fixtureModel()
    let metadata = EpisodeCommandMetadata(id: "a", shareURL: nil, subscriptionID: "s")
    #expect(EpisodeMenuTarget(ids: ["a"], metadata: metadata).podcastDestination(in: library) == "s")
    #expect(EpisodeMenuTarget(ids: ["b"], metadata: metadata).podcastDestination(in: library) == nil)
    #expect(EpisodeMenuTarget(ids: ["a", "b"], metadata: metadata).podcastDestination(in: library) == nil)
    let orphan = EpisodeCommandMetadata(id: "orphan", shareURL: nil, subscriptionID: "removed")
    #expect(EpisodeMenuTarget(ids: ["orphan"], metadata: orphan).podcastDestination(in: library) == nil)
}

@MainActor @Test func timelineEventsHaveNoEpisodeInspector() {
    let window = WindowModel()
    window.navigate(to: .playlist("playlist"))
    #expect(window.supportsEpisodeInspector)
    window.showPlaylistTab(.timeline)
    #expect(!window.supportsEpisodeInspector)
    window.showPlaylistTab(.history)
    #expect(window.supportsEpisodeInspector)
}

@MainActor @Test func storedEpisodeDragPrefersTheEpisodeOverItsFallbacks() {
    let source = StoredEpisodeDrag(rowID: 1, id: "episode", summary: nil, lookup: nil)
    let item = EpisodePasteboardProvider.drag(source)
    #expect(item.types == [.init(UTType.podListEpisode.identifier), .URL, .string])
}

@MainActor @Test func addToPlaylistHasItsOwnSymbol() {
    #expect(NSImage(systemSymbolName: EpisodeSwipeLabel.add.symbol, accessibilityDescription: nil) != nil)
}

@Test func librarySearchFitsBesideTheInspectorAndPlaylistPicker() {
    let view = LibraryToolbarLayout(width: 760, sidebar: 225, playlist: false, podcast: false)
    #expect((90...95).contains(view.searchWidth))
    let collapsed = LibraryToolbarLayout(width: 760, sidebar: nil, playlist: false, podcast: false)
    #expect((200...232).contains(collapsed.searchWidth))
    let tiled = LibraryToolbarLayout(width: 960, sidebar: 225, playlist: true, podcast: false)
    #expect(tiled.sectionsBelowToolbar)
    #expect(tiled.searchWidth == 260)
    let playlist = LibraryToolbarLayout(width: 1180, sidebar: 225, playlist: true, podcast: false)
    #expect(!playlist.sectionsBelowToolbar)
    #expect((200...245).contains(playlist.searchWidth))
    let full = LibraryToolbarLayout(width: 1440, sidebar: 320, playlist: true, podcast: false)
    #expect(full.searchWidth == 260)
}

@Test
@MainActor
func episodeSelectionKeepsAllowedRowsAndIgnoresOutgoingListEvents() {
    let window = WindowModel()
    window.navigate(to: .view("all"))
    let selection = window.episodeSelection(episodeIDs: ["one", "two"], otherIDs: ["failed"])
    selection.wrappedValue = ["failed", "outside"]
    #expect(window.selection == ["failed"])
    selection.wrappedValue = ["one"]
    #expect(window.selection == ["one"])

    window.navigate(to: .playlist("default"))
    selection.wrappedValue = ["two"] // An outgoing native list can still send events.
    #expect(window.selection.isEmpty)
    window.navigate(to: .view("all"))
    #expect(window.selection == ["one"])

    window.restore(WindowContext(destination: .search, selection: ["two"]))
    #expect(window.selection == ["two"])
}

@Test @MainActor func returningToAnEpisodeListRestoresSelectionWithoutOpeningInspector() {
    let window = WindowModel()
    window.navigate(to: .view("all"))
    let empty = window.inspectorSelection
    window.selection = ["one"]
    #expect(window.inspectorSelection.opensInspector(after: empty))

    window.navigate(to: .subscriptions)
    let subscriptions = window.inspectorSelection
    window.navigate(to: .view("all"))
    let restored = window.inspectorSelection
    #expect(window.selection == ["one"])
    #expect(!restored.opensInspector(after: subscriptions))

    window.selection = ["two"]
    let moved = window.inspectorSelection
    #expect(moved.opensInspector(after: restored))
    window.selection = []
    #expect(!window.inspectorSelection.opensInspector(after: moved))
}

@Test(arguments: [true, false])
@MainActor
func inspectorChoiceSurvivesNavigationThroughAllViews(initiallyVisible: Bool) {
    let window = WindowModel()
    var visible = initiallyVisible
    let preference = Binding(get: { visible }, set: { visible = $0 })
    window.navigate(to: .view("starred"))
    let starred = window.inspectorPresentation(preference)
    #expect(starred.wrappedValue == initiallyVisible)

    window.navigate(to: .views)
    let allViews = window.inspectorPresentation(preference)
    #expect(!allViews.wrappedValue)
    // SwiftUI can write back the dismissal while removing the pane from All Views.
    starred.wrappedValue = false
    allViews.wrappedValue = false
    #expect(visible == initiallyVisible)

    window.navigate(to: .playlist("default"))
    let playlist = window.inspectorPresentation(preference)
    allViews.wrappedValue = false // A delayed dismissal can arrive after navigation.
    starred.wrappedValue = false
    #expect(playlist.wrappedValue == initiallyVisible)
    playlist.wrappedValue = !initiallyVisible
    #expect(visible != initiallyVisible)
}
#endif
