import Foundation
import Observation
import PodListData
import PodListDomain

public enum LibraryMessages {
    public static func failure(_ error: any Error) -> String {
        libraryFailure(error)
    }
}

public enum ViewNames {
    public static func problem(_ name: String, views: [PodListDomain.View], excluding id: String? = nil) -> String? {
        let clean = name.trimmingCharacters(in: .whitespacesAndNewlines)
        if clean.isEmpty { return "Enter a View name." }
        if let taken = views.first(where: { $0.id != id && $0.name.trimmingCharacters(in: .whitespacesAndNewlines).caseInsensitiveCompare(clean) == .orderedSame }) { return "The View name ‘\(taken.name)’ is already in use." }
        return nil
    }
}

public enum ViewEdits {
    public enum Field: Hashable { case minimumLength, maximumLength, show, published }
    public static func problems(_ view: PodListDomain.View) -> [Field: String] {
        var errors: [Field: String] = [:]
        let f = view.filter
        if let min = f.minDuration, !min.isFinite || min < 0 { errors[.minimumLength] = "Minimum length must be a nonnegative number of minutes." }
        if let max = f.maxDuration, !max.isFinite || max < 0 { errors[.maximumLength] = "Maximum length must be a nonnegative number of minutes." }
        if let min = f.minDuration, let max = f.maxDuration, min > max {
            errors[.minimumLength] = "Minimum length must not exceed Maximum length."
            errors[.maximumLength] = "Maximum length must be at least Minimum length."
        }
        if let limit = view.limit, limit < 1 { errors[.show] = "Episodes to show must be a positive whole number." }
        if case let .lastDays(days) = f.published, days < 1 { errors[.published] = "Published days must be positive." }
        if case let .between(from, to) = f.published, let from, let to, from > to { errors[.published] = "From must be before Through." }
        return errors
    }
    public static func problem(_ view: PodListDomain.View) -> String? {
        let errors = problems(view)
        return [.minimumLength, .maximumLength, .show, .published].compactMap { errors[$0] }.first
    }
}

/// Two activations of the same control; another interaction explicitly disarms it.
public struct UnsubscribeControl: Sendable {
    public private(set) var isArmed = false
    public init() {}
    public mutating func click() -> Bool {
        if isArmed { reset(); return true }
        isArmed = true; return false
    }
    public mutating func reset() { isArmed = false }
}

@MainActor @Observable
public final class LibraryEditingModel {
    public let source: PodcastLibrary
    public let scope: String
    public var error: String? { didSet { edits.announcements.error(error) } }
    public var notice: String? {
        get { edits.status }
        set { edits.showNotice(newValue) }
    }
    public var busy = false
    var groupsDroppedImport = false
    #if os(macOS)
    var pendingEpisodeDrops: [PendingEpisodeDrop] = [] {
        didSet { displayedDropRows = nil; dropSlots = Self.groupDropSlots(pendingEpisodeDrops) }
    }
    private var dropSlots: [String: [EpisodeDropSlot]] = [:]
    func playlistDropSlots(_ id: String) -> [EpisodeDropSlot] { dropSlots[id] ?? [] }

    private static func groupDropSlots(_ drops: [PendingEpisodeDrop]) -> [String: [EpisodeDropSlot]] {
        var groups: [String: [EpisodeDropSlot]] = [:]
        for drop in drops {
            groups[drop.playlistID, default: []].append(contentsOf: drop.slots.filter { !$0.committed })
        }
        return groups
    }

    @ObservationIgnored private var displayedDropRows: (list: EpisodeListProjection, playlistID: String, projection: PlaylistDropRows)?
    func playlistDropRows(_ list: EpisodeListProjection, playlistID: String) -> PlaylistDropRows {
        // Keep the view's dependency on the source array even when the projection is already cached.
        let batches = pendingEpisodeDrops
        if let cached = displayedDropRows, cached.list === list, cached.playlistID == playlistID {
            return cached.projection
        }
        let projection = PlaylistDropRows(list.rows, batches: batches, playlistID: playlistID)
        displayedDropRows = (list, playlistID, projection)
        return projection
    }
    var episodeDrop: EpisodeDropProgress?
    var failedEpisodeDrop: FailedEpisodeDrop?
    let podcastDiscovery = PodcastDiscoveryModel()
    @ObservationIgnored private(set) var searchViewDraftRevision = 0

    @discardableResult
    func stageSearchViewDraft(_ name: String?) -> Int {
        searchViewDraftRevision &+= 1
        setDraft(name ?? "", field: "searchView.name")
        setDraft(name == nil ? "" : "true", field: "searchView.open")
        return searchViewDraftRevision
    }
    #endif
    public var importName = ""
    public var importFeeds: [String] = []
    public var importExisting = 0
    public var importReady = false
    public var importPresented = false
    public var importResults: [String: String] = [:]
    @ObservationIgnored private var importSelectionVersion = 0
    @ObservationIgnored private var importTask: Task<Void, Never>?
    public private(set) var importCancellationRequested = false
    public private(set) var importPaused = false
    public var importCompleted = 0
    public var importTotal = 0
    public var importFailed: [String] = []
    public var importFailureReasons: [String: String] = [:]
    // A stored true means Settings reopened it; the default follows the loaded Library.
    private var gettingStartedEnabled: Bool
    private var gettingStartedReopened: Bool
    private var automaticIntroduction = false
    private var hasSubscriptions = false
    private var addFlows = 0
    public var showGettingStarted: Bool {
        get { gettingStartedEnabled && (gettingStartedReopened || automaticIntroduction) }
        set {
            gettingStartedEnabled = newValue; gettingStartedReopened = newValue
            defaults.set(newValue, forKey: key("gettingStarted"))
        }
    }
    public func beginAddingPodcasts() { addFlows += 1 }
    public func endAddingPodcasts() {
        addFlows = max(0, addFlows - 1)
        if addFlows == 0 && hasSubscriptions { automaticIntroduction = false }
    }
    public let edits: PlaylistEditingModel
    public var undoName: String? { edits.history.undo?.name }
    public var redoName: String? { edits.history.redo?.name }
    @ObservationIgnored private let db: LocalDatabase
    @ObservationIgnored private let defaults: UserDefaults
    @ObservationIgnored private let changed: @MainActor @Sendable () async -> Void
    @ObservationIgnored private let stateChanged: @MainActor @Sendable () async -> Void

    public init(database: LocalDatabase, source: PodcastLibrary, scope: String, defaults: UserDefaults = .standard, edits: PlaylistEditingModel? = nil,
                stateChanged: (@MainActor @Sendable () async -> Void)? = nil,
                changed: @escaping @MainActor @Sendable () async -> Void = {}) {
        self.edits = edits ?? PlaylistEditingModel(database: database, drafts: PlaylistDrafts(scope: scope, defaults: defaults),
                                                  externalChanged: changed, changed: stateChanged ?? changed)
        db = database; self.source = source; self.scope = scope; self.defaults = defaults; self.changed = changed
        self.stateChanged = stateChanged ?? changed
        let remembered = defaults.object(forKey: "PodList.\(scope).gettingStarted") as? Bool
        gettingStartedEnabled = remembered ?? true
        gettingStartedReopened = remembered == true
    }
    private func key(_ suffix: String) -> String { "PodList.\(scope).\(suffix)" }
    func storedDraft(_ field: String) -> String? { defaults.string(forKey: key("draft." + field)) }
    public func draft(_ field: String) -> String { storedDraft(field) ?? "" }
    public func endSession() { edits.endSession() }
    public func hasDraft(_ field: String) -> Bool { defaults.object(forKey: key("draft." + field)) != nil }
    public func clearDraft(_ field: String) { defaults.removeObject(forKey: key("draft." + field)) }
    public func setDraft(_ value: String, field: String) { defaults.set(value, forKey: key("draft." + field)) }
    public func reconcile(_ snapshot: LibrarySnapshot) {
        // A partial server read says nothing about emptiness. Keep the previous decision.
        guard snapshot.isReady else { return }
        hasSubscriptions = snapshot.subscriptions.contains(where: { $0.unsubscribedAt == nil })
        automaticIntroduction = !hasSubscriptions || (addFlows > 0 && automaticIntroduction)
    }
    public func initialize() async throws {
        // Only seed after the database is read, once per Library; an empty sync is not first run.
        let starters: [PodListDomain.View] = [
            .init(id: "starter-week", name: "New this week", filter: .init(published: .lastDays(days: 7), played: .unplayed), sort: .publishedDesc, limit: nil),
            .init(id: "starter-short", name: "Under 30 minutes", filter: .init(played: .unplayed, maxDuration: 1800), sort: .durationAsc, limit: nil),
            .init(id: "starter-starred", name: "Starred", filter: .init(starred: true), sort: .publishedDesc, limit: nil)
        ]
        if try await db.seedGettingStarted(starters, at: Self.now) { await stateChanged() }
    }
    private static var now: Int64 { Int64(Date().timeIntervalSince1970 * 1000) }
    public func edit(_ change: Change) async throws {
        let name: String
        switch change {
        case .setSubscriptionOverrides: name = "Subscription Settings"
        case .markSubscriptionPlayed: name = "Mark All Played"
        default: name = "Library Change"
        }
        if case let .markSubscriptionPlayed(id) = change {
            let episodes = try await db.episodeIDs(subscriptionID: id)
            guard await edits.markPlayed(episodes, played: true) else { throw SyncResponseFailure(edits.error ?? "Could not mark Episodes Played") }
        } else {
            guard await edits.edit([change], name: name, reload: true) else { throw SyncResponseFailure(edits.error ?? "Could not save edit") }
        }
    }
    public func savedView(_ id: String) async throws -> PodListDomain.View? { try await db.loadState().views.first { $0.id == id } }
    public func saveView(_ view: PodListDomain.View) async throws {
        try await commitView { try await $0.saveUniqueView(view, at: Self.now) }
    }

    func saveViewDraft(_ draft: ViewEditorDraft, creating: Bool) async throws {
        if !creating, draft.touched.isEmpty { return }
        try await commitView { try await $0.saveViewDraft(draft, creating: creating, at: Self.now) }
    }

    private func commitView(_ write: (LocalDatabase) async throws -> (previous: PodListDomain.View?, saved: PodListDomain.View)?) async throws {
        try await edits.performExternal(changesCatalogue: false) {
            let db = self.db
            guard let (previous, saved) = try await write(db) else { return nil }
            return NamedEdit(name: "Edit View", changes: [], reload: false, action: {
                if let previous { _ = try await db.saveUniqueView(previous, at: Self.now) }
                else { try await db.record(.deleteView(viewId: saved.id), at: Self.now) }
            }, inverseAction: { _ = try await db.saveUniqueView(saved, at: Self.now) })
        }
    }
    public func clearViewDrafts(_ id: String, creating: Bool) {
        for field in ["view.\(id)", "rename.\(id)", "limit.\(id)", "days.\(id)", "\(id).Minimum length (minutes)", "\(id).Maximum length (minutes)"] {
            clearDraft(field)
        }
        if creating { clearDraft("newViewID") }
    }
    public func deleteView(_ view: PodListDomain.View) async throws {
        try await edits.performExternal(changesCatalogue: false) {
            try await self.db.record(.deleteView(viewId: view.id), at: Self.now)
            let db = self.db
            return NamedEdit(name: "Delete View", changes: [], reload: false,
                action: { _ = try await db.saveUniqueView(view, at: Self.now) },
                inverseAction: { try await db.record(.deleteView(viewId: view.id), at: Self.now) })
        }
        notice = "Deleted View “\(view.name)”"
    }
    public func subscribe(_ feed: String) async throws {
        try await edits.performExternal {
            let sub = try await self.source.subscribe(feed), source = self.source
            return NamedEdit(name: "Subscribe", changes: [], reload: true,
                action: { try await source.unsubscribe(sub.id) }, inverseAction: { _ = try await source.subscribe(feed) }, message: "Subscribed to \(sub.title)")
        }
    }
    public func unsubscribe(_ sub: Subscription) async throws {
        try await edits.performExternal {
            try await self.source.unsubscribe(sub.id)
            let source = self.source
            return NamedEdit(name: "Unsubscribe", changes: [], reload: true,
                action: { _ = try await source.subscribe(sub.feedUrl) }, inverseAction: { try await source.unsubscribe(sub.id) }, message: "Unsubscribed from \(sub.title)")
        }
    }
    public func prepareEpisode(_ feed: String, guid: String) async throws -> String {
        let id = try await source.bringEpisode(feed, guid: guid)
        await changed()
        return id
    }
    public func bring(_ feed: String, guid: String, play: Bool, app: ApplicationModel) async throws {
        let id = try await prepareEpisode(feed, guid: guid)
        _ = await edits.add([id], placement: play ? .now : .last)
    }
    public func undo(restored: (@MainActor ([RestoredEntries]) -> Void)? = nil) async {
        await reverse(redo: false, restored: restored)
    }
    public func redo(restored: (@MainActor ([RestoredEntries]) -> Void)? = nil) async {
        await reverse(redo: true, restored: restored)
    }
    func reverse(redo: Bool, restored: (@MainActor ([RestoredEntries]) -> Void)?) async {
        await edits.reverse(redo: redo, restored: restored)
        error = edits.error
    }
    public func run(_ action: @escaping @MainActor () async throws -> Void) {
        run(origin: EditOrigin.current, action)
    }
    func run(origin: EditOrigin?, _ action: @escaping @MainActor () async throws -> Void) {
        EditOrigin.start(origin) { do { try await action(); self.error = nil } catch { self.error = LibraryMessages.failure(error) } }
    }
    public func selectOPML(_ xml: String, name: String) async {
        guard !busy else { return }
        do { await selectImportFeeds(try OPML.parse(xml), name: name) }
        catch {
            cancelImportSelection(); importName = name; importPresented = true
            self.error = LibraryMessages.failure(error)
        }
    }
    func selectImportFeeds(_ feeds: [String], name: String, droppedBatch: Bool = false, selectionError: String? = nil) async {
        guard !busy else { return }
        cancelImportSelection(); importName = name; importPresented = true; error = selectionError
        groupsDroppedImport = droppedBatch
        let version = importSelectionVersion
        do {
            let known = Set(try await db.readSubscriptions(activeOnly: true).map(\.feedUrl))
            guard version == importSelectionVersion, !busy else { return }
            importFeeds = feeds; importTotal = feeds.count
            importExisting = feeds.filter { known.contains($0) }.count; importReady = !feeds.isEmpty
        } catch { if version == importSelectionVersion { self.error = LibraryMessages.failure(error) } }
    }
    public func cancelImportSelection() {
        guard !busy else { return }
        groupsDroppedImport = false
        importSelectionVersion += 1
        importReady = false; importName = ""; importFeeds = []; importResults = [:]
        importTotal = 0; importCompleted = 0; importFailed = []; importFailureReasons = [:]
        importPaused = false; importCancellationRequested = false
        defaults.removeObject(forKey: key("opmlImport"))
    }
    /// Finish the current subscription transaction before stopping. Cancelling its
    /// network task could leave a server-side subscription with no recorded result.
    public func cancelImport() {
        guard busy, !importCancellationRequested else { return }
        importCancellationRequested = true; importPaused = true
        saveImport()
        notice = "Cancelling import after the current podcast. Completed imports will stay in the Library."
    }
    private struct ImportJournal: Codable {
        let name: String
        let feeds: [String]
        let results: [String: String]
        let failures: [String: String]
        let paused: Bool?
        var droppedBatch: Bool? = nil
    }
    private func saveImport() {
        if let data = try? JSONEncoder().encode(ImportJournal(name: importName, feeds: importFeeds, results: importResults, failures: importFailureReasons, paused: importPaused, droppedBatch: groupsDroppedImport)) {
            defaults.set(data, forKey: key("opmlImport"))
        }
    }
    public func resumeImport(restorePausedNotice: Bool = true) {
        guard !busy, importTask == nil, let data = defaults.data(forKey: key("opmlImport")),
              let job = try? JSONDecoder().decode(ImportJournal.self, from: data) else { return }
        groupsDroppedImport = job.droppedBatch == true
        importName = job.name; importFeeds = job.feeds; importResults = job.results
        importFailureReasons = job.failures; importFailed = job.feeds.filter { job.failures[$0] != nil }
        importTotal = job.feeds.count; importCompleted = job.results.count
        if job.paused == true {
            importPaused = true; importReady = importCompleted < importTotal
            if restorePausedNotice { notice = cancelledImportSummary }
            return
        }
        startImport(resuming: true)
    }
    public func startImport(resuming: Bool = false) {
        guard !busy, importTask == nil, resuming || importReady else { return }
        // This unstructured task belongs to the editor, not the sheet's lifetime.
        importReady = false; busy = true; importPaused = false; importCancellationRequested = false; saveImport()
        importTask = Task { await performImport(); importTask = nil }
    }
    public func importSelected() async {
        guard !busy, importReady else { return }
        busy = true; importReady = false; importPaused = false; importCancellationRequested = false
        await performImport()
    }
    private func performImport() async {
        error = nil; saveImport()
        defer { busy = false }
        do {
            if groupsDroppedImport {
                let group = DroppedSubscriptionEdit(), source = source
                // Serialize the whole batch with other edits. The successful subset
                // becomes one history step, including when some feeds fail.
                try await edits.performExternal {
                    try await self.performImportFeeds(group: group)
                    let subscriptions = group.subscriptions
                    guard !subscriptions.isEmpty else { return nil }
                    return NamedEdit(name: "Import Podcasts", changes: [], reload: true,
                        action: { for sub in subscriptions.reversed() { try await source.unsubscribe(sub.id) } },
                        inverseAction: { for sub in subscriptions { _ = try await source.subscribe(sub.feedUrl) } }, message: self.notice)
                }
            } else { try await performImportFeeds(group: nil) }
        } catch { self.error = LibraryMessages.failure(error) }
    }
    private func performImportFeeds(group: DroppedSubscriptionEdit?) async throws {
        var known = Set(try await db.readSubscriptions(activeOnly: true).map(\.feedUrl))
        for feed in importFeeds where importResults[feed] == nil {
            if importCancellationRequested { break }
            if known.contains(feed) { importResults[feed] = "Already in the Library" }
            else {
                do { try await subscribeImportedFeed(feed, group: group); known.insert(feed); importResults[feed] = "Added" }
                catch {
                    importResults[feed] = "Failed"; importFailed.append(feed)
                    importFailureReasons[feed] = LibraryMessages.failure(error)
                }
            }
            importCompleted = importResults.count; saveImport()
        }
        if importCancellationRequested {
            importReady = importCompleted < importTotal
            saveImport()
            notice = cancelledImportSummary
        } else {
            notice = importSummary
            defaults.removeObject(forKey: key("opmlImport"))
        }
        await changed()
    }
    private func subscribeImportedFeed(_ feed: String, group: DroppedSubscriptionEdit?) async throws {
        guard let group else { try await subscribe(feed); return }
        group.subscriptions.append(try await source.subscribe(feed))
        await changed()
    }
    private var importSummary: String {
        "Imported \(importResults.values.filter { $0 == "Added" }.count); already in the Library \(importResults.values.filter { $0 == "Already in the Library" }.count); failed \(importFailed.count)."
    }
    var cancelledImportSummary: String {
        "Import cancelled after \(importCompleted) of \(importTotal). \(importSummary) Completed imports remain in the Library."
            + (importCompleted < importTotal ? " Choose Import to continue the remaining podcasts." : "")
    }
    public func retryImport() async {
        guard !busy else { return }
        for feed in importFailed { importResults.removeValue(forKey: feed) }
        importFailed = []; importFailureReasons = [:]; importReady = true
        importCompleted = importResults.count
        await importSelected()
    }

}

extension LocalDatabase {
    /// Validation and write run without suspension, so two windows cannot create duplicate names.
    @discardableResult
    public func saveUniqueView(_ view: PodListDomain.View, at: Int64) throws -> (previous: PodListDomain.View?, saved: PodListDomain.View)? {
        let state = try loadState()
        return try saveUniqueView(view, in: state, at: at)
    }

    func saveViewDraft(_ draft: ViewEditorDraft, creating: Bool, at: Int64) throws -> (previous: PodListDomain.View?, saved: PodListDomain.View)? {
        let state = try loadState()
        if creating { return try saveUniqueView(draft.value, in: state, at: at) }
        guard let current = state.views.first(where: { $0.id == draft.value.id }) else {
            throw FormFailure(message: "This View was deleted.")
        }
        return try saveUniqueView(draft.merging(into: current), in: state, at: at)
    }

    private func saveUniqueView(_ view: PodListDomain.View, in state: State, at: Int64) throws -> (previous: PodListDomain.View?, saved: PodListDomain.View)? {
        var clean = view
        clean.name = view.name.trimmingCharacters(in: .whitespacesAndNewlines)
        let previous = state.views.first { $0.id == view.id }
        if previous == clean { return nil }
        if let problem = ViewEdits.problem(view) { throw FormFailure(message: problem) }
        if let problem = ViewNames.problem(view.name, views: state.views, excluding: view.id) { throw FormFailure(message: problem) }
        try record(.saveView(view: clean), at: at)
        return (previous, clean)
    }
}

/// Collect the successful subset while the shared edit serializer is held.
/// Existing subscriptions are skipped and never included in the inverse.
@MainActor private final class DroppedSubscriptionEdit {
    var subscriptions: [Subscription] = []
}
