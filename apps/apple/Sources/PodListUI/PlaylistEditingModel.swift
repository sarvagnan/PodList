import Foundation
import Observation
import PodListData
import PodListDomain

#if DEBUG || PODLIST_UI_TOUR
/// A one-shot latch the UI tour sets from its own process, or a test sets directly.
/// XCTest's runner is sandboxed and can't share files with the app, so the tour
/// posts a distributed notification without a payload.
final class TourInputSignal: @unchecked Sendable {
    static func entryUndoName(token: String) -> String { "app.podlist.uitour.entry-undo.\(token)" }
    private let lock = NSLock()
    private var fired = false
    private var observer: (any NSObjectProtocol)?

    init() {}
    #if os(macOS)
    init(distributedName: String) {
        observer = DistributedNotificationCenter.default().addObserver(
            forName: .init(distributedName), object: nil, queue: nil) { [weak self] _ in self?.fire() }
    }
    #endif
    deinit {
        #if os(macOS)
        if let observer { DistributedNotificationCenter.default().removeObserver(observer) }
        #endif
    }
    func fire() { lock.withLock { fired = true } }
    var isFired: Bool { lock.withLock { fired } }
}
#endif

#if PODLIST_UI_TOUR
import OSLog

enum TourEditHistoryTrace {
    private static let bundleID = Bundle.main.bundleIdentifier ?? ""
    private static let logger = Logger(subsystem: "app.podlist", category: "TourEditHistory")

    static func record(_ message: @autoclosure () -> String) {
        guard bundleID.hasPrefix("app.podlist.uitour.") else { return }
        let line = message()
        logger.notice("\(bundleID, privacy: .public) \(line, privacy: .public)")
    }
}
#endif

enum EditOrigin: Equatable, Sendable {
    case library(Destination?)
    case podcast(String)

    @TaskLocal static var current: Self?

    // Capture the destination at the UI action. An edit can suspend while the
    // person navigates or brings another Library window forward.
    @MainActor @discardableResult static func start(_ origin: Self?, _ action: @escaping @MainActor () async -> Void) -> Task<Void, Never> {
        Task { await $current.withValue(origin, operation: action) }
    }
}

public struct NamedEdit: Sendable {
    public var id = UUID()
    public let name: String
    public let changes: [Change]
    public let reload: Bool
    public var action: (@MainActor @Sendable () async throws -> Void)? = nil
    public var inverseAction: (@MainActor @Sendable () async throws -> Void)? = nil
    public var message: String? = nil
    var origin: EditOrigin? = nil
    var changesCatalogue = false
    // Play Now also changes the local transport. Other edits leave playback intent alone.
    var restorePlayback: Bool? = nil
}

/// Entries newly present after a successful Undo or Redo, in Playlist order.
public struct RestoredEntries: Equatable, Sendable {
    public let playlistID: String
    public let episodeIDs: [String]

    init(_ entries: RestoredPlaylistEntries) {
        playlistID = entries.playlistID
        episodeIDs = entries.episodeIDs
    }

    init(playlistID: String, episodeIDs: [String]) {
        self.playlistID = playlistID
        self.episodeIDs = episodeIDs
    }

    static func between(_ before: State, and after: State) -> [Self] {
        RestoredPlaylistEntries.between(before, and: after).map(Self.init)
    }
}

/// A cached server version can predate an upgrade. Retry the refused write once after a fresh health check.
@MainActor func retryWithCurrentServerVersion<T>(_ check: (@MainActor (Int) async throws -> Void)?,
                                                _ write: @MainActor () async throws -> T) async throws -> T {
    do { return try await write() } catch let required as ServerVersionRequired {
        guard let check else { throw required }
        do { try await check(required.minimum) } catch { throw required }
        return try await write()
    }
}

/// App-wide, session-scoped edit history. Playback reporting and sync are never undo steps.
@MainActor @Observable
public final class PlaylistEditingModel {
    public private(set) var history = EditHistory<NamedEdit>()
    struct PendingEdit: Equatable {
        let message: String
        // Keep the original deadline if navigation remounts the feedback row.
        let showAt = ContinuousClock.now.advanced(by: .milliseconds(500))
    }
    private(set) var pendingEdit: PendingEdit?
    public var busy: Bool { pendingEdit != nil }
    @ObservationIgnored let announcements = FeedbackAnnouncements()
    @ObservationIgnored var playPlacement: () -> PlayPlacement = { .preferred }
    @ObservationIgnored var playlistPlay: () -> PlaylistPlay = { .preferred }
    private(set) var feedbackNotice: EditingNotice?
    public private(set) var status: String? {
        get { feedbackNotice?.message }
        set { feedbackNotice = newValue.map { EditingNotice($0) }; announcements.status(newValue) }
    }
    public private(set) var error: String? { didSet { announcements.error(error) } }
    enum RetryKind { case edit, undo, redo }
    private(set) var retryKind: RetryKind?
    @ObservationIgnored private var retryAction: (@MainActor () async -> Void)?
    public var canRetry: Bool { error != nil && retryAction != nil && !busy && !ended }
    public func retryFailure() async { guard canRetry else { return }; await retryAction?() }
    public let drafts: PlaylistDrafts
    @ObservationIgnored private var ended = false
    @ObservationIgnored private let database: LocalDatabase
    @ObservationIgnored private let changed: @MainActor () async -> Void
    @ObservationIgnored private let externalChanged: @MainActor () async -> Void
    @ObservationIgnored private let donate: @MainActor (ActionDonation) -> Void
    @ObservationIgnored private var intentUndoTask: Task<Void, Never>?
    @ObservationIgnored private let player: @MainActor () -> PlaybackController?
    @ObservationIgnored private let checkPurgeSupport: @MainActor () async throws -> Void
    @ObservationIgnored private let checkServerVersion: @MainActor (Int) async throws -> Void

    public init(database: LocalDatabase, drafts: PlaylistDrafts,
                player: @escaping @MainActor () -> PlaybackController? = { nil },
                checkPurgeSupport: @escaping @MainActor () async throws -> Void = {},
                checkServerVersion: @escaping @MainActor (_ minimum: Int) async throws -> Void = { _ in },
                donate: @escaping @MainActor (ActionDonation) -> Void = { _ in },
                externalChanged: (@MainActor () async -> Void)? = nil,
                changed: @escaping @MainActor () async -> Void = {}) {
        self.database = database; self.drafts = drafts; self.donate = donate; self.player = player; self.changed = changed
        self.externalChanged = externalChanged ?? changed
        self.checkPurgeSupport = checkPurgeSupport
        self.checkServerVersion = checkServerVersion
    }
    public func endSession() {
        ended = true; history.clear(); retryAction = nil; retryKind = nil
        #if DEBUG || PODLIST_UI_TOUR
        tourUndoInput = nil
        tourUndoWait?.cancel()
        #endif
    }
    /// Share the same serialization and history for metadata requests and State edits.
    /// Return nil when a batch has no successful changes to undo.
    public func performExternal(recordHistory: Bool = true, changesCatalogue: Bool = true,
                                _ apply: @MainActor () async throws -> NamedEdit?) async throws {
        let origin = EditOrigin.current
        guard !busy else { throw DatabaseFailure(description: "An edit is already in progress. Try again.") }
        pendingEdit = PendingEdit(message: "Saving…")
        error = nil; retryAction = nil; retryKind = nil
        defer { pendingEdit = nil }
        do {
            if var step = try await apply() {
                step.origin = origin
                step.changesCatalogue = changesCatalogue
                if !ended, recordHistory { history.record(step) }
                status = step.message ?? step.name
            }
            await (changesCatalogue ? externalChanged : changed)()
            if changesCatalogue { player()?.refresh() }
        } catch { self.error = LibraryMessages.failure(error); throw error }
    }
    func showNotice(_ text: String?) { status = text }
    public var undoTitle: String { history.undo.map { "Undo \($0.name)" } ?? "Undo" }
    public var redoTitle: String { history.redo.map { "Redo \($0.name)" } ?? "Redo" }

    func historyTitle(at origin: EditOrigin?, redo: Bool = false) -> String? {
        let step = redo ? history.redo : history.undo
        guard let origin, step?.origin == origin else { return nil }
        return redo ? redoTitle : undoTitle
    }

    typealias EpisodeFactObserver = (UUID, [String: EpisodeListFactEdit], Int64?) -> Void
    @ObservationIgnored private var episodeFactObservers: [UUID: EpisodeFactObserver] = [:]

    func observeEpisodeFacts(_ observer: @escaping EpisodeFactObserver) -> UUID {
        let id = UUID()
        episodeFactObservers[id] = observer
        return id
    }

    func stopObservingEpisodeFacts(_ id: UUID) { episodeFactObservers[id] = nil }

    @discardableResult
    public func edit(_ changes: [Change], name: String, message: String? = nil, reload: Bool = false, undoManager: UndoManager? = nil) async -> Bool {
        await performEdit(name: name, message: message, reload: reload, start: false, undoManager: undoManager,
                          factChanges: changes) { _ in changes }
    }
    @discardableResult
    public func edit(name: String, message: String? = nil, reload: Bool = false, start: Bool = false, undoManager: UndoManager? = nil,
                     build: @escaping @Sendable (State) throws -> [Change]) async -> Bool {
        await performEdit(name: name, message: message, reload: reload, start: start, undoManager: undoManager, build: build)
    }

    private struct StalePlaylistEntry: Error {}
    /// What an edit that starts playback plays. `playlistID` is nil for the Active Playlist, and `place`
    /// for the Entry's own Position.
    private struct Pick { let episodeID: String; var playlistID: String?; var place: Double? }

    private func performEdit(name: String, message: String?, reload: Bool, start: Bool, pick: Pick? = nil, undoManager: UndoManager?,
                             notify: Bool = true,
                             capturePlayback: Bool = false,
                             factChanges: [Change]? = nil, playlistTarget: LocalDatabase.PlaylistEditTarget? = nil,
                             rewindChanged: ((RewindPreview?) -> Void)? = nil,
                             build: @escaping @Sendable (State) throws -> [Change]) async -> Bool {
        guard !busy, !ended else { return false }
        let origin = EditOrigin.current
        let grant: PlayGrant?
        if start, let pick, let player = player() {
            // This can wait for an answer to a question, so other edits go on.
            switch await player.ask(pick.episodeID, in: pick.playlistID, at: pick.place) {
            case let .play(granted): grant = granted
            case .elsewhere: return true
            case .dropped: return false
            }
        } else {
            grant = nil
        }
        var recorded = false
        defer {
            grant?.finish()
            if !recorded { player()?.giveUp(grant) }
        }
        guard !busy, !ended else { return false }
        pendingEdit = PendingEdit(message: "Saving…")
        error = nil; retryAction = nil; retryKind = nil
        defer { pendingEdit = nil }
        let intent = UUID()
        let facts = episodeFactObservers.isEmpty ? [:] : await Self.episodeFacts(factChanges ?? [])
        if !facts.isEmpty { for observer in episodeFactObservers.values { observer(intent, facts, nil) } }
        do {
            let action: @MainActor () async throws -> Void = {
                // Inside the player's queue, after any preceding pause or play has settled.
                let playback = capturePlayback ? self.player()?.wantsPlayback : nil
                let (inverse, revision) = try await self.database.reversibleEditWithRevision(
                    at: Self.now, changes: factChanges, playlistTarget: playlistTarget, build: build)
                if !facts.isEmpty { for observer in self.episodeFactObservers.values { observer(intent, [:], revision) } }
                if !inverse.isEmpty {
                    let step = NamedEdit(name: name, changes: inverse, reload: reload || start, origin: origin, restorePlayback: playback)
                    self.history.record(step)
                    if let undoManager { self.registerIntentUndo(undoManager, id: step.id, name: step.name, redo: false) }
                    if notify { self.status = message ?? name }
                }
            }
            let attempt: @MainActor () async throws -> Void = {
                if let player = self.player() { try await player.performUserEdit(reload: reload, start: start, grant: grant, at: pick?.place, action: action) }
                else { try await action() }
            }
            try await retryWithCurrentServerVersion(checkServerVersion, attempt)
            recorded = true
            await changed()
            return true
        } catch is StalePlaylistEntry {
            return false
        } catch let mismatch as RewindPreviewChanged {
            rewindChanged?(mismatch.preview)
            return false
        } catch {
            if !facts.isEmpty { for observer in episodeFactObservers.values { observer(intent, [:], nil) } }
            self.error = LibraryMessages.failure(error, operation: .playlistEdit)
            retryKind = .edit
            retryAction = { [weak self] in
                await EditOrigin.$current.withValue(origin) {
                    _ = await self?.performEdit(name: name, message: message, reload: reload, start: start, pick: pick, undoManager: undoManager,
                                                notify: notify, capturePlayback: capturePlayback, factChanges: factChanges, playlistTarget: playlistTarget, build: build)
                }
            }
            await changed(); return false
        }
    }
    @concurrent private static func episodeFacts(_ changes: [Change]) async -> [String: EpisodeListFactEdit] {
        var facts: [String: EpisodeListFactEdit] = [:]
        for change in changes {
            switch change {
            case let .setStar(id, starred): facts[id, default: .init()].starred = starred
            case let .finishEntry(id, _), let .markPlayed(id, _): facts[id, default: .init()].played = true
            case let .markUnplayed(id): facts[id, default: .init()].played = false
            default: break
            }
        }
        return facts
    }

    func canReverse(redo: Bool) -> Bool {
        !busy && !ended && (redo ? history.redo != nil : history.undo != nil)
    }

    public func reverse(redo: Bool = false, restored: (@MainActor ([RestoredEntries]) async -> Void)? = nil) async {
        await beginReverse(redo: redo, restored: restored)?.value
    }
    #if PODLIST_UI_TOUR
    private static var nextTourUndoInput: String? = {
        guard Bundle.main.bundleIdentifier?.hasPrefix("app.podlist.uitour.") == true,
              let token = ProcessInfo.processInfo.environment["PODLIST_UI_DELAY_ENTRY_UNDO"].flatMap(UUID.init(uuidString:)) else { return nil }
        return TourInputSignal.entryUndoName(token: token.uuidString)
    }()

    func prepareTourEntryUndoIfRequested() {
        guard let name = Self.nextTourUndoInput else { return }
        if prepareTourEntryUndo(waitingFor: TourInputSignal(distributedName: name)) { Self.nextTourUndoInput = nil }
    }
    #endif

    #if DEBUG || PODLIST_UI_TOUR
    @ObservationIgnored private var tourUndoInput: (stepID: UUID, ready: TourInputSignal)?
    @ObservationIgnored private var tourUndoWait: Task<Void, any Error>?

    @discardableResult func prepareTourEntryUndo(waitingFor ready: TourInputSignal) -> Bool {
        guard !busy, !ended, let step = history.undo, step.name == "Remove from Playlist" else { return false }
        tourUndoInput = (step.id, ready)
        return true
    }
    #endif

    private func beginReverse(redo: Bool, expectedID: UUID? = nil,
                              restored: (@MainActor ([RestoredEntries]) async -> Void)? = nil) -> Task<Void, Never>? {
        let candidate = redo ? history.redo : history.undo
        guard !busy, !ended, let step = candidate, expectedID == nil || expectedID == step.id else {
            #if PODLIST_UI_TOUR
            let rejection = ended ? "ended" : busy ? "busy" : candidate == nil ? "no step" : "step changed"
            TourEditHistoryTrace.record("beginReverse redo=\(redo) step=\(candidate?.name ?? "none") result=nil (\(rejection))")
            #endif
            return nil
        }
        #if PODLIST_UI_TOUR
        let trace = "beginReverse redo=\(redo) step=\(step.name) id=\(step.id)"
        TourEditHistoryTrace.record("\(trace) result=started")
        #endif
        pendingEdit = PendingEdit(message: redo ? "Redoing…" : "Undoing…")
        error = nil; retryAction = nil; retryKind = nil
        return Task { @MainActor [self] in
            defer { self.pendingEdit = nil }
            do {
                #if DEBUG || PODLIST_UI_TOUR
                if !redo, restored != nil, let input = self.tourUndoInput, input.stepID == step.id {
                    self.tourUndoInput = nil
                    // XCTest signals once it returns from typing, before it looks
                    // for feedback. The signal is a latch, so either order of
                    // arrival works. Keep the wait off the main actor while
                    // XCTest waits for the app to idle and send the next UI event.
                    let ready = input.ready
                    let wait = Task.detached(priority: .utility) {
                        while !ready.isFired {
                            try await Task.sleep(for: .milliseconds(50))
                        }
                    }
                    self.tourUndoWait = wait
                    defer { self.tourUndoWait = nil }
                    do { try await wait.value }
                    catch is CancellationError { return }
                    guard !self.ended else { return }
                    #if PODLIST_UI_TOUR
                    TourEditHistoryTrace.record("\(trace) tour Search input arrived")
                    #endif
                }
                #endif
                // Compare the committed states, including external Undo steps and
                // Clear on Played side effects. Failed reversals never reveal content.
                let before = restored == nil || step.action == nil ? nil : try? await self.database.loadState()
                let feedback = "\(redo ? "Redone" : "Undone"): \(step.name)"
                var restoredByUndo: [RestoredEntries]?
                let action: @MainActor () async throws -> Void = {
                    if let external = step.action, let inverse = step.inverseAction {
                        try await external()
                        self.history.completeReverse(with: NamedEdit(id: step.id, name: step.name, changes: [], reload: true, action: inverse, inverseAction: external, origin: step.origin, changesCatalogue: step.changesCatalogue), redo: redo)
                        self.status = feedback
                        return
                    }
                    let playback = step.restorePlayback == nil ? nil : self.player()?.wantsPlayback
                    let result = try await retryWithCurrentServerVersion(self.checkServerVersion) {
                        try await self.database.reverseEdit(step.changes, at: Self.now, collectRestoredEntries: restored != nil)
                    }
                    self.history.completeReverse(with: NamedEdit(id: step.id, name: step.name, changes: result.inverse,
                        reload: step.reload, origin: step.origin, restorePlayback: playback), redo: redo)
                    restoredByUndo = result.restoredEntries.map(RestoredEntries.init)
                    var messages = [feedback]
                    if !result.restoredPlaylistNames.isEmpty {
                        let names = result.restoredPlaylistNames.map { "“\($0)”" }.joined(separator: ", ")
                        messages.append("Restored Playlist \(names)")
                    }
                    messages += result.alreadyRestoredPlaylists.map { "“\($0.name)” is already restored." }
                    self.status = messages.joined(separator: " · ")
                }
                if step.action != nil { try await action() }
                else if let player = player() { try await player.performUserEdit(reload: step.reload, restorePlayback: step.restorePlayback, action: action) }
                else { try await action() }
                let externalRestoration: [RestoredEntries]?
                if let before, let after = try? await self.database.loadState() {
                    externalRestoration = RestoredEntries.between(before, and: after)
                } else {
                    externalRestoration = nil
                }
                await (step.changesCatalogue ? externalChanged : changed)()
                if step.changesCatalogue { player()?.refresh() }
                if !self.ended, let entries = restoredByUndo ?? externalRestoration { await restored?(entries) }
                #if PODLIST_UI_TOUR
                TourEditHistoryTrace.record("\(trace) result=success changes=\(step.changes.count)")
                #endif
            } catch {
                #if PODLIST_UI_TOUR
                TourEditHistoryTrace.record("\(trace) result=error \(LibraryMessages.failure(error))")
                #endif
                self.error = LibraryMessages.failure(error, operation: redo ? .redo : .undo)
                self.retryKind = redo ? .redo : .undo
                self.retryAction = { [weak self] in await self?.reverse(redo: redo, restored: restored) }
                await (step.changesCatalogue ? externalChanged : changed)()
            }
        }
    }

    /// The system holds only a reference to an existing history step, never another inverse.
    /// Matching the step prevents a stale Siri Undo from reversing a later menu edit.
    func registerIntentUndo(_ manager: UndoManager?, since previousID: UUID?) {
        guard let manager, let step = history.undo, step.id != previousID else { return }
        registerIntentUndo(manager, id: step.id, name: step.name, redo: false)
    }
    private func registerIntentUndo(_ manager: UndoManager, id: UUID, name: String, redo: Bool) {
        manager.registerUndo(withTarget: self) { [weak manager] editor in
            guard let manager, let task = editor.beginReverse(redo: redo, expectedID: id) else { return }
            // UndoManager collects Redo synchronously, while the existing edit serializes IO.
            editor.registerIntentUndo(manager, id: id, name: name, redo: !redo)
            editor.intentUndoTask = Task { @MainActor in
                await task.value
                if editor.error != nil { manager.removeAllActions(withTarget: editor) }
            }
        }
        manager.setActionName(name)
    }
    func settleIntentUndo() async { await intentUndoTask?.value }
    @discardableResult
    public func add(_ ids: [String], to target: String? = nil, newName: String? = nil, placement: Placement, at place: Double? = nil, undoManager: UndoManager? = nil,
                    preserveActiveCursor: Bool = false, preserveTargetCursor: Bool = false) async -> String? {
        guard !ids.isEmpty else { return nil }
        let position = place, place = playPlacement()
        let newID = UUID().uuidString
        let targetScope: LocalDatabase.PlaylistEditTarget? = newName == nil ? target.map { .id($0) } ?? .active : nil
        let succeeded = await performEdit(name: placement == .now ? "Play Now" : placement == .next ? "Play Next" : "Play Last",
                                          message: nil, reload: false, start: placement == .now,
                                          pick: Pick(episodeID: ids[0], playlistID: newName == nil ? target : newID, place: position), undoManager: undoManager,
                                          capturePlayback: placement == .now, playlistTarget: targetScope) { state in
            let id = newName != nil ? newID : target ?? state.activePlaylistId
            var changes: [Change] = []
            let playlist: Playlist
            if let newName {
                let name = newName.trimmingCharacters(in: .whitespacesAndNewlines)
                changes.append(.createPlaylist(playlistId: id, name: name, clearOnPlayed: false))
                playlist = Playlist(id: id, name: name, isDefault: false, clearOnPlayed: false, entries: [], cursor: nil, history: [], timeline: [])
            } else {
                guard let existing = state.playlists.first(where: { $0.id == id }) else { throw DatabaseFailure(description: "Playlist unavailable.") }
                playlist = existing
            }
            // Resolve against the committed Cursor, even if it changed while the picker was open.
            let preservesCursor = placement != .now && (preserveTargetCursor || (preserveActiveCursor && id == state.activePlaylistId))
            let additions = preservesCursor ? ids.filter { $0 != playlist.cursor } : ids
            changes += EpisodeActions.addMany(additions, playlist: playlist, placement: placement, place: place)
            if placement == .now { changes.append(.setActivePlaylist(playlistId: id)) }
            return changes
        }
        guard succeeded else { return nil }
        let result: String?
        if newName != nil { result = newID }
        else if let target { result = target }
        else { result = try? await database.readPlayback().playlistID }
        if let result {
            if placement == .now, let id = ids.first { donate(.playEpisode(id, playlist: result)) }
            else { donate(.add(ids, playlist: result, placement: placement)) }
        }
        return result
    }
    /// Resolve insertion anchors against the latest State and retain copy semantics:
    /// an Episode already in the destination stays in place.
    func addDropped(_ insertions: [DroppedEpisodeInsertion], to playlistID: String, name: String) async -> Bool {
        let succeeded = await performEdit(name: name, message: nil, reload: false, start: false, undoManager: nil,
                                          playlistTarget: .id(playlistID)) { state in
            guard var playlist = state.playlists.first(where: { $0.id == playlistID }) else {
                throw DatabaseFailure(description: "Playlist unavailable.")
            }
            var changes: [Change] = []
            // A not-yet-inserted sibling falls back to the original boundary.
            // Forward order also preserves the first Entry as an empty Playlist’s cursor.
            for insertion in insertions {
                let id = insertion.episodeID
                guard !playlist.entries.contains(where: { $0.episodeId == id }) else { continue }
                changes.append(.addEntry(playlistId: playlistID, episodeId: id, placement: .last))
                playlist = PlaylistRules.addEntry(playlist, episodeId: id, placement: .last, at: 0)
                let boundary = [insertion.beforeID, insertion.fallbackBeforeID].compactMap { before in
                    before.flatMap { before in playlist.entries.firstIndex { $0.episodeId == before } }
                }.first
                if let boundary {
                    let after = boundary > 0 ? playlist.entries[boundary - 1].episodeId : nil
                    changes.append(.moveEntry(playlistId: playlistID, episodeId: id, after: after))
                    playlist = PlaylistRules.moveEntry(playlist, episodeId: id, after: after)
                }
            }
            return changes
        }
        // Recovery must finish the placeholder lifecycle, through the Episode
        // command or destination row, rather than replaying only the database edit.
        if !succeeded { retryAction = nil; retryKind = nil }
        return succeeded
    }
    func dismissDropFailure(matching message: String?) {
        if error == message, retryKind == nil { error = nil }
    }
    public func create(name: String) async -> String? {
        let id = UUID().uuidString
        return await edit([.createPlaylist(playlistId: id, name: name.trimmingCharacters(in: .whitespacesAndNewlines), clearOnPlayed: false)], name: "New Playlist") ? id : nil
    }
    public func rename(_ id: String, name: String) async -> Bool {
        let saved = await edit([.renamePlaylist(playlistId: id, name: name.trimmingCharacters(in: .whitespacesAndNewlines))], name: "Rename Playlist")
        if saved { drafts.remove("rename/\(id)"); drafts.remove("rename-open/\(id)") }
        return saved
    }
    public func delete(_ playlist: Playlist) async -> Bool {
        guard !playlist.isDefault else { return false }
        return await edit([.deletePlaylist(playlistId: playlist.id)], name: "Delete Playlist", message: "Playlist \(playlist.name) moved to Trash", reload: true)
    }
    public func restore(_ id: String) async -> Bool {
        let success = await edit([.restorePlaylist(playlistId: id)], name: "Restore Playlist")
        if success, let p = try? await database.loadState().playlists.first(where: { $0.id == id }) { status = "Restored Playlist “\(p.name)”" }
        return success
    }
    /// Confirmed by the caller. No undo step can recreate purged recovery data.
    public func deletePermanently(_ id: String) async -> Bool {
        do {
            try await performExternal(recordHistory: false, changesCatalogue: false) {
                try await self.checkPurgeSupport()
                try await self.database.purgePlaylist(id, at: Self.now)
                // Older Restore undo steps must not offer recovery of purged data.
                self.history.removeAll { step in
                    step.changes.contains(.restorePlaylist(playlistId: id)) || step.changes.contains(.deletePlaylist(playlistId: id))
                }
                return NamedEdit(name: "Delete Playlist Permanently", changes: [], reload: false)
            }
            return true
        } catch { return false }
    }
    @discardableResult
    public func setStar(_ ids: [String], starred: Bool, undoManager: UndoManager? = nil) async -> Bool {
        let succeeded = await edit(ids.map { .setStar(episodeId: $0, starred: starred) }, name: starred ? "Star" : "Unstar", undoManager: undoManager)
        if succeeded, !ids.isEmpty { donate(.star(ids, starred: starred)) }
        return succeeded
    }
    @discardableResult
    public func markPlayed(_ ids: [String], played: Bool, undoManager: UndoManager? = nil) async -> Bool {
        let succeeded = await edit(ids.map { played ? .markPlayed(episodeId: $0, source: .user) : .markUnplayed(episodeId: $0) }, name: played ? "Mark Played" : "Mark Unplayed", reload: true, undoManager: undoManager)
        if succeeded, !ids.isEmpty { donate(.markPlayed(ids, played: played)) }
        return succeeded
    }
    public func remove(_ ids: [String], playlistID: String) async {
        _ = await edit(ids.map { .removeEntry(playlistId: playlistID, episodeId: $0) }, name: "Remove from Playlist", reload: true)
    }
    public func move(_ ids: Set<String>, playlistID: String, to boundary: Int) async {
        _ = await performEdit(name: "Move Entries", message: nil, reload: false, start: false,
                              undoManager: nil, notify: false, playlistTarget: .id(playlistID)) { state in
            guard let playlist = state.playlists.first(where: { $0.id == playlistID }) else { return [] }
            return EpisodeActions.move(ids, in: playlist, to: boundary)
        }
    }
    func move(_ ids: Set<String>, playlistID: String, before beforeID: String?) async {
        _ = await performEdit(name: "Move Entries", message: nil, reload: false, start: false,
                              undoManager: nil, notify: false, playlistTarget: .id(playlistID)) { state in
            guard let playlist = state.playlists.first(where: { $0.id == playlistID }) else { return [] }
            let boundary: Int
            if let beforeID {
                guard let index = playlist.entries.firstIndex(where: { $0.episodeId == beforeID }) else { return [] }
                boundary = index
            } else {
                boundary = playlist.entries.count
            }
            return EpisodeActions.move(ids, in: playlist, to: boundary)
        }
    }
    public func move(_ ids: Set<String>, playlistID: String, down: Bool) async {
        _ = await performEdit(name: down ? "Move Down" : "Move Up", message: nil, reload: false, start: false,
                              undoManager: nil, notify: false, playlistTarget: .id(playlistID)) { state in
            guard let playlist = state.playlists.first(where: { $0.id == playlistID }) else { return [] }
            var order = playlist.entries.map(\.episodeId)
            var changes: [Change] = []
            // Walk each selected run from its leading edge so every move crosses
            // the same unselected neighbor. Runs against the boundary stay put.
            if down {
                for index in order.indices.dropLast().reversed() where ids.contains(order[index]) && !ids.contains(order[index + 1]) {
                    changes.append(.moveEntry(playlistId: playlistID, episodeId: order[index], after: order[index + 1]))
                    order.swapAt(index, index + 1)
                }
            } else {
                for index in order.indices.dropFirst() where ids.contains(order[index]) && !ids.contains(order[index - 1]) {
                    changes.append(.moveEntry(playlistId: playlistID, episodeId: order[index], after: index > 1 ? order[index - 2] : nil))
                    order.swapAt(index, index - 1)
                }
            }
            return changes
        }
    }
    /// Switch queues at the stored cursor, without issuing a Play request.
    func switchPlaylist(_ id: String) async -> Bool {
        await edit(name: "Switch Playlist", reload: true) { state in
            guard let target = state.playlists.first(where: { $0.id == id }) else { return [] }
            var changes: [Change] = [.setActivePlaylist(playlistId: id)]
            if target.cursor == nil, let first = target.entries.first {
                changes.append(.setCursor(playlistId: id, episodeId: first.episodeId))
            }
            return changes
        }
    }

    @discardableResult
    public func playFromHere(playlistID: String, episodeID: String?, undoManager: UndoManager? = nil) async -> Bool {
        await playFromHere(playlistID: playlistID, episodeID: episodeID, requiresActivePlaylist: false, undoManager: undoManager)
    }

    @discardableResult
    func playFromQueue(playlistID: String, episodeID: String) async -> Bool {
        await playFromHere(playlistID: playlistID, episodeID: episodeID, requiresActivePlaylist: true, undoManager: nil)
    }

    private func playFromHere(playlistID: String, episodeID: String?, requiresActivePlaylist: Bool,
                              undoManager: UndoManager?) async -> Bool {
        let succeeded = await performEdit(name: "Play from Here", message: nil, reload: true, start: episodeID != nil,
                                          pick: episodeID.map { Pick(episodeID: $0, playlistID: playlistID) }, undoManager: undoManager, playlistTarget: .id(playlistID)) { state in
            guard !requiresActivePlaylist || state.activePlaylistId == playlistID,
                  let playlist = state.playlists.first(where: { $0.id == playlistID }),
                  episodeID.map({ id in playlist.entries.contains { $0.episodeId == id } }) ?? true else {
                throw StalePlaylistEntry()
            }
            return [.setActivePlaylist(playlistId: playlistID), .setCursor(playlistId: playlistID, episodeId: episodeID)]
        }
        if succeeded, let episodeID { donate(.playInPlaylist(episodeID, playlist: playlistID)) }
        return succeeded
    }

    /// Play from a row in the Playlist's own list, which follows "Playing from a Playlist".
    @discardableResult
    func playRow(_ ids: [String], playlistID: String) async -> Bool {
        guard let first = ids.first else { return false }
        let play = playlistPlay()
        guard let place = play.place else { return await playFromHere(playlistID: playlistID, episodeID: first) }
        let succeeded = await performEdit(name: "Play Now", message: nil, reload: false, start: true,
                                          pick: Pick(episodeID: first, playlistID: playlistID), undoManager: nil, capturePlayback: true, playlistTarget: .id(playlistID)) { state in
            guard let playlist = state.playlists.first(where: { $0.id == playlistID }),
                  Set(ids).isSubset(of: playlist.entries.map(\.episodeId)) else { throw StalePlaylistEntry() }
            return [.setActivePlaylist(playlistId: playlistID)] + (ids.count == 1
                ? EpisodeActions.playRow(first, in: playlist, play: play)
                : EpisodeActions.addMany(ids, playlist: playlist, placement: .now, place: place))
        }
        if succeeded { donate(.playInPlaylist(first, playlist: playlistID)) }
        return succeeded
    }

    func removeFromQueue(playlistID: String, episodeID: String) async {
        _ = await performEdit(name: "Remove from Playlist", message: nil, reload: true, start: false,
                              undoManager: nil, playlistTarget: .id(playlistID)) { state in
            guard state.activePlaylistId == playlistID,
                  state.playlists.first(where: { $0.id == playlistID })?.entries.contains(where: { $0.episodeId == episodeID }) == true else {
                throw StalePlaylistEntry()
            }
            return [.removeEntry(playlistId: playlistID, episodeId: episodeID)]
        }
    }
    func moveInQueue(playlistID: String, episodeID: String, loaded: PlaybackQueueTarget?, down: Bool) async {
        _ = await performEdit(name: down ? "Move Down" : "Move Up", message: nil, reload: false, start: false,
                              undoManager: nil, notify: false, playlistTarget: .id(playlistID)) { state in
            guard state.activePlaylistId == playlistID,
                  let list = state.playlists.first(where: { $0.id == playlistID }) else { return [] }
            let entries = PlaylistEntryLookup(list)
            guard let index = entries.index(of: episodeID) else { return [] }
            let first = PlaybackQueueTarget.firstUpcoming(in: list, loaded: loaded, indexOf: entries.index(of:))
            let adjacent = index + (down ? 1 : -1)
            guard index >= first, adjacent >= first, list.entries.indices.contains(adjacent) else { return [] }
            return EpisodeActions.move([episodeID], in: list, to: down ? adjacent + 1 : adjacent)
        }
    }

    /// Before an upcoming Entry, or `nil` for the end. Nothing can go before the Episode that plays.
    func moveInQueue(playlistID: String, episodeID: String, loaded: PlaybackQueueTarget?, before beforeID: String?) async {
        _ = await performEdit(name: "Move Entries", message: nil, reload: false, start: false,
                              undoManager: nil, notify: false, playlistTarget: .id(playlistID)) { state in
            guard state.activePlaylistId == playlistID,
                  let list = state.playlists.first(where: { $0.id == playlistID }) else { return [] }
            let entries = PlaylistEntryLookup(list)
            let first = PlaybackQueueTarget.firstUpcoming(in: list, loaded: loaded, indexOf: entries.index(of:))
            guard let from = entries.index(of: episodeID), from >= first,
                  let to = beforeID.map({ entries.index(of: $0) }) ?? list.entries.count, to >= first,
                  to != from, to != from + 1 else { return [] }
            return EpisodeActions.move([episodeID], in: list, to: to)
        }
    }

    public func rewind(_ id: String, to: Int64) async -> Bool {
        guard await player()?.prepareRewind(id) ?? true else { return false }
        return await edit([.rewind(playlistId: id, to: to)], name: "Rewind", reload: true)
    }

    enum RewindResult: Equatable {
        case committed
        case changed(RewindPreview?)
        case failed
    }

    private struct RewindPreviewChanged: Error {
        let preview: RewindPreview?
    }

    func rewind(_ id: String, to: Int64, confirming preview: RewindPreview) async -> RewindResult {
        var result = RewindResult.failed
        guard await player()?.prepareRewind(id) ?? true else { return .failed }
        let now = Self.now
        let succeeded = await performEdit(name: "Rewind", message: nil, reload: true, start: false,
                                          undoManager: nil, rewindChanged: { result = .changed($0) }) { state in
            let current = TimelinePresentation.preview(state, playlistID: id, to: to, at: now)
            guard current == preview else { throw RewindPreviewChanged(preview: current) }
            return [.rewind(playlistId: id, to: to)]
        }
        return succeeded ? .committed : result
    }

    private static var now: Int64 { Int64(Date().timeIntervalSince1970 * 1000) }
}

/// Durable, server-scoped drafts. Closing a sheet or quitting never accepts or discards input.
@MainActor @Observable
public final class PlaylistDrafts {
    private var values: [String: String]
    @ObservationIgnored private let defaults: UserDefaults
    @ObservationIgnored private let key: String
    public init(scope: String, defaults: UserDefaults = .standard) {
        self.defaults = defaults; key = "PodList.playlistDrafts/" + scope
        values = defaults.dictionary(forKey: key) as? [String: String] ?? [:]
    }
    public subscript(_ field: String) -> String {
        get { values[field] ?? "" }
        set { values[field] = newValue; defaults.set(values, forKey: key) }
    }
    public func addTarget(prefix: String, active: String, playlists: [Playlist], preferNew: Bool) -> String {
        if preferNew { return "new" }
        let saved = self[prefix + "/target"]
        if self[prefix + "/open"] == "true" || (saved == "new" && !self[prefix + "/name"].isEmpty), saved == "new" || playlists.contains(where: { $0.id == saved }) { return saved }
        return active
    }
    public func remove(_ field: String) { values.removeValue(forKey: field); defaults.set(values, forKey: key) }
}

struct DroppedEpisodeInsertion: Sendable {
    let episodeID: String
    let beforeID: String?
    let fallbackBeforeID: String?
}
