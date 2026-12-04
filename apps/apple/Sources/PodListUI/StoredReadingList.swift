#if os(macOS)
import AppKit
import PodListData
import PodListDomain
import SwiftUI

struct StoredReadingRow: Sendable {
    let id: String
    let title: String
    let podcast: String
    let metadata: String
    let cursor: Bool
    let ordinal: String?

    init(_ value: EpisodeSummary, edit: EpisodeListFactEdit?) {
        id = value.id
        title = value.title
        podcast = value.podcast
        cursor = value.isCursor
        ordinal = value.entryOrdinal?.formatted()
        if let finished = value.finishedAt {
            metadata = "Finished \(Presentation.timelineDate(finished))"
        } else {
            let state = EpisodeBadge(played: edit?.played ?? value.played, starred: edit?.starred ?? value.starred, fixedProgress: value.inProgress).text
            let length = value.duration.map(Presentation.time) ?? "—"
            if let position = value.entryPosition {
                metadata = "Position \(Presentation.time(position)) · Length \(length) · \(state)"
            } else {
                let published = value.published.map {
                    Date(timeIntervalSince1970: Double($0) / 1000).formatted(date: .abbreviated, time: .omitted)
                } ?? "—"
                metadata = "Published \(published) · Length \(length) · \(state)"
            }
        }
    }
}

@MainActor @Observable
private final class ReadingEpisodePage {
    var values: [Int: StoredReadingRow] = [:]
    @ObservationIgnored var task: Task<Void, Never>?
}

@MainActor @Observable
private final class ReadingEpisodePages {
    private static let pageSize = 40
    private(set) var version = 0
    private(set) var selection = Set<Int>()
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

    func show(_ index: Int, page: ReadingEpisodePage, rows: StoreEpisodeRows) {
        guard page.task == nil, page.values.isEmpty else { return }
        let start = index / Self.pageSize * Self.pageSize
        let end = min(rows.count, start + Self.pageSize)
        guard start < end else { return }
        let version = version
        page.task = Task { [weak self, weak page] in
            guard let page else { return }
            defer { page.task = nil }
            guard let content = await rows.readingRows(start..<end), self?.version == version else { return }
            page.values = content
            if let self, pages.count > 12 {
                let farthest = pages.keys.max { abs($0 - start / Self.pageSize) < abs($1 - start / Self.pageSize) }
                if let farthest { pages.removeValue(forKey: farthest)?.task?.cancel() }
            }
        }
    }

    func apply(_ update: StoreEpisodeRows.Update, rows: StoreEpisodeRows) {
        selection = Set(rows.selectedIndexes)
        switch update {
        case .order:
            for page in pages.values { page.task?.cancel(); page.values = [:] }
            pages.removeAll(keepingCapacity: true)
            version &+= 1
        case .selection, .cells:
            break
        }
    }

    func select(_ indexes: Set<Int>, rows: StoreEpisodeRows) {
        rows.select(IndexSet(indexes))
        selection = indexes
    }

    func type(_ text: String, at time: TimeInterval, rows: StoreEpisodeRows, anchor: Binding<RowAnchor?>) {
        let input = typing.input(text, at: time)
        let preceding = typeTask
        typeTask = Task { [weak self] in
            await preceding?.value
            guard let self, !Task.isCancelled,
                  let match = await rows.revealTitle(input.prefix, fallback: text, cycling: input.cycling) else { return }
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
    let rowAction: (String, NativeEpisodeTable.RowAction) -> Void
    var showsRowActions = true
    var playlistID: String?
    var remove: (([String]) -> Void)?
    var drop: (([EpisodeTransfer], Int) -> Void)?
    @State private var pages = ReadingEpisodePages()

    var body: some SwiftUI.View {
        let selection = Binding(get: { pages.selection }, set: { pages.select($0, rows: rows) })
        let anchor = window.listBinding(\.scrollAnchor)
        List(selection: selection) {
            ForEach(0..<rows.displayedCount, id: \.self) { index in
                ReadingEpisodeCell(index: index, version: pages.version, pages: pages, rows: rows,
                    selected: pages.selection.contains(index), playlist: playlistID != nil, rowAction: showsRowActions ? rowAction : nil)
                    .tag(index)
            }
            .dropDestination(for: EpisodeTransfer.self) { values, index in drop?(values, index) }
        }
        .playbackBarScrollClearance()
        .contextMenu(forSelectionType: Int.self) { indexes in
            if let clicked = indexes.first, let id = rows.readingID(at: clicked) ?? pages.page(clicked).values[clicked]?.id,
               let content = menu(rows.menuIDs(clicked: id, row: clicked, selected: IndexSet(indexes))) {
                EpisodeMenuItems(items: content.items).disabled(!content.enabled)
            }
        } primaryAction: { resolve($0, perform: activate) }
        .onDeleteCommand(perform: remove.map { remove in { resolve(pages.selection, perform: remove) } })
        .onCopyCommand {
            snapshotProviders(IndexSet(pages.selection))
        }
        .dragContainerSelection(rows.selection.ids)
        .dragContainer(for: EpisodeTransfer.self, itemID: \.dragID) { (ids: [String]) in
            ids.map { id in
                let summary = rows.summary(for: id)
                return EpisodeTransfer(episodes: [DraggedEpisode(episodeID: id, title: summary?.title ?? "Episode")],
                                       sourcePlaylistID: playlistID, title: summary?.title ?? "Episode",
                                       shareURL: ShareLinks.web(summary?.shareURL))
            }
        }
        .background(MacRowScroll(ids: [], anchor: anchor,
            countRows: { rows.count },
            idAtRow: { index in rows.readingID(at: index) ?? pages.page(index).values[index]?.id },
            indexOfRow: { id in rows.index(of: id) ?? (anchor.wrappedValue?.id == id ? anchor.wrappedValue?.index : nil) },
            activateNative: { resolve(pages.selection, perform: activate); return !pages.selection.isEmpty },
            type: { text, time in pages.type(text, at: time, rows: rows, anchor: anchor) }))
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
        guard let store = rows.store else { return }
        let generation = rows.generation
        let snapshot = rows.selectionSnapshot(in: IndexSet(indexes))
        Task {
            if let ids = try? await snapshot.resolve(using: store, generation: generation), !ids.isEmpty { perform(ids) }
        }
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
    let playlist: Bool
    let rowAction: ((String, NativeEpisodeTable.RowAction) -> Void)?

    var body: some SwiftUI.View {
        let page = pages.page(index)
        Group {
            if let item = page.values[index] {
                MacReadingRow(isSelected: selected) {
                    HStack {
                        if let ordinal = item.ordinal { Text(ordinal).monospacedDigit() }
                        MacEpisodeRowTitle(title: item.title, podcast: item.podcast, isSelected: selected, isCurrentEntry: item.cursor)
                        Spacer()
                        if let rowAction {
                            if !playlist {
                                Button { rowAction(item.id, .add) } label: {
                                    MacIconLabel(title: "Add to a Playlist", systemImage: "text.line.last.and.arrowtriangle.forward")
                                }
                            }
                            Button { rowAction(item.id, .play) } label: {
                                MacIconLabel(title: playlist ? "Play from Here" : "Play Now", systemImage: "play.fill")
                            }
                        }
                    }.labelStyle(.iconOnly).buttonStyle(.borderless).macRowActions(isSelected: selected)
                } metadata: { item.metadata }
                .episodeDragSource(item.id)
            } else {
                Text("Loading Episode…").foregroundStyle(.secondary).frame(minHeight: 44)
            }
        }
        .task(id: version) { pages.show(index, page: page, rows: rows) }
    }
}
#endif
