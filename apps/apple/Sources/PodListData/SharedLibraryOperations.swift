import Foundation
import PodListCore
import PodListDomain

extension LocalDatabase {
    package nonisolated var isShared: Bool { shared != nil }

    /// Saves nothing if the Episode has other audio or another chapter file by now. `artwork` is a cover
    /// from inside the audio, which never replaces the feed's.
    func saveChapters(_ chapters: [Chapter], artwork: Artwork? = nil, episodeID: String, fetchedAt: Int64?, chaptersURL: String?, audioURL: String?) throws {
        let json = try ProtocolJSON.encode(chapters)
        guard let shared else {
            return try execute("""
                UPDATE episode SET chapters = ?1, chapters_fetched_at = ?2,
                    artwork_url = CASE WHEN ?6 IS NOT NULL AND (artwork_url IS NULL OR \(PictureInAudio.isOne("artwork_url"))) THEN ?6 ELSE artwork_url END
                WHERE id = ?3 AND chapters_url IS ?4 AND audio_url IS ?5
                """, [.text(json), .optional(fetchedAt), .text(episodeID), .optional(chaptersURL), .optional(audioURL), .optional(artwork?.url)])
        }
        guard !shared.isClosed else { throw SharedLibraryClosed() }
        guard let audioURL, try SharedLibrary.failures({
            try shared.library.core.saveChapters(episodeId: episodeID, chaptersJson: json, artworkUrl: artwork?.url, fetchedAt: fetchedAt, ifChaptersUrl: chaptersURL, ifAudioUrl: audioURL)
        }) else { return }
        // Only this Episode is read again. Rust's own commit doesn't say which one it was.
        try storage.publishEpisode(episodeID)
    }
}

// MARK: Opening and handing back

extension LocalDatabase {
    /// How the app opens a Library. `sharing` leaves it with Rust. If that isn't possible, or without it,
    /// this brings back whatever Rust changed, and then opens Swift's own file as before.
    /// `declined` hears why a Library that should be shared isn't.
    @concurrent package static func open(_ handoff: SharedLibraryHandoff, sharing: Bool, secrets: any CoreSecretsStore = KeychainCoreSecretsStore(),
                                         declined: @Sendable (any Error) -> Void = { _ in }) async throws -> LocalDatabase {
        if sharing {
            do { return try await openShared(handoff, secrets: secrets) } catch { declined(error) }
            try Task.checkCancellation()
        }
        // This process may have it open from before.
        if let path = LibraryWriter.canonicalPath(handoff.copy), let live = cached(path) { await live.release() }
        try await handoff.settleOrReportLoss()
        return try open(path: handoff.library, standalone: handoff.standalone)
    }

    @concurrent static func openShared(_ handoff: SharedLibraryHandoff, secrets: any CoreSecretsStore) async throws -> LocalDatabase {
        guard let path = LibraryWriter.canonicalPath(handoff.copy) else { throw SharedLibraryClosed() }
        if let live = cached(path) {
            if live.shared?.isClosed == false { return live }
            throw SharedLibraryClosed()
        }
        let library = try await SharedLibrary.open(handoff, secrets: secrets)
        return try caching(path) { try LocalDatabase(shared: library) }
    }

    /// Stops the work on a Library that Rust has, waits until it has stopped, and takes the Library back.
    /// Through this handle it can't be changed afterwards. If the return fails, both files stay, and the
    /// next launch tries again.
    package func handBack() async throws { try await handBack(keepingDownloads: false) }

    private func handBack(keepingDownloads: Bool) async throws {
        guard let shared else { return }
        await release()
        try await shared.library.giveBack(keepingDownloads: keepingDownloads)
    }

    /// `handBack`, and then opens Swift's own file, for a bring-over, which only that one can hold.
    /// See `SharedLibraryHandoff.takeBack` for `keepingDownloads`.
    package func reopenWithoutSharing(keepingDownloads: Bool) async throws -> LocalDatabase {
        guard let handoff = shared?.library.handoff else { return self }
        try await handBack(keepingDownloads: keepingDownloads)
        return try LocalDatabase.open(path: handoff.library, standalone: handoff.standalone)
    }

    /// Whoever still holds this can read what it had, and the path is free for whoever opens it next.
    private func release() async {
        await shared?.close()
        shared?.library.use.release()
        stopWatchingExternalLibraryChanges()
        storage.writerReservation = nil
        LocalDatabase.forget(self)
    }
}

// MARK: Another copy of the app

extension LocalDatabase {
    /// An older build doesn't know that this one uses the Library, and takes it back while it is open. This
    /// still shows the file from before, and saves nothing more. True if that has happened, once this has
    /// let go of the Library, so that it can be opened again. Everything saved until then is in it.
    package func releaseIfTakenBack() async -> Bool {
        guard isTakenBack else { return false }
        await release()
        return true
    }

    /// Another copy of the app is taking this Library back, or has.
    package var isLosingLibrary: Bool { shared.map { $0.isClosed || !isClaimed($0) } ?? false }

    private func isClaimed(_ shared: SharedLibrarySession) -> Bool {
        // The system can stop a connection whose file was deleted.
        do { return try storage.meta("nativeProfile") == shared.library.profile } catch {
            return SharedLibraryHandoff.exists(shared.library.handoff.copy)
        }
    }

    /// Rust's claim goes first, and comes back if the return then fails, so this waits until whoever is
    /// taking the Library back has ended.
    private var isTakenBack: Bool {
        guard let shared, !shared.isClosed else { return false }
        guard !isClaimed(shared), let lock = try? HandoffLock(library: shared.library.handoff.library) else { return false }
        return withExtendedLifetime(lock) { !isClaimed(shared) }
    }
}

// MARK: What the screens ask for

extension LocalDatabase {
    /// Rust answers each of these on a thread of its own, and other reads and edits go on meanwhile.
    private func ask<T: Sendable>(qos: DispatchQoS.QoSClass = .userInitiated,
                                  _ body: @escaping @Sendable (CoreLibrary, CoreCancelToken) throws -> T) async throws -> T {
        guard let shared else { throw SharedLibraryClosed() }
        defer { refreshExternalLibraryChanges() }
        return try await shared.run(qos: qos, body)
    }

    private final class IndexListener: CoreSearchIndexListener {
        func progressed(progress: CoreSearchIndexProgress) {}
    }

    /// Indexes everything that waits, a few Episodes at a time. Cancelling keeps what was done, and the
    /// next call goes on from there. A new copy starts with nothing indexed, so call this after each open.
    package func indexSharedSearch() async throws {
        guard let shared else { return }
        // Nothing that a screen shows depends on it, so there is no change to publish.
        let progress = try await shared.run(qos: .utility) { try $0.indexSearch(cancel: $1, listener: IndexListener()) }
        guard progress.waiting == 0 else { throw CancellationError() }
    }

    private final class SyncListener: CoreSyncListener {
        let pages: AsyncStream<CoreSyncStep>.Continuation
        init(_ pages: AsyncStream<CoreSyncStep>.Continuation) { self.pages = pages }
        func progressed(progress: CoreSyncProgress) { pages.yield(progress.step) }
    }

    /// This Device among the others of its Library. Only the shared engine knows.
    package nonisolated func playing(with address: ServerAddress?, host: any CorePlayingHost) throws -> CorePlaying {
        guard let shared else { throw SharedLibraryUnavailable(description: "This Library isn’t on the shared engine") }
        return try shared.library.core.playing(server: address.map(Self.server), deviceId: shared.library.device, host: host)
    }

    private nonisolated static func server(_ address: ServerAddress) -> CoreBrowserServer {
        CoreBrowserServer(origin: address.origin.absoluteString, userAgent: "PodList Apple", allowInsecureLocalhost: address.origin.scheme == "http")
    }

    func syncShared(with address: ServerAddress, onPage: @escaping @Sendable () async -> Void) async throws {
        guard let shared, let writer = storage.shared else { throw SharedLibraryClosed() }
        guard !standalone else { throw SharedLibraryUnavailable(description: "A Library without a server can’t sync") }
        try holdSpotlightForFirstImport()
        writer.importing += 1
        // Before a screen can miss it: a cancelled or failed sync may have saved pages too.
        defer {
            writer.importing -= 1
            releaseSpotlightAfterFirstImport()
            refreshExternalLibraryChanges()
        }
        let (steps, reached) = AsyncStream<CoreSyncStep>.makeStream(bufferingPolicy: .bufferingNewest(1))
        let pages = Task {
            for await step in steps {
                if step == .state { self.adoptSharedChanges() }
                await onPage()
            }
        }
        defer { reached.finish() }
        let server = Self.server(address)
        let end: CoreSyncEnd
        do {
            end = try await shared.run {
                try $0.syncInPages(server: server, deviceName: DeviceName.current, deviceKind: DeviceKind.desktop.rawValue,
                                   cancel: $1, listener: SyncListener(reached))
            }
        } catch {
            reached.finish()
            await pages.value
            throw error
        }
        reached.finish()
        await pages.value
        switch end {
        case .complete: return
        case .cancelled: throw CancellationError()
        case let .failed(failure): throw try syncFailure(failure)
        }
    }

    /// Also while pages arrive, when the poll doesn't.
    private func adoptSharedChanges() {
        guard (try? storage.libraryRevision()) != storage.libraryJournal?.revision else { return }
        try? storage.transaction {}
    }

    /// As `HttpTransport` and `SyncClient` report them, for the screens' messages and retries.
    private func syncFailure(_ failure: CoreReadFailure) throws -> any Error {
        switch failure {
        case .pairingRequired: return HttpFailure(status: 401)
        case let .serverTooOld(minimum, server, _):
            return SyncCompatibilityFailure("UnsupportedOperation", minimumProtocolVersion: minimum.map(Int.init), serverProtocolVersion: server.map(Int.init))
        case let .updateRequired(minimum, _):
            return SyncCompatibilityFailure("UpdateRequired", minimumProtocolVersion: minimum.map(Int.init))
        case .offline: return URLError(.cannotConnectToHost)
        case let .refused(status): return HttpFailure(status: Int(status))
        case let .unusable(detail): return SyncResponseFailure(detail)
        case let .device(detail): return DatabaseFailure(description: detail)
        }
    }

    /// As in `writeLibrary`: the first Spotlight rebuild lists these Episodes, so none has to be queued.
    private func holdSpotlightForFirstImport() throws {
        guard try !initialCatalogueComplete(), try spotlightCheckpoint() == nil, try getMeta("spotlightRebuildKind") == nil else { return }
        try storage.transaction { try setMeta("spotlightBulkCatalogue", "true") }
    }

    private func releaseSpotlightAfterFirstImport() {
        guard (try? getMeta("spotlightBulkCatalogue")) != nil else { return }
        try? storage.transaction { try storage.execute("DELETE FROM sync_meta WHERE key = 'spotlightBulkCatalogue'") }
    }

    /// The next sync reads the whole catalogue again. A crash between the two repeats less, and loses nothing.
    func resetSharedCatalogue() throws {
        guard let shared, !shared.isClosed else { throw SharedLibraryClosed() }
        try SharedLibrary.failures {
            try shared.library.core.deleteMeta(key: "librarySyncCompleted")
            try shared.library.core.deleteMeta(key: "libraryCursor")
        }
        adoptSharedChanges()
    }

    /// `DownloadStore` fetches the files. Rust has to know them, or a return would take a file that was
    /// fetched again for one that Rust deleted.
    package func recordDownloads(_ statuses: [String: DownloadStatus]) async throws {
        guard let shared else { return }
        waitingDownloads = statuses.filter { $0.value.phase == .stored }
        guard !recordingDownloads else { return }
        recordingDownloads = true
        defer { recordingDownloads = false }
        let library = shared.library
        // One at a time, so an older set can't end up on top of a newer one.
        while let stored = waitingDownloads {
            waitingDownloads = nil
            guard stored != recordedDownloads else { continue }
            try await shared.run(qos: .utility) { _, _ in try library.update(downloads: stored) }
            recordedDownloads = stored
        }
    }

    func subscribeShared(_ feed: String) async throws -> Subscription {
        let saved = try await ask { core, _ in try core.subscribeStandaloneFeedJson(feedUrl: feed) }
        struct Saved: Decodable { let id: String }
        guard let subscription = try readSubscription(feedURL: feed) ?? readSubscription(id: ProtocolJSON.decode(Saved.self, from: saved).id) else {
            throw SyncResponseFailure("Podcast details are still loading. Try again")
        }
        return subscription
    }

    func unsubscribeShared(_ id: String) async throws {
        try await ask { core, _ in try core.unsubscribeStandaloneFeed(subscriptionId: id) }
    }

    func refreshShared(_ id: String) async throws -> CoreFeedRefresh {
        try await ask { core, _ in try core.refreshStandaloneFeed(subscriptionId: id, force: false) }
    }

    func bringSharedEpisode(_ feed: String, guid: String) async throws -> String {
        try await ask { core, _ in try core.bringStandaloneEpisode(feedUrl: feed, guid: guid) }
    }
}
