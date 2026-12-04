import Foundation
import Network
import Observation
import PodListAutomation
import PodListData
import PodListDomain

@MainActor
public protocol ConnectionStore: AnyObject {
    var currentOrigin: String? { get set }
    func databaseID(for origin: String) -> String
}

@MainActor
public final class UserDefaultsConnectionStore: ConnectionStore {
    private let defaults: UserDefaults
    public init(defaults: UserDefaults = .standard) { self.defaults = defaults }
    public var currentOrigin: String? {
        get { defaults.string(forKey: "PodList.serverOrigin") }
        set { defaults.set(newValue, forKey: "PodList.serverOrigin") }
    }
    public func databaseID(for origin: String) -> String {
        var ids = defaults.dictionary(forKey: "PodList.serverDatabases") as? [String: String] ?? [:]
        if let id = ids[origin] { return id }
        let id = UUID().uuidString
        ids[origin] = id; defaults.set(ids, forKey: "PodList.serverDatabases")
        return id
    }
}

public enum ConnectionValidation {
    public static func address(_ input: String) throws -> ServerAddress {
        // Local HTTP is for the repository's demo server. Other servers require HTTPS.
        try ServerAddress(input, allowInsecureLocalhost: true)
    }
    public static func message(for error: any Error) -> String {
        LibraryMessages.log(error, operation: "Open or sync Library")
        if let failure = error as? SyncCompatibilityFailure { return failure.message }
        if let failure = error as? HttpFailure { return "The server returned HTTP \(failure.status). Try again." }
        if error is SyncResponseFailure { return "The server response could not be read. Check the server address and try again. If it keeps failing, check for updates." }
        if error is DecodingError { return "The server returned an unreadable response. Check the address and try again." }
        if let failure = error as? URLError {
            switch failure.code {
            case .secureConnectionFailed, .serverCertificateUntrusted, .serverCertificateHasBadDate:
                return "A secure connection could not be established. Check the server’s certificate."
            default: return "Could not reach the server. Check the address and your connection, then try again."
            }
        }
        return "Could not open or sync the local Library. Try again. If it keeps failing, reopen PodList."
    }
}

enum FeedRefreshTarget: Equatable {
    case all, subscription(String)
}

struct FeedRefreshCount: Equatable {
    let completed: Int
    let total: Int

    var title: String { "Refreshing \(min(completed + 1, total)) of \(total)…" }
}

struct FeedRefreshIssue {
    let target: FeedRefreshTarget
    let message: String
}

/// One app-wide session, with independent per-server databases and stable Device identities.
@MainActor @Observable
public final class ApplicationModel {
    #if os(macOS)
    @ObservationIgnored let libraryNavigation = LibraryNavigation()
    #endif
    @ObservationIgnored public lazy var actions = AutomationActions(app: self)
    @ObservationIgnored public lazy var automation = AutomationSettings { [weak self] name, arguments in
        guard let self else { throw AutomationFailure("PodList is not running.") }
        return try await self.actions.perform(name, arguments: arguments)
    }
    @ObservationIgnored public let donations: ActionDonations
    public var serverInput = ""
    public private(set) var origin: String?
    public private(set) var connecting = false
    public private(set) var starting = true
    public private(set) var connectionError: String? { didSet { announcements.error(connectionError) } }
    private var compatibilityFailure: SyncCompatibilityFailure?
    public private(set) var syncError: String? { didSet { announcements.error(syncError) } }
    public private(set) var syncing = false
    private(set) var refreshingFeeds: FeedRefreshTarget?
    private(set) var feedRefreshCount: FeedRefreshCount?
    private(set) var feedRefreshFinishing = false
    private(set) var feedRefreshCancelling = false
    @ObservationIgnored private var feedRefreshTask: Task<RefreshSummary?, any Error>?
    private(set) var feedRefreshIssue: FeedRefreshIssue? { didSet { announcements.error(feedRefreshIssue?.message) } }
    @ObservationIgnored package var libraryWillDisconnect: (@MainActor () -> Void)?
    @ObservationIgnored package var libraryChanged: (@MainActor (LocalDatabase?, Bool) -> Void)?
    #if DEBUG
    enum NowPlayingList { case chapters, upNext }
    @ObservationIgnored var nowPlayingChapterRowEvaluated: ((Int) -> Void)?
    @ObservationIgnored var nowPlayingListBodyEvaluated: ((NowPlayingList) -> Void)?
    @ObservationIgnored var libraryWindowBodyEvaluated: (() -> Void)?
    @ObservationIgnored var sidebarRowBodyEvaluated: ((Destination) -> Void)?
    @ObservationIgnored var beforeInstallingEditor: (() async -> Void)?
    #endif
    public private(set) var library: LibraryModel? {
        didSet { libraryChanged?(database, library?.snapshot.isReady == true) }
    }
    public private(set) var libraryEditing: LibraryEditingModel?
    public var isStandalone: Bool { library != nil && origin == nil }
    public private(set) var bringOverPreview: BringOverPreview?
    public private(set) var bringOverJob: BringOverJob?
    public private(set) var bringOverError: String? { didSet { announcements.error(bringOverError) } }
    public private(set) var bringOverAvailable = false
    @ObservationIgnored private var bringOver: BringOver?
    private struct BringOverSource {
        let database: LocalDatabase
        let downloads: [BringOverDownload]
    }

    @ObservationIgnored private var bringOverSource: BringOverSource?
    @ObservationIgnored private var acceptingBringOver = false
    public private(set) var lastSync: Date?
    public private(set) var editing: PlaylistEditingModel?
    public private(set) var playback: PlaybackController?
    #if DEBUG
    func installPlaybackForTesting(_ controller: PlaybackController) { playback = controller }
    #endif
    public private(set) var downloadStatuses: [String: DownloadStatus] = [:]
    public private(set) var downloadError: String? { didSet { announcements.error(downloadError) } }
    @ObservationIgnored var announcements = FeedbackAnnouncements()
    private enum DownloadRetry { case rules, request(String), remove(String) }
    @ObservationIgnored private var downloadRetry: DownloadRetry?
    public func retryDownloadFailure() {
        announcements.error(nil)
        switch downloadRetry {
        case .rules: scheduleRules()
        case let .request(id): download(id)
        case let .remove(id): removeDownload(id)
        case nil: break
        }
    }
    @ObservationIgnored private var downloads: DownloadStore?
    @ObservationIgnored private var cleanupTask: Task<Void, Never>?
    @ObservationIgnored private var lastDownloadPlan: (session: UUID, revision: Int64)?
    @ObservationIgnored private var ruleTask: Task<Void, Never>?
    @ObservationIgnored private var episodeSearchTask: Task<Void, Never>?

    @ObservationIgnored private let store: any ConnectionStore
    @ObservationIgnored private let databaseFactory: @Sendable (String) throws -> LocalDatabase
    @ObservationIgnored private let transportFactory: @Sendable (ServerAddress) -> any SyncTransport
    @ObservationIgnored package private(set) var database: LocalDatabase?
    @ObservationIgnored var storeViews = true
    #if os(macOS)
    @ObservationIgnored var episodeCountClock = EpisodeCountClock.system
    #endif
    @ObservationIgnored private var client: SyncClient?
    @ObservationIgnored private var deviceID = ""
    @ObservationIgnored private var generation = UUID()
    @ObservationIgnored private var started = false
    @ObservationIgnored private var syncTask: Task<Void, Never>?
    @ObservationIgnored private var syncSchedule = SyncSchedule()
    @ObservationIgnored private var monitor: NWPathMonitor?
    @ObservationIgnored private let automaticSync: Bool

    public init(store: any ConnectionStore = UserDefaultsConnectionStore(),
                automaticSync: Bool = true,
                databaseFactory: @escaping @Sendable (String) throws -> LocalDatabase = ApplicationModel.openDatabase,
                transportFactory: @escaping @Sendable (ServerAddress) -> any SyncTransport = { HttpTransport(address: $0) },
                donations: ActionDonations = ActionDonations()) {
        self.store = store; self.databaseFactory = databaseFactory; self.transportFactory = transportFactory
        self.automaticSync = automaticSync
        self.donations = donations
    }

    nonisolated public static func openDatabase(_ id: String) throws -> LocalDatabase {
        let directory = try ApplicationStorage.directory()
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        return try LocalDatabase.open(path: directory.appendingPathComponent(id + ".sqlite").path, standalone: id == "standalone")
    }

    private func loadDatabase(_ id: String) async throws -> LocalDatabase {
        let open = databaseFactory
        return try await Task.detached { try open(id) }.value
    }

    public func start() async {
        guard !started else { return }
        started = true
        defer { starting = false }
        guard let saved = store.currentOrigin else { return }
        if saved == "standalone" { await startStandalone(); return }
        serverInput = saved
        let token = generation
        do {
            let address = try ConnectionValidation.address(saved)
            let db = try await loadDatabase(store.databaseID(for: saved))
            guard generation == token else { return }
            try await install(db: db, address: address, token: token)
        } catch {
            guard generation == token else { return }
            connectionError = ConnectionValidation.message(for: error)
            return
        }
        starting = false
        await sync()
        await offerBringOver(showPreview: false)
    }

    public func startStandalone() async {
        guard !connecting, library == nil else { return }
        connecting = true; connectionError = nil
        let token = generation
        defer { if generation == token { connecting = false } }
        do {
            let db = try await loadDatabase("standalone")
            guard generation == token else { return }
            try await install(db: db, address: nil, token: token)
            guard generation == token else { return }
            store.currentOrigin = "standalone"
            try await libraryEditing?.initialize()
            libraryEditing?.resumeImport()
            if automaticSync { requestSync() }
        } catch {
            guard generation == token else { return }
            connectionError = ConnectionValidation.message(for: error)
        }
    }

    public func connect() async {
        guard !connecting, origin == nil else { return }
        connecting = true; connectionError = nil
        var token = generation
        defer { if generation == token { connecting = false } }
        do {
            let address: ServerAddress
            do { address = try ConnectionValidation.address(serverInput) }
            catch { connectionError = "Enter an HTTPS server address, or http://127.0.0.1:PORT for the local demo. Use only the address, without a path or sign-in details."; return }
            let db = try await loadDatabase(store.databaseID(for: address.origin.absoluteString))
            guard generation == token else { return }
            let client = SyncClient(db: db, transport: transportFactory(address))
            #if PODLIST_UI_TOUR
            if Self.tourDelaysOperations { try await Task.sleep(for: .seconds(8)) }
            #endif
            _ = try await client.health()
            guard generation == token else { return }
            if library != nil {
                generation = UUID(); token = generation
                libraryEditing?.endSession(); syncing = false; syncError = nil; lastSync = nil
                resetFeedRefresh(); feedRefreshIssue = nil
                await playback?.shutdown(); await downloads?.suspend()
                if let database {
                    let retainedDownloads = await downloads?.bringOverDownloads() ?? []
                    bringOverSource = BringOverSource(database: database, downloads: retainedDownloads)
                }
                syncTask?.cancel(); monitor?.cancel(); ruleTask?.cancel()
                pauseEpisodeSearchIndexing()
                downloads = nil; downloadStatuses = [:]
            }
            try await install(db: db, address: address, token: token, checkedClient: client)
            guard generation == token else { return }
            store.currentOrigin = address.origin.absoluteString
            await sync()
            await offerBringOver(showPreview: true)
        } catch {
            guard generation == token else { return }
            connectionError = ConnectionValidation.message(for: error)
        }
    }

    private func install(db: LocalDatabase, address: ServerAddress?, token: UUID, checkedClient: SyncClient? = nil) async throws {
        try await db.ensureState()
        let device = try await db.installation()
        let snapshot = try await db.readLibrary()
        guard generation == token else { return }
        let prepared = await Self.buildLibrary(snapshot, deviceID: device.id)
        guard generation == token else { return }
        database = db; deviceID = device.id
        client = address.map { checkedClient ?? SyncClient(db: db, transport: transportFactory($0)) }
        await client?.observeLibraryPages { [weak self] in
            guard let self else { return }
            await self.libraryPageCommitted(token: token)
        }
        guard generation == token else { return }
        origin = address?.origin.absoluteString
        let source = PodcastLibrary(database: db, transport: address.map { transportFactory($0) })
        library = prepared
        #if DEBUG
        await beforeInstallingEditor?()
        #endif
        await cleanupTask?.value
        guard generation == token else { return }
        if automaticSync {
            let databaseKey = address.map { store.databaseID(for: $0.origin.absoluteString) } ?? "standalone"
            let directory = try Self.audioDirectory(databaseKey)
            let downloads = try DownloadStore(directory: directory, identifier: "app.podlist.audio." + databaseKey) { [weak self] statuses in
                Task { @MainActor in
                    guard let self, self.generation == token else { return }
                    guard self.downloadStatuses != statuses else { return }
                    self.receiveDownloadStatuses(statuses)
                    self.scheduleRules()
                }
            }
            self.downloads = downloads
            try await downloads.start()
        }
        guard generation == token else { return }
        if let address, let client {
            bringOverJob = try await db.bringOverJob()
            bringOver = BringOver(destination: db, transport: transportFactory(address), sync: client,
                sourceFiles: automaticSync ? try AudioFiles(directory: Self.audioDirectory("standalone")) : nil,
                destinationDownloads: downloads)
        }
        playback = PlaybackController(database: db, origin: address?.origin, downloads: downloads, systemIntegration: automaticSync, donate: { [weak self] action in
            guard let self, self.generation == token else { return }; self.donations.record(action)
        }) { [weak self] in
            guard let self, self.generation == token else { return }
            await self.reloadLocalState()
            if self.generation == token { self.requestSync() }
        }
        editing = PlaylistEditingModel(database: db, drafts: PlaylistDrafts(scope: address?.origin.absoluteString ?? "standalone"),
            player: { [weak self] in self?.generation == token ? self?.playback : nil },
            checkPurgeSupport: { [client = self.client] in try await client?.requirePurgePlaylistSupport() },
            donate: { [weak self] action in
                guard let self, self.generation == token else { return }; self.donations.record(action)
            }, externalChanged: { [weak self] in
                guard let self, self.generation == token else { return }
                await self.catalogueEdited(token: token, refreshPlayback: false)
            }, changed: { [weak self] in
                guard let self, self.generation == token else { return }
                await self.reloadLocalState(includeSubscriptions: true)
                if self.generation == token { self.requestSync() }
            })
        if let editing { announcements = editing.announcements }
        libraryEditing = LibraryEditingModel(database: db, source: source, scope: address?.origin.absoluteString ?? "standalone", edits: editing,
            stateChanged: { [weak self] in
                guard let self, self.generation == token else { return }
                await self.reloadLocalState()
                if self.generation == token { self.requestSync() }
            }, changed: { [weak self] in await self?.catalogueEdited(token: token) })
        libraryEditing?.reconcile(snapshot)
        playback?.refresh()
        scheduleRules()
        startAutomaticSync(token: token)
        scheduleEpisodeSearchIndexing()
    }

    public func sync(forceRefresh: Bool = false) async {
        guard !syncing, refreshingFeeds == nil, library != nil else { return }
        await runSyncPass { await syncLibrary(forceRefresh: forceRefresh) }
    }

    var canRefreshFeeds: Bool { libraryEditing != nil && !connecting && !syncing && refreshingFeeds == nil }

    var feedRefreshProgress: String? {
        if feedRefreshCancelling { return "Cancelling Feed Refresh…" }
        if feedRefreshFinishing { return "Syncing refreshed feeds…" }
        return switch refreshingFeeds {
        case .all: feedRefreshCount?.title ?? "Refreshing All Feeds…"
        case let .subscription(id): "Refreshing \(refreshPodcastTitle(id) ?? "Podcast")…"
        case nil: nil
        }
    }

    var canCancelFeedRefresh: Bool {
        refreshingFeeds == .all && !feedRefreshCancelling && !feedRefreshFinishing
    }

    func cancelFeedRefresh() {
        guard canCancelFeedRefresh else { return }
        feedRefreshCancelling = true
        feedRefreshTask?.cancel()
    }

    private func resetFeedRefresh() {
        feedRefreshTask?.cancel()
        feedRefreshTask = nil
        refreshingFeeds = nil
        feedRefreshCount = nil
        feedRefreshFinishing = false
        feedRefreshCancelling = false
    }

    private func refreshPodcastTitle(_ id: String) -> String? {
        library?.snapshot.subscriptions.first { $0.id == id }?.title
    }

    func feedRefreshAction(_ target: FeedRefreshTarget) -> (() -> Void)? {
        guard canRefresh(target) else { return nil }
        let token = generation
        return { [weak self] in
            Task {
                guard let self, self.generation == token else { return }
                await self.refreshFeeds(target)
            }
        }
    }

    private func canRefresh(_ target: FeedRefreshTarget) -> Bool {
        guard canRefreshFeeds else { return false }
        if case let .subscription(id) = target {
            return library?.subscriptions.contains { $0.id == id } == true
        }
        return true
    }

    func refreshFeeds(_ target: FeedRefreshTarget) async {
        guard canRefresh(target), let source = libraryEditing?.source else { return }
        let token = generation
        let standalone = isStandalone
        let podcastTitle = if case let .subscription(id) = target { refreshPodcastTitle(id) } else { nil as String? }
        refreshingFeeds = target
        feedRefreshIssue = nil
        announcements.status(feedRefreshProgress)
        let request = Task<RefreshSummary?, any Error> {
            switch target {
            case .all:
                return try await source.refreshAllFeeds { [weak self] completed, total in
                    await self?.reportFeedRefresh(completed: completed, total: total, token: token)
                    #if PODLIST_UI_TOUR
                    if completed == 1, Self.tourDelaysOperations { try? await Task.sleep(for: .seconds(20)) }
                    #endif
                }
            case let .subscription(id):
                try await source.refreshSubscription(id)
                return nil
            }
        }
        feedRefreshTask = request
        await runSyncPass {
            var message: String?
            var syncFailure: (any Error)?
            var requestCompleted = false
            do {
                let summary = try await withTaskCancellationHandler { try await request.value } onCancel: { request.cancel() }
                if let summary, summary.failed > 0 {
                    let feeds = summary.checked == 1 ? "feed" : "feeds"
                    message = "Could not refresh \(summary.failed) of \(summary.checked) \(feeds). Try again."
                }
                requestCompleted = true
            } catch {
                if !feedRefreshCancelling && !Task.isCancelled && !(error is CancellationError) {
                    message = LibraryMessages.feedRefreshFailure(error, podcastTitle: podcastTitle)
                }
            }
            guard generation == token else { return nil }
            feedRefreshTask = nil
            let cancelled = feedRefreshCancelling
            if cancelled && !standalone {
                resetFeedRefresh()
                // The notice setter also posts the status announcement.
                libraryEditing?.notice = "Feed refresh cancelled. The server may finish the current feed."
                // The server can still commit changes from the current publisher.
                let failure = await syncLibrary(forceRefresh: true, restoreImportNotice: false)
                guard generation == token else { return nil }
                return failure
            }
            feedRefreshFinishing = target == .all
            if standalone {
                if target == .all { syncError = nil }
                await reloadLocal()
                guard generation == token else { return nil }
                playback?.refresh()
                if target == .all && requestCompleted && !cancelled && message == nil && syncError == nil { lastSync = Date() }
            } else if requestCompleted || target == .all {
                // Earlier publishers may already have changed the catalogue.
                syncFailure = await syncLibrary(forceRefresh: true)
                guard generation == token else { return nil }
            }
            resetFeedRefresh()
            if cancelled {
                let message = "Feed refresh cancelled."
                libraryEditing?.notice = message
                announcements.status(message)
            } else if let message { feedRefreshIssue = FeedRefreshIssue(target: target, message: message) }
            else if requestCompleted && syncError == nil {
                announcements.status(target == .all ? "Feeds refreshed." : "Podcast refreshed.")
            }
            return syncFailure
        }
    }

    #if PODLIST_UI_TOUR
    private nonisolated static var tourDelaysOperations: Bool {
        ProcessInfo.processInfo.environment["PODLIST_UI_DELAY_OPERATIONS"] == "1"
    }
    #endif

    private func reportFeedRefresh(completed: Int, total: Int, token: UUID) {
        guard generation == token, !feedRefreshCancelling else { return }
        feedRefreshCount = FeedRefreshCount(completed: completed, total: total)
    }

    private func runSyncPass(_ operation: () async -> (any Error)?) async {
        let scheduleToken = generation
        pauseEpisodeSearchIndexing()
        defer { if generation == scheduleToken { scheduleEpisodeSearchIndexing() } }
        syncTask?.cancel(); syncSchedule.begin()
        let failure = await operation()
        guard generation == scheduleToken, automaticSync else { return }
        scheduleSync(after: syncSchedule.finish(after: failure), token: scheduleToken)
    }

    private func syncLibrary(forceRefresh: Bool, restoreImportNotice: Bool = true) async -> (any Error)? {
        if isStandalone, let libraryEditing {
            let token = generation
            syncing = true
            var failure: String?
            do { try await libraryEditing.source.refresh(respectBackoff: !forceRefresh) }
            catch { failure = LibraryMessages.failure(error) }
            guard generation == token else { return nil }
            await reloadLocal()
            guard generation == token else { return nil }
            syncError = failure; syncing = false
            if failure == nil { lastSync = Date() }
            return nil
        }
        guard let client, let database else { return nil }
        let token = generation
        syncing = true
        defer { if generation == token { syncing = false } }
        if forceRefresh {
            compatibilityFailure = nil
            await client.retry()
            guard generation == token else { return nil }
        }
        var failure: (any Error)?
        do {
            if let compatibilityFailure { throw compatibilityFailure }
            if let bringOver, let job = try await database.bringOverJob(), !job.complete {
                let result = try await bringOver.resume()
                guard generation == token else { return nil }
                bringOverJob = result
                bringOverError = LibraryMessages.bringOverIssues(result.issues)
            } else { try await client.sync() }
        } catch {
            if generation == token, let compatibility = error as? SyncCompatibilityFailure { compatibilityFailure = compatibility }
            failure = error
            if generation == token, let job = try? await database.bringOverJob(), !job.complete {
                bringOverJob = job; bringOverError = LibraryMessages.failure(error, operation: .bringOver)
            }
        }
        // Read even on failure: either independent pull may already have committed.
        do {
            try await updateLibrary(.catalogue)
            guard generation == token else { return nil }
            playback?.refresh()
        } catch { failure = error }
        guard generation == token else { return nil }
        let syncFailure = compatibilityFailure ?? failure
        syncError = syncFailure.map { ConnectionValidation.message(for: $0) }
        if syncFailure == nil {
            lastSync = Date()
            try? await libraryEditing?.initialize()
            if generation == token { libraryEditing?.resumeImport(restorePausedNotice: restoreImportNotice) }
        }
        return syncFailure
    }

    nonisolated private static func audioDirectory(_ key: String) throws -> URL {
        try ApplicationStorage.directory().appendingPathComponent("Audio/" + key, isDirectory: true)
    }

    /// Not now writes no transfer checkpoint; Settings can offer the retained Library again.
    public func declineBringOver() { bringOverPreview = nil; bringOverSource = nil }
    public func offerBringOver(showPreview: Bool = true) async {
        guard origin != nil, let database, !syncing else { return }
        let token = generation
        do {
            if let job = try await database.bringOverJob() {
                guard token == generation else { return }
                bringOverJob = job; bringOverAvailable = false; return
            }
            let source: BringOverSource
            if let retained = bringOverSource { source = retained }
            else {
                let db = try await loadDatabase("standalone")
                let audio = automaticSync ? try DownloadStore(directory: Self.audioDirectory("standalone"), identifier: "app.podlist.audio.standalone") : nil
                source = BringOverSource(database: db, downloads: await audio?.bringOverDownloads() ?? [])
            }
            let available = try await source.database.hasBringOverData(downloads: source.downloads)
            guard token == generation else { return }
            bringOverAvailable = available
            guard showPreview, available else { return }
            guard syncError == nil else { throw SyncResponseFailure("Sync the server Library before previewing bring-over") }
            let preview = try await database.bringOverPreview(from: source.database, downloads: source.downloads)
            guard token == generation else { return }
            bringOverError = nil; bringOverSource = source; bringOverPreview = preview
        } catch {
            guard token == generation else { return }
            bringOverError = LibraryMessages.failure(error, operation: .bringOver)
        }
    }
    public func acceptBringOver() async {
        guard let database, let source = bringOverSource, bringOverPreview != nil, !syncing, !acceptingBringOver else { return }
        let token = generation
        acceptingBringOver = true
        defer { if generation == token { acceptingBringOver = false } }
        do {
            try await database.beginBringOver(from: source.database, downloads: source.downloads)
            guard token == generation else { return }
            bringOverJob = try await database.bringOverJob()
            bringOverPreview = nil; bringOverSource = nil; bringOverAvailable = false
            await sync()
        } catch {
            guard token == generation else { return }
            bringOverError = LibraryMessages.failure(error, operation: .bringOver)
        }
    }

    public func requestSync() {
        guard library != nil, automaticSync else { return }
        if syncSchedule.trigger() { scheduleSync(after: SyncSchedule.settle, token: generation) }
    }

    private func scheduleSync(after delay: Duration, token: UUID) {
        syncTask?.cancel()
        syncTask = Task { [weak self] in
            do { try await Task.sleep(for: delay) } catch { return }
            guard !Task.isCancelled, let self, self.generation == token else { return }
            // Release the timer before sync, so a pass never cancels its own network work.
            self.syncTask = nil
            if self.syncSchedule.phase == .waiting {
                self.syncSchedule.timeoutReached()
                self.scheduleSync(after: SyncSchedule.settle, token: token)
            } else { await self.sync() }
        }
    }

    private func libraryPageCommitted(token: UUID) async {
        let interval = PerformanceSignposts.begin("LibraryPageCommitted")
        defer { PerformanceSignposts.end("LibraryPageCommitted", interval) }
        guard generation == token else { return }
        await reloadLocal()
        guard generation == token else { return }
        playback?.refresh()
    }

    private func startAutomaticSync(token: UUID) {
        guard automaticSync else { return }
        syncSchedule = SyncSchedule()
        scheduleSync(after: SyncSchedule.timeout, token: token)
        monitor?.cancel()
        let monitor = NWPathMonitor()
        monitor.pathUpdateHandler = { [weak self] path in
            guard path.status == .satisfied else { return }
            Task { @MainActor [weak self] in
                guard let self, self.generation == token else { return }
                self.requestSync()
            }
        }
        monitor.start(queue: DispatchQueue(label: "app.podlist.network"))
        self.monitor = monitor
    }

    private func pauseEpisodeSearchIndexing() {
        episodeSearchTask?.cancel()
        episodeSearchTask = nil
    }

    private func scheduleEpisodeSearchIndexing() {
        guard automaticSync, !syncing, refreshingFeeds == nil, episodeSearchTask == nil, let database else { return }
        let token = generation
        episodeSearchTask = Task(priority: .background) { [weak self] in
            await Self.indexPendingEpisodes(in: database)
            if !Task.isCancelled, self?.generation == token { self?.episodeSearchTask = nil }
        }
    }

    @concurrent private nonisolated static func indexPendingEpisodes(in database: LocalDatabase) async {
        do {
            try await Task.sleep(for: .seconds(2))
            while try await database.indexPendingEpisodes() != 0 {
                try await Task.sleep(for: .milliseconds(20))
            }
        } catch is CancellationError {
        } catch {
            LibraryMessages.log(error, operation: "Index Episode Search")
        }
    }

    public func reloadLocal() async {
        do {
            try await updateLibrary(.catalogue)
            scheduleEpisodeSearchIndexing()
        } catch { syncError = ConnectionValidation.message(for: error) }
    }

    func reloadLocalState(includeSubscriptions: Bool = false) async {
        do { try await updateLibrary(.state(includeSubscriptions: includeSubscriptions)) }
        catch { syncError = ConnectionValidation.message(for: error) }
    }

    private func catalogueEdited(token: UUID, refreshPlayback: Bool = true) async {
        guard generation == token else { return }
        await reloadLocal()
        guard generation == token else { return }
        if refreshPlayback { playback?.refresh() }
        requestSync()
    }

    private enum LibraryRead {
        case catalogue
        case state(includeSubscriptions: Bool)
        case episodePresentation(id: String, publisherLinks: Bool)
    }

    private enum CatalogueRefresh {
        case state(LibrarySnapshot)
        case replacement(LibraryModel)
    }

    @concurrent private nonisolated static func buildLibrary(_ snapshot: LibrarySnapshot, deviceID: String) async -> LibraryModel {
        PerformanceSignposts.measure("LibraryModelInit") { LibraryModel(snapshot: snapshot, deviceID: deviceID) }
    }

    @concurrent private nonisolated static func readCatalogue(from database: LocalDatabase, reusing library: LibraryModel?,
                                                              deviceID: String) async throws -> CatalogueRefresh {
        let snapshot: LibrarySnapshot
        do {
            let interval = PerformanceSignposts.begin("UpdateLibraryRead")
            defer { PerformanceSignposts.end("UpdateLibraryRead", interval) }
            snapshot = try await database.readLibrary(reusing: library?.snapshot)
        }
        if let reused = PerformanceSignposts.measure("UpdateLibraryCompare", { library?.reusingCatalogue(for: snapshot) }) {
            return .state(reused)
        }
        return .replacement(await buildLibrary(snapshot, deviceID: deviceID))
    }

    @concurrent private nonisolated static func readEpisodePresentation(id: String, publisherLinks: Bool,
            store: EpisodeStore, snapshot: LibrarySnapshot, deviceID: String) async throws -> LibraryModel? {
        guard let update = try await store.presentationUpdate(for: id, publisherLinks: publisherLinks),
              let index = snapshot.episodes.firstIndex(where: { $0.id == id }) else { return nil }
        var episodeLinks = snapshot.episodeLinks
        var podcastLinks = snapshot.podcastLinks
        for link in update.episodeLinks { episodeLinks[link.id] = link.url }
        if let link = update.podcastLink { podcastLinks[link.id] = link.url }
        guard snapshot.episodes[index].chapters != update.chapters || episodeLinks != snapshot.episodeLinks ||
              podcastLinks != snapshot.podcastLinks else { return nil }
        var episodes = snapshot.episodes
        episodes[index].chapters = update.chapters
        return await buildLibrary(LibrarySnapshot(state: snapshot.state, subscriptions: snapshot.subscriptions,
            episodes: episodes, episodeLinks: episodeLinks, podcastLinks: podcastLinks, isReady: snapshot.isReady),
            deviceID: deviceID)
    }

    @ObservationIgnored private var libraryRead: Task<Void, any Error>?

    /// Keep publication in read order. In particular, a local State read must
    /// never overwrite State from a later pull or reuse an older catalogue.
    private func updateLibrary(_ kind: LibraryRead) async throws {
        let interval = PerformanceSignposts.begin("UpdateLibrary")
        defer { PerformanceSignposts.end("UpdateLibrary", interval) }
        guard let database else { return }
        let token = generation
        let previous = libraryRead
        let task = Task { @MainActor [weak self] in
            _ = await previous?.result
            guard let self, self.generation == token else { return }
            if case let .episodePresentation(id, publisherLinks) = kind {
                guard let library = self.library,
                      let updated = try await Self.readEpisodePresentation(id: id, publisherLinks: publisherLinks,
                          store: database.episodeStore, snapshot: library.snapshot, deviceID: self.deviceID),
                      self.generation == token else { return }
                self.library = updated
                return
            } else if case let .state(includeSubscriptions) = kind, let library = self.library {
                let snapshot = try await database.readLocalState(in: library.snapshot, includeSubscriptions: includeSubscriptions)
                guard self.generation == token else { return }
                guard library.applyLocalState(snapshot) else { return }
                self.libraryChanged?(database, library.snapshot.isReady)
            } else {
                let library = self.library
                let refresh = try await Self.readCatalogue(from: database, reusing: library, deviceID: self.deviceID)
                guard self.generation == token else { return }
                switch refresh {
                case let .state(snapshot):
                    guard let library, library.applyLocalState(snapshot) else { return }
                    self.libraryChanged?(database, snapshot.isReady)
                case let .replacement(prepared):
                    PerformanceSignposts.measure("UpdateLibraryPublish") {
                        self.library = prepared
                    }
                    PerformanceSignposts.measure("UpdateLibraryReconcile") {
                        self.libraryEditing?.reconcile(prepared.snapshot)
                    }
                }
            }
            self.scheduleRules()
        }
        libraryRead = task
        try await task.value
    }
    public func record(_ change: Change) async {
        let name: String = switch change {
        case .setPlaybackSettings: "Playback Settings"
        case .setTrashDays: "Trash Retention"
        default: "Library Change"
        }
        _ = await editing?.edit([change], name: name, reload: true)
    }
    public func resolveEpisodeDetails(_ id: String) async {
        guard let database else { return }
        let token = generation
        let store = database.episodeStore
        guard let source = try? await store.publisherSource(for: id), generation == token else { return }
        let readPublisherMetadata: Bool
        if source.websiteURL == nil {
            readPublisherMetadata = (try? await libraryEditing?.source.readPodcast(source.feedURL)) != nil
        } else { readPublisherMetadata = false }
        guard generation == token else { return }
        _ = try? await ChapterResolver.resolve(episodeID: id, origin: origin.flatMap(URL.init(string:)), database: database)
        guard generation == token else { return }
        do { try await updateLibrary(.episodePresentation(id: id, publisherLinks: readPublisherMetadata)) }
        catch { syncError = ConnectionValidation.message(for: error) }
        if generation == token { playback?.refresh() }
    }
    public func setDownloadRule(subscription: String, mode: DownloadMode, cap: Int64?) {
        Task { _ = await setDownloadRules(subscriptions: [subscription], mode: mode, cap: cap) }
    }
    public func setDownloadRules(subscriptions: [String], mode: DownloadMode, cap: Int64?) async -> Bool {
        guard let editing else { return false }
        var seen = Set<String>()
        let changes = subscriptions.filter { seen.insert($0).inserted }.map {
            Change.setDownloadRule(rule: DownloadRule(subscriptionId: $0, deviceId: deviceID, mode: mode, keepAtMost: cap))
        }
        return await editing.edit(changes, name: "Download Rules")
    }
    private func scheduleRules() {
        let interval = PerformanceSignposts.begin("ScheduleDownloadRules")
        defer { PerformanceSignposts.end("ScheduleDownloadRules", interval) }
        guard let downloads, let database, let library else { return }
        let store = database.episodeStore
        let deviceID = library.deviceID
        let origin = origin.flatMap(URL.init(string:))
        let token = generation
        ruleTask?.cancel()
        ruleTask = Task { [weak self] in
            do {
                try await Task.sleep(for: .seconds(1))
                guard let self, self.generation == token else { return }
                // A refresh can cancel the debounce. Once applying a plan, keep it
                // queued and advance its revision only after the files are reconciled.
                self.ruleTask = nil
                let previous = self.lastDownloadPlan.flatMap { $0.session == token ? $0.revision : nil }
                let scope = try await database.downloadScope(since: previous)
                if scope.subscriptions?.isEmpty != true {
                    try await downloads.apply(store: store, subscriptions: scope.subscriptions, deviceID: deviceID,
                                              origin: origin, now: Int64(Date().timeIntervalSince1970 * 1000))
                }
                guard self.generation == token else { return }
                self.lastDownloadPlan = (token, max(scope.revision, self.lastDownloadPlan.flatMap {
                    $0.session == token ? $0.revision : nil
                } ?? 0))
                if case .rules? = self.downloadRetry { self.downloadError = nil; self.downloadRetry = nil }
            } catch is CancellationError {} catch {
                guard self?.generation == token else { return }
                self?.downloadRetry = .rules
                self?.downloadError = LibraryMessages.failure(error, operation: .downloadRules)
            }
        }
    }
    /// Only transitions from a running download are completion announcements;
    /// loading stored downloads at launch must stay silent.
    func receiveDownloadStatuses(_ statuses: [String: DownloadStatus]) {
        for id in statuses.keys.sorted() {
            guard let next = statuses[id], let previous = downloadStatuses[id] else { continue }
            let completed = next.phase == .stored && previous.phase != .stored
            let failed = next.phase == .failed && (previous.phase != .failed || previous.error == nil)
            guard completed || failed else { continue }
            let title = library?.row(id).episode?.title ?? "Episode"
            if completed {
                editing?.showNotice("Downloaded \(title) on this Mac.")
            } else {
                // A failed retry is a new event even when the server repeats its error.
                announcements.error(nil)
                announcements.error("Could not download \(title). Check your connection and retry.")
            }
        }
        downloadStatuses = statuses.mapValues { status in
            var safe = status
            if status.phase == .failed {
                if let details = status.error { LibraryMessages.logDetails(details, operation: "Download Episode") }
                safe.error = FailureOperation.download.message
            }
            return safe
        }
    }

    public func download(_ ids: [String]) {
        var seen = Set<String>()
        for id in ids where seen.insert(id).inserted { download(id) }
    }
    public func download(_ id: String) {
        guard let downloads, let database else { return }
        let origin = origin.flatMap(URL.init(string:))
        Task { [weak self] in
            do {
                let audioURL = try await database.episodeAudioURL(id).flatMap(URL.init(string:))
                try await downloads.request(id, sources: PlaybackPolicy.sources(stored: nil, host: audioURL, proxy: origin.map { AudioSource.proxy($0, episodeID: id) }))
                self?.downloadError = nil; self?.downloadRetry = nil
            } catch {
                self?.downloadRetry = .request(id)
                self?.downloadError = LibraryMessages.failure(error, operation: .download)
            }
        }
    }
    public func removeDownload(_ id: String) {
        guard let downloads else { return }
        Task { [weak self] in
            do { try await downloads.remove(id); self?.downloadError = nil; self?.downloadRetry = nil }
            catch {
                self?.downloadRetry = .remove(id)
                self?.downloadError = LibraryMessages.failure(error, operation: .removeDownload)
            }
        }
    }
    public func shutdownPlayback() async { await playback?.shutdown() }
    public func disconnect() {
        if library != nil || store.currentOrigin != nil { libraryWillDisconnect?() }
        libraryEditing?.endSession()
        pauseEpisodeSearchIndexing()
        let oldPlayback = playback, oldDownloads = downloads, oldBringOver = bringOver
        cleanupTask = Task { await oldBringOver?.suspend(); await oldPlayback?.shutdown(); await oldDownloads?.suspend() }
        editing = nil; playback = nil; downloads = nil; downloadStatuses = [:]; downloadError = nil; downloadRetry = nil; ruleTask?.cancel()
        generation = UUID()
        syncTask?.cancel(); monitor?.cancel()
        syncTask = nil; syncSchedule = SyncSchedule(); monitor = nil
        store.currentOrigin = nil
        database = nil; client = nil; library = nil; libraryEditing = nil; origin = nil
        bringOver = nil; bringOverSource = nil; acceptingBringOver = false; bringOverPreview = nil; bringOverJob = nil; bringOverError = nil; bringOverAvailable = false
        connecting = false; syncing = false; connectionError = nil; syncError = nil; compatibilityFailure = nil; lastSync = nil
        resetFeedRefresh(); feedRefreshIssue = nil
    }
}
