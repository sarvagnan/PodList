import Foundation
import PodListDomain
import struct PodListDomain.Operation

public protocol SyncTransport: Sendable {
    func request(method: String, path: String, body: String?) async throws -> String
}
public struct Health: Codable, Equatable, Sendable {
    public let status: String
    public let protocolVersion: Int
    public let release: String?
}
public struct PullPage: Codable, Equatable, Sendable {
    public let cursor: Int64
    public let snapshot: State?
    public let operations: [Operation]
    public init(cursor: Int64, snapshot: State?, operations: [Operation]) {
        self.cursor = cursor; self.snapshot = snapshot; self.operations = operations
    }
    private enum CodingKeys: String, CodingKey { case cursor, snapshot, operations }
    public init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        cursor = try c.decode(Int64.self, forKey: .cursor)
        snapshot = try c.decode(State?.self, forKey: .snapshot)
        operations = try c.decode([Operation].self, forKey: .operations)
    }
    public func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(cursor, forKey: .cursor)
        try c.encode(snapshot, forKey: .snapshot)
        try c.encode(operations, forKey: .operations)
    }
}
public struct LibraryPage: Codable, Equatable, Sendable {
    public let cursor: Int64
    public let subscriptions: [Subscription]
    public let episodes: [Episode]
    public let more: Bool
    public let referencedSubscriptions: [Subscription]?
    public init(cursor: Int64, subscriptions: [Subscription], episodes: [Episode], more: Bool, referencedSubscriptions: [Subscription]? = nil) {
        self.cursor = cursor; self.subscriptions = subscriptions; self.episodes = episodes; self.more = more
        self.referencedSubscriptions = referencedSubscriptions
    }
}
private struct PushBody: Encodable { let operations: [Operation] }
private struct PushResult: Decodable { let cursor: Int64; let accepted: Int64 }
public struct SyncResponseFailure: Error, Sendable {
    public let reason: String
    public init(_ reason: String = "Invalid PodList response") { self.reason = reason }
}

public struct SyncCompatibilityFailure: Error, Codable, Sendable, Equatable {
    public let _tag: String
    public let minimumProtocolVersion: Int?
    public let serverProtocolVersion: Int?
    public var isCompatibilityError: Bool { _tag == "UpdateRequired" || _tag == "UnsupportedOperation" }
    public var message: String { _tag == "UpdateRequired" ? "Update PodList to keep syncing" : "Update the PodList server to keep syncing" }
    public init(_ tag: String, minimumProtocolVersion: Int? = nil, serverProtocolVersion: Int? = nil) {
        _tag = tag; self.minimumProtocolVersion = minimumProtocolVersion; self.serverProtocolVersion = serverProtocolVersion
    }
}

/// Opt-in clock measurements for the headless benchmark.
package enum SyncMeasurement: Sendable {
    case registration(Duration)
    case state(Duration)
    case library(Duration)
    case catalogueStatistics(checkpointWait: Duration, elapsed: Duration, writer: Duration)
    case page(Page)

    package struct Page: Sendable {
        package let since: Int64
        package let cursor: Int64
        package let episodesReceived: Int
        package let episodesUpserted: Int
        package let paced: Bool
        package let request: Duration
        package let decode: Duration
        package let filter: Duration
        package let checkpointWait: Duration
        package let upsert: Duration
        package let writerHold: Duration
        package let writerPhases: [String: Duration]
        package let callback: Duration
    }
}

/// Coalesces overlapping runs while allowing the database actor to accept edits during network calls.
public actor SyncClient {
    private let db: LocalDatabase
    private let transport: any SyncTransport
    private let onFailure: @Sendable (any Error) async -> Void
    private var onLibraryPage: @Sendable () async -> Void
    private var measurement: (@Sendable (SyncMeasurement) -> Void)?
    private var inFlight: Task<Void, any Error>?
    private var blocked: SyncCompatibilityFailure?

    public init(db: LocalDatabase, transport: any SyncTransport, onFailure: @escaping @Sendable (any Error) async -> Void = { _ in },
                onLibraryPage: @escaping @Sendable () async -> Void = {}) {
        self.db = db; self.transport = transport; self.onFailure = onFailure; self.onLibraryPage = onLibraryPage
    }
    public func observeLibraryPages(_ handler: @escaping @Sendable () async -> Void) {
        onLibraryPage = handler
    }
    package func observeMeasurements(_ handler: @escaping @Sendable (SyncMeasurement) -> Void) {
        measurement = handler
    }
    public func health() async throws -> Health {
        // Invalidate before the request so failed refreshes cannot leave a stale grant.
        try await db.setMeta("serverProtocolVersion", String(SyncProtocol.legacyVersion))
        let health: Health = try ProtocolJSON.decode(from: await transport.request(method: "GET", path: "/api/health", body: nil))
        guard health.status == "ok" else { throw SyncResponseFailure() }
        try await db.setMeta("serverProtocolVersion", String(health.protocolVersion))
        return health
    }
    public func requireServerVersion(_ minimum: Int) async throws {
        guard try await health().protocolVersion >= minimum else {
            throw SyncCompatibilityFailure("UnsupportedOperation", serverProtocolVersion: try await db.getMeta("serverProtocolVersion").flatMap(Int.init) ?? SyncProtocol.legacyVersion)
        }
    }
    public func requirePurgePlaylistSupport() async throws {
        try await requireServerVersion(SyncProtocol.minimumVersion(.purgePlaylist(playlistId: "")))
    }
    public static func isTransientNetworkFailure(_ error: any Error) -> Bool {
        guard let failure = error as? URLError else { return false }
        switch failure.code {
        case .timedOut, .cannotFindHost, .cannotConnectToHost, .networkConnectionLost,
             .dnsLookupFailed, .notConnectedToInternet: return true
        default: return false
        }
    }

    public func retry() { blocked = nil }
    public func sync() async throws {
        if let inFlight { return try await inFlight.value }
        if let blocked { throw blocked }
        let task = Task { try await performSync() }
        inFlight = task
        defer { inFlight = nil }
        do { try await task.value }
        catch let error as SyncCompatibilityFailure { blocked = error; throw error }
    }
    private func performSync() async throws {
        let interval = PerformanceSignposts.begin("Sync")
        defer { PerformanceSignposts.end("Sync", interval) }
        if db.shared != nil { return try await syncShared() }
        if try await db.getMeta("registered") != "true" {
            let interval = PerformanceSignposts.begin("SyncRegistration")
            let started = measurement == nil ? nil : ContinuousClock.now
            defer { PerformanceSignposts.end("SyncRegistration", interval) }
            let device = try await db.installation()
            let registered: Device = try ProtocolJSON.decode(from: await transport.request(method: "POST", path: "/api/devices", body: ProtocolJSON.encode(device)))
            guard registered.id == device.id else { throw SyncResponseFailure("Registration returned a different Device") }
            try await db.setMeta("registered", "true")
            if let started { measurement?(.registration(started.duration(to: .now))) }
        }
        var failure: (any Error)?
        do { try await syncState() }
        catch { failure = error; if let compatibility = error as? SyncCompatibilityFailure { blocked = compatibility }; await onFailure(error) }
        // State and Library have independent cursors and failures.
        do { try await syncLibrary() }
        catch {
            if let compatibility = failure as? SyncCompatibilityFailure { throw compatibility }
            // A catalogue timeout must not hide a state failure that needs attention.
            if let failure, Self.isTransientNetworkFailure(error), !Self.isTransientNetworkFailure(failure) { throw failure }
            throw error
        }
        if let failure { throw failure }
    }
    /// Rust registers this Device, sends the queue and saves the pages. `onFailure` hears of a failure of
    /// State, which for Rust ends the sync.
    private func syncShared() async throws {
        guard let address = (transport as? HttpTransport)?.address else {
            throw SharedLibraryUnavailable(description: "The shared engine connects to servers itself")
        }
        do { try await db.syncShared(with: address, onPage: onLibraryPage) } catch {
            if !(error is CancellationError) { await onFailure(error) }
            throw error
        }
    }
    private func syncState() async throws {
        let interval = PerformanceSignposts.begin("SyncState")
        let started = measurement == nil ? nil : ContinuousClock.now
        defer { PerformanceSignposts.end("SyncState", interval) }
        let sent = try await db.coalesceOutbox()
        // Recheck after restart or a server rollback, including Operations imported by bring-over.
        let minimum = try sent.map { try SyncProtocol.minimumVersion($0.change) }.max() ?? SyncProtocol.legacyVersion
        if minimum > SyncProtocol.legacyVersion { try await requireServerVersion(minimum) }
        if !sent.isEmpty {
            try await db.markOutboxPushAttempted(sent)
            let _: PushResult = try ProtocolJSON.decode(from: await transport.request(method: "POST", path: "/api/sync/push", body: ProtocolJSON.encode(PushBody(operations: sent))))
        }
        let since = try await db.userCursor() ?? 0
        let text = try await transport.request(method: "GET", path: "/api/sync/pull?since=\(since)", body: nil)
        let page: PullPage
        do {
            page = try ProtocolJSON.decode(from: text)
        } catch {
            if let object = try? JSONSerialization.jsonObject(with: Data(text.utf8)) as? [String: Any],
               let operations = object["operations"] as? [[String: Any]],
               operations.contains(where: { operation in
                   guard let change = operation["change"] as? [String: Any], let tag = change["_tag"] as? String else { return false }
                   return SyncProtocol.minimumVersions[tag] == nil
               }) {
                throw SyncCompatibilityFailure("UpdateRequired", minimumProtocolVersion: SyncProtocol.version + 1)
            }
            throw error
        }
        guard page.cursor >= since else { throw SyncResponseFailure("State cursor moved backwards") }
        try await db.commitPull(page, sent: sent)
        if let started { measurement?(.state(started.duration(to: .now))) }
    }
    private func syncLibrary() async throws {
        await db.beginCatalogueChanges()
        do { try await syncLibraryPages() }
        catch {
            await db.finishCatalogueChanges()
            throw error
        }
        await db.finishCatalogueChanges()
    }

    private func syncLibraryPages() async throws {
        let interval = PerformanceSignposts.begin("SyncLibrary")
        let begun = measurement == nil ? nil : ContinuousClock.now
        defer {
            PerformanceSignposts.end("SyncLibrary", interval)
            if let begun { measurement?(.library(begun.duration(to: .now))) }
        }
        // Rows already mirrored as an older reader may now carry publisher links.
        let progress = try await db.catalogueProgress()
        var cursor = progress.cursor
        // Pre-v7 servers can send Episodes before their Subscription. Keep the saved
        // cursor before any waiting Episodes so a restart fetches them again.
        var waiting: [Episode] = []
        // Each pass starts at the default page size. Only the immediately preceding
        // commit in this pass can signal contention for the next page.
        var lastWriterHold: Duration = .zero
        while true {
            try Task.checkCancellation()
            let pageInterval = PerformanceSignposts.begin("CataloguePage")
            defer { PerformanceSignposts.end("CataloguePage", pageInterval) }
            let measure = measurement
            let paced = await db.shouldPaceCatalogue(after: lastWriterHold)
            // Each response still commits as a single page, including its cursor.
            let limit = paced ? "&limit=250" : ""
            let started: ContinuousClock.Instant?
            let requested: ContinuousClock.Instant?
            let page: LibraryPage
            do {
                let text: String
                started = measure == nil ? nil : ContinuousClock.now
                do {
                    let interval = PerformanceSignposts.begin("CatalogueRequest")
                    defer { PerformanceSignposts.end("CatalogueRequest", interval) }
                    text = try await transport.request(method: "GET", path: "/api/library/changes?since=\(cursor)\(limit)", body: nil)
                }
                requested = measure == nil ? nil : ContinuousClock.now
                page = try PerformanceSignposts.measure("CatalogueDecode") {
                    try ProtocolJSON.decode(from: text)
                }
            }
            let decoded = measure == nil ? nil : ContinuousClock.now
            let subscriptions: [Subscription]
            let ready: [Episode]
            do {
                let interval = PerformanceSignposts.begin("CatalogueFilter")
                defer { PerformanceSignposts.end("CatalogueFilter", interval) }
                guard page.cursor >= cursor && (!page.more || page.cursor > cursor) else { throw SyncResponseFailure("Library cursor did not advance") }
                subscriptions = page.subscriptions + (page.referencedSubscriptions ?? [])
                if page.referencedSubscriptions != nil && waiting.isEmpty {
                    ready = page.episodes
                } else {
                    let all = waiting + page.episodes
                    let supplied = Set(subscriptions.map(\.id))
                    let needed = Set(all.map(\.subscriptionId)).subtracting(supplied)
                    let known = try await db.knownSubscriptionIDs(needed).union(supplied)
                    var available: [Episode] = []
                    waiting.removeAll(keepingCapacity: true)
                    for episode in all {
                        if known.contains(episode.subscriptionId) { available.append(episode) }
                        else { waiting.append(episode) }
                    }
                    ready = available
                }
            }
            let filtered = measure == nil ? nil : ContinuousClock.now
            // Let an active checkpoint finish before another bulk commit.
            // Playback can still write while the catalogue is suspended.
            if paced { await db.waitForPassiveCheckpoints() }
            let readyToWrite = measure == nil ? nil : ContinuousClock.now
            let commit: (writerHold: Duration, phases: [String: Duration])
            do {
                let interval = PerformanceSignposts.begin("CatalogueUpsert")
                defer { PerformanceSignposts.end("CatalogueUpsert", interval) }
                commit = try await db.commitCataloguePage(subscriptions: subscriptions, episodes: ready,
                    cursor: waiting.isEmpty ? page.cursor : nil, complete: !page.more && waiting.isEmpty,
                    reset: progress.reset, measured: measure != nil)
            }
            let upserted = measure == nil ? nil : ContinuousClock.now
            lastWriterHold = commit.writerHold
            do {
                let interval = PerformanceSignposts.begin("CatalogueCallback")
                defer { PerformanceSignposts.end("CatalogueCallback", interval) }
                await onLibraryPage()
            }
            if let measure, let started, let requested, let decoded, let filtered, let readyToWrite, let upserted {
                measure(.page(.init(since: cursor, cursor: page.cursor, episodesReceived: page.episodes.count,
                    episodesUpserted: ready.count, paced: paced, request: started.duration(to: requested),
                    decode: requested.duration(to: decoded), filter: decoded.duration(to: filtered),
                    checkpointWait: paced ? filtered.duration(to: readyToWrite) : .zero,
                    upsert: readyToWrite.duration(to: upserted), writerHold: lastWriterHold,
                    writerPhases: commit.phases, callback: upserted.duration(to: .now))))
            }
            cursor = page.cursor
            if !page.more { break }
            await Task.yield()
        }
        if !waiting.isEmpty { throw SyncResponseFailure("Episodes still waiting for their Subscription") }
        var checkpointWait: Duration = .zero
        if await db.shouldPaceCatalogue(after: lastWriterHold) {
            let checkpointStart = ContinuousClock.now
            await db.waitForPassiveCheckpoints()
            checkpointWait = checkpointStart.duration(to: .now)
        }
        let statisticsStart = ContinuousClock.now
        let writer = (try? await db.refreshCatalogueStatistics(reset: progress.reset)) ?? .zero
        measurement?(.catalogueStatistics(checkpointWait: checkpointWait,
                                           elapsed: statisticsStart.duration(to: .now), writer: writer))
    }
}
