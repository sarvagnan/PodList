#if os(macOS)
import AppKit
import PodListData
import Testing
@testable import PodListUI

@MainActor
@Test func episodeSwipePreferencesRestoreDeviceChoices() throws {
    let suite = "EpisodeSwipeTests.\(UUID().uuidString)"
    let defaults = try #require(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }

    let preferences = EpisodeSwipePreferences(defaults: defaults)
    #expect(preferences.right == .play)
    #expect(preferences.left == .star)
    preferences.right = .markPlayed
    preferences.left = .none

    let restored = EpisodeSwipePreferences(defaults: try #require(UserDefaults(suiteName: suite)))
    #expect(restored.right == .markPlayed)
    #expect(restored.left == .none)

    for action in EpisodeSwipeAction.allCases {
        restored.left = action
        #expect(EpisodeSwipePreferences(defaults: defaults).left == action)
    }
    defaults.set("future-action", forKey: "PodList.swipeLeft")
    #expect(EpisodeSwipePreferences(defaults: defaults).left == .star)
}

@Test func compactEpisodeActionsUsePhysicalSwipesAndKeepOtherCommandsReachable() {
    let episode = BrowseEpisode(id: "a", title: "Alpha", detail: "", artworkURL: nil,
                                played: true, starred: true, playlistID: "commute")
    let defaults = BrowseEpisodeActions(episode: episode, settings: .init(), layout: .leftToRight,
                                       canEdit: true, canPlay: true, download: .download)
    #expect(defaults.leading?.label == .playFromHere)
    #expect(defaults.trailing?.label == .star(true))
    #expect(defaults.items.map(\.id) == [.play, .star, .markPlayed, .addToPlaylist, .download])

    let custom = BrowseEpisodeActions(episode: episode, settings: .init(right: .markPlayed, left: .none),
                                     layout: .rightToLeft, canEdit: true, canPlay: true, download: .remove)
    #expect(custom.leading == nil)
    #expect(custom.trailing?.label.title == "Mark Unplayed")
    #expect(custom.items.map(\.label.title) == [
        "Play from Here", "Unstar", "Mark Unplayed", "Add to a Playlist…", "Remove Download"
    ])

    let unavailable = BrowseEpisodeActions(episode: episode, settings: .init(right: .download, left: .addToPlaylist),
                                          layout: .leftToRight, canEdit: false, canPlay: false, download: nil)
    #expect(unavailable.items.isEmpty)
    #expect(unavailable.leading == nil)
    #expect(unavailable.trailing == nil)
}

@Test func compactEpisodeDownloadCommandTracksItsPhase() {
    let episode = BrowseEpisode(id: "a", title: "Alpha", detail: "", artworkURL: nil,
                                played: false, starred: false, playlistID: nil)
    let phases: [(DownloadPhase?, String)] = [
        (nil, "Download"), (.queued, "Cancel Download"), (.transferring, "Cancel Download"),
        (.failed, "Retry Download"), (.stored, "Remove Download")
    ]
    for (phase, title) in phases {
        let actions = BrowseEpisodeActions(episode: episode, settings: .init(right: .download, left: .addToPlaylist),
                                          layout: .leftToRight, canEdit: true, canPlay: true, download: .primary(for: phase))
        #expect(actions.leading?.label.title == title)
        #expect(actions.trailing?.label == .add)
        #expect(actions.items.prefix(3).map(\.label.title) == ["Play Now", "Star", "Mark Played"])
    }
}

@MainActor
@Test func episodeSwipeCommandsUseCurrentToggleWordingAndAvailability() async throws {
    let db = try await fixtureDatabase()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db })
    await app.startStandalone()
    let editing = try #require(app.editing)
    let library = try #require(app.library)
    let commands = EpisodeMenuActions(ids: ["a"], library: library, editing: editing, presentation: nil, app: app, origin: nil)

    #expect(commands.swipe(.star)?.label == .init(title: "Star", symbol: "star"))
    #expect(commands.swipe(.markPlayed)?.label == .init(title: "Mark Played", symbol: "checkmark.circle"))
    #expect(commands.swipe(.none) == nil)
    #expect(commands.swipe(.addToPlaylist) == nil)
    #expect(commands.swipe(.download) == nil)

    #expect(await editing.setStar(["a"], starred: true))
    #expect(await editing.markPlayed(["a"], played: true))
    #expect(commands.swipe(.star)?.label == .init(title: "Unstar", symbol: "star.slash"))
    #expect(commands.swipe(.markPlayed)?.label == .init(title: "Mark Unplayed", symbol: "circle"))
}

@MainActor
@Test func nativeEpisodeSwipeResolvesTheSwipedRowAndConfiguredEdge() async throws {
    let library = try await fixtureModel()
    let rows = EpisodeListProjection([library.row("a"), library.row("b")])
    let scroll = NativeEpisodeScrollView(podcast: false)
    let coordinator = NativeEpisodeTable.Coordinator()
    coordinator.attach(to: scroll)
    var configuration = nativeTableFixture(rows, selection: .constant(["a"]))
    var requested: [(String, EpisodeSwipeAction)] = []
    configuration.swipe = { id, action in
        requested.append((id, action))
        if action == .play { return .init(label: .playNow, perform: {}) }
        if action == .star, id == "b" { return .init(label: .star(true), perform: {}) }
        return nil
    }

    coordinator.apply(configuration, to: scroll)
    #expect(coordinator.tableView(scroll.table, rowActionsForRow: 1, edge: .leading).map(\.title) == ["Play Now"])
    #expect(coordinator.tableView(scroll.table, rowActionsForRow: 1, edge: .trailing).map(\.title) == ["Unstar"])
    #expect(coordinator.tableView(scroll.table, rowActionsForRow: 0, edge: .trailing).isEmpty)
    #expect(requested.map(\.0) == ["b", "b", "a"])
    #expect(requested.map(\.1) == [.play, .star, .star])
    #expect(scroll.table.selectedRowIndexes == [0])
    #expect(EpisodeSwipeSettings().action(on: .trailing, layout: .rightToLeft) == .play)

    coordinator.apply(configuration, to: scroll, swipes: .init(right: .none, left: .play))
    #expect(coordinator.tableView(scroll.table, rowActionsForRow: 1, edge: .leading).isEmpty)
    #expect(coordinator.tableView(scroll.table, rowActionsForRow: 1, edge: .trailing).map(\.title) == ["Play Now"])
    #expect(requested.count == 4)

    scroll.table.selectRowIndexes([0, 1], byExtendingSelection: false)
    #expect(coordinator.tableView(scroll.table, rowActionsForRow: 1, edge: .trailing).isEmpty)
    #expect(requested.count == 4)
}
#endif
