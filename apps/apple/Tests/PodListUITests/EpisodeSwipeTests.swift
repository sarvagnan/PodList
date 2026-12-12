#if os(macOS)
import AppKit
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
