#if os(macOS)
import Observation
import SwiftUI
import PodListData
import PodListDomain

struct LibraryFeedback: SwiftUI.View {
    @Bindable var editor: LibraryEditingModel
    var surface: EditingFeedbackSurface = .secondary
    var origin: EditOrigin? = nil
    var sync: ApplicationModel? = nil
    var reservesSpace = true
    var reverse: ((Bool) -> Void)? = nil
    var followUp = MenuActionContext()
    var body: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 8) {
            EditingFeedback(editing: editor.edits, surface: surface, origin: origin, sync: sync, additionalError: editor.error, additionalStatus: dropStatus,
                            undo: { if let reverse { reverse(false) } else { Task { await editor.undo() } } },
                            redo: { if let reverse { reverse(true) } else { Task { await editor.redo() } } },
                            followUp: followUp, reservesSpace: reservesSpace)
            if let sync, sync.feedRefreshIssue != nil {
                FeedRefreshFeedback(app: sync).macContentFont(.caption).padding(.horizontal, 14).padding(.bottom, 6)
            }
        }
    }
    private var dropStatus: String? {
        if let drop = editor.episodeDrop { return "Adding Episodes… \(drop.completed) of \(drop.total) prepared" }
        if editor.failedEpisodeDrop != nil { return "Some Episodes could not be added. Use Episode › Retry All Failed Episode Drops, or open the destination Playlist." }
        return nil
    }
}

struct FeedRefreshFeedback: SwiftUI.View {
    let app: ApplicationModel
    var body: some SwiftUI.View {
        if let progress = app.feedRefreshProgress {
            HStack(spacing: 8) {
                if let count = app.feedRefreshCount, count.total > 0, app.canCancelFeedRefresh {
                    ProgressView(value: Double(count.completed), total: Double(count.total))
                        .frame(width: 42)
                        .accessibilityHidden(true)
                } else {
                    ProgressView().controlSize(.mini).accessibilityHidden(true)
                }
                Text(progress)
                if app.canCancelFeedRefresh {
                    Button("Cancel Feed Refresh") { app.cancelFeedRefresh() }
                }
            }.foregroundStyle(MacReadableSecondaryStyle())
        } else if let issue = app.feedRefreshIssue {
            let retry = app.feedRefreshAction(issue.target)
            FailureFeedback(message: issue.message, indexedElsewhere: true) { retry?() }
                .disabled(retry == nil)
        } else if let status = app.feedRefreshStatus {
            Text(status).foregroundStyle(MacReadableSecondaryStyle())
        }
    }
}

/// The parent offers a detail viewport, never the table's AppKit ideal height.
/// Keep metadata bounded and give only the Episode list the remaining space.
struct PodcastPageLayout<Header: SwiftUI.View, Episodes: SwiftUI.View>: SwiftUI.View {
    @Environment(\.libraryPlaybackBarInset) private var playbackInset
    @ViewBuilder let header: (CGFloat, Bool) -> Header
    @ViewBuilder let episodes: () -> Episodes
    var body: some SwiftUI.View {
        GeometryReader { viewport in
            let size = EpisodeTableLayout.viewportSize(viewport.size)
            let unobstructedHeight = max(0, size.height - (playbackInset ?? 0))
            let compact = unobstructedHeight < 356
            let padding: CGFloat = compact ? 6 : 18
            let visibleHeight = max(0, unobstructedHeight - 2 * padding)
            let descriptionHeight = compact ? min(24, visibleHeight * 0.25) : visibleHeight * 0.25
            VStack(alignment: .leading, spacing: compact ? 6 : 12) {
                header(descriptionHeight, compact)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .fixedSize(horizontal: false, vertical: true)
                    .controlSize(compact ? .small : .regular)
                    .padding(.horizontal, 18)
                GeometryReader { table in
                    let size = EpisodeTableLayout.viewportSize(table.size)
                    episodes().frame(width: size.width, height: size.height)
                }
            }
            .padding(.vertical, padding)
            .frame(width: size.width, height: size.height, alignment: .topLeading)
        }
    }
}

@MainActor @Observable
final class PodcastSettingsPresentation {
    var isPresented = false
    private(set) var pageTextScale: CGFloat?

    func present(at textScale: CGFloat) {
        // Text Size can resize the sheet without relaying out its native rows underneath.
        pageTextScale = pageTextScale ?? textScale
        isPresented = true
    }

    func didDismiss() { pageTextScale = nil }
}

extension LibraryEditingModel {
    func performPublisherAction(in app: ApplicationModel, play: Bool,
                                prepare: () async throws -> String, present: (String) -> Void) async rethrows {
        guard app.libraryEditing === self else { return }
        let id = try await prepare()
        // The originating window can outlive its Library while the publisher responds.
        guard app.libraryEditing === self, !Task.isCancelled else { return }
        if play { _ = await edits.add([id], placement: .now) }
        else { present(id) }
    }
}

struct PodcastPageScreen: SwiftUI.View {
    @Environment(\.libraryEditOrigin) private var origin
    let feedURL: String
    @Bindable var app: ApplicationModel
    @Bindable var editor: LibraryEditingModel
    let library: LibraryModel
    var stored: StoreEpisodeRows? = nil
    var window: WindowModel? = nil
    var selection: Binding<Set<String>> = .constant([])
    @Binding var search: String
    @Binding var scrollAnchor: RowAnchor?
    var selectedPublisher: ((PodcastPageSelection?) -> Void)? = nil
    let displayed: (PodcastPageRows?) -> Void
    @Environment(\.macTextScale) private var textScale
    @State private var publisher: PodcastPublisherFeed?
    @State private var header = PodcastPageHeader(title: "Podcast", artworkURL: nil, author: "", description: "")
    @State private var publisherRows: PodcastPageRows?
    @State private var publisherRowsReady = false
    @State private var coverageReady = false
    @State private var preparedSelection = PodcastPageSelection.empty
    #if DEBUG
    var beforePublisherMerge: (() async -> Void)? = nil
    #endif

    private struct SelectionInput: Equatable {
        let list: ObjectIdentifier
        let ids: Set<String>
    }
    private struct PublisherInput: Equatable {
        let header: PodcastPageHeader.Input
        let search: String
        let database: ObjectIdentifier?
    }
    private var feed: ParsedFeed? { publisher?.value }
    @State private var loading = true
    @State private var error: String?
    @State private var control = UnsubscribeControl()
    @State private var subscriptionBusy = false
    @State private var descriptionExpanded = false
    @State private var descriptionTruncated = false
    @State var settings = PodcastSettingsPresentation()
    @State private var downloadRules = false
    @FocusState private var unsubscribeFocused: Bool
    @Observable fileprivate final class Bringing {
        var ids = Set<String>()
    }
    @State private var bringing = Bringing()
    @Environment(\.episodeSwipeSettings) private var episodeSwipes
    @State private var addPresentation = PlaylistPresentation()
    private func podcastEpisodeTitle(_ episode: PodcastPageEpisode, podcast: String, state: EpisodePlaybackMark? = nil) -> some SwiftUI.View {
        let selected = selection.wrappedValue.contains(episode.id)
        return HStack(spacing: 8) {
            MacEpisodeRowTitle(title: episode.title, podcast: podcast, isSelected: selected)
            Spacer(minLength: 4)
            if let state { MacEpisodeStateMark(state: state, isSelected: selected) }
            Button { bring(episode, play: false) } label: {
                MacIconLabel(title: "Add to a Playlist", systemImage: "text.line.last.and.arrowtriangle.forward")
            }
                .labelStyle(.iconOnly).buttonStyle(.borderless).foregroundStyle(MacRowActionStyle()).accessibilityLabel("Add \(episode.title) to a Playlist")
                .help("Add to a playlist")
            Button { bring(episode, play: true) } label: {
                MacIconLabel(title: "Play", systemImage: "play.fill")
            }
                .labelStyle(.iconOnly).buttonStyle(.borderless).foregroundStyle(MacRowActionStyle()).accessibilityLabel("Play \(episode.title) now")
                .help("Play now")
        }.macRowActions(isSelected: selected).disabled(bringing.ids.contains(episode.guid))
    }
    private var subscription: Subscription? { library.subscriptionForFeed(feedURL) }
    private var subscribed: Bool { subscription?.unsubscribedAt == nil && subscription != nil }
    var body: some SwiftUI.View {
        let page = header
        let headerInput = PodcastPageHeader.Input(subscription: subscription, publisher: publisher)
        let publisherInput = PublisherInput(header: headerInput, search: search, database: app.database.map(ObjectIdentifier.init))
        let list = publisherRows ?? .empty
        let stored = publisherRows == nil ? self.stored : nil
        let episodes = list.episodes
        let ids = list.ids
        let visibleIDs = list.idSet
        let selectedIDs = selection.wrappedValue
        let selected = preparedSelection.ids == selectedIDs ? preparedSelection : .empty
        let selectionInput = SelectionInput(list: ObjectIdentifier(list), ids: selectedIDs)
        let pageTextScale = settings.pageTextScale ?? textScale
        let readingLayout = pageTextScale > 1
        let userSelection = Binding(get: { selection.wrappedValue }, set: { ids in
            control.reset()
            let selected = stored == nil ? ids.intersection(visibleIDs) : ids
            if selection.wrappedValue != selected { selection.wrappedValue = selected }
        })
        let activate: (Set<String>) -> Void = { selected in
            let chosen = list.selectedEpisodes(selected)
            if chosen.allSatisfy({ $0.localID != nil }) {
                EpisodeRowActivation(orderedIDs: ids, selection: selected)?.start(using: app.editing, origin: origin)
            } else if let first = chosen.first, canBring(first) {
                bring(first, play: true)
            }
        }
        return PodcastPageLayout { descriptionHeight, compact in
            VStack(alignment: .leading, spacing: compact ? 6 : 12) {
                HStack(alignment: .top, spacing: 16) {
                    ArtworkView(url: page.artworkURL, title: page.title, size: compact ? 48 : 96, direct: !subscribed)
                    VStack(alignment: .leading, spacing: compact ? 2 : 6) {
                        Text(page.title).macContentFont(compact ? .headline : .title2).bold().lineLimit(compact ? 1 : 2)
                        if !compact {
                            Text(page.author).foregroundStyle(MacReadableSecondaryStyle()).lineLimit(1)
                        }
                        PodcastDescription(text: page.description,
                            expanded: $descriptionExpanded, truncated: $descriptionTruncated, maximumHeight: descriptionHeight,
                            showsToggle: !compact, toggle: toggleDescription)
                        if !compact { headerActions(compact: false) }
                    }
                }
                if compact { headerActions(compact: true) }
                if subscribed, let subscription {
                    DownloadRuleEditor(subscriptionID: subscription.id, library: library, app: app, compact: compact)
                }
                if loading { ProgressView("Reading Episodes…") }
                if let error {
                    FailureFeedback(message: error, announcements: editor.edits.announcements, retryTitle: "Retry Reading Episodes") { load() }
                        .disabled(loading || !app.canRefreshFeeds)
                }
                PodcastEpisodeCount(rows: stored, fallback: episodes.count)
                    .foregroundStyle(MacReadableSecondaryStyle())
                    .accessibilityIdentifier("podcast.episodeCount")
                    .macContentFont(compact ? .caption : .body)
            }
        } episodes: {
            if let stored, let window {
                storedEpisodes(stored, window: window, readingLayout: readingLayout, selection: userSelection)
            } else if episodes.isEmpty, !loading, publisherRowsReady, error == nil {
                PodListEmptyState(search.isEmpty ? "No Episodes Yet" : "No Matching Episodes", systemImage: "list.bullet",
                                  description: search.isEmpty ? "The publisher has no Episodes available yet. Try again later." : "Try another Search.") {
                    if !search.isEmpty { Button("Clear Search") { search = "" } }
                }
            } else {
                Group {
                    if readingLayout {
                        List(selection: userSelection) {
                            ForEach(episodes) { episode in
                                MacReadingRow(isSelected: selection.wrappedValue.contains(episode.id)) { podcastEpisodeTitle(episode, podcast: page.title) } metadata: {
                                    "Published \(episode.dateText) · Length \(episode.durationText) · \(episode.stateText)"
                                }
                                .modifier(ReadingEpisodeSwipes(row: episode.id, settings: episodeSwipes,
                                    resolve: selection.wrappedValue.count < 2 ? { @MainActor in publisherSwipe(episode, choice: $0) } : nil))
                                .episodeDragSource(episode.id).tag(episode.id)
                            }
                        }
                        .playbackBarScrollClearance()
                        .dragContainer(for: EpisodeTransfer.self, itemID: \.dragID) { (ids: [String]) in
                            list.selectedEpisodes(Set(ids)).map(dragPayload)
                        }
                        .dragContainerSelection(selected.episodeIDs)
                        .typeSelectingRows(list.keyboardRows, physicalIDs: list.physicalIDs,
                            selection: userSelection, anchor: $scrollAnchor,
                            reselect: { userSelection.wrappedValue = [$0] }, activate: activate,
                            menuAtRow: { index, selected in
                                episodeContextMenu(episodes: list.contextMenuEpisodes(at: index, selected: selected))
                            }, feedPullApp: app)
                        .alternatingRowBackgrounds(.disabled)
                        .contextMenu(forSelectionType: String.self) { _ in EmptyView() } primaryAction: { activate($0) }
                        .onCopyCommand(perform: selected.episodes.isEmpty ? nil : {
                            list.selectedEpisodes(userSelection.wrappedValue).map {
                                SelectionCopyContent(title: $0.title, url: $0.shareURL).itemProvider()
                            }
                        })
                        .simultaneousGesture(DragGesture().onChanged { _ in control.reset() })
                        .accessibilityLabel("Podcast Episodes")
                    } else {
                        EpisodeTableViewport { layout in
                            NativeEpisodeTable(rows: list, layout: layout, podcast: true,
                                selection: userSelection, anchor: $scrollAnchor,
                                activate: activate,
                                contextMenu: { episodeContextMenu(episodes: list.selectedEpisodes($0)) },
                                swipe: { id, choice in
                                    guard let index = list.indices[id] else { return nil }
                                    return publisherSwipe(episodes[index], choice: choice)
                                },
                                copy: { ids in
                                    list.selectedEpisodes(ids).map { SelectionCopyContent(title: $0.title, url: $0.shareURL) }
                                },
                                drag: { dragPayload(episodes[$0]) },
                                rowAction: { index, action in bring(episodes[index], play: action == .play) },
                                disabledRowIDs: bringing.ids, interacted: { control.reset() }, feedPullApp: app)
                        }
                    }
                }
                // Give each native layout its own row interactions when the Table and List swap.
                .id(readingLayout)
            }
        }
        .macContentFont(.body)
        .environment(\.macTextScale, pageTextScale)
        .focusedSceneValue(\.podListPodcast, podcastCommands)
        .focusedSceneValue(\.podListRemoteEpisode, remoteEpisodeActions(selected))
        .focusedSceneValue(\.podListEpisodeDetails, selected.episodes.first.map { _ in
            { userSelection.wrappedValue = selection.wrappedValue }
        })
        .modifier(PlaylistSheetHost(presentation: addPresentation, app: app, created: { _ in }))
        .coordinateSpace(name: "podcastPage")
        .task(id: feedURL) { control.reset(); await read() }
        .onChange(of: loading || !coverageReady || publisherRows != nil, initial: true) { _, publisherOwnsSelection in
            if let window, window.isPodcastPage {
                self.stored?.setPublisherSelection(publisherOwnsSelection, for: window.listID)
            }
        }
        .task(id: selectionInput) {
            guard publisherRows != nil else {
                preparedSelection = .empty
                selectedPublisher?(nil)
                return
            }
            let prepared = await PodcastPageSelection.prepare(list, ids: selectedIDs, library: library, store: app.database?.episodeStore)
            if !Task.isCancelled {
                preparedSelection = prepared
                selectedPublisher?(prepared)
            }
        }
        .task(id: publisherInput) {
            let builtHeader = await PodcastPageHeader.prepare(headerInput)
            guard !Task.isCancelled else { return }
            header = builtHeader
            guard publisher != nil || stored == nil else { return }
            if let database = app.database, let id = headerInput.subscription?.id {
                async let subscription = database.subscribeToLibraryChanges()
                var applied = await preparePublisherRows(builtHeader, subscriptionID: id, store: database.episodeStore)
                let feed = await subscription
                if applied < min(feed.revision, database.episodeStore.publishedRevision) {
                    applied = await preparePublisherRows(builtHeader, subscriptionID: id, store: database.episodeStore)
                }
                for await _ in feed.updates {
                    guard !Task.isCancelled else { return }
                    switch await database.libraryChanges(since: max(0, applied), publishedOnly: true) {
                    case .reset:
                        applied = await preparePublisherRows(builtHeader, subscriptionID: id, store: database.episodeStore)
                    case let .changes(_, changes) where applied < 0 || changes.contains(where: \.affectsEpisodeRows):
                        applied = await preparePublisherRows(builtHeader, subscriptionID: id, store: database.episodeStore)
                    case .changes:
                        break
                    }
                }
            } else {
                _ = await preparePublisherRows(builtHeader, subscriptionID: nil, store: nil)
            }
        }
        .onChange(of: search) { _, text in control.reset(); editor.setDraft(text, field: "podcast.\(feedURL).search") }
        .onChange(of: ObjectIdentifier(list), initial: true) { _, _ in
            if stored == nil, library.snapshot.isReady, publisherRowsReady, !loading {
                selection.wrappedValue.formIntersection(visibleIDs)
                scrollAnchor = scrollAnchor?.reconciled(with: ids)
            }
        }
        .onChange(of: loading) { _, loading in
            if stored == nil, library.snapshot.isReady, publisherRowsReady, !loading {
                selection.wrappedValue.formIntersection(visibleIDs)
                scrollAnchor = scrollAnchor?.reconciled(with: ids)
            }
        }
        .onChange(of: library.snapshot.isReady) { _, ready in
            if ready, stored == nil, publisherRowsReady, !loading {
                selection.wrappedValue.formIntersection(visibleIDs)
                scrollAnchor = scrollAnchor?.reconciled(with: ids)
            }
        }
        .onDisappear { control.reset(); displayed(nil); selectedPublisher?(nil) }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.willResignActiveNotification)) { _ in control.reset() }
        .sheet(isPresented: $downloadRules) {
            if let subscription { BulkDownloadRuleSheet(ids: [subscription.id], app: app) }
        }
        .sheet(isPresented: Bindable(settings).isPresented, onDismiss: settings.didDismiss) {
            if let subscription { SubscriptionSettingsScreen(subscription: subscription, library: library, app: app, editor: editor) }
        }
    }
    private func preparePublisherRows(_ header: PodcastPageHeader, subscriptionID: String?, store: EpisodeStore?) async -> Int64 {
        let subscribed = subscribed
        let query = search
        let publisher = publisher
        let result: EpisodeQueryResult<[EpisodeDetail]>?
        if let store, let subscriptionID {
            if self.stored != nil, subscribed, let publisher {
                guard let coverage = try? await store.containsPublisherEpisodes(subscriptionID: subscriptionID, guids: publisher.guids),
                      coverage.revision <= store.publishedRevision, !Task.isCancelled else { return -1 }
                if coverage.value {
                    coverageReady = true
                    publisherRows = nil
                    displayed(nil)
                    return coverage.revision
                }
            }
            guard let catalogue = try? await store.podcastCatalogue(subscriptionID),
                  catalogue.revision <= store.publishedRevision else { return -1 }
            result = catalogue
        } else {
            result = nil
        }
        #if DEBUG
        await beforePublisherMerge?()
        #endif
        let next = await PodcastPageRows.publisherRows(publisher, catalogue: result?.value ?? [], subscribed: subscribed,
                                                       search: query, header: header, library: library)
        guard !Task.isCancelled else { return -1 }
        publisherRowsReady = true
        publisherRows = next
        coverageReady = true
        displayed(next)
        return result?.revision ?? 0
    }

    private func storedEpisodes(_ rows: StoreEpisodeRows, window: WindowModel, readingLayout: Bool,
                                selection: Binding<Set<String>>) -> some SwiftUI.View {
        Group {
            if !rows.loaded || !rows.matches(window) {
                ProgressView("Loading Episodes…").frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if rows.displayedCount == 0 {
                PodListEmptyState(search.isEmpty ? "No Episodes Yet" : "No Matching Episodes", systemImage: "list.bullet",
                                  description: search.isEmpty ? "The publisher has no Episodes available yet. Try again later." : "Try another Search.") {
                    if !search.isEmpty { Button("Clear Search") { search = "" } }
                }
            } else if readingLayout {
                StoredReadingList(rows: rows, window: window, activate: activateStored,
                    menu: { storedMenu(rows.menuSelection($0)) },
                    swipe: { id, choice in storedActions(rows.menuSelection([id]))?.swipe(choice) },
                    rowAction: { id, action in
                        if action == .play { activateStored([id]) }
                        else { addPresentation.present(.add([id], false), from: origin) }
                    }, showsRowActions: app.editing != nil, podcast: true, feedPullApp: app)
                    .accessibilityLabel("Podcast Episodes")
            } else {
                EpisodeTableViewport { layout in
                    NativeEpisodeTable(rows: rows, layout: layout, podcast: true,
                        selection: selection, anchor: $scrollAnchor, activate: { activateStored(rows.menuSelection($0).ids) },
                        contextMenu: { targets in storedMenu(rows.menuSelection(targets)) },
                        swipe: { id, choice in storedActions(rows.menuSelection([id]))?.swipe(choice) },
                        rowAction: { index, action in
                            guard let id = rows.id(at: index) else { return }
                            if action == .play { activateStored([id]) }
                            else { addPresentation.present(.add([id], false), from: origin) }
                        }, showsRowActions: app.editing != nil, interacted: { control.reset() },
                        copyStoredRows: { EpisodePasteboardProvider.copy(ids: $0, rows: rows) },
                        dragStoredRow: { EpisodePasteboardProvider.drag($0) },
                        activateStoredRows: activateStored, feedPullApp: app)
                }
            }
        }
    }

    private func activateStored(_ ids: [String]) {
        guard let editing = app.editing, !editing.busy, !ids.isEmpty else { return }
        EditOrigin.start(origin) { await editing.add(ids, placement: .now) }
    }

    private func storedMenu(_ selection: StoreEpisodeRows.Selection) -> EpisodeTableContextMenu.Presentation? {
        guard let actions = storedActions(selection) else { return nil }
        return .init(items: actions.items, enabled: actions.editing?.busy == false)
    }

    private func storedActions(_ selection: StoreEpisodeRows.Selection) -> EpisodeMenuActions? {
        guard let editing = app.editing, !selection.ids.isEmpty else { return nil }
        return EpisodeMenuActions(ids: selection.ids, library: library, editing: editing,
            presentation: addPresentation, app: app, origin: origin, storedSelection: selection, lazyChapters: true)
    }

    private func headerActions(compact: Bool) -> some SwiftUI.View {
        HStack(spacing: compact ? 4 : nil) {
            Button {
                if subscribed, !control.click() { return }
                changeSubscription()
            } label: {
                SubscriptionButtonLabel(subscribed: subscribed, armed: control.isArmed)
                    .foregroundStyle(control.isArmed ? Color.podListError : Color.primary)
            }.disabled(subscriptionBusy)
                .focused($unsubscribeFocused)
                .onHover { if !$0 { control.reset() } }
                .onChange(of: unsubscribeFocused) { _, focused in if !focused { control.reset() } }
                .background(UnsubscribeInteractionGuard(armed: control.isArmed, focused: unsubscribeFocused) { control.reset() })
                .accessibilityHint(subscribed ? "Click twice to Unsubscribe. Moving away cancels." : "Add this podcast to your Library")
            if let url = ShareLinks.podcast(page: feed?.link ?? subscription.flatMap { library.snapshot.podcastLinks[$0.id] }, feed: feedURL) {
                ViewThatFits(in: .horizontal) {
                    if !compact { shareActions(url, iconsOnly: false).fixedSize(horizontal: true, vertical: false) }
                    shareActions(url, iconsOnly: true)
                }
            }
            if subscribed { Button("Subscription Settings…", systemImage: "gearshape", action: openSettings).labelStyle(.iconOnly).help("Subscription settings") }
            let refresh = refreshPodcast
            Button(PodcastCommandContext.refreshTitle, systemImage: "arrow.clockwise") { refresh?() }
                .labelStyle(.iconOnly).help("Refresh this podcast").disabled(refresh == nil)
            if compact, descriptionTruncated {
                let title = descriptionExpanded ? "Hide Description" : "Show Description"
                Button(title, systemImage: descriptionExpanded ? "chevron.up" : "chevron.down", action: toggleDescription)
                    .labelStyle(.iconOnly).help(descriptionExpanded ? "Hide description" : "Show description")
            }
        }
    }
    private func shareActions(_ url: URL, iconsOnly: Bool) -> some SwiftUI.View {
        HStack(spacing: iconsOnly ? 4 : nil) {
            ShareLink(item: url) {
                if iconsOnly { Label("Share Podcast", systemImage: "square.and.arrow.up").labelStyle(.iconOnly) }
                else { Label("Share Podcast", systemImage: "square.and.arrow.up") }
            }
            .accessibilityLabel("Share Podcast").help("Share this podcast")
            Button {
                if let feed = ShareLinks.web(feedURL) { ShareLinks.copy(feed) }
            } label: {
                if iconsOnly { Label("Copy Feed Address", systemImage: "doc.on.doc").labelStyle(.iconOnly) }
                else { Text("Copy Feed Address") }
            }
            .accessibilityLabel("Copy Feed Address").help("Copy the feed address")
        }
    }
    private func dragPayload(_ episode: PodcastPageEpisode) -> EpisodeTransfer {
        let reference = episode.localID.map { DraggedEpisode(episodeID: $0, title: episode.title) }
            ?? DraggedEpisode(episodeID: nil, feedURL: feedURL, guid: episode.guid, title: episode.title)
        return EpisodeTransfer(episodes: [reference], sourcePlaylistID: nil, title: episode.title, shareURL: episode.shareURL)
    }
    private func remoteEpisodeActions(_ selected: PodcastPageSelection) -> EpisodeMenuOverrides? {
        guard let episode = selected.episodes.first, selected.hasRemote, canBring(episode) else { return nil }
        return bringActions(episode)
    }

    private func canBring(_ episode: PodcastPageEpisode) -> Bool {
        !bringing.ids.contains(episode.guid) && !editor.busy && !editor.edits.busy
    }

    private func bringActions(_ episode: PodcastPageEpisode) -> EpisodeMenuOverrides {
        EpisodeMenuOverrides(play: { bring(episode, play: true) }, add: { bring(episode, play: false) })
    }
    private var podcastCommands: PodcastCommandContext {
        let available = !subscriptionBusy && !editor.busy && !editor.edits.busy
        var commands = PodcastCommandContext()
        commands.subscribed = subscribed
        if available { commands.subscriptionAction = { changeSubscription() } }
        if subscribed && available {
            commands.settings = { openSettings() }
            commands.downloadRules = { control.reset(); downloadRules = true }
            commands.markAllPlayed = SubscriptionPlayedAction.action(subscription, editor: editor, origin: origin)
        }
        commands.shareURL = ShareLinks.podcast(page: feed?.link ?? subscription.flatMap { library.snapshot.podcastLinks[$0.id] }, feed: feedURL)
        commands.feedURL = ShareLinks.web(feedURL)
        commands.refresh = refreshPodcast
        commands.descriptionExpanded = descriptionExpanded
        commands.toggleDescription = descriptionTruncated ? { toggleDescription() } : nil
        return commands
    }
    private var refreshPodcast: (() -> Void)? {
        guard !loading, !subscriptionBusy, app.canRefreshFeeds else { return nil }
        if subscribed, let subscription {
            guard let refresh = app.feedRefreshAction(.subscription(subscription.id)) else { return nil }
            return { control.reset(); refresh() }
        }
        return { load() }
    }
    private func toggleDescription() { control.reset(); descriptionExpanded.toggle() }
    private func openSettings() {
        control.reset()
        settings.present(at: textScale)
    }
    private func changeSubscription() {
        guard !subscriptionBusy, !editor.busy, !editor.edits.busy else { return }
        control.reset(); subscriptionBusy = true
        EditOrigin.start(origin) {
            do {
                if subscribed, let subscription { try await editor.unsubscribe(subscription) }
                else { try await editor.subscribe(feedURL) }
            } catch { editor.error = LibraryMessages.failure(error) }
            subscriptionBusy = false
        }
    }
    private func load() {
        guard !loading, app.canRefreshFeeds else { return }
        control.reset(); loading = true
        Task { await read() }
    }
    private func read() async {
        loading = true; coverageReady = false; error = nil
        do {
            let feed = try await editor.source.readPodcast(feedURL)
            publisher = await Self.preparePublisher(feed)
        }
        catch { self.error = LibraryMessages.failure(error); coverageReady = publisher == nil }
        loading = false
    }
    @concurrent private static func preparePublisher(_ feed: ParsedFeed) async -> PodcastPublisherFeed {
        PodcastPublisherFeed(feed)
    }

    private func episodeContextMenu(episodes: [PodcastPageEpisode]) -> EpisodeTableContextMenu.Presentation? {
        guard let first = episodes.first else { return nil }
        if let editing = app.editing, episodes.allSatisfy({ $0.localID != nil }) {
            let items = publisherActions(episodes.compactMap(\.localID), first: first, editing: editing).items
            return .init(items: items, enabled: !editing.busy)
        }
        let actions = bringActions(first)
        return .init(items: [
            .button(EpisodeSwipeLabel.playNow.title, action: actions.play),
            .button(EpisodeSwipeLabel.add.title, action: actions.add)
        ])
    }

    private func publisherActions(_ ids: [String], first: PodcastPageEpisode,
                                  editing: PlaylistEditingModel) -> EpisodeMenuActions {
        EpisodeMenuActions(ids: ids, library: library, editing: editing, presentation: addPresentation, app: app,
            origin: origin, lazyChapters: ids.count == 1 && first.hasChapters,
            commandMetadata: first.localID.map { .init(id: $0, shareURL: first.shareURL) })
    }

    private func publisherSwipe(_ episode: PodcastPageEpisode, choice: EpisodeSwipeAction) -> EpisodeSwipeCommand? {
        if let id = episode.localID, let editing = app.editing {
            return publisherActions([id], first: episode, editing: editing).swipe(choice)
        }
        guard canBring(episode) else { return nil }
        let actions = bringActions(episode)
        switch choice {
        case .play: return .init(label: .playNow, perform: actions.play)
        case .addToPlaylist: return .init(label: .add, perform: actions.add)
        case .star, .markPlayed, .download, .none: return nil
        }
    }

    private func bring(_ episode: PodcastPageEpisode, play: Bool) {
        control.reset(); bringing.ids.insert(episode.guid)
        EditOrigin.start(origin) {
            do {
                try await editor.performPublisherAction(in: app, play: play) {
                    if let local = episode.localID { return local }
                    return try await editor.prepareEpisode(feedURL, guid: episode.guid)
                } present: { id in
                    addPresentation.present(.add([id], false), from: origin)
                }
            } catch { editor.error = LibraryMessages.failure(error) }
            bringing.ids.remove(episode.guid)
        }
    }
}

private struct PodcastEpisodeCount: SwiftUI.View {
    let rows: StoreEpisodeRows?
    let fallback: Int
    @State private var text = ""
    var body: some SwiftUI.View {
        Text(text).task(id: rows?.totalCount ?? fallback) {
            let count = rows?.totalCount ?? fallback
            text = await Self.format(count)
        }
    }

    @concurrent private static func format(_ count: Int) async -> String { CountText.format(count, .episode) }
}

/// Measure both layouts at the actual reading width and font. Expanded prose has
/// no line cap; only the prose scrolls, leaving page actions and counts visible.
struct PodcastDescription: SwiftUI.View {
    let text: String
    @Binding var expanded: Bool
    @Binding var truncated: Bool
    var maximumHeight: CGFloat = 140
    var showsToggle = true
    let toggle: () -> Void
    @Environment(\.macTextScale) private var textScale
    @State private var fullHeight: CGFloat = 0
    @State private var collapsedHeight: CGFloat = 0
    var body: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 6) {
            ScrollView {
                Text(text).lineLimit(expanded ? nil : 3).textSelection(.enabled)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .accessibilityIdentifier("podcast.description")
                    .background(alignment: .topLeading) {
                        Text(text).lineLimit(nil).fixedSize(horizontal: false, vertical: true)
                            .hidden().accessibilityHidden(true)
                            .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { fullHeight = $0; updateTruncation() }
                        Text(text).lineLimit(3).fixedSize(horizontal: false, vertical: true)
                            .hidden().accessibilityHidden(true)
                            .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { collapsedHeight = $0; updateTruncation() }
                    }
            }
            .frame(maxWidth: 520 * textScale)
            .frame(height: min(expanded ? fullHeight : collapsedHeight, maximumHeight))
            .scrollBounceBehavior(.basedOnSize)
            .accessibilityLabel("Podcast Description")
            if truncated, showsToggle {
                Button(expanded ? "Hide Description" : "Show Description", action: toggle).buttonStyle(MacReadableAccentButtonStyle())
            }
        }
    }
    private func updateTruncation() { truncated = fullHeight > collapsedHeight + 0.5 }
}

struct SubscriptionSettingsScreen: SwiftUI.View {
    @Environment(\.libraryEditOrigin) private var origin
    let subscription: Subscription
    let library: LibraryModel
    @Bindable var app: ApplicationModel
    @Bindable var editor: LibraryEditingModel
    @Environment(\.dismiss) private var dismiss
    @StateObject private var state: SheetState<SubscriptionSettingsDraft>
    private var draft: SubscriptionSettingsDraft {
        get { state.value }
        nonmutating set { state.value = newValue }
    }
    @State private var saving = false
    init(subscription: Subscription, library: LibraryModel, app: ApplicationModel, editor: LibraryEditingModel) {
        self.subscription = subscription; self.library = library; self.app = app; self.editor = editor
        var initial = editor.edits.drafts.subscriptionSettings(
            subscription, rule: library.downloadRule(subscription.id), deviceID: library.deviceID)
        initial.initializeEffects(library.state.audioSettings?.choices(for: subscription.id) ?? AudioChoices())
        _state = StateObject(wrappedValue: SheetState(initial))
    }
    var body: some SwiftUI.View {
        PodListSheet(title: "\(subscription.title) Settings", width: 600, actionTitle: "Save",
                     actionEnabled: !saving && !editor.edits.busy, cancelEnabled: !saving,
                     cancel: cancel, action: save) {
            settingsFields
        } status: {
            EditingFeedback(editing: editor.edits, retry: save)
        }
        .interactiveDismissDisabled(saving)
        .onExitCommand { if !saving { cancel() } }
        .focusedSceneValue(\.podListPanelActions, MenuActionContext(actions: [
            .cancel: saving ? nil : cancel, .save: !saving && !editor.edits.busy ? save : nil
        ].compactMapValues { $0 }))
        .focusedSceneValue(\.podListPodcast, PodcastCommandContext(subscribed: true,
            markAllPlayed: markAllPlayed))
    }
    private var settingsFields: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 16) {
            PodListSheetSectionHeading("On This Mac")
            DownloadRuleFields(mode: value(\.mode), cap: value(\.cap))
            PodListSheetSectionHeading("Played")
            VStack(alignment: .leading, spacing: 12) {
                PodListSheetField("Played Threshold") {
                    Picker("", selection: value(\.threshold)) {
                        Text("Default (30 seconds)").tag(nil as Double?)
                        ForEach([0.0, 10, 30, 60, 120, 300], id: \.self) { Text(CountText.format(Int($0), .second)).tag(Optional($0)) }
                        if let threshold = draft.threshold, ![0.0, 10, 30, 60, 120, 300].contains(threshold) { Text(CountText.seconds(threshold)).tag(Optional(threshold)) }
                    }.labelsHidden().frame(maxWidth: .infinity, alignment: .leading)
                }
            }
            PodListSheetSectionHeading("Playback Settings Overrides")
            VStack(alignment: .leading, spacing: 12) {
                Text("Default inherits the global Playback Settings.").macContentFont(.caption).foregroundStyle(MacReadableSecondaryStyle()).fixedSize(horizontal: false, vertical: true)
                overrideNumber("Speed", path: \.speed, choices: [0.5, 0.75, 1, 1.25, 1.5, 1.75, 2, 2.5, 3])
                overrideNumber("Skip Intro", path: \.skipIntro, choices: [0, 15, 30, 45, 60, 90, 120], seconds: true)
                overrideNumber("Skip Outro", path: \.skipOutro, choices: [0, 15, 30, 45, 60, 90, 120], seconds: true)
                PodListSheetField("Volume Boost") {
                    Picker("", selection: value(\.overrides.volumeBoost)) {
                        Text("Default").tag(nil as Bool?); Text("On").tag(Optional(true)); Text("Off").tag(Optional(false))
                    }.labelsHidden().frame(maxWidth: .infinity, alignment: .leading)
                }
                PodListSheetField("Trim Silence") {
                    Picker("", selection: value(\.effects.trimSilence)) {
                        Text("Default").tag(nil as TrimSilence?)
                        Text("Off").tag(Optional(TrimSilence.off))
                        Text("Gentle").tag(Optional(TrimSilence.gentle))
                        Text("Balanced").tag(Optional(TrimSilence.balanced))
                        Text("Aggressive").tag(Optional(TrimSilence.aggressive))
                    }.labelsHidden().frame(maxWidth: .infinity, alignment: .leading)
                }
                overrideSwitch("Normalize Volume", path: \.effects.normalizeVolume)
                PodListSheetField("Enhance Speech") {
                    Picker("", selection: value(\.effects.enhanceSpeech)) {
                        Text("Default").tag(nil as EnhanceSpeech?)
                        Text("Off").tag(Optional(EnhanceSpeech.off))
                        Text("Light").tag(Optional(EnhanceSpeech.light))
                        Text("Strong").tag(Optional(EnhanceSpeech.strong))
                    }.labelsHidden().frame(maxWidth: .infinity, alignment: .leading)
                }
                overrideSwitch("Mono Audio", path: \.effects.monoAudio)
            }
        }.disabled(saving)
    }
    private func overrideSwitch(_ name: String, path: WritableKeyPath<SubscriptionSettingsDraft, Bool?>) -> some SwiftUI.View {
        PodListSheetField(name) {
            Picker("", selection: value(path)) {
                Text("Default").tag(nil as Bool?); Text("On").tag(Optional(true)); Text("Off").tag(Optional(false))
            }.labelsHidden().frame(maxWidth: .infinity, alignment: .leading)
        }
    }
    private func overrideNumber(_ name: String, path: WritableKeyPath<PlaybackSettingsOverride, Double?>, choices: [Double], seconds: Bool = false) -> some SwiftUI.View {
        let overrides: WritableKeyPath<SubscriptionSettingsDraft, PlaybackSettingsOverride> = \.overrides
        return PodListSheetField(name) {
            Picker("", selection: value(overrides.appending(path: path))) {
                Text("Default").tag(nil as Double?)
                ForEach(choices, id: \.self) { Text(seconds ? CountText.seconds($0) : $0.formatted()).tag(Optional($0)) }
                if let current = draft.overrides[keyPath: path], !choices.contains(current) { Text(seconds ? CountText.seconds(current) : current.formatted()).tag(Optional(current)) }
            }.labelsHidden().frame(maxWidth: .infinity, alignment: .leading)
        }
    }
    private func value<T>(_ path: WritableKeyPath<SubscriptionSettingsDraft, T>) -> Binding<T> {
        Binding(get: { draft[keyPath: path] }, set: { value in
            var updated = draft; updated[keyPath: path] = value
            editor.edits.drafts.stage(updated); draft = updated
        })
    }
    private var markAllPlayed: (() -> Void)? {
        saving ? nil : SubscriptionPlayedAction.action(subscription, editor: editor, origin: origin)
    }
    private func cancel() { editor.edits.drafts.remove(draft.field); dismiss() }
    private func save() {
        guard !saving, !editor.edits.busy else { return }
        let changes = draft.changes
        saving = true
        EditOrigin.start(origin) {
            let saved = changes.isEmpty ? true : await editor.edits.edit(changes, name: "Subscription Settings", reload: true)
            if saved { editor.edits.drafts.remove(draft.field); dismiss() }
            saving = false
        }
    }
}

/// Reserve the widest native label at the current font size, including its icon.
/// Arming and disarming must not move the neighbouring actions.
struct SubscriptionButtonLabel: SwiftUI.View {
    let subscribed: Bool
    let armed: Bool
    var body: some SwiftUI.View {
        ZStack {
            Label("Subscribed", systemImage: "checkmark.circle.fill").hidden().accessibilityHidden(true)
            Label("Unsubscribe", systemImage: "minus.circle.fill").hidden().accessibilityHidden(true)
            Label("Subscribe", systemImage: "plus.circle").hidden().accessibilityHidden(true)
            Label(subscribed ? (armed ? "Unsubscribe" : "Subscribed") : "Subscribe",
                  systemImage: subscribed ? (armed ? "minus.circle.fill" : "checkmark.circle.fill") : "plus.circle")
        }.fixedSize()
    }
}
#endif
