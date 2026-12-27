#if os(macOS)
import AppKit
import OSLog
import Observation
import PodListData
import PodListDomain

/// The first screen and complete list share the same physical row identities.
struct EpisodeRowChange: Equatable, Sendable {
    static let limit = 24
    let removed: IndexSet
    let inserted: IndexSet

    static func between(_ old: [Int64], _ new: [Int64]) -> Self? {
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

/// An AppKit command captures the physical selection without walking the
/// array on the main actor. Its IDs can be resolved even after the list moves.
struct StoreEpisodeSelectionSnapshot: Sendable {
    let order: [Int64]
    let indexes: IndexSet
    let knownIDs: [String]?
    var entryIDs: [String]? = nil
    var ignoredIndexes = IndexSet()

    @concurrent func rowIDs() async -> [Int64] {
        if indexes == IndexSet(order.indices) { return order }
        return indexes.compactMap { order.indices.contains($0) ? order[$0] : nil }
    }

    @concurrent func resolve(using store: EpisodeStore, generation: UInt64, includingSlots: Bool = false) async throws -> [String] {
        if let knownIDs { return knownIDs }
        if let entryIDs {
            var seen = Set<String>()
            let selected = includingSlots ? indexes : indexes.subtracting(ignoredIndexes)
            return selected.compactMap { index in
                guard entryIDs.indices.contains(index), seen.insert(entryIDs[index]).inserted else { return nil }
                return entryIDs[index]
            }
        }
        let rowIDs = await rowIDs()
        let result = try await store.identities(rowIDs: rowIDs, generation: generation)
        let ids = Dictionary(uniqueKeysWithValues: result.value.map { ($0.rowID, $0.id) })
        return rowIDs.compactMap { ids[$0] }
    }
}

@MainActor @Observable
final class StoreEpisodeRows: NativeEpisodeRows {
    struct Selection {
        var ids: [String] = []
        var facts: PodListData.EpisodeSelectionSummary?
        var detail: EpisodeDetail?
        var chapters: [ChapterRow] = []
        var summary: EpisodeSummary?
        var store: EpisodeStore?
        var playlistID: String?
        var allStarred: Bool { facts.map { $0.starred == ids.count } ?? (summary?.starred == true) }
        var allPlayed: Bool { facts.map { $0.played == ids.count } ?? (summary?.played == true) }
    }

    private(set) var displayedCount = 0
    private(set) var totalCount: Int?
    private(set) var loaded = false
    private(set) var selection = Selection()
    /// Pane visibility stays independent of detail reads and command availability.
    /// A same-list filter can change the rows before its selection is resolved.
    private(set) var hasInspectorSelection = false
    private(set) var selectedDropIDs = Set<String>()
    private(set) var hasSelectionCommand = false

    @ObservationIgnored private(set) var order: [Int64] = []
    @ObservationIgnored private var entryIDs: [String]?
    @ObservationIgnored private var dropBatches: [PlaylistDropBatch] = []
    @ObservationIgnored private var dropPlaylistID: String?
    @ObservationIgnored private var inlineSlots: [Int64: EpisodeDropSlot] = [:]
    @ObservationIgnored private var inlineIndexes = IndexSet()
    @ObservationIgnored private var visibleSummaries: [Int64: EpisodeSummary] = [:]
    @ObservationIgnored private var orderReadPending = false
    @ObservationIgnored private var orderVersion = 0
    @ObservationIgnored private var episodeListRevision: Int64?
    @ObservationIgnored private var openingRevision: Int64 = 0
    @ObservationIgnored private(set) var query: EpisodeListQuery?
    @ObservationIgnored private(set) var store: EpisodeStore?
    @ObservationIgnored private(set) var generation: UInt64 = 0
    @ObservationIgnored private(set) var copySequence = 0
    @ObservationIgnored private(set) var revision: Int64 = 0
    @ObservationIgnored private var minimumRevision: Int64 = 0
    @ObservationIgnored private weak var window: WindowModel?
    @ObservationIgnored private weak var database: LocalDatabase?
    // A new tab can render before run() starts. Views waiting on matches(_:)
    // must refresh when this changes, even if they haven't read loaded yet.
    private var origin: WindowModel.RestorationOrigin?
    @ObservationIgnored private var refreshTask: Task<Void, Never>?
    @ObservationIgnored private var fillTask: Task<Void, Never>?
    @ObservationIgnored private var selectionTask: Task<Void, Never>?
    @ObservationIgnored private(set) var selectedIndexes = IndexSet()
    @ObservationIgnored private var selectionPositions: [String: Int] = [:]
    private var ready = true
    @ObservationIgnored private var screenPending = false
    @ObservationIgnored private var externalSelectionRevision: Int64?
    @ObservationIgnored private var publisherSelectionOwner: WindowModel.ListID?
    @ObservationIgnored private var selectionTarget = SelectionTarget.ids([])
    @ObservationIgnored private var selectionPending = false
    @ObservationIgnored private var boundSelection = Set<String>()
    @ObservationIgnored private var resolvedIDs = Set<String>()
    @ObservationIgnored private var expiryRefreshPending = false
    @ObservationIgnored private weak var editor: PlaylistEditingModel?
    @ObservationIgnored private var editorObservation: UUID?

    #if DEBUG
    @ObservationIgnored var beforeSelectionRead: (() async -> Void)?
    /// Brackets the selected Episode's detail read, whether or not its result is kept.
    @ObservationIgnored var beforeDetailRead: ((String) async -> Void)?
    @ObservationIgnored var afterDetailRead: ((String) -> Void)?
    @ObservationIgnored var beforeOrderRead: (() async -> Void)?
    @ObservationIgnored var beforeViewportRead: (() async -> Void)?
    @ObservationIgnored var beforeChangeSubscription: (() async -> Void)?
    @ObservationIgnored var changeSubscriptionReady: (() -> Void)?
    // The test can observe the publication alongside the table's observer.
    @ObservationIgnored var didPublishOrder: (() -> Void)?
    func waitForViewport() async { await fillTask?.value }
    #endif

    private enum SelectionTarget {
        case ids(Set<String>)
        case physical(StoreEpisodeSelectionSnapshot)
        case all
    }
    @ObservationIgnored private var clock: EpisodeCountClock?
    @ObservationIgnored private var syncing = false
    @ObservationIgnored private var expiryTask: Task<Void, Never>?
    @ObservationIgnored private var playingTask: Task<Void, Never>?
    @ObservationIgnored private var selectionByIndex: [Int: EpisodeRowIdentity] = [:]
    @ObservationIgnored private var visibleIDs: [Int64: String] = [:]
    @ObservationIgnored private var readingPositions: [Int: [String: (index: Int, rowID: Int64)]] = [:]
    @ObservationIgnored private var readingCheckPending = false
    @ObservationIgnored private(set) var preservesReadingRows = false
    @ObservationIgnored private var readingSummaries: [Int: [Int64: EpisodeSummary]] = [:]
    @ObservationIgnored private var visiblePositions: [String: Int] = [:]
    @ObservationIgnored private var summaries = EpisodeSummaryCache()
    @ObservationIgnored private var completeOrder = false
    @ObservationIgnored private var fillRange: Range<Int>?
    @ObservationIgnored private var event: ((Update) -> Void)?
    @ObservationIgnored private var observer: UUID?
    @ObservationIgnored private var playingID: String?

    // The editor serializes local intents. Keep the overlay until a reader sees its receipt.
    private enum IntentMembership { case query, projectingRemoval, projectedRemoval }
    @ObservationIgnored private var editInterval: OSSignpostIntervalState?
    @ObservationIgnored private var intent: (id: UUID, edits: [String: EpisodeListFactEdit], receipt: Int64?, membership: IntentMembership)?

    enum Update {
        case order(EpisodeRowChange?)
        case cells(IndexSet)
        case selection
    }

    var count: Int { order.count }

    func matches(_ window: WindowModel) -> Bool { window.restorationOrigin == origin }

    func keepsInspectorDuringFilterChange(in window: WindowModel) -> Bool {
        hasInspectorSelection && self.window === window && origin?.list == window.listID && !window.selection.isEmpty
    }

    func deactivate() {
        expiryTask?.cancel()
        generation &+= 1
        refreshTask?.cancel()
        fillTask?.cancel()
        selectionTask?.cancel()
        playingTask?.cancel()
        intent = nil
        endEditInterval()
        window = nil
        database = nil
        origin = nil
        query = nil
        entryIDs = nil
        inlineSlots = [:]
        inlineIndexes = []
        selectedDropIDs = []
        hasSelectionCommand = false
        store = nil
        replaceSelection(Selection())
        selectionTarget = .ids([])
        selectionPending = false
        boundSelection = []
        resolvedIDs = []
        selectedIndexes = []
        selectionByIndex = [:]
        selectionPositions = [:]
        visibleIDs = [:]
        visibleSummaries = [:]
        visiblePositions = [:]
        readingPositions = [:]
        readingSummaries = [:]
        readingCheckPending = false
        preservesReadingRows = false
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

    func setDropBatches(_ batches: [PlaylistDropBatch], playlistID: String) {
        guard dropPlaylistID != playlistID || batches != dropBatches else { return }
        dropPlaylistID = playlistID
        dropBatches = batches
        if case let .playlist(id, _) = query, id == playlistID, !batches.isEmpty || !inlineSlots.isEmpty {
            refresh(firstScreen: !loaded)
        }
    }

    func dropSlot(at index: Int) -> EpisodeDropSlot? {
        order.indices.contains(index) ? inlineSlots[order[index]] : nil
    }

    func boundaryID(at index: Int) -> String? {
        guard order.indices.contains(index) else { return nil }
        var position = index
        while inlineIndexes.contains(position) { position += 1 }
        return id(at: position)
    }

    func anchorID(at index: Int) -> String? {
        dropSlot(at: index) == nil ? id(at: index) : nil
    }

    func dropIDs(in indexes: IndexSet) -> Set<String> {
        Set(indexes.intersection(inlineIndexes).compactMap(id(at:)))
    }

    func id(at index: Int) -> String? {
        guard order.indices.contains(index) else { return nil }
        return entryIDs?[index] ?? visibleIDs[order[index]] ?? selectionByIndex[index]?.id ?? readingSummary(rowID: order[index])?.id
    }
    func index(of id: String) -> Int? {
        if let index = visiblePositions[id] ?? selectionPositions[id] { return index }
        return readingPositions.values.lazy.compactMap { page -> Int? in
            guard let position = page[id], self.order.indices.contains(position.index),
                  self.order[position.index] == position.rowID else { return nil }
            return position.index
        }.first
    }

    private func readingSummary(rowID: Int64) -> EpisodeSummary? {
        readingSummaries.values.lazy.compactMap { $0[rowID] }.first
    }
    func indexes(for selection: Set<String>) -> IndexSet {
        if selection == resolvedIDs { return selectedIndexes }
        return IndexSet(selection.compactMap { visiblePositions[$0] })
    }
    func summary(for id: String) -> EpisodeSummary? { summaries[id] }
    func podcastName(at index: Int) -> String {
        id(at: index).flatMap { summaries[$0]?.podcast } ?? ""
    }
    func subscriptionID(at index: Int) -> String? {
        id(at: index).flatMap { summaries[$0]?.subscriptionID }
    }
    func episode(at index: Int) -> any NativeEpisodeRow {
        guard order.indices.contains(index) else { return StoreEpisodeRow(summary: nil, edits: nil) }
        let id = id(at: index)
        let summary = (visibleSummaries[order[index]] ?? readingSummary(rowID: order[index])).flatMap { $0.id == id ? $0 : nil }
        return StoreEpisodeRow(summary: summary, edits: id.flatMap { intent?.edits[$0] })
    }

    func run(_ query: EpisodeListQuery, database: LocalDatabase, window: WindowModel,
             ready: Bool = true, clock: EpisodeCountClock? = nil) async {
        let keepInspector = self.database === database && keepsInspectorDuringFilterChange(in: window)
        let pendingSelection: StoreEpisodeSelectionSnapshot?
        if self.window === window, self.database === database,
           origin?.list == window.restorationOrigin.list, window.selection == boundSelection, selectionPending,
           case let .physical(snapshot) = selectionTarget {
            pendingSelection = snapshot
        } else {
            pendingSelection = nil
        }
        generation &+= 1
        let generation = generation
        if self.database !== database { intent = nil; endEditInterval() }
        intent?.membership = .query
        self.query = query
        entryIDs = nil
        inlineSlots = [:]
        inlineIndexes = []
        selectedDropIDs = []
        hasSelectionCommand = false
        self.store = database.episodeStore
        self.window = window
        self.database = database
        self.ready = ready
        self.clock = clock
        expiryTask?.cancel()
        expiryRefreshPending = false
        origin = window.restorationOrigin
        refreshTask?.cancel()
        fillTask?.cancel()
        selectionTask?.cancel()
        minimumRevision = 0
        revision = 0
        orderReadPending = true
        openingRevision = 0
        episodeListRevision = nil
        boundSelection = window.selection
        externalSelectionRevision = nil
        selectionTarget = pendingSelection.map(SelectionTarget.physical) ?? .ids(boundSelection)
        selectionPending = pendingSelection != nil || !boundSelection.isEmpty
        resolvedIDs = []
        selectionByIndex = [:]
        selectionPositions = [:]
        selectedIndexes = []
        // Disable commands and discard stale details immediately. Retain only
        // the pane until applySelection confirms or rejects the new target.
        selection = Selection()
        if !keepInspector && hasInspectorSelection { hasInspectorSelection = false }
        visibleIDs = [:]
        visibleSummaries = [:]
        visiblePositions = [:]
        completeOrder = false
        readingPositions = [:]
        readingSummaries = [:]
        readingCheckPending = false
        preservesReadingRows = false
        summaries = EpisodeSummaryCache()
        playingTask?.cancel()
        if let playingID { loadPlaying(playingID) }
        loaded = false
        totalCount = nil
        screenPending = true
        fillRange = nil
        publishOrder([], change: nil, loaded: false)
        refresh(firstScreen: true)

        defer {
            if self.generation == generation {
                expiryTask?.cancel()
                refreshTask?.cancel()
                fillTask?.cancel()
                selectionTask?.cancel()
                playingTask?.cancel()
            }
        }
        #if DEBUG
        await beforeChangeSubscription?()
        #endif
        let subscription = await database.subscribeToLibraryChanges()
        // Subscription can see a committed page before the publication fence
        // allows a full order. Keep that page in the feed unless we opened on it.
        var cursor = max(revision, min(subscription.revision, database.episodeStore.publishedRevision))
        if current(generation), revision < cursor {
            minimumRevision = cursor
            refresh(firstScreen: !loaded)
        }
        #if DEBUG
        changeSubscriptionReady?()
        #endif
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
                guard changes.contains(where: { change in
                    Self.affectsRows(change) || query.usesEntryIdentity &&
                        (!change.stateParts.isDisjoint(with: ["entry_index", "playlist", "setting"]))
                }) || orderReadPending else { continue }
                minimumRevision = max(minimumRevision, through)
                refresh(firstScreen: !loaded)
            }
        }
    }

    func bindEditor(_ editor: PlaylistEditingModel?) {
        guard self.editor !== editor else { return }
        if let editorObservation { self.editor?.stopObservingEpisodeFacts(editorObservation) }
        self.editor = editor
        editorObservation = editor?.observeEpisodeFacts { [weak self] id, edits, receipt in
            guard let self, store != nil else { return }
            if edits.isEmpty { finish(id, receipt: receipt) } else { begin(id, edits: edits) }
        }
    }

    isolated deinit {
        if let editorObservation { editor?.stopObservingEpisodeFacts(editorObservation) }
    }

    private static func affectsRows(_ change: LibraryChanges) -> Bool {
        change.catalogueComplete || change.affectsEpisodeRows
    }

    private func current(_ generation: UInt64) -> Bool {
        self.generation == generation && !Task.isCancelled && window?.restorationOrigin == origin
    }

    func syncActivityChanged(_ syncing: Bool) {
        self.syncing = syncing
        guard !syncing, expiryRefreshPending, window?.restorationOrigin == origin else { return }
        refresh(firstScreen: !loaded)
    }

    private func scheduleExpiry(for query: EpisodeListQuery, count: Int, store: EpisodeStore, generation: UInt64) {
        guard count > 0, let clock, case let .view(view, now, _, _) = query, case .lastDays = view.filter.published else { return }
        expiryTask = Task { [weak self] in
            guard let result = try? await store.relativeViewExpiry(view.filter, now: now, generation: generation),
                  let deadline = result.value else { return }
            do { try await clock.sleepUntil(deadline) } catch { return }
            guard let self, current(generation) else { return }
            expiryRefreshPending = true
            if !syncing { refresh() }
        }
    }

    func setReady(_ ready: Bool) {
        guard self.ready != ready else { return }
        self.ready = ready
        if ready && completeOrder { refresh() }
    }

    private func refresh(firstScreen: Bool = false) {
        guard let store, let query else { return }
        // The displayed order already represents the intent until its write
        // commits. A refresh from the change feed can arrive before the receipt.
        if let intent, intent.membership == .projectingRemoval ||
            (intent.membership == .projectedRemoval && intent.receipt == nil) { return }
        let effectiveQuery: EpisodeListQuery
        if let clock, case let .view(view, _, search, displaySort) = query, case .lastDays = view.filter.published {
            effectiveQuery = .view(view, now: clock.now(), search: search, displaySort: displaySort)
        } else {
            effectiveQuery = query
        }
        expiryTask?.cancel()
        refreshTask?.cancel()
        orderReadPending = true
        let generation = generation
        let edits = intent?.edits ?? [:]
        let receipt = intent?.receipt
        refreshTask = Task { [weak self] in
            guard let self else { return }
            do {
                if firstScreen && screenPending && edits.isEmpty {
                    let screen = try await store.firstScreen(effectiveQuery, size: 40, generation: generation)
                    guard accepts(screen), !effectiveQuery.requiresPublishedRevision || screen.revision <= store.publishedRevision else { return }
                    // A fresh destination may open the partial catalogue that
                    // already exists. Further refreshes use the published fence.
                    openingRevision = max(openingRevision, screen.revision)
                    revision = screen.revision
                    episodeListRevision = screen.episodeListRevision
                    screenPending = false
                    if effectiveQuery.usesEntryIdentity { entryIDs = screen.value.map(\.id) }
                    let rowIDs = screen.value.map(\.rowID)
                    fill(screen, order: rowIDs, range: rowIDs.indices)
                    publishOrder(rowIDs, change: nil)
                }
                #if DEBUG
                await beforeOrderRead?()
                #endif
                let result: EpisodeQueryResult<[Int64]>
                let entryOrder: [String]?
                let slots: [Int64: EpisodeDropSlot]
                let slotIndexes: IndexSet
                let realCount: Int
                if effectiveQuery.usesEntryIdentity {
                    let entries = try await store.entryOrder(effectiveQuery, generation: generation)
                    let batches: [PlaylistDropBatch] = if case let .playlist(id, _) = effectiveQuery, id == dropPlaylistID { dropBatches } else { [] }
                    (result, entryOrder, slots, slotIndexes) = await Self.splitEntryOrder(entries, batches: batches)
                    realCount = entries.value.count
                } else {
                    result = try await store.order(effectiveQuery, generation: generation, edits: receipt == nil ? edits : [:])
                    entryOrder = nil
                    slots = [:]
                    slotIndexes = []
                    realCount = result.value.count
                }
                guard acceptsOrder(result) else { return }
                let oldOrder = order
                let oldEntryIDs = entryIDs
                // While the initial catalogue is partial, preserve the archived
                // anchor until its Episode arrives or the catalogue completes.
                let oldAnchor = ready && !publisherOwnsPosition ? window?.scrollAnchor : nil
                let oldAnchorRowID = oldAnchor.flatMap { anchor in
                    visiblePositions[anchor.id].flatMap { oldOrder.indices.contains($0) ? oldOrder[$0] : nil }
                }
                let anchorRowID: Int64?
                if let oldAnchor, oldAnchorRowID == nil, entryOrder == nil {
                    let identity = try await store.identities(ids: [oldAnchor.id], generation: generation)
                    guard identity.episodeListRevision == result.episodeListRevision else { return }
                    anchorRowID = identity.value.first?.rowID
                } else {
                    anchorRowID = oldAnchorRowID
                }
                let layout = await Self.updateLayout(old: oldOrder, new: result.value, anchorRowID: anchorRowID,
                                                     fallback: ready ? oldAnchor?.index : nil, anchorID: oldAnchor?.id, entryIDs: entryOrder, oldEntryIDs: oldEntryIDs, excluded: slotIndexes)
                let anchor: RowAnchor?
                if let index = layout.anchor {
                    let rowID = result.value[index]
                    if let entryOrder {
                        anchor = RowAnchor(id: entryOrder[index], index: index)
                    } else if let oldAnchor, rowID == anchorRowID {
                        anchor = RowAnchor(id: oldAnchor.id, index: index)
                    } else {
                        let identity = try await store.identities(rowIDs: [rowID], generation: generation)
                        guard identity.episodeListRevision == result.episodeListRevision else { return }
                        anchor = identity.value.first.map { RowAnchor(id: $0.id, index: index) }
                    }
                } else {
                    anchor = nil
                }
                guard acceptsOrder(result) else { return }
                let refreshReadingCells = episodeListRevision != result.episodeListRevision ||
                    (effectiveQuery.usesEntryIdentity && result.revision != revision)
                revision = result.revision
                orderReadPending = false
                episodeListRevision = result.episodeListRevision
                expiryRefreshPending = false
                if let receipt, revision >= receipt, intent?.receipt == receipt { intent = nil }
                let keepsFirstScreenPositions = !completeOrder && entryOrder == nil && result.value.starts(with: oldOrder)
                completeOrder = true
                if !publisherOwnsPosition, let anchor, window?.scrollAnchor == oldAnchor { window?.scrollAnchor = anchor }
                else if ready, !publisherOwnsPosition, result.value.isEmpty, window?.scrollAnchor == oldAnchor { window?.scrollAnchor = nil }
                if layout.change.map({ !$0.removed.isEmpty || !$0.inserted.isEmpty }) ?? true {
                    if !keepsFirstScreenPositions { visiblePositions = [:] }
                    if let anchor { visiblePositions[anchor.id] = anchor.index }
                    selectionByIndex = [:]
                    selectionPositions = [:]
                    selectedIndexes = []
                }
                if totalCount != realCount { totalCount = realCount }
                // A viewport request queued against the previous order is obsolete.
                fillTask?.cancel()
                fillRange = nil
                let changedSlots = slots != inlineSlots
                entryIDs = entryOrder
                inlineSlots = slots
                inlineIndexes = slotIndexes
                publishOrder(result.value, change: layout.change)
                preservesReadingRows = false
                scheduleExpiry(for: effectiveQuery, count: realCount, store: store, generation: generation)
                if !edits.isEmpty { endEditInterval() }
                if changedSlots { event?(.cells(slotIndexes)) }
                if let playingID, summaries[playingID] == nil { loadPlaying(playingID) }
                resolveSelection()
                readingCheckPending = readingCheckPending || refreshReadingCells
                if readingCheckPending { await compareReadingSummaries(store: store, query: effectiveQuery) }
            } catch {
                if current(generation) { loaded = true }
            }
        }
    }

    @concurrent private static func splitEntryOrder(_ result: EpisodeQueryResult<[EpisodeRowIdentity]>, batches: [PlaylistDropBatch])
        async -> (EpisodeQueryResult<[Int64]>, [String], [Int64: EpisodeDropSlot], IndexSet) {
        let layout = PlaylistInlineRows(entries: result.value, batches: batches)
        let indexes = batches.isEmpty ? IndexSet() : IndexSet(layout.order.indices.filter { layout.order[$0] < 0 })
        return (.init(revision: result.revision, generation: result.generation, value: layout.order,
                      episodeListRevision: result.episodeListRevision), layout.ids, layout.slots, indexes)
    }

    @concurrent private static func updateLayout(old: [Int64], new: [Int64], anchorRowID: Int64?, fallback: Int?,
                                                 anchorID: String?, entryIDs: [String]?, oldEntryIDs: [String]?, excluded: IndexSet)
        async -> (change: EpisodeRowChange?, anchor: Int?) {
        // A reused rowid can compare equal while its Entry identity changed.
        let change = old == new && oldEntryIDs != entryIDs ? nil : EpisodeRowChange.between(old, new)
        let exact = if let entryIDs { anchorID.flatMap { entryIDs.firstIndex(of: $0) } }
            else { anchorRowID.flatMap { new.firstIndex(of: $0) } }
        if let exact, !excluded.contains(exact) { return (change, exact) }
        guard let fallback, !new.isEmpty else { return (change, nil) }
        let nearest = min(max(0, fallback), new.count - 1)
        let next = (nearest..<new.count).first { !excluded.contains($0) }
        let previous = (0..<nearest).reversed().first { !excluded.contains($0) }
        return (change, next ?? previous)
    }

    private func accepts<T>(_ result: EpisodeQueryResult<T>) -> Bool {
        current(result.generation) && result.isCurrent(generation: generation, since: max(revision, minimumRevision))
    }

    private func acceptsOrder<T>(_ result: EpisodeQueryResult<T>) -> Bool {
        let published = store?.publishedRevision ?? 0
        return accepts(result) && (query?.requiresPublishedRevision == true ? result.revision <= published
            : result.episodeListRevision <= max(openingRevision, published))
    }

    private func acceptsMetadata<T>(_ result: EpisodeQueryResult<T>) -> Bool {
        current(result.generation) && result.episodeListRevision == episodeListRevision &&
            (query?.requiresPublishedRevision != true || (result.revision >= revision && result.revision <= (store?.publishedRevision ?? 0)))
    }

    private func publishOrder(_ rows: [Int64], change: EpisodeRowChange?, loaded: Bool = true) {
        if change.map({ !$0.removed.isEmpty || !$0.inserted.isEmpty }) ?? true { orderVersion &+= 1 }
        order = rows
        if displayedCount != rows.count { displayedCount = rows.count }
        if self.loaded != loaded { self.loaded = loaded }
        event?(.order(change))
        #if DEBUG
        didPublishOrder?()
        #endif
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
                #if DEBUG
                await self?.beforeViewportRead?()
                #endif
                let result = try await store.summaries(query, rowIDs: physical, generation: generation)
                guard let self, current(generation) else { return }
                guard acceptsMetadata(result), range.upperBound <= order.count, order[range].elementsEqual(physical) else {
                    fillRange = nil
                    return
                }
                let byRow = Dictionary(uniqueKeysWithValues: result.value.map { ($0.rowID, $0) })
                let changed = IndexSet(range.filter { index in
                    let row = order[index]
                    return visibleSummaries[row] != byRow[row]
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
        visibleSummaries = Dictionary(uniqueKeysWithValues: result.value.map { ($0.rowID, $0) })
        var positions: [String: Int] = [:]
        for index in range {
            if let id = visibleIDs[order[index]], positions[id] == nil { positions[id] = index }
        }
        visiblePositions = positions
        summaries.pin(Set(positions.keys), for: .visible)
        summaries.fill(result, generation: generation)
    }

    func readingID(at index: Int) -> String? { id(at: index) }

    func readingRows(_ range: Range<Int>, retaining retained: [Int: StoredReadingRow] = [:]) async -> [Int: StoredReadingRow]? {
        guard let store, let query, range.lowerBound >= 0, range.upperBound <= count else { return nil }
        let physical = Array(order[range])
        let retained = retained.filter { range.contains($0.key) && order[$0.key] == $0.value.rowID }
        let missing = retained.isEmpty ? physical : range.compactMap { retained[$0] == nil ? order[$0] : nil }
        let version = orderVersion
        guard let result = try? await store.summaries(query, rowIDs: missing, generation: generation),
              acceptsMetadata(result), orderVersion == version else { return nil }
        let fetched = await Self.renderReadingRows(result.value, order: physical, start: range.lowerBound, edits: intent?.edits ?? [:])
        guard !Task.isCancelled, acceptsMetadata(result), orderVersion == version else { return nil }
        let rendered = retained.merging(fetched) { _, latest in latest }
        cacheReadingPage(rendered, start: range.lowerBound)
        if readingSummaries.count > 12, let farthest = readingSummaries.keys.max(by: {
            abs($0 - range.lowerBound) < abs($1 - range.lowerBound)
        }) { releaseReadingPage(start: farthest) }
        summaries.fill(result, generation: generation)
        return rendered
    }

    private func compareReadingSummaries(store: EpisodeStore, query: EpisodeListQuery) async {
        let pages = readingSummaries
        guard !pages.isEmpty else { readingCheckPending = false; return }
        let version = orderVersion
        let generation = generation
        let ids = await Self.readingRowIDs(pages)
        guard let result = try? await store.summaries(query, rowIDs: ids, generation: generation),
              acceptsMetadata(result), orderVersion == version else { return }
        let changed = await Self.changedReadingPages(pages, summaries: result.value)
        guard acceptsMetadata(result), orderVersion == version else { return }
        readingCheckPending = false
        if !changed.isEmpty {
            summaries.fill(result, generation: generation)
            event?(.cells(changed))
        }
    }

    @concurrent private static func readingRowIDs(_ pages: [Int: [Int64: EpisodeSummary]]) async -> [Int64] {
        Array(Set(pages.values.flatMap(\.keys)))
    }

    @concurrent private static func changedReadingPages(_ pages: [Int: [Int64: EpisodeSummary]],
                                                        summaries: [EpisodeSummary]) async -> IndexSet {
        let byRow = Dictionary(uniqueKeysWithValues: summaries.map { ($0.rowID, $0) })
        return IndexSet(pages.compactMap { start, contents in
            contents.contains { byRow[$0.key] != $0.value } ? start : nil
        })
    }

    func releaseReadingPage(start: Int) {
        readingPositions[start] = nil
        readingSummaries[start] = nil
        summaries.pin([], for: .reading(start))
    }

    func remapReadingPages(_ pages: [Int: [Int: StoredReadingRow]]) {
        // Keep both sets of pins until the rows are registered at their destinations.
        for (start, values) in pages {
            let previous = readingPositions[start]?.keys.map { $0 } ?? []
            summaries.pin(Set(previous).union(values.values.map(\.id)), for: .reading(start))
        }
        for (start, values) in pages { cacheReadingPage(values, start: start) }
    }

    private func cacheReadingPage(_ values: [Int: StoredReadingRow], start: Int) {
        guard !values.isEmpty else { releaseReadingPage(start: start); return }
        readingPositions[start] = Dictionary(values.map { ($0.value.id, (index: $0.key, rowID: $0.value.rowID)) },
                                             uniquingKeysWith: { first, _ in first })
        readingSummaries[start] = Dictionary(uniqueKeysWithValues: values.values.map { ($0.rowID, $0.summary) })
        summaries.pin(Set(values.values.map(\.id)), for: .reading(start))
    }

    @concurrent private static func renderReadingRows(_ values: [EpisodeSummary], order: [Int64], start: Int,
                                                      edits: [String: EpisodeListFactEdit])
        async -> [Int: StoredReadingRow] {
        let byRowID = Dictionary(uniqueKeysWithValues: values.map { ($0.rowID, $0) })
        return Dictionary(uniqueKeysWithValues: order.enumerated().compactMap { offset, rowID in
            byRowID[rowID].map { (start + offset, StoredReadingRow($0, edit: edits[$0.id])) }
        })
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
                  let self, acceptsMetadata(result), playingID == id else { return }
            summaries.fill(result, generation: generation)
        }
    }

    func menuSelection(_ ids: Set<String>) -> Selection {
        if ids == resolvedIDs { return selection }
        if let id = ids.first, ids.count == 1 {
            return Selection(ids: [id], summary: summary(for: id), store: store)
        }
        return Selection(ids: ids.sorted { (index(of: $0) ?? .max) < (index(of: $1) ?? .max) }, store: store)
    }

    func menuIDs(clicked id: String, row: Int, selected indexes: IndexSet) -> Set<String> {
        if !selectionPending, indexes.contains(row), indexes == selectedIndexes, resolvedIDs.contains(id) { return resolvedIDs }
        return [id]
    }

    var publisherOwnsPosition: Bool {
        guard let origin else { return false }
        return publisherSelectionOwner == origin.list
    }

    var canRestoreReadingAnchor: Bool { ready && !publisherOwnsPosition }

    func setPublisherSelection(_ external: Bool, for list: WindowModel.ListID) {
        if external {
            publisherSelectionOwner = list
        } else if publisherSelectionOwner == list {
            publisherSelectionOwner = nil
            if origin?.list == list { refresh(firstScreen: !loaded) }
        }
    }

    func syncSelection(_ ids: Set<String>) {
        guard window?.restorationOrigin == origin, ids != boundSelection else { return }
        boundSelection = ids
        selectionTarget = .ids(ids)
        if case .playlist = query, !ids.isEmpty, let store, store.publishedRevision > revision {
            externalSelectionRevision = store.publishedRevision
            minimumRevision = max(minimumRevision, store.publishedRevision)
            if !orderReadPending { refresh(firstScreen: !loaded) }
        } else { externalSelectionRevision = nil }
        resolveSelection()
    }

    func hasNativeSelection(in indexes: IndexSet) -> Bool {
        if selectionPending {
            switch selectionTarget {
            case let .physical(snapshot): return !snapshot.indexes.isEmpty
            case .all: return false
            case .ids: break
            }
        }
        return !indexes.isEmpty
    }

    func selectionSnapshot(in indexes: IndexSet) -> StoreEpisodeSelectionSnapshot {
        if selectionPending {
            switch selectionTarget {
            case let .physical(snapshot): return snapshot
            case .all: return snapshot(at: [])
            case .ids: break
            }
        }
        return snapshot(at: indexes)
    }

    @discardableResult
    func performSelection(in indexes: IndexSet, requiresCurrentList: Bool = true,
                          beforeRead: (() async -> Void)? = nil, perform: @escaping ([String]) -> Void) -> Task<Void, Never>? {
        guard !requiresCurrentList || current(generation) else { return nil }
        let snapshot = selectionSnapshot(in: indexes)
        if let ids = snapshot.knownIDs {
            if !ids.isEmpty { perform(ids) }
            return nil
        }
        guard let store else { return nil }
        let generation = generation
        return Task { [weak self] in
            await beforeRead?()
            guard let ids = try? await snapshot.resolve(using: store, generation: generation), !ids.isEmpty,
                  !requiresCurrentList || self?.current(generation) == true else { return }
            perform(ids)
        }
    }

    func beginCopy() -> Int {
        copySequence &+= 1
        return copySequence
    }

    private func snapshot(at indexes: IndexSet) -> StoreEpisodeSelectionSnapshot {
        let ignored = indexes.intersection(inlineIndexes)
        let known = indexes.count <= 40 && ignored.isEmpty ? indexes.compactMap(id(at:)) : []
        return StoreEpisodeSelectionSnapshot(order: order, indexes: indexes,
                                             knownIDs: known.count == indexes.count && Set(known).count == known.count ? known : nil, entryIDs: entryIDs, ignoredIndexes: ignored)
    }

    func snapshotForRow(at index: Int) -> StoreEpisodeSelectionSnapshot { snapshot(at: IndexSet(integer: index)) }

    func dragSnapshot(at index: Int) -> StoredEpisodeDrag? {
        guard order.indices.contains(index) else { return nil }
        guard dropSlot(at: index) == nil else { return nil }
        let id = id(at: index)
        return StoredEpisodeDrag(rowID: order[index], id: id, summary: id.flatMap(summary(for:)),
                                 lookup: store?.pasteboardLookup)
    }

    func select(_ requested: IndexSet) {
        let indexes = requested.subtracting(IndexSet(inlineIndexes.filter { dropSlot(at: $0)?.failure == nil }))
        guard let window, window.restorationOrigin == origin else { return }
        boundSelection = window.selection
        externalSelectionRevision = nil
        let snapshot = snapshot(at: indexes)
        selectedIndexes = indexes
        if hasSelectionCommand != !indexes.isEmpty { hasSelectionCommand = !indexes.isEmpty }
        selectionTarget = .physical(snapshot)
        selectionPending = true
        if let ids = snapshot.knownIDs, query?.isHistory != true {
            let entries = zip(indexes, ids).map { index, id in
                (index, EpisodeRowIdentity(rowID: order[index], id: id))
            }
            applySelection(ResolvedSelection(entries), preserveMissing: false)
        }
        resolveSelection()
    }

    func waitForOrder() async { await refreshTask?.value }
    func waitForSelection() async { await selectionTask?.value }

    func selectAll() {
        guard let window, window.restorationOrigin == origin else { return }
        guard completeOrder else {
            boundSelection = window.selection
            selectionTarget = .all
            hasSelectionCommand = false
            selectionPending = true
            return
        }
        select(IndexSet(order.indices))
        if selectionPending { event?(.selection) }
    }

    private func resolveSelection() {
        guard let store, completeOrder else { return }
        selectionTask?.cancel()
        if let receipt = externalSelectionRevision, revision < receipt { return }
        let generation = generation
        let ordered = order
        let entryIDs = entryIDs
        let expected = orderVersion
        if case .all = selectionTarget {
            selectAll()
            return
        }
        let target = selectionTarget
        if case let .ids(ids) = target, ids.isEmpty {
            applySelection(ResolvedSelection([]), preserveMissing: false)
            return
        }
        // Keeping the target separate from the last resolved IDs lets the
        // next publication retry a pending request against its new order.
        let alreadyResolved: Bool
        if case let .ids(ids) = target { alreadyResolved = ids == resolvedIDs && !selectionPending && !selectedIndexes.isEmpty }
        else { alreadyResolved = false }
        selectionPending = !alreadyResolved
        selectionTask = Task { [weak self] in
            guard let self else { return }
            if !alreadyResolved {
                #if DEBUG
                await beforeSelectionRead?()
                #endif
                guard current(generation) else { return }
                if let entryIDs {
                    let ids: Set<String>
                    switch target {
                    case let .ids(requested): ids = requested
                    case let .physical(snapshot):
                        ids = Set((try? await snapshot.resolve(using: store, generation: generation, includingSlots: true)) ?? [])
                    case .all: return
                    }
                    let selected = await Self.locateEntries(ids, entryIDs: entryIDs, order: ordered)
                    guard current(generation), expected == orderVersion else { return }
                    applySelection(selected, preserveMissing: !ready || intent != nil)
                    await loadSelectionFacts(generation: generation)
                    return
                }
                let result: EpisodeQueryResult<[EpisodeRowIdentity]>?
                switch target {
                case let .ids(ids):
                    result = try? await store.identities(ids: ids, generation: generation)
                case let .physical(snapshot):
                    let rows = await snapshot.rowIDs()
                    result = try? await store.identities(rowIDs: rows, generation: generation)
                case .all:
                    return
                }
                guard let result, acceptsMetadata(result), expected == orderVersion else { return }
                let selected = await Self.locate(result.value, in: ordered)
                guard acceptsMetadata(result), expected == orderVersion else { return }
                if case .ids = target {
                    applySelection(selected, preserveMissing: !ready || intent != nil)
                } else {
                    applySelection(selected, preserveMissing: false)
                }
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
            positions = Dictionary(entries.map { ($0.1.id, $0.0) }, uniquingKeysWith: { first, _ in first })
            indexes = IndexSet(entries.map(\.0))
            var seen = Set<String>()
            ids = entries.compactMap { seen.insert($0.1.id).inserted ? $0.1.id : nil }
            idSet = seen
        }
    }

    @concurrent private static func locateEntries(_ ids: Set<String>, entryIDs: [String], order: [Int64]) async -> ResolvedSelection {
        ResolvedSelection(entryIDs.enumerated().compactMap { index, id in
            ids.contains(id) ? (index, EpisodeRowIdentity(rowID: order[index], id: id)) : nil
        })
    }

    @concurrent private static func locate(_ identities: [EpisodeRowIdentity], in order: [Int64]) async -> ResolvedSelection {
        let byRowID = Dictionary(uniqueKeysWithValues: identities.map { ($0.rowID, $0) })
        return ResolvedSelection(order.enumerated().compactMap { index, rowID in byRowID[rowID].map { (index, $0) } })
    }

    private func applySelection(_ selected: ResolvedSelection, preserveMissing: Bool, notify: Bool = true) {
        guard let window, window.restorationOrigin == origin else { return }
        if window.selection != boundSelection {
            syncSelection(window.selection)
            return
        }
        selectionByIndex = selected.byIndex
        selectionPositions = selected.positions
        selectedIndexes = selected.indexes
        if hasSelectionCommand != !selected.indexes.isEmpty { hasSelectionCommand = !selected.indexes.isEmpty }
        let slotIDs = dropIDs(in: selected.indexes)
        if selectedDropIDs != slotIDs { selectedDropIDs = slotIDs }
        let ids = slotIDs.isEmpty ? selected.ids : selected.ids.filter { !slotIDs.contains($0) }
        resolvedIDs = selected.idSet
        selectionPending = false
        let keepsWindowSelection = preserveMissing || publisherSelectionOwner == origin?.list
        if !keepsWindowSelection { selectionTarget = .ids(selected.idSet) }
        if selection.ids != ids || hasInspectorSelection != !ids.isEmpty {
            let playlistID: String? = if case let .playlist(id, _) = query { id } else { nil }
            replaceSelection(Selection(ids: ids, summary: ids.count == 1 ? summaries[ids[0]] : nil, store: store, playlistID: playlistID))
        }
        summaries.pin(ids.count <= 40 ? selected.idSet : [], for: .selected)
        if !keepsWindowSelection, window.selection != selected.idSet {
            boundSelection = selected.idSet
            window.selection = selected.idSet
            #if PODLIST_UI_TOUR
            if ids.count == 1 { TourResponseTiming.inspectorSelectionHandled(ids[0]) }
            #endif
        }
        if notify { event?(.selection) }
    }

    private func replaceSelection(_ next: Selection) {
        selection = next
        if hasInspectorSelection == next.ids.isEmpty { hasInspectorSelection = !next.ids.isEmpty }
    }

    /// Reads the selection's summary, detail and facts, then publishes what changed in one update,
    /// since every reader of `selection` re-runs on each write.
    private func loadSelectionFacts(generation: UInt64) async {
        guard let store, !selection.ids.isEmpty else { return }
        let ids = selection.ids
        let expected = revision
        var summary: EpisodeSummary??
        var detail: (value: EpisodeDetail?, chapters: [ChapterRow])?
        if ids.count == 1, let id = ids.first {
            let summaryRead: EpisodeQueryResult<[EpisodeSummary]>?
            if let query, query.usesEntryIdentity, let index = selectedIndexes.first, order.indices.contains(index) {
                summaryRead = try? await store.summaries(query, rowIDs: [order[index]], generation: generation)
            } else {
                summaryRead = try? await store.summaries(ids: [id], generation: generation)
            }
            if let result = summaryRead,
               acceptsMetadata(result), expected == revision, selection.ids == ids {
                summaries.fill(result, generation: generation)
                summary = .some(result.value.first)
            }
            #if DEBUG
            await beforeDetailRead?(id)
            defer { afterDetailRead?(id) }
            #endif
            if let result = try? await store.detail(id, generation: generation),
               acceptsMetadata(result), expected == revision, selection.ids == ids,
               selection.detail?.episode != result.value?.episode ||
                selection.detail?.websiteURL != result.value?.websiteURL ||
                selection.detail?.chaptersURL != result.value?.chaptersURL {
                let chapters = await Self.chapterRows(result.value?.episode.chapters ?? [])
                if acceptsMetadata(result) { detail = (result.value, chapters) }
            }
        }
        let facts = try? await store.selectionFacts(ids: ids, generation: generation)
        guard expected == revision, selection.ids == ids else { return }
        var updated = selection
        var changed = false
        if let summary, updated.summary != summary {
            updated.summary = summary
            changed = true
        }
        if let detail {
            updated.detail = detail.value
            updated.chapters = detail.chapters
            changed = true
        }
        if let facts, acceptsMetadata(facts), updated.facts != facts.value {
            updated.facts = facts.value
            changed = true
        }
        if changed { selection = updated }
    }

    @concurrent private static func chapterRows(_ chapters: [Chapter]) async -> [ChapterRow] {
        ChapterRow.rows(chapters)
    }

    func begin(_ id: UUID, edits: [String: EpisodeListFactEdit]) {
        guard !edits.isEmpty, window?.restorationOrigin == origin else { return }
        endEditInterval()
        editInterval = PerformanceSignposts.begin("EpisodeEditToVisible")
        intent = (id, edits, nil, .query)
        let removed = localViewRemovals(edits)
        if removed.isEmpty {
            refresh()
            event?(.cells(IndexSet(visiblePositions.values)))
            return
        }

        intent?.membership = .projectingRemoval
        refreshTask?.cancel()
        let generation = generation
        let rows = order
        refreshTask = Task { [weak self] in
            let remaining = await Self.removing(removed, from: rows)
            guard let self, current(generation), intent?.id == id, let window else { return }
            guard canRemapLocalSelection else {
                intent?.membership = .query
                refresh()
                return
            }
            intent?.membership = .projectedRemoval
            publishLocalRemoval(removed, remaining: remaining, window: window)
            endEditInterval()
            if intent?.receipt != nil { refresh() }
        }
    }

    private var canRemapLocalSelection: Bool {
        !selectionPending && selectedIndexes.count <= 40 && window?.selection == boundSelection
    }

    private func localViewRemovals(_ edits: [String: EpisodeListFactEdit]) -> IndexSet {
        guard completeOrder, canRemapLocalSelection, edits.count <= EpisodeRowChange.limit,
              case let .view(view, _, _, _) = query, view.limit.map({ $0 < 0 }) ?? true else { return [] }
        let filter = view.filter
        let requiresUnplayed = filter.played == .unplayed || filter.played == .inProgress
        // Only project explicit exclusions. SQL handles insertions, limit
        // backfill and membership that depends on other state or metadata.
        guard edits.values.allSatisfy({ edit in
            (requiresUnplayed && edit.played == true) || (filter.played == .played && edit.played == false) ||
                (edit.starred.map { filter.starred == !$0 } ?? false)
        }) else { return [] }
        return IndexSet(edits.keys.compactMap { id in
            guard let index = index(of: id), self.id(at: index) == id else { return nil }
            return index
        })
    }

    @concurrent private static func removing(_ removed: IndexSet, from rows: [Int64]) async -> [Int64] {
        var remaining: [Int64] = []
        remaining.reserveCapacity(rows.count - removed.count)
        var start = rows.startIndex
        for range in removed.rangeView {
            remaining.append(contentsOf: rows[start..<range.lowerBound])
            start = range.upperBound
        }
        remaining.append(contentsOf: rows[start...])
        return remaining
    }

    private func publishLocalRemoval(_ removed: IndexSet, remaining: [Int64], window: WindowModel) {
        func remap(_ index: Int) -> Int? {
            removed.contains(index) ? nil : index - removed.count(in: 0..<index)
        }
        if ready, let anchor = window.scrollAnchor {
            let oldIndex = min(max(0, index(of: anchor.id) ?? anchor.index), order.count - 1)
            let updated: RowAnchor?
            if remaining.isEmpty {
                updated = nil
            } else {
                let index = min(oldIndex - removed.count(in: 0..<oldIndex), remaining.count - 1)
                let neighborID = removed.rangeView.first { $0.contains(oldIndex) }.flatMap { range in
                    id(at: range.upperBound < order.count ? range.upperBound : range.lowerBound - 1)
                }
                // An unloaded neighbor can be resolved by the committed read.
                updated = RowAnchor(id: neighborID ?? anchor.id, index: index)
            }
            if updated != anchor { window.scrollAnchor = updated }
        }
        visiblePositions = visiblePositions.compactMapValues(remap)
        let selected = ResolvedSelection(selectedIndexes.compactMap { oldIndex in
            guard let index = remap(oldIndex), let identity = selectionByIndex[oldIndex] else { return nil }
            return (index, identity)
        })
        if selected.indexes != selectedIndexes {
            applySelection(selected, preserveMissing: true, notify: false)
        }
        fillTask?.cancel()
        fillRange = nil
        totalCount = remaining.count
        preservesReadingRows = true
        publishOrder(remaining, change: EpisodeRowChange(removed: removed, inserted: []))
    }

    func finish(_ id: UUID, receipt: Int64?) {
        guard intent?.id == id else { return }
        if let receipt {
            intent?.receipt = receipt
            minimumRevision = max(minimumRevision, receipt)
        } else {
            intent = nil
            endEditInterval()
            event?(.cells(IndexSet(visiblePositions.values)))
        }
        refresh()
    }

    private func endEditInterval() {
        PerformanceSignposts.end("EpisodeEditToVisible", editInterval)
        editInterval = nil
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
                                                     rowIDs: displayed, list: query, episodeIDs: entryIDs, generation: generation),
              acceptsMetadata(result), expected == orderVersion else { return nil }
        return result.value
    }
}

private struct StoreEpisodeRow: NativeEpisodeRow {
    let summary: EpisodeSummary?
    let edits: EpisodeListFactEdit?

    var id: String { summary?.id ?? "" }
    var actionID: String { id }
    var title: String { summary?.title ?? "Loading Episode…" }
    var tablePublished: Int64? { summary?.finishedAt ?? summary?.published }
    var durationText: String { summary?.duration.map(Presentation.time) ?? "—" }
    var badge: EpisodeBadge {
        EpisodeBadge(played: edits?.played ?? (summary?.played == true), starred: edits?.starred ?? (summary?.starred == true),
                     fixedProgress: summary?.inProgress == true)
    }
    var ordinal: Int? { summary?.entryOrdinal }
    var positionText: String { summary?.entryPosition.map(Presentation.time) ?? "—" }
    var isCursor: Bool { summary?.isCursor == true }
    var artworkURL: URL? { ShareLinks.web(summary?.artworkURL) }
}
#endif
