#if os(macOS)
import SwiftUI
import PodListDomain

/// Navigation commands name their destination and never imply an object edit.
enum LibraryNavigationCommand: CaseIterable {
    case trash, subscriptions, views
    var title: String {
        switch self {
        case .trash: "Show Trash"
        case .subscriptions: "Show Subscriptions"
        case .views: "Show All Views"
        }
    }
    var destination: Destination {
        switch self {
        case .trash: .trash
        case .subscriptions: .subscriptions
        case .views: .views
        }
    }
}

private struct LibraryActionKey: FocusedValueKey { typealias Value = LibraryWindowActions }
/// One command receiver per connected Library window. The focused values only
/// publish action availability and data, and dispatch through this receiver.
@MainActor
final class LibraryCommandTarget {
    struct Callbacks {
        let add: () -> Void
        let newView: () -> Void
        let editView: () -> Void
        let openInNewWindow: () -> Void
        let renameView: () -> Void
        let deleteView: () -> Void
        let toggleSidebar: () -> Void
        let showInspector: () -> Void
        let performMenuAction: (MenuAction) -> Void
    }

    var callbacks: Callbacks?
    lazy var menuActions = MenuActionContext.Source { [weak self] action in
        self?.callbacks?.performMenuAction(action)
    }
}

@MainActor
public struct LibraryWindowActions: Equatable {
    let target: LibraryCommandTarget
    let window: WindowModel
    let library: LibraryModel
    let presentation: PlaylistPresentation
    let origin: EditOrigin
    let openDestination: Destination?
    public let selectedViewID: String?
    private let canModifyView: Bool
    private let libraryIdentity: LibraryProjectionIdentity

    init(target: LibraryCommandTarget, window: WindowModel, library: LibraryModel, presentation: PlaylistPresentation,
         origin: EditOrigin, openDestination: Destination?, selectedViewID: String?, libraryBusy: Bool?, playlistBusy: Bool?) {
        self.target = target
        self.window = window
        self.library = library
        libraryIdentity = library.snapshotIdentity
        self.presentation = presentation
        self.origin = origin
        self.openDestination = openDestination
        self.selectedViewID = selectedViewID
        canModifyView = selectedViewID != nil && libraryBusy == false && playlistBusy == false
    }

    public var add: () -> Void { { target.callbacks?.add() } }
    public var newView: () -> Void { { target.callbacks?.newView() } }
    public var search: () -> Void { window.openLibrarySearch }
    public var editView: () -> Void { { target.callbacks?.editView() } }
    public var openInNewWindow: (() -> Void)? {
        openDestination.map { _ in { target.callbacks?.openInNewWindow() } }
    }
    public var renameView: (() -> Void)? { canModifyView ? { target.callbacks?.renameView() } : nil }
    public var deleteView: (() -> Void)? { canModifyView ? { target.callbacks?.deleteView() } : nil }

    nonisolated public static func == (lhs: Self, rhs: Self) -> Bool {
        lhs.target === rhs.target && lhs.window === rhs.window && lhs.presentation === rhs.presentation
            && lhs.libraryIdentity == rhs.libraryIdentity && lhs.origin == rhs.origin
            && lhs.openDestination == rhs.openDestination && lhs.selectedViewID == rhs.selectedViewID
            && lhs.canModifyView == rhs.canModifyView
    }
}
public extension FocusedValues {
    var podListLibraryActions: LibraryWindowActions? {
        get { self[LibraryActionKey.self] }
        set { self[LibraryActionKey.self] = newValue }
    }
}
@MainActor
struct LibrarySidebarContext: Equatable {
    let visible: Bool
    let target: LibraryCommandTarget
    var title: String { visible ? "Hide Sidebar" : "Show Sidebar" }
    func toggle() { target.callbacks?.toggleSidebar() }

    nonisolated static func == (lhs: Self, rhs: Self) -> Bool {
        lhs.visible == rhs.visible && lhs.target === rhs.target
    }
}
private struct LibrarySidebarKey: FocusedValueKey { typealias Value = LibrarySidebarContext }
extension FocusedValues {
    var podListSidebar: LibrarySidebarContext? {
        get { self[LibrarySidebarKey.self] }
        set { self[LibrarySidebarKey.self] = newValue }
    }
}
public struct LibrarySidebarCommands: Commands {
    @FocusedValue(\.podListSidebar) private var sidebar
    public init() {}
    public var body: some Commands {
        CommandGroup(replacing: .sidebar) {
            Button(sidebar?.title ?? "Show Sidebar") { sidebar?.toggle() }
                // ⌃⌘S is the system Show/Hide Sidebar binding (SwiftUI SidebarCommands,
                // NSSplitViewController.toggleSidebar); only the state-specific title is ours.
                .keyboardShortcut("s", modifiers: [.command, .control])
                .disabled(sidebar == nil)
        }
    }
}

public struct LibraryCommands: Commands {
    @Bindable var app: ApplicationModel
    @FocusedValue(\.podListLibraryActions) private var actions
    @FocusedValue(\.podListPodcast) private var podcast
    @FocusedValue(\.podListViewEditorActions) private var viewEditor
    @Environment(\.openWindow) private var openWindow
    public init(app: ApplicationModel) { self.app = app }
    public var body: some Commands {
        CommandGroup(replacing: .newItem) {
            Button("New Window") { openWindow(id: "library") }.keyboardShortcut("n", modifiers: [.command, .option, .shift])
            Button("New View…", action: { actions?.newView() }).keyboardShortcut("n").disabled(actions == nil)
            Button("New Playlist…") { actions?.presentation.present(.newPlaylist, from: actions?.origin) }
                .keyboardShortcut("n", modifiers: [.command, .shift]).disabled(actions == nil || app.editing == nil)
            Button("Open in New Window") { actions?.openInNewWindow?() }.disabled(actions?.openInNewWindow == nil)
            Divider()
            Button("Add Podcasts…") { openWindow(id: "add-podcasts") }.keyboardShortcut("a", modifiers: [.command, .shift]).disabled(app.libraryEditing == nil)
            Button("Import OPML…") { LibraryFileActions.importOPML(app) }
                .keyboardShortcut("o").disabled(app.libraryEditing?.busy != false)
            Button("Export OPML…") { LibraryFileActions.exportOPML(app) }.disabled(app.library == nil)
            MenuActionItems(menu: .file, app: app)
        }
        CommandMenu("Podcast") {
            Button(LibraryNavigationCommand.subscriptions.title) { actions?.window.navigate(to: LibraryNavigationCommand.subscriptions.destination) }.disabled(actions == nil)
            MenuActionItems(menu: .podcast, app: app)
            if let progress = app.feedRefreshProgress {
                Button(progress) {}.disabled(true)
            }
            Button("Cancel Feed Refresh") { app.cancelFeedRefresh() }.disabled(!app.canCancelFeedRefresh)
            Button(podcast?.openTitle ?? "Open Subscription") { podcast?.open?() }.disabled(podcast?.open == nil)
            Divider()
            Button(podcast?.subscribed == true ? "Unsubscribe" : "Subscribe") { podcast?.subscriptionAction?() }
                .disabled(podcast?.subscriptionAction == nil)
            Button("Mark All Played") { podcast?.markAllPlayed?() }.disabled(podcast?.markAllPlayed == nil)
            Button(PodcastCommandContext.refreshTitle) { podcast?.refresh?() }.disabled(podcast?.refresh == nil || !app.canRefreshFeeds)
            Button("Subscription Settings…") { podcast?.settings?() }.disabled(podcast?.settings == nil)
            Button("Edit Download Rules…") { podcast?.downloadRules?() }.disabled(podcast?.downloadRules == nil)
            Divider()
            ShareLink(items: podcast?.shareURL.map { [$0] } ?? []) { Text("Share Podcast…") }.disabled(podcast?.shareURL == nil)
            Button("Copy PodList Link") {
                if let url = podcast?.feedURL { ShareLinks.copy(PodListLink.podcast(url.absoluteString).url) }
            }.disabled(podcast?.feedURL == nil)
            Button("Copy Feed Address") { if let url = podcast?.feedURL { ShareLinks.copy(url) } }.disabled(podcast?.feedURL == nil)
        }
        CommandMenu("Saved Views") {
            Menu("Open View") {
                ForEach(actions?.library.state.views ?? [], id: \.id) { view in
                    Button(view.name) { actions?.window.navigate(to: .view(view.id)) }
                }
            }.disabled(actions?.library.state.views.isEmpty != false)
            MenuActionItems(menu: .views)
            Button(LibraryNavigationCommand.views.title) { actions?.window.navigate(to: LibraryNavigationCommand.views.destination) }.disabled(actions == nil)
            Button("Edit View…") { actions?.editView() }.keyboardShortcut(PodListShortcut.editView.shortcut)
                .disabled(selectedViewID == nil || app.libraryEditing?.busy != false || app.editing?.busy != false)
            Button("Rename View…") {
                if let viewEditor { viewEditor.rename?() } else { actions?.renameView?() }
            }.disabled(viewEditor != nil ? viewEditor?.rename == nil : actions?.renameView == nil)
            Button("Copy PodList Link") {
                if let id = selectedViewID { ShareLinks.copy(PodListLink.view(id).url) }
            }.disabled(selectedViewID == nil)
            Button("Delete View", role: .destructive) {
                if let viewEditor { viewEditor.delete?(); return }
                actions?.deleteView?()
            }.disabled(viewEditor != nil ? viewEditor?.delete == nil : actions?.deleteView == nil)
        }
        // The standard Find submenu also uses Command-F. SwiftUI resolves
        // duplicate equivalents in menu order.
        CommandGroup(before: .textEditing) {
            Button(PodListShortcut.searchLibrary.title) { actions?.search() }
                .keyboardShortcut(PodListShortcut.searchLibrary.shortcut).disabled(actions == nil)
        }
        CommandGroup(after: .textEditing) { MenuActionItems(menu: .edit) }
    }
    private var selectedViewID: String? {
        actions?.selectedViewID
    }
}
#endif
