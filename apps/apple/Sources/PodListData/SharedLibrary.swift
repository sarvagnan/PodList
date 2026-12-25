import Foundation
import PodListCore
import PodListDomain

/// A Library that Rust owns for now. Opening it again after any launch or crash goes on where it was,
/// and `giveBack` returns it to `LocalDatabase` with every edit, sync and Download.
///
/// The app opens one if `useSharedLibrary` is on, through `LocalDatabase.open(_:sharing:)`, which keeps the screens'
/// interface. The calls block while Rust works or waits for the network: keep them off the main thread.
package struct SharedLibrary: Sendable {
    /// Browsing, search, feeds and indexing need nothing of Swift's, so use them directly.
    package let core: CoreLibrary
    let handoff: SharedLibraryHandoff
    let device: String
    /// Keeps other copies of the app from taking the Library back.
    let use: SharedCopyUse
    var standalone: Bool { handoff.standalone }
    /// What Rust's file says while this Library is lent.
    var profile: String { standalone ? "standalone" : "paired" }

    /// Every Episode of a new copy still waits for Rust's search index. Searches find the same Episodes
    /// meanwhile, more slowly. After each open, call `core.indexSearch` off the main thread until nothing waits.
    package static func open(_ handoff: SharedLibraryHandoff, secrets: any CoreSecretsStore = KeychainCoreSecretsStore()) async throws -> Self {
        do {
            let db = try LocalDatabase(path: handoff.library, standalone: handoff.standalone)
            try await db.ensureStateExists()
            _ = try await db.installation()
        } catch is LibraryLent {
            // Rust has it already, or a crash interrupted a handoff that did the above first.
        }
        let use = try handoff.lend()
        let core = try CoreLibrary.open(dbPath: handoff.copy, secrets: secrets)
        guard let device = try core.getMeta(key: "deviceId") else {
            throw SharedLibraryHandoff.Refused(.changed, "The Library has no Device")
        }
        return Self(core: core, handoff: handoff, device: device, use: use)
    }

    package func state() throws -> State { try ProtocolJSON.decode(State.self, from: core.loadStateJson()) }

    /// Part of what undoes a step.
    package struct Reversal: Equatable, Sendable {
        package let change: Change
        /// When to record it, if that isn't when the step is undone.
        package let at: Int64?
    }

    @discardableResult
    package func edit(_ change: Change, at: Int64) throws -> [Reversal] { try edit([change], at: at) }

    /// Records all of these or, if it throws, none. Returns what undoes them, for `undo`. A standalone
    /// edit goes to the history that a bring-over sends, and any other to the queue for the next sync.
    /// `ids` has one Operation id for each Change. Throws if one is still in that history or queue.
    @discardableResult
    package func edit(_ changes: [Change], ids: [String]? = nil, at: Int64) throws -> [Reversal] {
        let edits = try Self.edits(changes.map { Reversal(change: $0, at: nil) }, ids: ids)
        return try Self.reversals(core.recordEdits(deviceId: device, edits: edits, at: at, standalone: handoff.standalone))
    }

    /// Undoes or redoes a whole step or, if it throws, nothing. Returns what reverses it again.
    @discardableResult
    package func undo(_ step: [Reversal], ids: [String]? = nil, at: Int64) throws -> [Reversal] {
        try Self.reversals(core.undoEdits(deviceId: device, edits: Self.edits(step, ids: ids), at: at, standalone: handoff.standalone))
    }

    private static func edits(_ step: [Reversal], ids: [String]?) throws -> [CoreEdit] {
        guard ids == nil || ids?.count == step.count else { throw DatabaseFailure(description: "Operation ids must match Changes") }
        return try step.enumerated().map { index, edit in
            CoreEdit(changeJson: try ProtocolJSON.encode(edit.change), id: ids?[index], at: edit.at)
        }
    }

    private static func reversals(_ edits: [CoreEdit]) throws -> [Reversal] {
        try edits.map { Reversal(change: try ProtocolJSON.decode(Change.self, from: $0.changeJson), at: $0.at) }
    }

    package func podcasts() throws -> [Subscription] {
        try ProtocolJSON.decode([Subscription].self, from: core.listSubscriptionsJson(includeUnsubscribed: true))
    }

    /// Sends queued edits and pulls everyone's. A failure leaves them queued.
    package func sync(with address: ServerAddress, deviceName: String) throws {
        guard !handoff.standalone else { throw SharedLibraryHandoff.Refused(.changed, "A standalone Library has no server") }
        _ = try core.syncServerAs(origin: address.origin.absoluteString, deviceName: deviceName, deviceKind: DeviceKind.desktop.rawValue,
                                  userAgent: "PodList", allowInsecureLocalhost: address.origin.scheme == "http")
    }

    /// `DownloadStore` goes on fetching and deleting files. This tells Rust which are finished.
    package func update(downloads: [String: DownloadStatus]) throws {
        struct Known: Decodable { let episodeId: String; let manual: Bool; let bytes: Int64 }
        let known = try JSONDecoder().decode([Known].self, from: Data(core.listDownloadsJson().utf8))
        // The system can clear a file that the statuses still list.
        let files = try AudioFiles(directory: handoff.audio)
        let stored = downloads.filter { $0.value.phase == .stored && files.stored($0.key, bytes: $0.value.received) != nil }
        for download in known where stored[download.episodeId] == nil { try core.deleteDownload(episodeId: download.episodeId) }
        let current = Dictionary(uniqueKeysWithValues: known.map { ($0.episodeId, $0) })
        for (id, status) in stored where current[id]?.manual != status.manual || current[id]?.bytes != status.received {
            try core.recordDownload(episodeId: id, manual: status.manual, bytes: status.received, savedAt: Int64(Date.now.timeIntervalSince1970 * 1000))
        }
    }

    /// Edits through a handle that is still open are refused from here on.
    package func giveBack(keepingDownloads: Bool = false) async throws {
        use.release()
        try await handoff.takeBack(keepingDownloads: keepingDownloads)
    }
}

extension SharedLibraryHandoff {
    package struct Rehearsal: Sendable {
        package let lend, compare, takeBack: Duration
        /// Empty if both clients read the same Library.
        package let differences: [String]
    }

    /// Lends this Library, compares what both clients read, and takes it back, before the app opens it.
    /// Rust edits nothing in between, so if this fails, giving up the copy loses nothing.
    package func rehearse() async throws -> Rehearsal {
        let clock = ContinuousClock(), now = Int64(Date.now.timeIntervalSince1970 * 1000)
        try await settle()
        let expected = try await Self.reading(LocalDatabase(path: library, standalone: standalone), now: now)
        // Refuses, and changes nothing, if there is a copy that settling left alone.
        let lend = try clock.measure { try self.lend() }
        do {
            var differences: [String] = []
            let compare = try clock.measure {
                let core = try CoreLibrary.open(dbPath: copy, secrets: NoSecrets())
                differences = try expected.differences(from: Reading(core, views: expected.state.views, now: now))
            }
            let takeBack = try await clock.measure { try await self.takeBack() }
            let after = try await Self.reading(LocalDatabase(path: library, standalone: standalone), now: now)
            differences += expected.differences(from: after).map { $0 + ", after the return" }
            return Rehearsal(lend: lend, compare: compare, takeBack: takeBack, differences: differences)
        } catch {
            // Otherwise the app would find a Library that is lent.
            try? abandonCopy(keeping: false)
            throw error
        }
    }

    fileprivate struct Reading {
        let state: State
        let podcasts: Set<String>
        /// The Episodes in each saved View, and in one with every Episode.
        let views: [String: Int]

        func differences(from other: Self) -> [String] {
            var names: [String] = []
            if state != other.state { names.append("State") }
            if podcasts != other.podcasts { names.append("Podcasts") }
            return names + views.keys.filter { views[$0] != other.views[$0] }.sorted().map { "View \($0)" }
        }
    }

    fileprivate static let everything = View(id: "", name: "", filter: .init(), sort: .publishedDesc, limit: nil)

    private static func reading(_ db: LocalDatabase, now: Int64) async throws -> Reading {
        // As `SharedLibrary.open` does: a Library that nobody used yet has none.
        try await db.ensureStateExists()
        let state = try await db.loadState()
        var views: [String: Int] = [:]
        for view in state.views + [everything] { views[view.id] = try await db.count(view, now: now) }
        return try await Reading(state: state, podcasts: Set(db.readSubscriptions().map(\.id)), views: views)
    }
}

fileprivate extension SharedLibraryHandoff.Reading {
    init(_ core: CoreLibrary, views: [View], now: Int64) throws {
        state = try ProtocolJSON.decode(State.self, from: core.loadStateJson())
        podcasts = try Set(ProtocolJSON.decode([Subscription].self, from: core.listSubscriptionsJson(includeUnsubscribed: true)).map(\.id))
        var counts: [String: Int] = [:]
        for view in views + [SharedLibraryHandoff.everything] {
            let input = #"{"filter":\#(try ProtocolJSON.encode(view.filter)),"sort":"\#(view.sort.rawValue)","limit":\#(view.limit.map { "\($0)" } ?? "null")}"#
            counts[view.id] = Int(try core.queryViewCount(inputJson: input, now: now, useFts5: true))
        }
        self.views = counts
    }
}

private extension LocalDatabase {
    func count(_ view: View, now: Int64) throws -> Int {
        let query = ViewQuery.compile(view, now: now, mode: .count)
        return Int(try storage.number(query.sql, query.params))
    }
}
