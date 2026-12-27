#if os(macOS)
import SwiftUI
import AppKit

/// The visible surface publishes its existing handlers and validation. Menu
/// placement follows the object or task, independently of the publishing surface.
enum MenuAction: String, CaseIterable {
    case done = "Done", close = "Close", cancel = "Cancel", save = "Save", cancelRename = "Cancel Rename"
    case createPlaylist = "Create Playlist", createView = "Create View"
    case playNow = "Play Now", playNext = "Play Next", playLast = "Play Last"
    case go = "Go", deletePermanently = "Delete Permanently"
    case rewind = "Rewind", bringOver = "Bring Over", notNow = "Not Now"
    case refresh = "Refresh All Feeds", retryFeedRefresh = "Retry Feed Refresh"
    case showImport = "Show Import Results", retryImport = "Retry Failed Imports"
    case importSelection = "Import", chooseFile = "Choose a File…", cancelImport = "Cancel Import"
    case connect = "Check and Connect", standalone = "Start on This Mac", disconnect = "Disconnect"
    case syncNow = "Sync Now"
    case openWithoutLatestChanges = "Open Without Latest Changes…"
    case devices = "Devices…", showKeptFiles = "Show Kept Files in Finder"
    case openShortcuts = "Open Shortcuts", linkCommand = "Link podlist Command"
    case offerBringOver = "Bring Library from This Mac…", retryBringOver = "Retry Bring Over"
    case showRestoredEntries = "Show Restored Entries", showAddedEntries = "Show Added Entries"
    case clearSearch = "Clear Search", backToLibrary = "Back to Library", dismissTutorial = "Hide Getting Started"
    case createViewFromSearch = "Create View from Search…", openCreatedView = "Open Created View", searchPodcasts = "Search Podcasts"
    case retry = "Retry Failed Operation", copyConfiguration = "Copy Configuration", retryAutomation = "Retry MCP Server"
    case backToNowPlaying = "Back to Now Playing", retryPlayback = "Retry Playback"
    case retrySelectedEpisodeDrop = "Retry Selected Episode Drop"
    case retryAllEpisodeDrops = "Retry All Failed Episode Drops"
    case removeEpisodeDrop = "Remove Failed Episode Drops"

    var menu: MenuActionMenu? {
        switch self {
        case .showImport, .cancelImport, .retryImport: .file
        case .showRestoredEntries, .showAddedEntries: .editHistory
        case .clearSearch, .retry: .edit
        case .retrySelectedEpisodeDrop, .retryAllEpisodeDrops, .removeEpisodeDrop: .episode
        case .refresh, .retryFeedRefresh, .backToLibrary, .searchPodcasts: .podcast
        case .createViewFromSearch, .openCreatedView: .views
        case .connect, .standalone, .disconnect, .syncNow, .openWithoutLatestChanges, .devices, .showKeptFiles, .offerBringOver, .retryBringOver: .connection
        case .backToNowPlaying, .retryPlayback: .controls
        case .copyConfiguration, .retryAutomation, .openShortcuts, .linkCommand: .automation
        // Dialog submission stays on its own surface; recovery is indexed separately.
        case .done, .close, .cancel, .save, .cancelRename, .createPlaylist, .createView,
             .playNow, .playNext, .playLast, .go, .deletePermanently,
             .rewind, .bringOver, .notNow, .importSelection, .chooseFile,
             .dismissTutorial: nil
        }
    }

    var shortcut: KeyboardShortcut? {
        switch self {
        case .refresh: PodListShortcut.refreshAllFeeds.shortcut
        case .backToLibrary: KeyboardShortcut("[", modifiers: .command)
        default: nil
        }
    }
}

enum MenuActionMenu: CaseIterable {
    case file, editHistory, edit, podcast, views, episode, connection, controls, automation
    private static let itemsByMenu = Dictionary(uniqueKeysWithValues: allCases.map { menu in
        (menu, MenuAction.allCases.filter { $0.menu == menu })
    })
    var items: [MenuAction] { Self.itemsByMenu[self] ?? [] }
}
struct MenuActionContext: Equatable {
    final class Source {
        let perform: (MenuAction) -> Void
        init(_ perform: @escaping (MenuAction) -> Void) { self.perform = perform }
    }

    private let source: Source?
    let enabledActions: Set<MenuAction>
    let retryTitle: String

    init(actions: [MenuAction: () -> Void] = [:], retryTitle: String = "Retry Failed Operation") {
        self.init(enabledActions: Set(actions.keys), source: Source { actions[$0]?() }, retryTitle: retryTitle)
    }

    init(enabledActions: Set<MenuAction>, source: Source, retryTitle: String = "Retry Failed Operation") {
        self.source = enabledActions.isEmpty ? nil : source
        self.enabledActions = enabledActions
        self.retryTitle = retryTitle
    }

    var actions: [MenuAction: () -> Void] {
        Dictionary(uniqueKeysWithValues: enabledActions.compactMap { action in
            self[action].map { (action, $0) }
        })
    }

    subscript(_ action: MenuAction) -> (() -> Void)? {
        guard enabledActions.contains(action), let source else { return nil }
        return { source.perform(action) }
    }

    static func == (lhs: Self, rhs: Self) -> Bool {
        lhs.enabledActions == rhs.enabledActions && lhs.retryTitle == rhs.retryTitle && lhs.source === rhs.source
    }
}

extension WindowModel {
    func followUpActions(in library: LibraryModel, currentLibrary: @escaping () -> LibraryModel?) -> MenuActionContext {
        var actions: [MenuAction: () -> Void] = [:]
        if canShowRestoredEntries(in: library) {
            actions[.showRestoredEntries] = { if let current = currentLibrary() { self.showRestoredEntries(in: current) } }
        }
        if canShowAddedEntries(in: library) {
            actions[.showAddedEntries] = { if let current = currentLibrary() { self.showAddedEntries(in: current) } }
        }
        if createdView(in: library) != nil {
            actions[.openCreatedView] = { if let current = currentLibrary() { self.openCreatedView(in: current) } }
        }
        return MenuActionContext(actions: actions)
    }
}
private struct PanelActionsKey: FocusedValueKey { typealias Value = MenuActionContext }
private struct WindowActionsKey: FocusedValueKey { typealias Value = MenuActionContext }
private struct ImportActionsKey: FocusedValueKey { typealias Value = MenuActionContext }
private struct DiscoveryActionsKey: FocusedValueKey { typealias Value = MenuActionContext }
private struct SearchViewActionsKey: FocusedValueKey { typealias Value = MenuActionContext }
private struct RecoveryActionsKey: FocusedValueKey { typealias Value = MenuActionContext }
private struct SettingsActionsKey: FocusedValueKey { typealias Value = MenuActionContext }
private struct TutorialActionsKey: FocusedValueKey { typealias Value = MenuActionContext }
private struct PlayerActionsKey: FocusedValueKey { typealias Value = MenuActionContext }
private struct SelectedDropRetryKey: FocusedValueKey { typealias Value = () -> Void }
private struct DailyTableKey: FocusedValueKey { typealias Value = Binding<Bool> }
extension FocusedValues {
    var podListPanelActions: MenuActionContext? { get { self[PanelActionsKey.self] } set { self[PanelActionsKey.self] = newValue } }
    var podListWindowActions: MenuActionContext? { get { self[WindowActionsKey.self] } set { self[WindowActionsKey.self] = newValue } }
    var podListImportActions: MenuActionContext? { get { self[ImportActionsKey.self] } set { self[ImportActionsKey.self] = newValue } }
    var podListDiscoveryActions: MenuActionContext? { get { self[DiscoveryActionsKey.self] } set { self[DiscoveryActionsKey.self] = newValue } }
    var podListSearchViewActions: MenuActionContext? { get { self[SearchViewActionsKey.self] } set { self[SearchViewActionsKey.self] = newValue } }
    var podListRecoveryActions: MenuActionContext? { get { self[RecoveryActionsKey.self] } set { self[RecoveryActionsKey.self] = newValue } }
    var podListSettingsActions: MenuActionContext? { get { self[SettingsActionsKey.self] } set { self[SettingsActionsKey.self] = newValue } }
    var podListTutorialActions: MenuActionContext? { get { self[TutorialActionsKey.self] } set { self[TutorialActionsKey.self] = newValue } }
    var podListPlayerActions: MenuActionContext? { get { self[PlayerActionsKey.self] } set { self[PlayerActionsKey.self] = newValue } }
    var podListSelectedDropRetry: (() -> Void)? { get { self[SelectedDropRetryKey.self] } set { self[SelectedDropRetryKey.self] = newValue } }
    var podListDailyTable: Binding<Bool>? { get { self[DailyTableKey.self] } set { self[DailyTableKey.self] = newValue } }
}

/// The registry is also used in menus that already own the corresponding domain.
struct MenuActionItems: SwiftUI.View {
    let menu: MenuActionMenu
    var app: ApplicationModel? = nil
    @FocusedValue(\.podListWindowActions) private var window
    @FocusedValue(\.podListImportActions) private var imports
    @FocusedValue(\.podListDiscoveryActions) private var discovery
    @FocusedValue(\.podListSearchViewActions) private var searchView
    @FocusedValue(\.podListSettingsActions) private var settings
    @FocusedValue(\.podListPlayerActions) private var player
    @FocusedValue(\.podListRecoveryActions) private var recovery
    @FocusedValue(\.podListSelectedDropRetry) private var selectedDropRetry
    @FocusedValue(\.podListNowPlayingPresentation) private var nowPlayingPresentation
    var body: some SwiftUI.View {
        let items = menu.items
        let persistent = items.contains(where: PersistentMenuActions.owns) ? app.map(PersistentMenuActions.context) : nil
        ForEach(items, id: \.self) { item in
            Button(item == .retry ? retryTitle : item.rawValue) { action(item)?() }
                .keyboardShortcut(item.shortcut)
                .disabled(!isEnabled(item, persistent: persistent))
        }
    }
    private func isEnabled(_ item: MenuAction, persistent: MenuActionContext?) -> Bool {
        if item == .retrySelectedEpisodeDrop { return nowPlayingPresentation?.isOpen != true && selectedDropRetry != nil }
        if let persistent, PersistentMenuActions.owns(item) { return persistent.enabledActions.contains(item) }
        return [recovery, discovery, searchView, imports, settings, player, window]
            .contains { $0?.enabledActions.contains(item) == true }
    }
    private var retryTitle: String {
        [recovery, discovery, searchView, imports, settings, player, window]
            .compactMap { $0 }.first { $0[.retry] != nil }?.retryTitle ?? MenuAction.retry.rawValue
    }
    private func action(_ item: MenuAction) -> (() -> Void)? {
        if item == .retrySelectedEpisodeDrop { return nowPlayingPresentation?.isOpen == true ? nil : selectedDropRetry }
        if let app, PersistentMenuActions.owns(item) { return PersistentMenuActions.context(app)[item] }
        return recovery?[item] ?? discovery?[item] ?? searchView?[item] ?? imports?[item] ?? settings?[item] ?? player?[item] ?? window?[item]
    }
}

@MainActor enum SettingsLinks {
    static func reveal(_ files: [URL]) {
        guard !files.isEmpty else { return }
        NSWorkspace.shared.activateFileViewerSelecting(files)
    }

    static func openDevices(_ app: ApplicationModel) {
        Task { if let url = await app.deviceManagementURL() { NSWorkspace.shared.open(url) } }
    }

    static func openShortcuts() {
        if let url = URL(string: "shortcuts://") { NSWorkspace.shared.open(url) }
    }
}

/// These operations outlive their presenting sheet and use application state,
/// so moving focus to Settings or closing the progress sheet does not hide them.
@MainActor enum PersistentMenuActions {
    static func owns(_ action: MenuAction) -> Bool {
        [.refresh, .retryFeedRefresh, .showImport, .cancelImport, .retryImport, .retryBringOver,
         .devices, .syncNow, .showKeptFiles, .openShortcuts, .retryPlayback, .retryAllEpisodeDrops, .removeEpisodeDrop, .copyConfiguration, .retryAutomation].contains(action)
    }
    static func episodeDrops(_ editor: LibraryEditingModel) -> MenuActionContext {
        guard editor.episodeDrop == nil, !editor.busy, !editor.edits.busy else { return MenuActionContext() }
        var actions: [MenuAction: () -> Void] = [:]
        if let failure = editor.failedEpisodeDrop {
            actions[.retryAllEpisodeDrops] = {
                editor.edits.announcements.error(nil)
                Task { await failure.retry() }
            }
        }
        if !EpisodeDrop.failedIDs(editor: editor).isEmpty {
            actions[.removeEpisodeDrop] = {
                for id in EpisodeDrop.failedIDs(editor: editor) { EpisodeDrop.remove(id, editor: editor) }
            }
        }
        return MenuActionContext(actions: actions)
    }

    static func imports(_ editor: LibraryEditingModel) -> MenuActionContext {
        var actions: [MenuAction: () -> Void] = [:]
        if editor.busy || editor.importReady || !editor.importFeeds.isEmpty || !editor.importFailed.isEmpty {
            actions[.showImport] = { editor.importPresented = true }
        }
        if editor.busy && !editor.importCancellationRequested { actions[.cancelImport] = { editor.cancelImport() } }
        if !editor.busy && !editor.importFailed.isEmpty { actions[.retryImport] = { Task { await editor.retryImport() } } }
        return MenuActionContext(actions: actions)
    }
    static func context(_ app: ApplicationModel) -> MenuActionContext {
        var actions = app.libraryEditing.map(imports)?.actions ?? [:]
        if let editor = app.libraryEditing { actions.merge(episodeDrops(editor).actions) { _, new in new } }
        if !app.keptLibraryFiles.isEmpty {
            actions[.showKeptFiles] = { SettingsLinks.reveal(app.keptLibraryFiles) }
        }
        actions[.openShortcuts] = SettingsLinks.openShortcuts
        if app.origin != nil, app.library != nil, !app.connecting, !app.syncing, app.refreshingFeeds == nil {
            actions[.syncNow] = { Task { await app.sync(forceRefresh: true) } }
        }
        if app.origin != nil { actions[.devices] = { SettingsLinks.openDevices(app) } }
        actions[.refresh] = app.feedRefreshAction(.all)
        actions[.retryFeedRefresh] = app.feedRefreshIssue.flatMap { app.feedRefreshAction($0.target) }
        if app.origin != nil && app.bringOverJob?.complete == false && !app.syncing && app.refreshingFeeds == nil {
            actions[.retryBringOver] = { Task { await app.sync(forceRefresh: true) } }
        }
        if let player = app.playback, player.error != nil { actions[.retryPlayback] = { player.play() } }
        let automation = app.automation
        if automation.isEnabled {
            actions[.copyConfiguration] = {
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString(automation.clientConfiguration, forType: .string)
            }
        }
        if automation.error != nil || automation.cliError != nil {
            actions[.retryAutomation] = { automation.retry() }
        }
        return MenuActionContext(actions: actions)
    }
}

public struct AdditionalMenuCommands: Commands {
    @Bindable var app: ApplicationModel
    @FocusedValue(\.podListDailyTable) private var dailyTable
    @FocusedValue(\.podListPodcast) private var podcast
    @Environment(\.openWindow) private var openWindow
    public init(app: ApplicationModel) { self.app = app }
    public var body: some Commands {
        // The Settings scene's own Settings… item follows anything placed in .appSettings
        // (and survives replacing it), so configuration submenus go after it, before Services.
        CommandGroup(before: .systemServices) {
            Menu("Connection") { MenuActionItems(menu: .connection, app: app) }
            Menu("Automation") { MenuActionItems(menu: .automation, app: app) }
        }
        CommandGroup(after: .sidebar) {
            Button(podcast?.descriptionExpanded == true ? "Hide Description" : "Show Description") { podcast?.toggleDescription?() }
                .disabled(podcast?.toggleDescription == nil)
            Menu("Listening Stats") {
                Toggle("Show Daily Table", isOn: Binding(get: { dailyTable?.wrappedValue ?? false }, set: { dailyTable?.wrappedValue = $0 }))
            }.disabled(dailyTable == nil)
        }
        // Window › Listening Stats comes from its Window scene; a custom item here listed it
        // twice (WMENU-03).
    }
}
#endif
