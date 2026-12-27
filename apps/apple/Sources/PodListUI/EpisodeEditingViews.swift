#if os(macOS)
import SwiftUI
import AppKit
import PodListData
import Observation
import PodListDomain

extension EnvironmentValues {
    @Entry var libraryEditOrigin: EditOrigin? = nil
}

@MainActor @Observable
final class PlaylistPresentation {
    enum Sheet: Identifiable {
        case newPlaylist, add([String], Bool), settings(String)
        var id: String {
            switch self { case .newPlaylist: "new"; case let .add(ids, new): "add/\(ids)/\(new)"; case let .settings(id): "settings/\(id)" }
        }
    }
    var sheet: Sheet?
    private(set) var sheetOrigin: EditOrigin?
    struct SettingsRequest: Equatable {
        let playlistID: String
        let action: PlaylistSettingsCommandContext.Action
        let token = UUID()
    }
    private(set) var settingsRequest: SettingsRequest?

    func present(_ sheet: Sheet, from origin: EditOrigin?) {
        sheetOrigin = origin
        self.sheet = sheet
    }

    func requestSettings(_ action: PlaylistSettingsCommandContext.Action, in context: PlaylistSettingsCommandContext) {
        guard case let .settings(id) = sheet, id == context.playlistID, context.allows(action) else { return }
        settingsRequest = SettingsRequest(playlistID: id, action: action)
    }
}

struct EpisodeActionItems: SwiftUI.View {
    @Environment(\.libraryEditOrigin) private var libraryOrigin
    let ids: [String]
    let library: LibraryModel?
    let editing: PlaylistEditingModel?
    let presentation: PlaylistPresentation?
    let app: ApplicationModel
    var keyboardShortcuts = false
    var overrides: EpisodeMenuOverrides? = nil
    var commandOrigin: EditOrigin? = nil
    var storedSelection: StoreEpisodeRows.Selection? = nil
    var commandMetadata: EpisodeCommandMetadata? = nil
    var playRow: EpisodeSwipeCommand? = nil
    var body: some SwiftUI.View {
        EpisodeMenuItems(items: EpisodeMenuActions(ids: ids, library: library, editing: editing, presentation: presentation,
            app: app, keyboardShortcuts: keyboardShortcuts, overrides: overrides, origin: commandOrigin ?? libraryOrigin,
            storedSelection: storedSelection, playRow: playRow, commandMetadata: commandMetadata).items)
    }
}

@MainActor struct EpisodeMenuActions {
    let ids: [String]
    let library: LibraryModel?
    let editing: PlaylistEditingModel?
    let presentation: PlaylistPresentation?
    let app: ApplicationModel
    var keyboardShortcuts = false
    var overrides: EpisodeMenuOverrides? = nil
    let origin: EditOrigin?
    var storedSelection: StoreEpisodeRows.Selection? = nil
    var lazyChapters = false
    /// How Play works in a Playlist's own list and in Up Next, and what a swipe calls it.
    var playRow: EpisodeSwipeCommand? = nil

    var items: [EpisodeMenuItem] {
        guard keyboardShortcuts || !ids.isEmpty || overrides != nil else { return [] }
        let localEnabled = !ids.isEmpty && overrides == nil
        let activeName = library.flatMap { $0.playlist($0.state.activePlaylistId)?.name } ?? "Active Playlist"
        var items: [EpisodeMenuItem] = [
            .button(EpisodeSwipeLabel.playNow.title, shortcut: shortcut(.playNow), action: playNow)
        ]
        if keyboardShortcuts || overrides == nil {
            items += [
                .button("Play Next in \(activeName)", enabled: localEnabled, shortcut: shortcut(.playNext)) { place(.next) },
                .button("Play Last in \(activeName)", enabled: localEnabled, shortcut: shortcut(.playLast)) { place(.last) }
            ]
            if keyboardShortcuts {
                for (placement, title) in [(Placement.now, "Play Now In"), (.next, "Play Next In"), (.last, "Play Last In")] {
                    let playlists: [EpisodeMenuItem] = (library?.state.playlists ?? []).map { playlist in
                        .button(playlist.name) { place(placement, playlistID: playlist.id) }
                    }
                    items.append(.submenu(title, enabled: localEnabled, items: playlists + [
                        .divider,
                        .button("New Playlist…") { presentation?.present(.add(ids, true), from: origin) }
                    ]))
                }
            }
        }
        items.append(.button(EpisodeSwipeLabel.add.title, shortcut: shortcut(.addToPlaylist), action: addToPlaylist))
        if keyboardShortcuts || overrides == nil { items += localItems(enabled: localEnabled) }
        return items
    }

    private func localItems(enabled: Bool) -> [EpisodeMenuItem] {
        var items: [EpisodeMenuItem] = []
        let memberships = memberships
        if keyboardShortcuts || !memberships.isEmpty {
            items.append(.submenu("Resume in Playlist", enabled: enabled && !memberships.isEmpty, items: memberships.map { membership in
                .button(membership.name) {
                    guard let id = ids.first else { return }
                    EditOrigin.start(origin) { await EpisodePlaybackAction.resume(episodeID: id, playlistID: membership.id, app: app) }
                }
            }))
        }
        if ids.count == 1, let id = ids.first {
            if lazyChapters {
                // Stored Chapters only: a menu never asks the publisher for them.
                if storedSelection?.summary?.hasStoredChapters != false,
                   let store = storedSelection?.store ?? app.database?.episodeStore {
                    items.append(.lazySubmenu("Play Chapter", enabled: enabled) {
                        let chapters = try? await store.chapters(for: id, generation: 0).value
                        return chapterActions(ChapterRow.rows(chapters ?? []), id: id)
                    })
                }
            } else {
                let chapters = storedSelection?.chapters ?? metadataForTarget?.chapters ?? []
                if keyboardShortcuts || !chapters.isEmpty {
                    items.append(.submenu("Play Chapter", enabled: enabled && !chapters.isEmpty,
                                          items: chapterActions(chapters, id: id)))
                }
            }
        } else if keyboardShortcuts {
            items.append(.submenu("Play Chapter", enabled: false, items: []))
        }
        items.append(.divider)
        let available = EpisodeDownloadAction.available(in: ids, phase: { app.downloadStatuses[$0]?.phase })
        items += (keyboardShortcuts ? EpisodeDownloadAction.allCases : available).map { action in
            .button(action.title, enabled: enabled && available.contains(action),
                    shortcut: action == .download ? shortcut(.download) : nil) { action.perform(ids, app: app) }
        }
        let shareURL = shareURL
        if keyboardShortcuts || shareURL != nil {
            items += [
                .share(enabled ? shareURL : nil),
                .button("Copy Link", enabled: enabled && shareURL != nil) { if let shareURL { ShareLinks.copy(shareURL) } }
            ]
        }
        if keyboardShortcuts || ids.count == 1 {
            items.append(.button("Copy PodList Link", enabled: enabled && ids.count == 1) {
                if let id = ids.first { ShareLinks.copy(PodListLink.episode(id).url) }
            })
        }
        let labels = EpisodeActionLabels(allStarred: allStarred, allPlayed: allPlayed)
        items.append(.button(labels.star, enabled: enabled && hasFacts, shortcut: shortcut(.star)) { setStar(!allStarred) })
        items.append(.button(labels.played, enabled: enabled && hasFacts, shortcut: shortcut(.played)) { setPlayed(!allPlayed) })
        return items
    }

    func swipe(_ choice: EpisodeSwipeAction) -> EpisodeSwipeCommand? {
        guard choice != .none, ids.count == 1, let id = ids.first, let editing, !editing.busy else { return nil }
        switch choice {
        case .play:
            return playRow ?? .init(label: .playNow, perform: playNow)
        case .addToPlaylist:
            guard presentation != nil else { return nil }
            return .init(label: .add, perform: addToPlaylist)
        case .star:
            guard hasFacts, overrides == nil else { return nil }
            let starred = allStarred
            return .init(label: .star(starred)) { setStar(!starred) }
        case .markPlayed:
            guard hasFacts, overrides == nil else { return nil }
            let played = allPlayed
            return .init(label: .played(played)) { setPlayed(!played) }
        case .download:
            guard app.supportsManualDownloads, overrides == nil else { return nil }
            let action = EpisodeDownloadAction.primary(for: app.downloadStatus(for: id)?.phase)
            return .init(label: action.swipeLabel) { action.perform(ids, app: app) }
        case .none:
            return nil
        }
    }

    private var hasFacts: Bool {
        storedSelection.map { ids.count == 1 ? $0.summary != nil : $0.facts != nil } ?? true
    }

    private func playNow() {
        if let overrides { overrides.play() } else if let playRow { playRow.perform() } else { place(.now) }
    }

    private func addToPlaylist() {
        if let overrides { overrides.add() } else { presentation?.present(.add(ids, false), from: origin) }
    }

    private func setStar(_ starred: Bool) {
        EditOrigin.start(origin) { await editing?.setStar(ids, starred: starred) }
    }

    private func setPlayed(_ played: Bool) {
        EditOrigin.start(origin) { await editing?.markPlayed(ids, played: played) }
    }

    private func chapterActions(_ chapters: [ChapterRow], id: String) -> [EpisodeMenuItem] {
        chapters.map { row in
            let chapter = row.chapter
            return .button(chapter.title.isEmpty ? "Chapter \(row.index + 1)" : chapter.title) {
                EditOrigin.start(origin) { await EpisodePlaybackAction.chapter(chapter.start, episodeID: id, app: app) }
            }
        }
    }

    private func place(_ placement: Placement, playlistID: String? = nil) {
        EditOrigin.start(origin) { await editing?.add(ids, to: playlistID, placement: placement) }
    }
    private var memberships: [(id: String, name: String, position: Double)] {
        guard ids.count == 1, let id = ids.first else { return [] }
        return library?.memberships(id) ?? []
    }
    private func shortcut(_ action: PodListShortcut) -> KeyboardShortcut? { keyboardShortcuts ? action.shortcut : nil }
    var commandMetadata: EpisodeCommandMetadata? = nil

    private var metadataForTarget: EpisodeCommandMetadata? {
        guard ids.count == 1, commandMetadata?.id == ids.first else { return nil }
        return commandMetadata
    }

    private var shareURL: URL? {
        guard ids.count == 1 else { return nil }
        return ShareLinks.web(storedSelection?.summary?.shareURL) ?? metadataForTarget?.shareURL
    }
    private var allStarred: Bool {
        storedSelection?.allStarred ?? (!ids.isEmpty && ids.allSatisfy { library?.episodeFact($0)?.starred == true })
    }
    private var allPlayed: Bool {
        storedSelection?.allPlayed ?? (!ids.isEmpty && ids.allSatisfy { library?.episodeFact($0)?.played != nil })
    }
}

/// Both the SwiftUI commands and the native Episode table render these actions.
@MainActor enum EpisodeMenuItem {
    case button(String, enabled: Bool = true, shortcut: KeyboardShortcut? = nil, action: () -> Void)
    case submenu(String, enabled: Bool, items: [EpisodeMenuItem])
    case lazySubmenu(String, enabled: Bool, load: @MainActor () async -> [EpisodeMenuItem])
    case share(URL?)
    case divider
}

struct EpisodeMenuItems: SwiftUI.View {
    let items: [EpisodeMenuItem]

    var body: some SwiftUI.View {
        ForEach(items.indices, id: \.self) { index in
            switch items[index] {
            case let .button(title, enabled, shortcut, action):
                Button(title, action: action).keyboardShortcut(shortcut).disabled(!enabled)
            case let .submenu(title, enabled, items):
                Menu(title) { EpisodeMenuItems(items: items) }.disabled(!enabled)
            case let .lazySubmenu(title, enabled, load):
                Menu(title) { LazyEpisodeMenuItems(load: load) }.disabled(!enabled)
            case let .share(url):
                ShareLink(items: url.map { [$0] } ?? []) { Text("Share Episode…") }.disabled(url == nil)
            case .divider:
                Divider()
            }
        }
    }
}

private struct LazyEpisodeMenuItems: SwiftUI.View {
    let load: @MainActor () async -> [EpisodeMenuItem]
    @State private var items: [EpisodeMenuItem]?

    var body: some SwiftUI.View {
        Group {
            if let items, !items.isEmpty { EpisodeMenuItems(items: items) }
            else { Button(items == nil ? "Loading Chapters…" : "No Chapters Available") {}.disabled(true) }
        }
        .task {
            guard items == nil else { return }
            let loaded = await load()
            if !Task.isCancelled { items = loaded }
        }
    }
}

/// The visible and spoken action vocabulary is shared by the toolbar and menus.
struct EpisodeActionLabels {
    let allStarred: Bool
    let allPlayed: Bool
    let play = "Play Now"
    let add = "Add to a Playlist"
    let download = "Download"
    let more = "More Episode Actions"
    var star: String { EpisodeSwipeLabel.star(allStarred).title }
    var played: String { EpisodeSwipeLabel.played(allPlayed).title }
    var names: [String] { [play, add, download, star, played, more] }
}

struct EpisodeActionButtons: ToolbarContent {
    let ids: [String]
    let library: LibraryModel
    let editing: PlaylistEditingModel
    let presentation: PlaylistPresentation
    let app: ApplicationModel
    var origin: EditOrigin? = nil
    var playlist: Playlist? = nil
    var editView: (() -> Void)? = nil
    var storedSelection: StoreEpisodeRows.Selection? = nil
    var commandMetadata: EpisodeCommandMetadata? = nil
    var covered = false
    private var playsPlaylist: Bool { ids.isEmpty && playlist != nil }
    private var disabled: Bool { covered || ids.isEmpty || editing.busy }
    var body: some ToolbarContent {
        // Give each action its own native toolbar item so its name and help
        // stay attached to that control while the glass background is shared.
        ToolbarItemGroup(placement: .primaryAction) {
            let playTitle = playsPlaylist ? "Play This Playlist" : "Play Now"
            Button(playTitle, systemImage: "play.fill") {
                EditOrigin.start(origin) {
                    if playsPlaylist, let playlist {
                        await editing.playFromHere(playlistID: playlist.id, episodeID: playlist.cursor ?? playlist.entries.first?.episodeId)
                    } else { await editing.add(ids, placement: .now) }
                }
            }
            .labelStyle(.iconOnly)
            .accessibilityIdentifier("toolbar.play")
            .help(playsPlaylist ? "Play this playlist" : "Play selected episodes now (\(PodListShortcut.playNow.notation))")
            .disabled(covered || editing.busy || (playsPlaylist ? playlist?.entries.isEmpty != false : ids.isEmpty))
            Button("Add to a Playlist", systemImage: EpisodeSwipeLabel.add.symbol) {
                presentation.present(.add(ids, false), from: origin)
            }
            .labelStyle(.iconOnly)
            .accessibilityIdentifier("toolbar.add")
            .help("Add selected episodes to a playlist")
            .disabled(disabled)
        }
        .sharedBackgroundVisibility(.visible)
        ToolbarItem(placement: .primaryAction) {
            // Host the labelled Menu as the only control in its item. The automatic
            // toolbar menu in a ToolbarItemGroup was drawn without an AX element.
            HStack {
                Menu {
                    EpisodeActionItems(ids: ids, library: library, editing: editing, presentation: presentation, app: app, commandOrigin: origin, storedSelection: storedSelection, commandMetadata: commandMetadata)
                } label: {
                    Label("More Episode Actions", systemImage: "ellipsis.circle")
                        .labelStyle(.iconOnly)
                }
                .menuStyle(.button).buttonStyle(.borderless).menuIndicator(.hidden)
                .accessibilityLabel("More Episode Actions")
                .accessibilityIdentifier("toolbar.more")
                .help("Show more episode actions")
                .disabled(disabled)
            }
            .fixedSize()
        }
        .sharedBackgroundVisibility(.visible)
        ToolbarItem(placement: .primaryAction) {
            if let playlist {
                Button("Playlist Settings…", systemImage: "slider.horizontal.3") {
                    presentation.present(.settings(playlist.id), from: origin)
                }
                .labelStyle(.iconOnly)
                .help("Playlist settings (\(PodListShortcut.playlistSettings.notation))")
                .accessibilityIdentifier("playlist.settings")
            } else if let editView {
                Button("Edit View…", systemImage: "slider.horizontal.3", action: editView)
                    .labelStyle(.iconOnly)
                    .help("Edit view (\(PodListShortcut.editView.notation))")
            }
        }
        .sharedBackgroundVisibility(.visible)
    }
}

enum EditingFeedbackSurface {
    case library, secondary
}

struct LibrarySyncStatus: SwiftUI.View {
    let app: ApplicationModel
    var body: some SwiftUI.View {
        HStack(spacing: 8) {
            if app.feedRefreshProgress != nil {
                FeedRefreshFeedback(app: app)
            } else if app.syncing {
                ProgressView().controlSize(.mini).accessibilityLabel("Syncing")
                Text("Syncing…")
            } else if let error = app.syncError {
                Image(systemName: "exclamationmark.icloud").accessibilityHidden(true)
                FailureFeedback(message: error, retryTitle: "Retry Sync") { Task { await app.sync(forceRefresh: true) } }
                    .help(Presentation.tooltip(error))
            } else if !app.isStandalone, let last = app.lastSync {
                TimelineView(.periodic(from: last, by: 15)) { context in
                    if SyncSchedule.isOverdue(lastSync: last, now: context.date) {
                        Label("Sync overdue", systemImage: "exclamationmark.icloud")
                        Button("Sync Now") { Task { await app.sync(forceRefresh: true) } }
                    } else {
                        Label("Synced", systemImage: "checkmark.icloud")
                    }
                }
                .help("Last successful sync: \(last.formatted())")
            } else {
                Image(systemName: "checkmark.icloud").accessibilityHidden(true)
                Text("Local Library")
            }
        }.foregroundStyle(MacReadableSecondaryStyle())
    }
}

struct EditingFeedback: SwiftUI.View {
    @Environment(\.macTextScale) private var textScale
    @State private var lifetime: EditingFeedbackLifetime
    @State private var expiredNotice: UUID?
    @State private var visibleProgress: PlaylistEditingModel.PendingEdit?
    let editing: PlaylistEditingModel
    let surface: EditingFeedbackSurface
    let origin: EditOrigin?
    let sync: ApplicationModel?
    var additionalError: String? = nil
    var additionalStatus: String? = nil
    var undo: (() -> Void)? = nil
    var redo: (() -> Void)? = nil
    var retry: (() -> Void)? = nil
    var followUp = MenuActionContext()
    var reservesSpace: Bool
    init(editing: PlaylistEditingModel, surface: EditingFeedbackSurface = .secondary, origin: EditOrigin? = nil, sync: ApplicationModel? = nil,
         additionalError: String? = nil, additionalStatus: String? = nil,
         undo: (() -> Void)? = nil, redo: (() -> Void)? = nil, retry: (() -> Void)? = nil,
         followUp: MenuActionContext = MenuActionContext(), reservesSpace: Bool = true) {
        self.editing = editing; self.surface = surface; self.sync = sync; self.additionalError = additionalError; self.additionalStatus = additionalStatus; self.undo = undo; self.redo = redo; self.retry = retry
        self.origin = origin
        self.followUp = followUp
        self.reservesSpace = reservesSpace
        _lifetime = State(initialValue: EditingFeedbackLifetime(currentNotice: editing.feedbackNotice))
    }
    private var error: String? { additionalError ?? editing.error }
    var body: some SwiftUI.View {
        let notice = editing.feedbackNotice
        let message = expiredNotice == notice?.id ? nil : lifetime.message(for: notice, at: .now)
        let text = error ?? additionalStatus ?? message
        let pending = surface == .library ? editing.pendingEdit : nil
        Group {
            if reservesSpace || text != nil || sync != nil || retryCommand != nil || undoTitle != nil || redoTitle != nil {
                feedbackRow(text: text, progress: pending == visibleProgress ? pending?.message : nil)
            }
        }
        // Ordinary edits complete before the delay. A replacement operation
        // must earn its own indicator even when the row never saw an idle frame.
        .task(id: pending) {
            guard let pending else { return }
            do { try await Task.sleep(until: pending.showAt, clock: .continuous) }
            catch { return }
            if !Task.isCancelled { visibleProgress = pending }
        }
        // The row and its accessibility identifier stay mounted while a notice expires.
        .task(id: notice?.id) {
            guard let notice, lifetime.message(for: notice, at: .now) != nil else { return }
            do { try await Task.sleep(for: .seconds(max(0, notice.expiresAt.timeIntervalSinceNow))) }
            catch { return }
            if !Task.isCancelled { expiredNotice = notice.id }
        }
        .onChange(of: additionalError) { _, message in editing.announcements.error(message) }
        .modifier(FocusedRetry(action: retryCommand, title: editing.retryKind == .undo ? "Retry Undo" : editing.retryKind == .redo ? "Retry Redo" : "Retry Last Edit"))
    }
    private var undoTitle: String? { surface == .library ? editing.historyTitle(at: origin) : nil }
    private var redoTitle: String? { surface == .library ? editing.historyTitle(at: origin, redo: true) : nil }
    private func feedbackRow(text: String?, progress: String?) -> some SwiftUI.View {
        HStack {
            if let sync, sync.feedRefreshProgress != nil || (sync.syncError != nil && error == nil) {
                LibrarySyncStatus(app: sync)
            } else if let progress, error == nil {
                ProgressView().controlSize(.mini).accessibilityHidden(true)
                Text(progress).accessibilityIdentifier("library.editProgress")
            } else if let text {
                Text(text).foregroundStyle(error == nil ? Color.primary : Color.podListError)
                    .fixedSize(horizontal: false, vertical: true).help(Presentation.tooltip(text)).textSelection(.enabled)
            } else if let sync {
                LibrarySyncStatus(app: sync)
            }
            Spacer(minLength: 8)
            if retryCommand != nil {
                Button("Retry", action: retryFailure).disabled(editing.busy)
            }
            ForEach([MenuAction.showRestoredEntries, .showAddedEntries, .openCreatedView], id: \.self) { command in
                if let action = followUp[command] {
                    Button(command.rawValue, action: action).disabled(editing.busy)
                }
            }
            if let undoTitle {
                Button(undoTitle) { if let undo { undo() } else { Task { await editing.reverse() } } }.disabled(editing.busy)
            }
            if let redoTitle {
                Button(redoTitle) { if let redo { redo() } else { Task { await editing.reverse(redo: true) } } }.disabled(editing.busy)
            }
        }.macContentFont(.caption).lineLimit(reservesSpace || textScale <= 1 ? 1 : nil).padding(.horizontal, 14)
            .padding(.vertical, reservesSpace ? 0 : 3)
            .frame(height: reservesSpace ? ceil(32 * textScale) : nil)
            .accessibilityElement(children: .contain).accessibilityLabel(sync == nil ? "Edit status" : "Library status")
            .accessibilityIdentifier(sync == nil ? "editing.status" : "library.status")
    }
    private var retryCommand: (() -> Void)? {
        guard error == editing.error, editing.canRetry else { return nil }
        guard surface == .library || editing.retryKind == .edit else { return nil }
        return { retryFailure() }
    }
    private func retryFailure() {
        switch editing.retryKind {
        case .edit: if let retry { retry(); return }
        case .undo: if let undo { undo(); return }
        case .redo: if let redo { redo(); return }
        case nil: return
        }
        Task { await editing.retryFailure() }
    }

}

struct PlaylistSheetHost: ViewModifier {
    @Bindable var presentation: PlaylistPresentation
    let app: ApplicationModel
    var nowPlaying: NowPlayingPresentation?
    let created: (String) -> Void
    func body(content: Content) -> some SwiftUI.View {
        content.sheet(item: $presentation.sheet) { sheet in
            if let editing = app.editing {
                let origin = presentation.sheetOrigin
                switch sheet {
                case .newPlaylist:
                    NewPlaylistSheet(app: app, editing: editing, origin: origin) { id in presentation.sheet = nil; created(id) }
                case let .add(ids, new):
                    AddPlaylistSheet(ids: ids, preferNew: new, app: app, editing: editing, origin: origin,
                                     preserveActiveCursor: nowPlaying?.isOpen == true) { presentation.sheet = nil }
                case let .settings(id):
                    PlaylistSettingsSheet(id: id, app: app, editing: editing, presentation: presentation, origin: origin) {
                        presentation.sheet = nil
                    }
                }
            }
        }
    }
}

@MainActor
struct EpisodeCommandContext: Equatable {
    let ids: [String]
    let library: LibraryModel
    let window: WindowModel
    let presentation: PlaylistPresentation
    let target: LibraryCommandTarget
    let editOrigin: EditOrigin
    let playlistSettings: PlaylistSettingsCommandContext?
    private let libraryIdentity: LibraryProjectionIdentity
    let storedSelection: StoreEpisodeRows.Selection?
    let commandMetadata: EpisodeCommandMetadata?
    private let facts: PodListData.EpisodeSelectionSummary?
    private let rowSummary: EpisodeSummary?
    private let chapters: [ChapterRow]?

    init(ids: [String], library: LibraryModel, window: WindowModel, presentation: PlaylistPresentation,
         target: LibraryCommandTarget, editOrigin: EditOrigin, playlistBusy: Bool? = nil,
         storedSelection: StoreEpisodeRows.Selection? = nil, commandMetadata: EpisodeCommandMetadata? = nil) {
        self.ids = ids
        self.library = library
        self.window = window
        self.presentation = presentation
        self.target = target
        self.editOrigin = editOrigin
        libraryIdentity = library.snapshotIdentity
        self.storedSelection = storedSelection
        self.commandMetadata = commandMetadata
        facts = storedSelection?.facts
        rowSummary = storedSelection?.summary
        chapters = storedSelection?.chapters
        // The Library remains the command source when the sheet's fields lose focus.
        playlistSettings = PlaylistSettingsCommandContext.presented(presentation, in: library, busy: playlistBusy)
    }

    func showDetails() { target.callbacks?.showInspector() }

    nonisolated static func == (lhs: Self, rhs: Self) -> Bool {
        lhs.ids == rhs.ids && lhs.libraryIdentity == rhs.libraryIdentity
            && lhs.window === rhs.window && lhs.presentation === rhs.presentation
            && lhs.target === rhs.target && lhs.editOrigin == rhs.editOrigin
            && lhs.playlistSettings == rhs.playlistSettings
            && lhs.facts == rhs.facts && lhs.rowSummary == rhs.rowSummary && lhs.chapters == rhs.chapters && lhs.commandMetadata == rhs.commandMetadata
    }
}
private struct RemovePlaylistSelectionKey: FocusedValueKey { typealias Value = () -> Void }
private struct EpisodeContextKey: FocusedValueKey { typealias Value = EpisodeCommandContext }
extension FocusedValues {
    var podListRemovePlaylistSelection: (() -> Void)? {
        get { self[RemovePlaylistSelectionKey.self] }
        set { self[RemovePlaylistSelectionKey.self] = newValue }
    }
    var podListEpisodes: EpisodeCommandContext? {
        get { self[EpisodeContextKey.self] }
        set { self[EpisodeContextKey.self] = newValue }
    }
}

public struct PlaylistEditingCommands: Commands {
    @Bindable private var app: ApplicationModel
    @State private var textUndo = MacTextUndo()
    @FocusedValue(\.podListEpisodes) private var libraryContext
    @FocusedValue(\.podListRemovePlaylistSelection) private var removeLibrarySelection
    @FocusedValue(\.podListEpisodeDetails) private var episodeDetails
    @FocusedValue(\.podListRemoteEpisode) private var libraryRemoteEpisode
    @FocusedValue(\.podListNowPlayingEpisode) private var nowPlayingEpisode
    @FocusedValue(\.podListPlaylist) private var libraryPlaylistContext
    @FocusedValue(\.podListEditHistory) private var editHistory
    @FocusedValue(\.podListRestore) private var libraryRestore
    @FocusedValue(\.podListDeletePermanently) private var libraryDeletePermanently
    @FocusedValue(\.podListRewind) private var libraryRewind
    @FocusedValue(\.podListNowPlayingPresentation) private var nowPlayingPresentation
    @FocusedValue(\.podListQueueSelection) private var queueSelection
    private var sheetOpen: Bool { nowPlayingPresentation?.isOpen == true }
    private var selection: NowPlayingQueueCommandScope {
        NowPlayingQueueCommandScope(isOpen: sheetOpen, librarySelection: removeLibrarySelection, queueSelection: queueSelection)
    }
    private var context: EpisodeCommandContext? { sheetOpen ? nil : libraryContext }
    private var playlistContext: PlaylistCommandContext? { sheetOpen ? nil : libraryPlaylistContext }
    private var remoteEpisode: EpisodeMenuOverrides? { sheetOpen ? nil : libraryRemoteEpisode }
    private var restore: (() -> Void)? { sheetOpen ? nil : libraryRestore }
    private var deletePermanently: (() -> Void)? { sheetOpen ? nil : libraryDeletePermanently }
    private var rewind: (() -> Void)? { sheetOpen ? nil : libraryRewind }

    public init(app: ApplicationModel) { self.app = app }
    public var body: some Commands {
        let episodeTarget = selection.episodeTarget(library: context, playing: nowPlayingEpisode)
        let podcastID = libraryContext.flatMap { episodeTarget.podcastDestination(in: $0.library) }
        let text = textUndo.state
        let undo = EditHistoryMenuAction(redo: false, text: text, editing: app.editing)
        let redo = EditHistoryMenuAction(redo: true, text: text, editing: app.editing)
        CommandGroup(replacing: .undoRedo) {
            Button(undo.title) {
                undo.perform(textUndo: textUndo, keyboardShortcut: EditHistoryMenuAction.isKeyboardShortcut,
                             editor: app.libraryEditing, context: editHistory)
            }.keyboardShortcut("z").disabled(!undo.isEnabled)
            Button(redo.title) {
                redo.perform(textUndo: textUndo, keyboardShortcut: EditHistoryMenuAction.isKeyboardShortcut,
                             editor: app.libraryEditing, context: editHistory)
            }.keyboardShortcut("z", modifiers: [.command, .shift]).disabled(!redo.isEnabled)
            MenuActionItems(menu: .editHistory)
        }
        CommandMenu("Episode") {
            MenuActionItems(menu: .episode, app: app)
            Button("Show Episode Details") {
                if sheetOpen { nowPlayingPresentation?.open(.details) }
                else if let episodeDetails { episodeDetails() }
                else { context?.showDetails() }
            }.disabled(!sheetOpen && episodeDetails == nil && context?.ids.isEmpty != false)
            Button("Open Podcast in Subscriptions") {
                guard !PlaybackKeyboardGuard.sheetIsKey, let podcastID, let libraryContext,
                      libraryContext.library.activeSubscription(podcastID) != nil else { return }
                libraryContext.window.nowPlaying.close()
                libraryContext.window.navigate(to: .subscription(podcastID))
            }
            .disabled(podcastID == nil || remoteEpisode != nil || PlaybackKeyboardGuard.sheetIsKey)
            Divider()
            EpisodeActionItems(ids: episodeTarget.ids, library: nowPlayingEpisode?.library ?? context?.library ?? app.library, editing: app.editing,
                               presentation: nowPlayingEpisode?.presentation ?? context?.presentation, app: app, keyboardShortcuts: true,
                               overrides: remoteEpisode, commandOrigin: selection.visibleQueueSelection?.origin ?? context?.editOrigin,
                               storedSelection: remoteEpisode == nil ? episodeTarget.selection : nil,
                               commandMetadata: remoteEpisode == nil ? episodeTarget.metadata : nil,
                               playRow: playRow)
                .disabled((selectionUnavailable && remoteEpisode == nil) || app.editing?.busy == true)
            Divider()
            Button("Play from Here") {
                if let visible = selection.visibleQueueSelection { visible.play(app.editing) }
                else if let id = entriesPlaylistID, let episode = context?.ids.first {
                    EditOrigin.start(context?.editOrigin) { await app.editing?.playFromHere(playlistID: id, episodeID: episode) }
                }
            }.disabled(selectionUnavailable || (entriesPlaylistID == nil && selection.visibleQueueSelection == nil))
            Button("Move Up") { move(down: false) }
                .keyboardShortcut(.upArrow, modifiers: [.command, .option]).disabled(!canMoveEntries(down: false))
            Button("Move Down") { move(down: true) }
                .keyboardShortcut(.downArrow, modifiers: [.command, .option]).disabled(!canMoveEntries(down: true))
            Button(context?.ids.isEmpty == true && selection.visibleLibrarySelection != nil ? "Remove Selected Failed Episode Drops" : "Remove from Playlist") {
                if let visible = selection.visibleQueueSelection { visible.remove(app.editing) }
                else { selection.visibleLibrarySelection?() }
            }
            .keyboardShortcut(.delete, modifiers: .command)
            .disabled(text != nil || (selection.visibleLibrarySelection == nil &&
                (selection.visibleQueueSelection == nil || app.editing?.busy != false)))
        }
        CommandMenu("Playlist") {
            Menu("Open Playlist") {
                ForEach(context?.library.state.playlists ?? [], id: \.id) { playlist in
                    Button(playlist.name) { context?.window.navigate(to: .playlist(playlist.id)) }
                }
            }.disabled(context?.library.state.playlists.isEmpty != false)
            Button("Switch Playlist…") {
                guard !PlaybackKeyboardGuard.sheetIsKey else { return }
                nowPlayingPresentation?.showPlaylistChooser()
            }
            .disabled(nowPlayingPresentation == nil || app.playback?.hasDisplay != true ||
                      app.editing == nil || PlaybackKeyboardGuard.sheetIsKey)
            Picker("Show", selection: Binding(get: { playlistContext?.window.playlistTab ?? .entries }, set: { playlistContext?.window.showPlaylistTab($0) })) {
                ForEach(PlaylistTab.allCases, id: \.self) { Text($0.rawValue).tag($0) }
            }.pickerStyle(.inline).disabled(playlistContext == nil)
            Divider()
            Button("Move Up") { move(down: false) }.disabled(!canMoveEntries(down: false))
            Button("Move Down") { move(down: true) }.disabled(!canMoveEntries(down: true))
            Toggle("Clear on Played", isOn: Binding(get: { playlistContext?.playlist.clearOnPlayed ?? false }, set: { value in
                guard let playlistContext else { return }
                EditOrigin.start(context?.editOrigin) {
                    await app.editing?.edit([.setClearOnPlayed(playlistId: playlistContext.playlist.id, clearOnPlayed: value)], name: "Clear on Played")
                }
            })).disabled(playlistContext == nil || app.editing == nil || app.editing?.busy == true)
            Button("Restore") {
                if let playlistSettings { context?.presentation.requestSettings(.restore, in: playlistSettings) }
                else { restore?() }
            }.disabled(!(playlistSettings?.allows(.restore) ?? (restore != nil)))
            Button("Delete Permanently…", role: .destructive) { deletePermanently?() }
                .disabled(playlistSettings != nil || deletePermanently == nil)
            Button("Rewind to Here…") { rewind?() }.disabled(rewind == nil)
            Divider()
            Button(LibraryNavigationCommand.trash.title) { context?.window.navigate(to: LibraryNavigationCommand.trash.destination) }.disabled(context == nil)
            Button("Play This Playlist") {
                guard let playlist = playlistContext?.playlist else { return }
                EditOrigin.start(context?.editOrigin) {
                    await app.editing?.playFromHere(playlistID: playlist.id, episodeID: playlist.cursor ?? playlist.entries.first?.episodeId)
                }
            }.disabled(playlistUnavailable || playlistContext?.playlist.entries.isEmpty != false)
            Button("Copy PodList Link") {
                if let id = playlistContext?.playlist.id { ShareLinks.copy(PodListLink.playlist(id).url) }
            }.disabled(playlistContext == nil)
            Button("Playlist Settings…") {
                guard let playlistContext else { return }
                playlistContext.presentation.present(.settings(playlistContext.playlist.id), from: context?.editOrigin)
            }.keyboardShortcut(PodListShortcut.playlistSettings.shortcut).disabled(playlistUnavailable)
            Button("Rename Playlist…") {
                if let playlistSettings { context?.presentation.requestSettings(.rename, in: playlistSettings); return }
                guard let playlistContext, let editing = app.editing else { return }
                if PlaylistRenameAction.prepare(playlistContext.playlist, editing: editing) {
                    playlistContext.presentation.present(.settings(playlistContext.playlist.id), from: context?.editOrigin)
                }
            }.disabled(!(playlistSettings?.allows(.rename) ?? canEditPlaylist))
            Button("Delete Playlist", role: .destructive) {
                if let playlistSettings { context?.presentation.requestSettings(.delete, in: playlistSettings); return }
                guard let playlist = playlistContext?.playlist else { return }
                EditOrigin.start(context?.editOrigin) { _ = await app.editing?.delete(playlist) }
            }.disabled(!(playlistSettings?.allows(.delete) ?? canEditPlaylist))
        }
    }
    private var actionIDs: [String] { selection.episodeTarget(library: context, playing: nowPlayingEpisode).ids }
    private var selectionUnavailable: Bool { actionIDs.isEmpty || app.editing == nil || app.editing?.busy == true }
    private var playlistUnavailable: Bool { playlistContext == nil || app.editing == nil || app.editing?.busy == true }
    private var canEditPlaylist: Bool { !playlistUnavailable && playlistContext?.playlist.isDefault == false }
    private var playlistSettings: PlaylistSettingsCommandContext? { context?.playlistSettings }
    /// Return and Play Now on an Entry, in its Playlist's list or in Up Next.
    private var playRow: EpisodeSwipeCommand? {
        if let visible = selection.visibleQueueSelection {
            return .init(label: .playFromHere) { visible.play(app.editing) }
        }
        guard let id = entriesPlaylistID, let context, !context.ids.isEmpty else { return nil }
        return .init(label: app.playChoices.playlistPlay.rowLabel) {
            EditOrigin.start(context.editOrigin) { await app.editing?.playRow(context.ids, playlistID: id) }
        }
    }
    private var entriesPlaylistID: String? {
        guard playlistContext?.window.playlistTab == .entries else { return nil }
        return playlistContext?.playlist.id
    }
    private func canMoveEntries(down: Bool) -> Bool {
        guard app.editing?.busy == false else { return false }
        if let visible = selection.visibleQueueSelection { return down ? visible.canMoveDown : visible.canMoveUp }
        guard entriesPlaylistID != nil, let entries = playlistContext?.entries, let ids = context?.ids else { return false }
        return entries.canMove(Set(ids), down: down)
    }
    private func move(down: Bool) {
        guard canMoveEntries(down: down) else { return }
        if let visible = selection.visibleQueueSelection { visible.move(app.editing, down: down) }
        else if let id = entriesPlaylistID {
            EditOrigin.start(context?.editOrigin) { await app.editing?.move(Set(context?.ids ?? []), playlistID: id, down: down) }
        }
    }
}
#endif
