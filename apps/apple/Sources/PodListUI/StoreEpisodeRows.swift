#if os(macOS)
import AppKit
import Observation
import PodListData
import PodListDomain

/// The first screen and complete list share the same physical row identities.
struct EpisodeRowChange: Equatable, Sendable {
    let removed: IndexSet
    let inserted: IndexSet

    static func between(_ old: [Int64], _ new: [Int64]) -> Self? {
        let limit = 24
        guard abs(old.count - new.count) <= limit else { return nil }
        var i = 0, j = 0
        var removed = IndexSet(), inserted = IndexSet()
        while i < old.count, j < new.count {
            if old[i] == new[j] {
                i += 1; j += 1
                continue
            }
            let remaining = limit - removed.count - inserted.count
            guard remaining > 0 else { return nil }
            if let next = new[j..<min(new.count, j + remaining + 1)].firstIndex(of: old[i]) {
                inserted.insert(integersIn: j..<next)
                j = next
            } else if let next = old[i..<min(old.count, i + remaining + 1)].firstIndex(of: new[j]) {
                removed.insert(integersIn: i..<next)
                i = next
            } else {
                return nil
            }
        }
        removed.insert(integersIn: i..<old.count)
        inserted.insert(integersIn: j..<new.count)
        guard removed.count + inserted.count <= limit else { return nil }
        return .init(removed: removed, inserted: inserted)
    }
}

@MainActor @Observable
final class StoreEpisodeRows: NativeEpisodeRows {
    struct Selection {
        var ids: [String] = []
        var facts: PodListData.EpisodeSelectionSummary?
        var detail: EpisodeDetail?
        var summary: EpisodeSummary?
        var store: EpisodeStore?
        var allStarred: Bool { facts.map { $0.starred == ids.count } ?? (summary?.starred == true) }
        var allPlayed: Bool { facts.map { $0.played == ids.count } ?? (summary?.played == true) }
    }

    private(set) var displayedCount = 0
    private(set) var totalCount: Int?
    private(set) var loaded = false
    private(set) var selection = Selection()

    @ObservationIgnored private(set) var order: [Int64] = []
    @ObservationIgnored private var orderVersion = 0
    @ObservationIgnored private(set) var query: EpisodeListQuery?
    @ObservationIgnored private(set) var store: EpisodeStore?
    @ObservationIgnored private(set) var generation: UInt64 = 0
    @ObservationIgnored private(set) var revision: Int64 = 0
    @ObservationIgnored private var minimumRevision: Int64 = 0
    @ObservationIgnored private weak var window: WindowModel?
    @ObservationIgnored private var origin: WindowModel.RestorationOrigin?
    @ObservationIgnored private var refreshTask: Task<Void, Never>?
    @ObservationIgnored private var fillTask: Task<Void, Never>?
    @ObservationIgnored private var selectionTask: Task<Void, Never>?
    @ObservationIgnored private(set) var selectedIndexes = IndexSet()
    @ObservationIgnored private var selectionPositions: [String: Int] = [:]
    @ObservationIgnored private var ready = true
    @ObservationIgnored private var screenPending = false
    @ObservationIgnored private var selectAllPending = false
    @ObservationIgnored private var now: Int64?
    @ObservationIgnored private var nextViewExpiry: Double?
    @ObservationIgnored private var playingTask: Task<Void, Never>?
    @ObservationIgnored private var selectionByIndex: [Int: EpisodeRowIdentity] = [:]
    @ObservationIgnored private var visibleIDs: [Int64: String] = [:]
    @ObservationIgnored private var visiblePositions: [String: Int] = [:]
    @ObservationIgnored private var summaries = EpisodeSummaryCache()
    @ObservationIgnored private var pendingSelection = Set<String>()
    @ObservationIgnored private var completeOrder = false
    @ObservationIgnored private var fillRange: Range<Int>?
    @ObservationIgnored private var event: ((Update) -> Void)?
    @ObservationIgnored private var observer: UUID?
    @ObservationIgnored private var playingID: String?

    // The editor serializes local intents. Keep the overlay until a reader sees its receipt.
    @ObservationIgnored private var intent: (id: UUID, edits: [String: EpisodeListFactEdit], receipt: Int64?)?

    enum Update {
        case order(EpisodeRowChange?)
        case cells(IndexSet)
        case selection
    }

    var count: Int { order.count }

    func matches(_ window: WindowModel) -> Bool { window.restorationOrigin == origin }

    func deactivate() {
        generation &+= 1
        refreshTask?.cancel()
        fillTask?.cancel()
        selectionTask?.cancel()
        playingTask?.cancel()
        window = nil
        origin = nil
        query = nil
        store = nil
        selection = Selection()
        pendingSelection = []
        selectedIndexes = []
        selectionByIndex = [:]
        selectionPositions = [:]
        visibleIDs = [:]
        visiblePositions = [:]
        summaries = EpisodeSummaryCache()
        totalCount = nil
        publishOrder([], change: nil, loaded: false)
    }

    func observe(_ handler: @escaping (Update) -> Void) -> UUID {
        let id = UUID()
        observer = id
        event = handler
        return id
    }

    func stopObserving(_ id: UUID) {
        guard observer == id else { return }
        observer = nil
        event = nil
    }

    func id(at index: Int) -> String? {
        guard order.indices.contains(index) else { return nil }
        return visibleIDs[order[index]] ?? selectionByIndex[index]?.id
    }
    func index(of id: String) -> Int? {
        visiblePositions[id] ?? selectionPositions[id]
    }
    func indexes(for selection: Set<String>) -> IndexSet {
        if selection == pendingSelection { return selectedIndexes }
        return IndexSet(selection.compactMap { visiblePositions[$0] })
    }
    func summary(for id: String) -> EpisodeSummary? { summaries[id] }
    func podcastName(at index: Int) -> String {
        id(at: index).flatMap { summaries[$0]?.podcast } ?? ""
    }
    func episode(at index: Int) -> any NativeEpisodeRow {
        let id = id(at: index)
        return StoreEpisodeRow(summary: id.flatMap { summaries[$0] }, edits: id.flatMap { intent?.edits[$0] })
    }

    func run(_ query: EpisodeListQuery, database: LocalDatabase, window: WindowModel,
             editor: PlaylistEditingModel? = nil, ready: Bool = true, nextViewExpiry: Double? = nil) async {
        generation &+= 1
        let generation = generation
        self.query = query
        self.store = database.episodeStore
        self.window = window
        self.ready = ready
        self.nextViewExpiry = nextViewExpiry
        now = nil
        origin = window.restorationOrigin
        refreshTask?.cancel()
        fillTask?.cancel()
        selectionTask?.cancel()
        intent = nil
        minimumRevision = 0
        revision = 0
        pendingSelection = window.selection
        selectionByIndex = [:]
        selectionPositions = [:]
        selectedIndexes = []
        selection = Selection()
        visibleIDs = [:]
        visiblePositions = [:]
        completeOrder = false
        summaries = EpisodeSummaryCache()
        playingTask?.cancel()
        if let playingID { loadPlaying(playingID) }
        loaded = false
        totalCount = nil
        screenPending = true
        selectAllPending = false
        fillRange = nil
        publishOrder([], change: nil, loaded: false)
        refresh(firstScreen: true)

        let observation = editor?.observeEpisodeFacts { [weak self] id, edits, receipt in
            guard let self, self.generation == generation else { return }
            if edits.isEmpty { finish(id, receipt: receipt) } else { begin(id, edits: edits) }
        }
        defer {
            if let observation { editor?.stopObservingEpisodeFacts(observation) }
            if self.generation == generation {
                refreshTask?.cancel()
                fillTask?.cancel()
                selectionTask?.cancel()
                playingTask?.cancel()
            }
        }
        let subscription = await database.subscribeToLibraryChanges()
        var cursor = subscription.revision
        // The reader may have opened its first snapshot before subscription.
        if current(generation), revision < cursor {
            minimumRevision = cursor
            refresh(firstScreen: !loaded)
        }
        for await _ in subscription.updates {
            guard current(generation) else { return }
            let batch = await database.libraryChanges(since: cursor, publishedOnly: true)
            guard current(generation) else { return }
            switch batch {
            case let .reset(to: through):
                cursor = through
                minimumRevision = max(minimumRevision, through)
                summaries.invalidate(through: through)
                visibleIDs = [:]
                refresh(firstScreen: !loaded)
            case let .changes(through, changes):
                cursor = through
                if changes.contains(where: \.catalogueComplete) { self.ready = true }
                guard changes.contains(where: Self.affectsRows) else { continue }
                minimumRevision = max(minimumRevision, through)
                refresh(firstScreen: !loaded)
            }
        }
    }

    private static func affectsRows(_ change: LibraryChanges) -> Bool {
        change.catalogueComplete || !change.insertedEpisodes.isEmpty || !change.updatedEpisodes.isEmpty || !change.deletedEpisodes.isEmpty ||
            !change.subscriptions.isEmpty || change.affectsEpisodeListFacts
    }

    private func current(_ generation: UInt64) -> Bool {
        self.generation == generation && !Task.isCancelled && window?.restorationOrigin == origin
    }

    func updateClock(_ now: Int64, expiry: Double?, syncing: Bool) {
        guard case let .view(view, _, _) = query, case .lastDays = view.filter.published,
              window?.restorationOrigin == origin else { return }
        self.now = now
        if !syncing, let nextViewExpiry, Double(now) > nextViewExpiry { refresh() }
        nextViewExpiry = expiry
    }

    func setReady(_ ready: Bool) {
        guard self.ready != ready else { return }
        self.ready = ready
        if ready && completeOrder { refresh() }
    }

    private func refresh(firstScreen: Bool = false) {
        guard let store, let query else { return }
        let effectiveQuery: EpisodeListQuery
        if let now, case let .view(view, _, search) = query {
            effectiveQuery = .view(view, now: now, search: search)
        } else {
            effectiveQuery = query
        }
        refreshTask?.cancel()
        let generation = generation
        let edits = intent?.edits ?? [:]
        let receipt = intent?.receipt
        refreshTask = Task { [weak self] in
            guard let self else { return }
            do {
                if firstScreen && screenPending && edits.isEmpty {
                    let screen = try await store.firstScreen(effectiveQuery, size: 40, generation: generation)
                    guard accepts(screen) else { return }
                    revision = screen.revision
                    screenPending = false
                    let rowIDs = screen.value.map(\.rowID)
                    fill(screen, order: rowIDs, range: rowIDs.indices)
                    publishOrder(rowIDs, change: nil)
                }
                let result = try await store.order(effectiveQuery, generation: generation, edits: receipt == nil ? edits : [:])
                guard accepts(result) else { return }
                let oldOrder = order
                // While the initial catalogue is partial, preserve the archived
                // anchor until its Episode arrives or the catalogue completes.
                let oldAnchor = window?.scrollAnchor
                let oldAnchorRowID = oldAnchor.flatMap { anchor in
                    visiblePositions[anchor.id].flatMap { oldOrder.indices.contains($0) ? oldOrder[$0] : nil }
                }
                let anchorRowID: Int64?
                if let oldAnchor, oldAnchorRowID == nil {
                    anchorRowID = try await store.identities(ids: [oldAnchor.id], generation: generation).value.first?.rowID
                } else {
                    anchorRowID = oldAnchorRowID
                }
                let layout = await Self.updateLayout(old: oldOrder, new: result.value, anchorRowID: anchorRowID,
                                                     fallback: ready ? oldAnchor?.index : nil)
                let anchor: RowAnchor?
                if let index = layout.anchor {
                    let rowID = result.value[index]
                    if let oldAnchor, rowID == anchorRowID {
                        anchor = RowAnchor(id: oldAnchor.id, index: index)
                    } else {
                        let id = try await store.identities(rowIDs: [rowID], generation: generation).value.first?.id
                        anchor = id.map { RowAnchor(id: $0, index: index) }
                    }
                } else {
                    anchor = nil
                }
                guard accepts(result) else { return }
                revision = result.revision
                if let receipt, revision >= receipt, intent?.receipt == receipt { intent = nil }
                completeOrder = true
                if let anchor, window?.scrollAnchor == oldAnchor { window?.scrollAnchor = anchor }
                else if ready, result.value.isEmpty, window?.scrollAnchor == oldAnchor { window?.scrollAnchor = nil }
                let selectionIDs = pendingSelection
                if layout.change.map({ !$0.removed.isEmpty || !$0.inserted.isEmpty }) ?? true {
                    visiblePositions = [:]
                    if let anchor { visiblePositions[anchor.id] = anchor.index }
                    selectionByIndex = [:]
                    selectionPositions = [:]
                    selectedIndexes = []
                }
                if totalCount != result.value.count { totalCount = result.value.count }
                // A viewport request queued against the previous order is obsolete.
                fillTask?.cancel()
                fillRange = nil
                publishOrder(result.value, change: layout.change)
                if selectAllPending { selectAll() }
                else if !selectionIDs.isEmpty { resolveSelection(ids: selectionIDs) }
            } catch {
                if current(generation) { loaded = true }
            }
        }
    }

    @concurrent private static func updateLayout(old: [Int64], new: [Int64], anchorRowID: Int64?, fallback: Int?)
        async -> (change: EpisodeRowChange?, anchor: Int?) {
        let change = EpisodeRowChange.between(old, new)
        let anchor = anchorRowID.flatMap { new.firstIndex(of: $0) }
            ?? fallback.flatMap { new.isEmpty ? nil : min(max(0, $0), new.count - 1) }
        return (change, anchor)
    }

    private func accepts<T>(_ result: EpisodeQueryResult<T>) -> Bool {
        current(result.generation) && result.isCurrent(generation: generation, since: max(revision, minimumRevision))
    }

    private func publishOrder(_ rows: [Int64], change: EpisodeRowChange?, loaded: Bool = true) {
        orderVersion &+= 1
        order = rows
        if displayedCount != rows.count { displayedCount = rows.count }
        if self.loaded != loaded { self.loaded = loaded }
        event?(.order(change))
    }

    func loadRows(_ range: Range<Int>) {
        let lower = max(0, range.lowerBound - 12)
        let upper = min(count, range.upperBound + 12, lower + 200)
        guard lower < upper, let store, let query else { return }
        if let fillRange, fillRange.lowerBound <= range.lowerBound, fillRange.upperBound >= range.upperBound { return }
        let range = lower..<upper
        fillRange = range
        let physical = Array(order[range])
        let generation = generation
        fillTask?.cancel()
        fillTask = Task { [weak self] in
            do {
                let result = try await store.summaries(query, rowIDs: physical, generation: generation)
                guard let self, accepts(result), range.upperBound <= order.count,
                      order[range].elementsEqual(physical) else { return }
                let changed = IndexSet(range.filter { index in
                    let offset = index - range.lowerBound
                    guard result.value.indices.contains(offset), result.value[offset].rowID == order[index] else { return true }
                    let summary = result.value[offset]
                    return summaries[summary.id] != summary
                })
                fill(result, order: order, range: range)
                event?(.cells(changed))
            } catch {
                guard let self, current(generation) else { return }
                fillRange = nil
            }
        }
    }

    private func fill(_ result: EpisodeQueryResult<[EpisodeSummary]>, order: [Int64], range: Range<Int>) {
        visibleIDs = Dictionary(uniqueKeysWithValues: result.value.map { ($0.rowID, $0.id) })
        var positions: [String: Int] = [:]
        for index in range {
            if let id = visibleIDs[order[index]] { positions[id] = index }
        }
        visiblePositions = positions
        summaries.pin(Set(positions.keys), for: .visible)
        summaries.fill(result, generation: generation)
    }

    func pinPlaying(_ id: String?) {
        guard id != playingID else { return }
        playingID = id
        playingTask?.cancel()
        summaries.pin(id.map { [$0] } ?? [], for: .playing)
        if let id { loadPlaying(id) }
    }

    private func loadPlaying(_ id: String) {
        guard let store else { return }
        summaries.pin([id], for: .playing)
        let generation = generation
        playingTask = Task { [weak self] in
            guard let result = try? await store.summaries(ids: [id], generation: generation),
                  let self, accepts(result), playingID == id else { return }
            summaries.fill(result, generation: generation)
        }
    }

    func menuSelection(_ ids: Set<String>) -> Selection {
        if ids == pendingSelection, selection.ids.count == ids.count { return selection }
        if let id = ids.first, ids.count == 1 {
            return Selection(ids: [id], summary: summary(for: id), store: store)
        }
        return Selection(ids: ids.sorted { (index(of: $0) ?? .max) < (index(of: $1) ?? .max) }, store: store)
    }

    func syncSelection(_ ids: Set<String>) {
        guard window?.restorationOrigin == origin, ids != pendingSelection else { return }
        selectAllPending = false
        resolveSelection(ids: ids)
    }

    func select(_ indexes: IndexSet) {
        guard window?.restorationOrigin == origin else { return }
        selectAllPending = false
        if indexes.count <= 40 {
            let known = indexes.compactMap(id(at:))
            if known.count == indexes.count {
                resolveSelection(ids: Set(known), indexes: indexes)
                return
            }
        }
        resolveSelection(indexes: indexes)
    }

    func selectedIDs(in indexes: IndexSet) -> [String] {
        if indexes == selectedIndexes { return selection.ids }
        return indexes.compactMap(id(at:))
    }

    func selectedIDSet(in indexes: IndexSet) -> Set<String> {
        if indexes == selectedIndexes && selection.ids.count == pendingSelection.count { return pendingSelection }
        return Set(selectedIDs(in: indexes))
    }

    func waitForSelection() async { await selectionTask?.value }

    func selectAll() {
        guard window?.restorationOrigin == origin, let store else { return }
        guard completeOrder else {
            selectAllPending = true
            return
        }
        selectAllPending = false
        let generation = generation
        let expected = orderVersion
        let ordered = order
        selectionTask?.cancel()
        selectionTask = Task { [weak self] in
            // During an optimistic edit the displayed order includes the overlay.
            let result = try? await store.identities(rowIDs: ordered, generation: generation)
            guard let self, let result, accepts(result), expected == orderVersion else { return }
            let selected = await Self.locate(result.value, in: ordered)
            guard accepts(result), expected == orderVersion else { return }
            applySelection(selected, preserveMissing: false)
            await loadSelectionFacts(generation: generation)
        }
    }

    private func resolveSelection(indexes: IndexSet) {
        guard let store else { return }
        let generation = generation
        let expected = orderVersion
        let ordered = order
        selectionTask?.cancel()
        selectionTask = Task { [weak self] in
            let rows = await Self.rowIDs(at: indexes, in: ordered)
            guard !Task.isCancelled, let result = try? await store.identities(rowIDs: rows, generation: generation),
                  let self, accepts(result), expected == orderVersion else { return }
            let selected = await Self.locate(result.value, in: ordered)
            guard accepts(result), expected == orderVersion else { return }
            applySelection(selected, preserveMissing: false)
            await loadSelectionFacts(generation: generation)
        }
    }

    private func resolveSelection(ids: Set<String>, indexes: IndexSet? = nil) {
        guard let store else { return }
        selectionTask?.cancel()
        let generation = generation
        let expected = orderVersion
        pendingSelection = ids
        if let indexes {
            let selected = indexes.compactMap { index in
                id(at: index).map { (index, EpisodeRowIdentity(rowID: order[index], id: $0)) }
            }
            applySelection(ResolvedSelection(selected), preserveMissing: false)
        } else if ids.isEmpty {
            applySelection(ResolvedSelection([]), preserveMissing: false)
            return
        }
        selectionTask = Task { [weak self] in
            guard let self else { return }
            if indexes == nil {
                guard let result = try? await store.identities(ids: ids, generation: generation),
                      accepts(result), expected == orderVersion else { return }
                let selected = await Self.locate(result.value, in: order)
                guard accepts(result), expected == orderVersion else { return }
                applySelection(selected, preserveMissing: !ready || intent != nil)
            }
            await loadSelectionFacts(generation: generation)
        }
    }

    private struct ResolvedSelection: Sendable {
        let byIndex: [Int: EpisodeRowIdentity]
        let positions: [String: Int]
        let indexes: IndexSet
        let ids: [String]
        let idSet: Set<String>

        init(_ entries: [(Int, EpisodeRowIdentity)]) {
            byIndex = Dictionary(uniqueKeysWithValues: entries)
            positions = Dictionary(uniqueKeysWithValues: entries.map { ($0.1.id, $0.0) })
            indexes = IndexSet(entries.map(\.0))
            ids = entries.map(\.1.id)
            idSet = Set(ids)
        }
    }

    @concurrent private static func rowIDs(at indexes: IndexSet, in order: [Int64]) async -> [Int64] {
        indexes.compactMap { order.indices.contains($0) ? order[$0] : nil }
    }

    @concurrent private static func locate(_ identities: [EpisodeRowIdentity], in order: [Int64]) async -> ResolvedSelection {
        let byRowID = Dictionary(uniqueKeysWithValues: identities.map { ($0.rowID, $0) })
        return ResolvedSelection(order.enumerated().compactMap { index, rowID in byRowID[rowID].map { (index, $0) } })
    }

    private func applySelection(_ selected: ResolvedSelection, preserveMissing: Bool) {
        selectionByIndex = selected.byIndex
        selectionPositions = selected.positions
        selectedIndexes = selected.indexes
        let ids = selected.ids
        if !preserveMissing { pendingSelection = selected.idSet }
        if selection.ids != ids {
            selection = Selection(ids: ids, summary: ids.count == 1 ? summaries[ids[0]] : nil, store: store)
        }
        summaries.pin(ids.count <= 40 ? selected.idSet : [], for: .selected)
        guard window?.restorationOrigin == origin else { return }
        if window?.selection != pendingSelection {
            window?.selection = pendingSelection
            #if PODLIST_UI_TOUR
            if ids.count == 1 { TourResponseTiming.inspectorSelectionHandled(ids[0]) }
            #endif
        }
        event?(.selection)
    }

    private func loadSelectionFacts(generation: UInt64) async {
        guard let store, !pendingSelection.isEmpty else { return }
        let ids = selection.ids
        let expected = revision
        if ids.count == 1, let id = ids.first {
            if let result = try? await store.summaries(ids: [id], generation: generation),
               accepts(result), expected == revision, selection.ids == ids {
                summaries.fill(result, generation: generation)
                if selection.summary != result.value.first { selection.summary = result.value.first }
            }
            if let result = try? await store.detail(id, generation: generation),
               accepts(result), expected == revision, selection.ids == ids {
                if selection.detail?.episode != result.value?.episode ||
                    selection.detail?.websiteURL != result.value?.websiteURL ||
                    selection.detail?.chaptersURL != result.value?.chaptersURL {
                    selection.detail = result.value
                }
            }
        }
        if let facts = try? await store.selectionFacts(ids: ids, generation: generation),
           accepts(facts), expected == revision, selection.ids == ids, selection.facts != facts.value {
            selection.facts = facts.value
        }
    }

    func begin(_ id: UUID, edits: [String: EpisodeListFactEdit]) {
        guard !edits.isEmpty, window?.restorationOrigin == origin else { return }
        intent = (id, edits, nil)
        refresh()
        event?(.cells(IndexSet(visiblePositions.values)))
    }

    func finish(_ id: UUID, receipt: Int64?) {
        guard intent?.id == id else { return }
        if let receipt {
            intent?.receipt = receipt
            minimumRevision = max(minimumRevision, receipt)
        } else {
            intent = nil
            event?(.cells(IndexSet(visiblePositions.values)))
        }
        refresh()
    }

    func revealTitle(_ prefix: String, fallback: String, cycling: Bool, selectedIndex: Int? = nil)
        async -> (position: Int, usedFallback: Bool)? {
        guard let store else { return nil }
        let generation = generation
        let expected = orderVersion
        let singleSelection = selectedIndex ?? (selectedIndexes.count == 1 ? selectedIndexes.first : nil)
        let position = cycling ? singleSelection : nil
        let displayed = order
        guard let result = try? await store.nextTitle(prefix: prefix, fallback: fallback, after: position,
                                                     rowIDs: displayed, generation: generation),
              accepts(result), expected == orderVersion else { return nil }
        return result.value
    }
}

private struct StoreEpisodeRow: NativeEpisodeRow {
    let summary: EpisodeSummary?
    let edits: EpisodeListFactEdit?

    var id: String { summary?.id ?? "" }
    var actionID: String { id }
    var title: String { summary?.title ?? "Loading Episode…" }
    var tablePublished: Int64? { summary?.published }
    var durationText: String { summary?.duration.map(Presentation.time) ?? "—" }
    var badge: EpisodeBadge {
        EpisodeBadge(played: edits?.played ?? (summary?.played == true), starred: edits?.starred ?? (summary?.starred == true),
                     fixedProgress: summary?.inProgress == true)
    }
    var ordinal: Int? { nil }
    var isCursor: Bool { false }
}
#endif
