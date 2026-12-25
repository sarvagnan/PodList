#if os(macOS)
import AppKit
import PodListData
import PodListDomain
import SwiftUI

struct StoredReadingRow: Equatable, Sendable {
    let summary: EpisodeSummary
    var rowID: Int64 { summary.rowID }
    var id: String { summary.id }
    var title: String { summary.title }
    var podcast: String { summary.podcast }
    var cursor: Bool { summary.isCursor }
    let metadata: String
    let ordinal: String?

    init(_ value: EpisodeSummary, edit: EpisodeListFactEdit?) {
        summary = value
        ordinal = value.entryOrdinal.map { Presentation.ordinal($0) }
        if let finished = value.finishedAt {
            metadata = "Finished \(Presentation.timelineDate(finished))"
        } else {
            let state = EpisodeBadge(played: edit?.played ?? value.played, starred: edit?.starred ?? value.starred, fixedProgress: value.inProgress).text
            let length = value.duration.map(Presentation.time) ?? "—"
            if let position = value.entryPosition {
                metadata = "Position \(Presentation.time(position)) · Length \(length) · \(state)"
            } else {
                let published = value.published.map(Presentation.shortDate) ?? "—"
                metadata = "Published \(published) · Length \(length) · \(state)"
            }
        }
    }
}

@MainActor @Observable
final class ReadingEpisodePage {
    var values: [Int: StoredReadingRow] = [:]
    var revision = 0
    @ObservationIgnored var request = 0
    @ObservationIgnored var task: Task<Void, Never>?
}

@MainActor @Observable
final class ReadingEpisodePages {
    private static let pageSize = 40
    private(set) var version = 0
    private(set) var selection = Set<Int>()
    @ObservationIgnored private var selectedIndexes = IndexSet()
    @ObservationIgnored private var pages: [Int: ReadingEpisodePage] = [:]
    @ObservationIgnored private var typing = RowTypeSelection()
    @ObservationIgnored private var typeTask: Task<Void, Never>?

    func page(_ index: Int) -> ReadingEpisodePage {
        let page = index / Self.pageSize
        if let existing = pages[page] { return existing }
        let value = ReadingEpisodePage()
        pages[page] = value
        return value
    }

    func show(_ index: Int, page: ReadingEpisodePage, rows: StoreEpisodeRows, refresh: Bool = false, missingOnly: Bool = false) {
        guard refresh || page.values.isEmpty else { return }
        if let task = page.task {
            guard refresh else { return }
            task.cancel()
        }
        let start = index / Self.pageSize * Self.pageSize
        let end = min(rows.count, start + Self.pageSize)
        guard start < end else { return }
        let version = version
        let retained = missingOnly ? page.values : [:]
        page.request &+= 1
        let request = page.request
        page.task = Task { [weak self, weak page] in
            guard let page else { return }
            defer { if page.request == request { page.task = nil } }
            guard let content = await rows.readingRows(start..<end, retaining: retained), !Task.isCancelled,
                  self?.version == version else { return }
            if page.values != content { page.values = content }
            if let self, pages.count > 12 {
                let farthest = pages.keys.max { abs($0 - start / Self.pageSize) < abs($1 - start / Self.pageSize) }
                if let farthest {
                    pages.removeValue(forKey: farthest)?.task?.cancel()
                    rows.releaseReadingPage(start: farthest * Self.pageSize)
                }
            }
        }
    }

    func apply(_ update: StoreEpisodeRows.Update, rows: StoreEpisodeRows) {
        if selectedIndexes != rows.selectedIndexes {
            selectedIndexes = rows.selectedIndexes
            selection = Set(selectedIndexes)
        }
        switch update {
        case .order(let changes):
            if let changes, changes.removed.isEmpty && changes.inserted.isEmpty {
                // Refill rows that were exposed while the committed order was pending.
                for (index, page) in pages {
                    let start = index * Self.pageSize
                    if page.values.count < min(Self.pageSize, rows.count - start) {
                        show(start, page: page, rows: rows, refresh: true, missingOnly: true)
                    }
                }
                return
            }
            let firstChange = [changes?.removed.first, changes?.inserted.first].compactMap { $0 }.min() ?? 0
            if rows.preservesReadingRows {
                remapPages(from: firstChange, rows: rows)
                return
            }
            for (index, page) in pages where (index + 1) * Self.pageSize > firstChange {
                page.task?.cancel()
                page.request &+= 1
                page.task = nil
                page.values = [:]
                rows.releaseReadingPage(start: index * Self.pageSize)
            }
            version &+= 1
        case .cells(let cells):
            for (index, page) in pages {
                let start = index * Self.pageSize
                if cells.intersects(integersIn: start..<start + Self.pageSize) {
                    page.revision &+= 1
                    show(start, page: page, rows: rows, refresh: true)
                }
            }
        case .selection:
            break
        }
    }

    private func remapPages(from first: Int, rows: StoreEpisodeRows) {
        let affected = pages.filter { ($0.key + 1) * Self.pageSize > first }
        var cached: [Int64: StoredReadingRow] = [:]
        for page in affected.values {
            for row in page.values.values { cached[row.rowID] = row }
        }
        var remapped: [Int: [Int: StoredReadingRow]] = [:]
        for (index, page) in affected {
            page.task?.cancel()
            page.request &+= 1
            page.task = nil
            let start = index * Self.pageSize
            let end = min(rows.count, start + Self.pageSize)
            let range = start..<max(start, end)
            let values = Dictionary(uniqueKeysWithValues: range.compactMap { position in
                cached[rows.order[position]].map { (position, $0) }
            })
            remapped[start] = values
            if page.values != values { page.values = values }
            if values.count < range.count { show(start, page: page, rows: rows, refresh: true, missingOnly: true) }
        }
        rows.remapReadingPages(remapped)
    }

    func select(_ indexes: Set<Int>, rows: StoreEpisodeRows) {
        let physical = IndexSet(indexes)
        selectedIndexes = physical
        selection = indexes
        rows.select(physical)
    }

    func type(_ text: String, at time: TimeInterval, rows: StoreEpisodeRows, anchor: Binding<RowAnchor?>) {
        let generation = rows.generation
        let preceding = typeTask
        typeTask = Task { [weak self] in
            await preceding?.value
            guard let self, !Task.isCancelled, rows.generation == generation else { return }
            let input = typing.input(text, at: time)
            guard let match = await rows.revealTitle(input.prefix, fallback: text, cycling: input.cycling) else {
                typing.useFallback(text)
                return
            }
            if match.usedFallback { typing.useFallback(text) }
            select([match.position], rows: rows)
            let start = match.position / Self.pageSize * Self.pageSize
            let end = min(rows.count, start + Self.pageSize)
            guard start < end, let id = await rows.readingRows(start..<end)?[match.position]?.id else { return }
            anchor.wrappedValue = RowAnchor(id: id, index: match.position)
        }
    }
}

/// SwiftUI's variable-height reading layout requests only the pages it mounts.
struct StoredReadingList: SwiftUI.View {
    let rows: StoreEpisodeRows
    let window: WindowModel
    let activate: ([String]) -> Void
    let menu: (Set<String>) -> EpisodeTableContextMenu.Presentation?
    var swipe: (@MainActor (String, EpisodeSwipeAction) -> EpisodeSwipeCommand?)?
    let rowAction: (String, NativeEpisodeTable.RowAction) -> Void
    var showsRowActions = true
    var isDownloaded: ((String) -> Bool)? = nil
    var podcast = false
    var playlistID: String?
    var playlistPlay = PlaylistPlay.keep
    var remove: (([String]) -> Void)?
    var drop: (([EpisodeTransfer], Int) -> Void)?
    var dropSlotView: ((EpisodeDropSlot) -> AnyView)?
    var dropSlotMenu: ((EpisodeDropSlot) -> EpisodeTableContextMenu.Presentation?)?
    var deleteCommand: (() -> Void)?
    var feedPullApp: ApplicationModel?
    @Environment(\.episodeSwipeSettings) private var episodeSwipes
    @State private var pages = ReadingEpisodePages()

    var body: some SwiftUI.View {
        let selection = Binding(get: { pages.selection }, set: { pages.select($0, rows: rows) })
        let anchor = window.listBinding(\.scrollAnchor)
        let allowAnchor = rows.canRestoreReadingAnchor
        List(selection: selection) {
            ForEach(0..<rows.displayedCount, id: \.self) { index in
                ReadingEpisodeCell(index: index, version: pages.version, pages: pages, rows: rows,
                    selected: pages.selection.contains(index), podcast: podcast, playlist: playlistID != nil, playlistPlay: playlistPlay,
                    rowAction: showsRowActions ? rowAction : nil, swipes: episodeSwipes, swipe: pages.selection.count < 2 ? swipe : nil, isDownloaded: isDownloaded,
                    drag: { dragProvider(at: index) }, dropSlotView: dropSlotView)
                    .tag(index)
            }
            .dropDestination(for: EpisodeTransfer.self) { values, index in drop?(values, index) }
        }
        .playbackBarScrollClearance()
        .contextMenu(forSelectionType: Int.self) { _ in
            EmptyView()
        } primaryAction: { resolve($0, perform: activate) }
        .onDeleteCommand(perform: deleteCommand ?? remove.map { remove in { resolve(pages.selection, perform: remove) } })
        .onCopyCommand {
            snapshotProviders(IndexSet(pages.selection))
        }
        .background(MacRowScroll(ids: [], anchor: anchor,
            countRows: { rows.count },
            idAtRow: { index in
                guard rows.dropSlot(at: index) == nil else { return nil }
                return rows.readingID(at: index) ?? pages.page(index).values[index]?.id
            },
            indexOfRow: { id in rows.canRestoreReadingAnchor ? rows.index(of: id) : nil },
            activateNative: { resolve(pages.selection, perform: activate); return !pages.selection.isEmpty },
            type: { text, time in pages.type(text, at: time, rows: rows, anchor: anchor) },
            allowAnchor: { allowAnchor }, selectAll: rows.selectAll,
            menuAtRow: { index, selected in
                if let slot = rows.dropSlot(at: index) { return dropSlotMenu?(slot) }
                guard let id = rows.readingID(at: index) ?? pages.page(index).values[index]?.id else { return nil }
                return menu(rows.menuIDs(clicked: id, row: index, selected: selected))
            }, feedPullApp: feedPullApp))
        .onChange(of: window.selection, initial: true) { _, ids in rows.syncSelection(ids) }
        .task(id: rows.generation) {
            pages.apply(.order(nil), rows: rows)
            let observer = rows.observe { pages.apply($0, rows: rows) }
            defer { rows.stopObserving(observer) }
            // Keep the observation scoped to this SwiftUI layout.
            let (updates, continuation) = AsyncStream<Void>.makeStream()
            defer { continuation.finish() }
            for await _ in updates {}
        }
    }

    private func resolve(_ indexes: Set<Int>, perform: @escaping ([String]) -> Void) {
        rows.performSelection(in: IndexSet(indexes), perform: perform)
    }

    private func dragProvider(at index: Int) -> NSItemProvider {
        guard let store = rows.store else { return NSItemProvider() }
        let snapshot = pages.selection.contains(index)
            ? rows.selectionSnapshot(in: IndexSet(pages.selection)) : rows.snapshotForRow(at: index)
        return store.readingDrag(snapshot: snapshot, generation: rows.generation, playlistID: playlistID)
    }

    private func snapshotProviders(_ indexes: IndexSet) -> [NSItemProvider] {
        guard let store = rows.store else { return [] }
        let generation = rows.generation
        let snapshot = rows.selectionSnapshot(in: indexes)
        guard !snapshot.indexes.isEmpty else { return [] }
        if let known = snapshot.knownIDs { return store.pasteboardProviders(ids: known) }
        return store.pasteboardProviders(snapshot: snapshot, generation: generation)
    }
}

private struct ReadingEpisodeCell: SwiftUI.View {
    let index: Int
    let version: Int
    let pages: ReadingEpisodePages
    let rows: StoreEpisodeRows
    let selected: Bool
    let podcast: Bool
    let playlist: Bool
    let playlistPlay: PlaylistPlay
    let rowAction: ((String, NativeEpisodeTable.RowAction) -> Void)?
    let swipes: EpisodeSwipeSettings
    let swipe: (@MainActor (String, EpisodeSwipeAction) -> EpisodeSwipeCommand?)?
    let isDownloaded: ((String) -> Bool)?
    let drag: () -> NSItemProvider
    let dropSlotView: ((EpisodeDropSlot) -> AnyView)?
    @Environment(\.episodeNavigationActions) private var episodeNavigationActions

    var body: some SwiftUI.View {
        let page = pages.page(index)
        let revision = page.revision
        Group {
            if let slot = rows.dropSlot(at: index), let content = dropSlotView?(slot) {
                content.selectionDisabled(slot.failure == nil)
            } else if let item = page.values[index] {
                MacReadingRow(isSelected: selected) {
                    HStack {
                        if let ordinal = item.ordinal { Text(ordinal).monospacedDigit() }
                        if !podcast {
                            ArtworkView(url: ShareLinks.web(item.summary.artworkURL), title: item.podcast, size: 32)
                        }
                        MacEpisodeRowTitle(
                            title: item.title,
                            podcast: item.podcast,
                            isSelected: selected,
                            isCurrentEntry: item.cursor,
                            openPodcast: !podcast ? item.summary.subscriptionID.flatMap { subID in
                                episodeNavigationActions?.openPodcast.map { open in { open(subID) } }
                            } : nil
                        )
                        Spacer()
                        if isDownloaded?(item.id) == true {
                            ReadingDownloadedMark().frame(width: 14, height: 14)
                        }
                        if let rowAction {
                            if !playlist {
                                Button { rowAction(item.id, .add) } label: {
                                    MacIconLabel(title: "Add to a Playlist", systemImage: "text.line.last.and.arrowtriangle.forward")
                                }
                            }
                            Button { rowAction(item.id, .play) } label: {
                                MacIconLabel(title: (playlist ? playlistPlay.rowLabel : .playNow).title, systemImage: "play.fill")
                            }
                        }
                    }.labelStyle(.iconOnly).buttonStyle(.borderless).macRowActions(isSelected: selected)
                } metadata: { item.metadata }
                .modifier(ReadingEpisodeSwipes(row: item, settings: swipes, resolve: swipe.map { resolve in
                    { @MainActor action in resolve(item.id, action) }
                }))
                .onDrag(drag)
            } else {
                Text("Loading Episode…").foregroundStyle(.secondary).frame(minHeight: 44)
            }
        }
        .task(id: [version, revision]) { pages.show(index, page: page, rows: rows) }
    }
}
private struct ReadingDownloadedMark: NSViewRepresentable {
    private static let symbolImage = NSImage(systemSymbolName: "arrow.down.circle.fill", accessibilityDescription: "Downloaded")

    func makeNSView(context: Context) -> NSImageView {
        let view = NSImageView()
        view.image = Self.symbolImage
        view.imageScaling = .scaleProportionallyUpOrDown
        view.setAccessibilityElement(true)
        view.setAccessibilityRole(.image)
        view.setAccessibilityLabel("Downloaded")
        return view
    }

    func updateNSView(_ view: NSImageView, context: Context) {}
}
#endif
