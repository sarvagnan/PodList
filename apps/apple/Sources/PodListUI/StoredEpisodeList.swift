#if os(macOS)
import AppKit
import PodListData
import PodListDomain
import SwiftUI

/// Query identity excludes catalogue publication and its timestamp. Catalogue
/// changes are consumed by the row source through the revisioned feed.
struct StoreEpisodeRequest: Equatable {
    let database: LocalDatabase
    let view: PodListDomain.View?
    let search: String
    var displaySort: ViewSort? = nil
    var playlistID: String? = nil
    var historyID: String? = nil
    var subscriptionID: String? = nil
    var isTrashed = false
    var listID: WindowModel.ListID? = nil

    static func == (lhs: Self, rhs: Self) -> Bool {
        lhs.database === rhs.database && lhs.listID == rhs.listID && lhs.view == rhs.view && lhs.displaySort == rhs.displaySort &&
            lhs.search == rhs.search && lhs.playlistID == rhs.playlistID &&
            lhs.historyID == rhs.historyID && lhs.isTrashed == rhs.isTrashed && lhs.subscriptionID == rhs.subscriptionID
    }

    static func make(database: LocalDatabase, destination: Destination?, search: String, podcastPage: Bool,
                     library: LibraryModel, playlistTab: PlaylistTab = .entries,
                     isTrashed: Bool = false, podcastFeed: String? = nil, displaySort: ViewSort? = nil) -> Self? {
        if podcastPage || Self.isSubscription(destination) {
            let subscription: Subscription?
            if let podcastFeed { subscription = library.subscriptionForFeed(podcastFeed) }
            else if case let .subscription(id) = destination { subscription = library.subscription(id) }
            else { subscription = nil }
            if let subscription, subscription.unsubscribedAt == nil {
                return .init(database: database, view: nil, search: search, subscriptionID: subscription.id,
                             listID: podcastFeed.map(WindowModel.ListID.podcast) ?? .destination(destination))
            }
            return nil
        }
        if case let .playlist(id) = destination, playlistTab == .history {
            return .init(database: database, view: nil, search: "", historyID: id, isTrashed: isTrashed)
        }
        if case let .playlist(id) = destination, playlistTab == .entries {
            return .init(database: database, view: nil, search: search, playlistID: id, isTrashed: isTrashed)
        }
        switch destination {
        case let .view(id):
            return library.savedView(id).map { .init(database: database, view: $0, search: search, displaySort: displaySort) }
        case .search:
            return .init(database: database, view: nil, search: search)
        default:
            return nil
        }
    }

    private static func isSubscription(_ destination: Destination?) -> Bool {
        if case .subscription = destination { return true }
        return false
    }

    func query(now: Int64) -> EpisodeListQuery {
        if let subscriptionID { return .podcast(subscriptionID, search: search) }
        if let historyID { return .history(historyID, trashed: isTrashed) }
        if let playlistID {
            return isTrashed ? .archivedPlaylist(playlistID, search: search) : .playlist(playlistID, search: search)
        }
        if let view { return .view(view, now: now, search: search, displaySort: displaySort) }
        return .search(search)
    }
}

struct StoredEpisodeList: SwiftUI.View {
    let rows: StoreEpisodeRows
    let window: WindowModel
    let library: LibraryModel
    let app: ApplicationModel
    let presentation: PlaylistPresentation
    let origin: EditOrigin
    let editView: () -> Void
    let addPodcasts: () -> Void

    @Environment(\.macTextScale) private var textScale
    @State private var viewDescription: (input: ViewDescription.Input, text: String)?
    private var descriptionInput: ViewDescription.Input? {
        guard case let .view(id) = window.destination else { return nil }
        var input = library.viewDescription(id)
        input?.displaySort = window.displaySort
        return input
    }

    private var feedPullApp: ApplicationModel? {
        if case .view = window.destination { return app }
        return nil
    }

    var body: some SwiftUI.View {
        let input = descriptionInput
        let view = input?.view
        VStack(alignment: .leading, spacing: 0) {
            if let viewDescription, viewDescription.input == input {
                Text(viewDescription.text).macContentFont(.subheadline).foregroundStyle(MacReadableSecondaryStyle())
                    .padding(.horizontal, 16).padding(.vertical, 10)
            }
            if !rows.loaded || !rows.matches(window) || rows.displayedCount == 0 && app.syncing {
                ProgressView("Loading Episodes…").frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if rows.displayedCount == 0 {
                if library.subscriptions.isEmpty {
                    PodListEmptyState("No Subscriptions", systemImage: "rectangle.stack",
                                      description: "Add podcasts to find Episodes.") {
                        Button("Add Podcasts…", action: addPodcasts)
                    }
                } else {
                    PodListEmptyState("No Matching Episodes", systemImage: "magnifyingglass",
                                      description: "Change this View or Search to find Episodes.") {
                        if view != nil { Button("Edit View…", action: editView) }
                        if !window.search.isEmpty { Button("Clear Search") { window.search = "" } }
                    }
                }
            } else {
                Group {
                    if textScale > 1 {
                        StoredReadingList(rows: rows, window: window, activate: activate, menu: menu, swipe: swipe,
                                          rowAction: perform(id:action:),
                                          showsRowActions: app.editing != nil,
                                          isDownloaded: { app.isDownloaded($0) },
                                          feedPullApp: feedPullApp)
                    } else {
                        EpisodeTableViewport { layout in
                            NativeEpisodeTable(rows: rows, layout: layout, selection: window.listBinding(\.selection),
                        anchor: window.listBinding(\.scrollAnchor), activate: { activate(rows.menuSelection($0).ids) }, contextMenu: menu,
                        swipe: swipe, rowAction: perform, showsRowActions: app.editing != nil,
                        isDownloaded: { [app] in app.isDownloaded($0) },
                        copyStoredRows: { [rows] ids in
                            EpisodePasteboardProvider.copy(ids: ids, rows: rows)
                        },
                        dragStoredRow: { EpisodePasteboardProvider.drag($0) },
                        activateStoredRows: activate, feedPullApp: feedPullApp,
                        sort: view.map { saved in
                            Binding(get: { window.displaySort ?? saved.sort }, set: { order in
                                guard window.destination == .view(saved.id) else { return }
                                window.displaySort = order == saved.sort ? nil : order
                            })
                        })
                                .scrollEdgeEffectHidden(for: .top)
                        }
                    }
                }
                #if DEBUG || PODLIST_UI_TOUR
                .tourResponse(tourStep(view))
                #endif
            }
        }
        .task(id: input) {
            guard let input else { viewDescription = nil; return }
            let text = await ViewDescription.prepare(input)
            if !Task.isCancelled { viewDescription = (input, text) }
        }
        .modifier(PinPlayingEpisode(rows: rows, playback: app.playback))
    }

    private func activate(_ ids: [String]) {
        guard let editing = app.editing, !editing.busy, !ids.isEmpty else { return }
        EditOrigin.start(origin) { await editing.add(ids, placement: .now) }
    }

    private func perform(_ index: Int, _ action: NativeEpisodeTable.RowAction) {
        guard let id = rows.id(at: index) else { return }
        perform(id: id, action: action)
    }

    private func perform(id: String, action: NativeEpisodeTable.RowAction) {
        guard let editing = app.editing else { return }
        switch action {
        case .add: presentation.present(.add([id], false), from: origin)
        case .play: EditOrigin.start(origin) { await editing.add([id], placement: .now) }
        }
    }

    private func menu(_ targets: Set<String>) -> EpisodeTableContextMenu.Presentation? {
        guard let actions = actions(targets) else { return nil }
        return .init(items: actions.items, enabled: actions.editing?.busy == false)
    }

    private func swipe(_ id: String, _ choice: EpisodeSwipeAction) -> EpisodeSwipeCommand? {
        actions([id])?.swipe(choice)
    }

    private func actions(_ targets: Set<String>) -> EpisodeMenuActions? {
        guard let editing = app.editing, !targets.isEmpty else { return nil }
        let selected = rows.menuSelection(targets)
        return EpisodeMenuActions(ids: selected.ids, library: library, editing: editing, presentation: presentation,
                                  app: app, origin: origin, storedSelection: selected, lazyChapters: true)
    }

    #if DEBUG || PODLIST_UI_TOUR
    private func tourStep(_ view: PodListDomain.View?) -> TourResponseTiming.Step? {
        guard view?.name == "New this week" else { return nil }
        if window.search.isEmpty { return .sidebar }
        return window.search == "rice" && rows.displayedCount == 1 ? .filter : nil
    }
    #endif
}

struct StoredEpisodeEditorBinding: ViewModifier {
    let rows: StoreEpisodeRows
    let editor: PlaylistEditingModel?

    func body(content: Content) -> some SwiftUI.View {
        content
            .onChange(of: editor.map(ObjectIdentifier.init), initial: true) { _, _ in rows.bindEditor(editor) }
            .onDisappear { rows.bindEditor(nil) }
    }
}

struct StoredEpisodeSyncActivity: ViewModifier {
    let rows: StoreEpisodeRows
    let app: ApplicationModel

    func body(content: Content) -> some SwiftUI.View {
        content.onChange(of: app.syncing, initial: true) { _, syncing in rows.syncActivityChanged(syncing) }
    }
}

private struct PinPlayingEpisode: ViewModifier {
    let rows: StoreEpisodeRows
    let playback: PlaybackController?

    func body(content: Content) -> some SwiftUI.View {
        content.onChange(of: playback?.displayedEpisodeID, initial: true) { _, id in
            rows.pinPlaying(id)
        }
    }
}
#endif
