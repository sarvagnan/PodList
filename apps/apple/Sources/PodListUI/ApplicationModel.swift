import Foundation
import Network
import Observation
import os
import PodListAutomation
import PodListCore
import PodListData
import PodListDomain
#if canImport(UIKit)
import UIKit
#endif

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

/// What this Device is called in feedback text, e.g. "Downloaded on this iPhone".
enum ThisDevice {
    @MainActor static var kind: String {
        #if os(iOS)
        UIDevice.current.userInterfaceIdiom == .pad ? "iPad" : "iPhone"
        #elseif os(tvOS)
        "Apple TV"
        #else
        "Mac"
        #endif
    }

    /// The same as `kind` on iPhone and iPad, where iOS keeps the person's own name for it to itself.
    @MainActor static var name: String {
        #if os(macOS)
        if let name = Host.current().localizedName, !name.isEmpty { return name }
        #endif
        return kind
    }
}

public enum ConnectionValidation {
    public static func address(_ input: String) throws -> ServerAddress {
        // Local HTTP is for the repository's demo server. Other servers require HTTPS.
        try ServerAddress(input, allowInsecureLocalhost: true)
    }
    /// The name a pairing gives this Device in the server's Devices list.
    @MainActor static var deviceName: String {
        Bundle.main.bundleIdentifier == "app.podlist.gpui" ? "PodList GPUI" : "PodList on " + ThisDevice.kind
    }
    private static var unpairedMessage: String {
        #if os(macOS)
        "Pair this Mac under Settings → Server using a new device link."
        #else
        "Pair this device: paste a new pairing link or code from Settings → Server on your server."
        #endif
    }
    fileprivate static let unusableCopyMessage = "This Library can’t open, because a file with its latest changes is missing, damaged or doesn’t match it. Nothing was deleted. Restore both files from the same backup."
    fileprivate static let usedElsewhereMessage = "Another copy of PodList is using this Library. Quit it, then try again."
    /// The Library is open, and only bringing another one to it has to wait.
    static func bringOverMessage(for error: any Error) -> String {
        guard let refusal = error as? SharedLibraryHandoff.Refused else { return LibraryMessages.failure(error, operation: .bringOver) }
        return switch refusal.reason {
        case .busy, .inUse: message(for: refusal)
        case .space: "Bringing over needs more free space. \(refusal.description)."
        case .missing, .changed: LibraryMessages.failure(refusal, operation: .bringOver)
        }
    }
    public static func message(for error: any Error) -> String {
        LibraryMessages.log(error, operation: "Open or sync Library")
        if let failure = error as? SyncCompatibilityFailure { return failure.message }
        if let error = error as? ServerAccess.Failure { return error.localizedDescription }
        if let failure = error as? HttpFailure, failure.status == 401 { return unpairedMessage }
        if let failure = error as? HttpFailure, failure.status == 403 { return "Check administrator access or create a fresh pairing code." }
        if let failure = error as? HttpFailure { return "The server returned HTTP \(failure.status). Try again." }
        if error is SyncResponseFailure { return "The server response could not be read. Check the server address and try again. If it keeps failing, check for updates." }
        if let refusal = error as? SharedLibraryHandoff.Refused { return refusal.message }
        if error is SharedCopyLost { return unusableCopyMessage }
        if error is LibraryLent { return usedElsewhereMessage }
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

private extension SharedLibraryHandoff.Refused {
    var message: String {
        switch reason {
        case .busy: "Another copy of PodList is moving this Library. Try again when it has finished."
        case .inUse: ConnectionValidation.usedElsewhereMessage
        case .space: "This Library can’t open until there is more free space. \(description)."
        case .missing, .changed: ConnectionValidation.unusableCopyMessage
        }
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
    #if os(iOS) || os(macOS)
    @ObservationIgnored let episodeSwipePreferences = EpisodeSwipePreferences()
    #endif
    #if os(macOS)
    @ObservationIgnored let libraryNavigation = LibraryNavigation()
    #endif
    @ObservationIgnored public lazy var actions = AutomationActions(app: self)
    @ObservationIgnored public lazy var automation = AutomationSettings(cli: { [weak self] name, arguments in
        guard let self else { throw AutomationFailure("PodList is not running.") }
        return try await self.actions.perform(name, arguments: arguments, cli: true)
    }) { [weak self] name, arguments in
        guard let self else { throw AutomationFailure("PodList is not running.") }
        return try await self.actions.perform(name, arguments: arguments)
    }
    @ObservationIgnored public let donations: ActionDonations
    public var serverInput = ""
    public var pairingInput = ""
    public func acceptAddress(_ value: String) {
        if let link = ServerAccess.link(value) {
            pairingInput = value
            serverInput = link.origin
        } else { serverInput = value }
    }
    private func pairIfNeeded(_ address: ServerAddress) async throws {
        let code = pairingInput.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !code.isEmpty else { return }
        pairingInput = ""
        try await ServerAccess.pair(address, input: code, name: ConnectionValidation.deviceName)
    }
    public func pairCurrentServer() async {
        guard !connecting, let origin else { return }
        connecting = true
        defer { connecting = false }
        do {
            try await pairIfNeeded(ConnectionValidation.address(origin))
            connectionError = nil
            await sync()
        } catch { connectionError = ConnectionValidation.message(for: error) }
    }
    public func deviceManagementURL() async -> URL? {
        guard let origin else { return nil }
        do { return try await ServerAccess.panel(ConnectionValidation.address(origin)) }
        catch { connectionError = ConnectionValidation.message(for: error); return nil }
    }
    public private(set) var origin: String?
    public private(set) var connecting = false
    public private(set) var starting = true
    public private(set) var connectionError: String? { didSet { announcements.error(connectionError) } }
    /// Set while the Library that last failed to open can open without the shared engine's changes.
    private(set) var libraryRecovery: LibraryRecovery?
    /// Files that this Library, or the one that failed to open, was opened without.
    private(set) var keptLibraryFiles: [URL] = []
    private var compatibilityFailure: SyncCompatibilityFailure?
    public private(set) var syncError: String? { didSet { announcements.error(syncError) } }
    public private(set) var syncing = false
    private(set) var refreshingFeeds: FeedRefreshTarget?
    private(set) var feedRefreshCount: FeedRefreshCount?
    private(set) var feedRefreshFinishing = false
    private(set) var feedRefreshCancelling = false
    @ObservationIgnored private var feedRefreshTask: Task<RefreshSummary, any Error>?
    private(set) var feedRefreshIssue: FeedRefreshIssue? { didSet { announcements.error(feedRefreshIssue?.message) } }
    /// What the last finished refresh said, such as "Checked 12 minutes ago."
    private(set) var feedRefreshStatus: String?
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
    public let playChoices: PlayChoicesModel
    #if DEBUG || PODLIST_STATE_BENCH
    func installPlaybackForTesting(_ controller: PlaybackController) { playback = controller }
    #endif
    private final class EpisodeDownloadCell {
        let status: LibraryValue<DownloadStatus?>
        let isStored: LibraryValue<Bool>
        var observedExternally = false

        init(_ value: DownloadStatus?, onObserversEmpty: @escaping @MainActor @Sendable () -> Void) {
            status = LibraryValue(value, onObserversEmpty: onObserversEmpty)
            isStored = LibraryValue(value?.phase == .stored, onObserversEmpty: onObserversEmpty)
        }

        var hasExplicitObservers: Bool {
            status.hasExplicitObservers || isStored.hasExplicitObservers
        }

        @MainActor func set(_ value: DownloadStatus?) {
            status.set(value)
            isStored.set(value?.phase == .stored)
        }

        @MainActor func resetAndInvalidate() {
            let statusChanged = status.unobserved != nil
            let storedChanged = isStored.unobserved != false
            status.set(nil)
            isStored.set(false)
            if !statusChanged { status.invalidate() }
            if !storedChanged { isStored.invalidate() }
        }
    }

    private static let maxExternalDownloadCells = 512
    public private(set) var downloadStatuses: [String: DownloadStatus] = [:]
    @ObservationIgnored private var rawDownloadStatuses: [String: DownloadStatus] = [:]
    @ObservationIgnored private var downloadCells: [String: EpisodeDownloadCell] = [:]

    #if DEBUG
    var downloadCellCountForTesting: Int { downloadCells.count }
    #endif

    /// Fine-grained per-episode download status observation. Progress ticks on one
    /// episode never invalidate views observing a different episode.
    func downloadStatus(for id: String) -> DownloadStatus? {
        if LibraryValueTracker.isDetachedRead { return rawDownloadStatuses[id] }
        return downloadCell(for: id).status.value
    }

    /// Fine-grained per-episode stored-download observation. Only invalidates when
    /// this specific episode transitions to or from `.stored`.
    func isDownloaded(_ id: String) -> Bool {
        if LibraryValueTracker.isDetachedRead { return rawDownloadStatuses[id]?.phase == .stored }
        return downloadCell(for: id).isStored.value
    }

    private func downloadCell(for id: String) -> EpisodeDownloadCell {
        let external = !LibraryValueTracker.isTracking
        if let existing = downloadCells[id] {
            if external { existing.observedExternally = true }
            return existing
        }
        if external && downloadCells.count >= Self.maxExternalDownloadCells {
            pruneExternalDownloadCells()
        }
        let cell = EpisodeDownloadCell(rawDownloadStatuses[id]) { [weak self] in
            self?.pruneDownloadCellIfUnused(id)
        }
        cell.observedExternally = external
        downloadCells[id] = cell
        return cell
    }

    private func pruneDownloadCellIfUnused(_ id: String) {
        guard let cell = downloadCells[id], !cell.observedExternally, !cell.hasExplicitObservers,
              rawDownloadStatuses[id] == nil else { return }
        downloadCells.removeValue(forKey: id)
    }

    private func pruneExternalDownloadCells() {
        var evicted: [EpisodeDownloadCell] = []
        for (id, cell) in downloadCells where !cell.hasExplicitObservers && rawDownloadStatuses[id] == nil {
            downloadCells.removeValue(forKey: id)
            evicted.append(cell)
        }
        for cell in evicted {
            cell.resetAndInvalidate()
        }
    }

    private func updateDownloadStatuses(_ next: [String: DownloadStatus]) {
        let previous = rawDownloadStatuses
        guard previous != next else { return }
        rawDownloadStatuses = next
        downloadStatuses = next
        for (id, status) in next where previous[id] != status {
            downloadCells[id]?.set(status)
        }
        for id in previous.keys where next[id] == nil {
            downloadCells[id]?.set(nil)
            pruneDownloadCellIfUnused(id)
        }
    }

    private func clearDownloadStatuses() {
        rawDownloadStatuses = [:]
        if !downloadStatuses.isEmpty { downloadStatuses = [:] }
        let surviving = Array(downloadCells.values)
        downloadCells.removeAll()
        for cell in surviving { cell.resetAndInvalidate() }
    }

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
    package var downloadSessionIdentifier: String? { downloads?.identifier }
    #if os(macOS) || os(iOS)
    var supportsManualDownloads: Bool { downloads != nil }
    #endif
    @ObservationIgnored private var cleanupTask: Task<Void, Never>?
    @ObservationIgnored private var lastDownloadPlan: (session: UUID, revision: Int64)?
    @ObservationIgnored private var ruleTask: Task<Void, Never>?
    #if DEBUG
    func installDownloadsForTesting(_ store: DownloadStore) { downloads = store; scheduleRules() }
    func settleDownloadPlanForTesting() async { await ruleTask?.value }
    #endif
    @ObservationIgnored private var episodeSearchTask: Task<Void, Never>?
    @ObservationIgnored private var lastLibraryPageReload: ContinuousClock.Instant?
    private static let libraryPageReloadInterval: Duration = .milliseconds(400)

    @ObservationIgnored private let store: any ConnectionStore
    @ObservationIgnored private let databaseFactory: @Sendable (String) async throws -> LocalDatabase
    @ObservationIgnored private let transportFactory: @Sendable (ServerAddress) -> any SyncTransport
    @ObservationIgnored package private(set) var database: LocalDatabase?
    #if os(macOS)
    @ObservationIgnored var episodeCountClock = EpisodeCountClock.system
    #endif
    @ObservationIgnored private var client: SyncClient?
    @ObservationIgnored private var deviceID = ""
    @ObservationIgnored private var generation = UUID()
    /// Changes when another Library is opened. `generation` also changes when this one is opened again,
    /// and what plays then goes on.
    @ObservationIgnored private var session = UUID()
    @ObservationIgnored private var takeBackWatch: Task<Void, Never>?
    @ObservationIgnored private var started = false
    @ObservationIgnored private var syncTask: Task<Void, Never>?
    @ObservationIgnored private var syncSchedule = SyncSchedule()
    @ObservationIgnored private var monitor: NWPathMonitor?
    @ObservationIgnored private let automaticSync: Bool
    @ObservationIgnored var backgroundTime = BackgroundTime.system

    /// Tests give it audio that needs no network.
    @ObservationIgnored var makeAudio: @MainActor () -> any PlayerAudio = { AVPlayerAudio() }

    public init(store: any ConnectionStore = UserDefaultsConnectionStore(),
                automaticSync: Bool = true,
                databaseFactory: @escaping @Sendable (String) async throws -> LocalDatabase = ApplicationModel.openDatabase,
                transportFactory: @escaping @Sendable (ServerAddress) -> any SyncTransport = { HttpTransport(address: $0) },
                donations: ActionDonations = ActionDonations(), defaults: UserDefaults = .standard) {
        playChoices = PlayChoicesModel(defaults: defaults)
        DeviceName.current = ThisDevice.name
        self.store = store; self.databaseFactory = databaseFactory; self.transportFactory = transportFactory
        self.automaticSync = automaticSync
        self.donations = donations
    }

    @concurrent nonisolated public static func openDatabase(_ id: String) async throws -> LocalDatabase {
        try await openDatabase(id, in: ApplicationStorage.directory())
    }

    /// Turned on by `-rehearseSharedLibrary YES`. Lends this Library to the shared engine and takes it
    /// back before each launch opens it, and logs how long that took and what differed. This is how to
    /// try the move on a real device before anything depends on it.
    nonisolated package static let rehearsalKey = "rehearseSharedLibrary"

    /// With `useSharedLibrary` on, the screens work on the copy that the shared engine has. The next
    /// launch without it takes the Library back. The Mac, iPhone and iPad apps turn it on with
    /// `useSharedLibraryByDefault()`. It is off elsewhere unless asked for with `-useSharedLibrary YES`.
    nonisolated package static let sharingKey = "useSharedLibrary"

    /// Call before the first `ApplicationModel()`. Registered defaults come last, so `-useSharedLibrary NO`
    /// and a saved setting still turn it off.
    nonisolated public static func useSharedLibraryByDefault() {
        UserDefaults.standard.register(defaults: [sharingKey: true])
    }

    @concurrent nonisolated private static func rehearse(_ handoff: SharedLibraryHandoff) async {
        let log = Logger(subsystem: "app.podlist", category: "SharedLibrary")
        do {
            let result = try await handoff.rehearse()
            log.notice("Rehearsal lent in \(result.lend.description, privacy: .public), compared in \(result.compare.description, privacy: .public), took back in \(result.takeBack.description, privacy: .public). Differences: \(result.differences.count)")
            for difference in result.differences { log.error("Rehearsal differs: \(difference, privacy: .public)") }
        } catch let refusal as SharedLibraryHandoff.Refused {
            log.error("Rehearsal refused: \(refusal.description, privacy: .public)")
        } catch { log.error("Rehearsal failed: \(String(describing: error))") }
    }

    @concurrent nonisolated package static func openDatabase(_ id: String, in directory: URL,
                                                             rehearsing: Bool = UserDefaults.standard.bool(forKey: rehearsalKey),
                                                             sharing: Bool = UserDefaults.standard.bool(forKey: sharingKey),
                                                             secrets: any CoreSecretsStore = KeychainCoreSecretsStore()) async throws -> LocalDatabase {
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let path = directory.appendingPathComponent(id + ".sqlite").path, standalone = id == "standalone"
        let handoff = SharedLibraryHandoff(library: path, audio: audioDirectory(id, in: directory), standalone: standalone)
        if rehearsing, !sharing {
            try await handoff.settleOrReportLoss()
            await rehearse(handoff)
        }
        let log = Logger(subsystem: "app.podlist", category: "SharedLibrary")
        // Without sharing, this brings back what the shared engine changed, however a trial of it ended.
        return try await LocalDatabase.open(handoff, sharing: sharing, secrets: secrets) {
            log.error("The shared engine isn’t used: \(String(describing: $0))")
        }
    }

    private func loadDatabase(_ id: String) async throws -> LocalDatabase {
        let open = databaseFactory
        return try await backgroundTime.during { try await Task.detached { try await open(id) }.value }
    }

    /// Also waits for another copy of the app that is moving this Library.
    private func loadDatabase(_ id: String, patience: Duration) async throws -> LocalDatabase {
        let deadline = ContinuousClock.now + patience
        while true {
            do { return try await loadDatabase(id) }
            catch let refusal as SharedLibraryHandoff.Refused where refusal.reason == .busy && .now < deadline {
                try await Task.sleep(for: .seconds(1))
            }
        }
    }

    @ObservationIgnored private var launchWaiters: [CheckedContinuation<Void, Never>] = []

    /// Shortcuts may start the same session concurrently with the window.
    /// Wait for the cached Library, without waiting for the network refresh.
    package func prepareForIntent() async {
        guard starting else { return }
        await withCheckedContinuation { waiter in
            launchWaiters.append(waiter)
            if !started { Task { await self.start() } }
        }
    }

    private func finishLaunch() {
        starting = false
        let waiters = launchWaiters
        launchWaiters.removeAll()
        for waiter in waiters { waiter.resume() }
    }

    public func start() async {
        guard !started else { return }
        started = true
        defer { if starting { finishLaunch() } }
        #if DEBUG && os(iOS) && targetEnvironment(simulator)
        if Bundle.main.bundleIdentifier == PhoneTourFixture.bundle, !automaticSync {
            do {
                let mode = ProcessInfo.processInfo.environment["PODLIST_TOUR"] ?? "standalone"
                if let store = try await PhoneTourFixture.audio(mode: mode) {
                    downloads = store
                    await receiveDownloadStatuses(store.statuses())
                }
                let db = try await PhoneTourFixture.prepare(mode: mode)
                let server = mode == "server" ? try ConnectionValidation.address("https://example.invalid") : nil
                try await install(db: db, address: server, token: generation, publisher: PhoneTourFixture.Publisher())
                if mode == "empty" { try await libraryEditing?.initialize() }
                if mode == "opml" {
                    await libraryEditing?.selectOPML(PhoneTourFixture.opml, name: "Subscriptions.opml")
                }
            } catch { connectionError = String(describing: error) }
            return
        }
        #endif
        guard let saved = store.currentOrigin else { return }
        if saved == "standalone" { await startStandalone(); return }
        await openSavedServer(saved)
    }

    private func openSavedServer(_ saved: String) async {
        serverInput = saved
        let token = generation
        do {
            let address = try ConnectionValidation.address(saved)
            let db = try await loadDatabase(store.databaseID(for: saved))
            guard generation == token else { return }
            try await install(db: db, address: address, token: token)
        } catch {
            guard generation == token else { return }
            connectionFailed(error, server: saved)
            return
        }
        finishLaunch()
        await sync()
        await offerBringOver(showPreview: false)
    }

    private func connectionFailed(_ error: any Error, server: String?) {
        connectionError = ConnectionValidation.message(for: error)
        libraryRecovery = (error as? SharedCopyLost).map { LibraryRecovery(lost: $0, server: server) }
    }

    /// Call this only once the user has confirmed `LibraryRecovery.warning`. Then does what failed again.
    func openWithoutLatestChanges() async {
        guard !connecting, let recovery = libraryRecovery else { return }
        connecting = true; connectionError = nil
        let token = generation
        do { try await backgroundTime.during { try await recovery.lost.openWithoutCopy() } }
        catch {
            guard generation == token else { return }
            connecting = false
            // Trying to open it again says whether this can still help.
            connectionFailed(error, server: recovery.server)
            return
        }
        guard generation == token else { return }
        connecting = false; libraryRecovery = nil
        keptLibraryFiles = recovery.lost.keptFiles()
        guard let server = recovery.server else { return await startStandalone() }
        // A server that this Device already used may be out of reach.
        if library == nil, store.currentOrigin == server {
            starting = true
            defer { if starting { finishLaunch() } }
            await openSavedServer(server)
        } else {
            serverInput = server
            await connect()
        }
    }

    public func startStandalone() async {
        guard !connecting, library == nil else { return }
        connecting = true; connectionError = nil; libraryRecovery = nil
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
            connectionFailed(error, server: nil)
        }
    }

    public func connect() async {
        guard !connecting, origin == nil else { return }
        connecting = true; connectionError = nil; libraryRecovery = nil
        var token = generation
        var server: String?
        defer { if generation == token { connecting = false } }
        do {
            let address: ServerAddress
            do { address = try ConnectionValidation.address(serverInput) }
            catch { connectionError = "Enter an HTTPS server address, or http://127.0.0.1:PORT for the local demo. Use only the address, without a path or sign-in details."; return }
            server = address.origin.absoluteString
            try await pairIfNeeded(address)
            let db = try await loadDatabase(store.databaseID(for: address.origin.absoluteString))
            guard generation == token else { return }
            let client = SyncClient(db: db, transport: transportFactory(address))
            #if PODLIST_UI_TOUR
            if Self.tourDelaysOperations { try await Task.sleep(for: .seconds(8)) }
            #endif
            _ = try await client.health()
            guard generation == token else { return }
            if library != nil {
                generation = UUID(); token = generation; session = UUID()
                libraryEditing?.endSession(); syncing = false; syncError = nil; lastSync = nil
                resetFeedRefresh(); feedRefreshIssue = nil; feedRefreshStatus = nil
                await playback?.shutdown(); await downloads?.suspend()
                if let database {
                    let retainedDownloads = await downloads?.bringOverDownloads() ?? []
                    bringOverSource = BringOverSource(database: database, downloads: retainedDownloads)
                }
                syncTask?.cancel(); monitor?.cancel(); ruleTask?.cancel()
                pauseEpisodeSearchIndexing()
                downloads = nil; clearDownloadStatuses()
            }
            try await install(db: db, address: address, token: token, checkedClient: client)
            guard generation == token else { return }
            store.currentOrigin = address.origin.absoluteString
            await sync()
            await offerBringOver(showPreview: true)
        } catch {
            guard generation == token else { return }
            connectionFailed(error, server: server)
        }
    }

    private func install(db: LocalDatabase, address: ServerAddress?, token: UUID, checkedClient: SyncClient? = nil, reopening: Bool = false,
                         publisher: any PublisherReader = PublisherHTTP()) async throws {
        try await db.ensureStateExists()
        let device = try await db.installation()
        let initial = try await db.readLibraryUpdate(since: nil)
        guard case let .snapshot(snapshot) = initial.value else { preconditionFailure("Expected initial Library snapshot") }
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
        ArtworkImages.shared.origin = address?.origin
        let source = PodcastLibrary(database: db, transport: address.map { transportFactory($0) }, publisher: publisher)
        libraryRevision = initial.revision
        lastLibraryPageReload = nil
        library = prepared
        // Connecting has just asked. Opening a paired Library hasn't.
        versionAskedAt = checkedClient == nil ? nil : .now
        #if PODLIST_STATE_BENCH
        StateBenchmarkTrace.current?.visible()
        #endif
        #if DEBUG
        await beforeInstallingEditor?()
        #endif
        await cleanupTask?.value
        guard generation == token else { return }
        let session = session, playing = reopening ? playback : nil
        if reopening {
            if db.isShared, let downloads { await receiveDownloadStatuses(downloads.statuses()) }
        } else if automaticSync {
            let databaseKey = address.map { store.databaseID(for: $0.origin.absoluteString) } ?? "standalone"
            let directory = try Self.audioDirectory(databaseKey)
            let downloads = try DownloadStore(directory: directory, identifier: "app.podlist.audio." + databaseKey,
                onStored: { file in
                    #if os(macOS)
                    DownloadAnalysis.schedule(file)
                    #endif
                }) { [weak self] statuses in
                Task { @MainActor in
                    guard let self, self.session == session else { return }
                    guard self.downloadStatuses != statuses else { return }
                    await self.receiveDownloadStatuses(statuses)
                    self.scheduleRules()
                }
            }
            self.downloads = downloads
            try await downloads.start()
        }
        guard generation == token else { return }
        if let downloads { ArtworkImages.shared.storedAudio = { await downloads.stored(audio: $0, in: db) } }
        if let address, let client {
            bringOverJob = try await db.bringOverJob()
            bringOver = BringOver(destination: db, transport: transportFactory(address), sync: client,
                sourceFiles: automaticSync ? try AudioFiles(directory: Self.audioDirectory("standalone")) : nil,
                destinationDownloads: downloads)
        }
        playing?.join(nil)
        playing?.move(to: db)
        playback = playing ?? PlaybackController(database: db, origin: address?.origin, downloads: downloads, audio: makeAudio(), makeAudio: makeAudio,
                                                   systemIntegration: automaticSync, donate: { [weak self] action in
            guard let self, self.session == session else { return }; self.donations.record(action)
        }, changed: { [weak self] in
            guard let self, self.session == session else { return }
            await self.reloadLocalState()
        }, syncRequested: { [weak self] in
            guard let self, self.session == session else { return }
            self.requestSync()
        })
        editing = PlaylistEditingModel(database: db, drafts: PlaylistDrafts(scope: address?.origin.absoluteString ?? "standalone"),
            player: { [weak self] in self?.generation == token ? self?.playback : nil },
            checkPurgeSupport: { [client = self.client] in try await client?.requirePurgePlaylistSupport() },
            checkServerVersion: { [client = self.client] minimum in try await client?.requireServerVersion(minimum) },
            donate: { [weak self] action in
                guard let self, self.generation == token else { return }; self.donations.record(action)
            }, externalChanged: { [weak self] in
                guard let self, self.generation == token else { return }
                await self.catalogueEdited(token: token, refreshPlayback: false)
            }, changed: { [weak self] in
                guard let self, self.generation == token else { return }
                await self.reloadLocalState()
                if self.generation == token { self.requestSync() }
            })
        if let editing { announcements = editing.announcements }
        updatePlayChoices(try await serverVersion(of: db))
        guard generation == token else { return }
        editing?.playPlacement = { [playChoices] in playChoices.placement }
        editing?.playlistPlay = { [playChoices] in playChoices.playlistPlay }
        playback?.playPlacement = { [playChoices] in playChoices.placement }
        playback?.playlistPlay = { [playChoices] in playChoices.playlistPlay }
        playback?.notify = { [weak self] in self?.editing?.showNotice($0) }
        playback?.checkServerVersion = { [client = self.client] minimum in try await client?.requireServerVersion(minimum) }
        playback?.syncNow = { [weak self] in await self?.syncAgain() }
        joinOtherDevices(db: db, address: address, token: token)
        libraryEditing = LibraryEditingModel(database: db, source: source, scope: address?.origin.absoluteString ?? "standalone", edits: editing,
            stateChanged: { [weak self] in
                guard let self, self.generation == token else { return }
                await self.reloadLocalState()
                if self.generation == token { self.requestSync() }
            }, changed: { [weak self] in await self?.catalogueEdited(token: token) })
        libraryEditing?.reconcile(snapshot)
        playback?.refresh()
        if isStandalone { await settlePlayChoices(token: token) }
        guard generation == token else { return }
        scheduleRules()
        startAutomaticSync(token: token)
        watchForTakeBack(of: db, token: token)
        let kept = (try? await db.keptSharedCopies()) ?? []
        guard generation == token else { return }
        if keptLibraryFiles != kept { keptLibraryFiles = kept }
        scheduleEpisodeSearchIndexing()
    }

    /// Only a Mac runs two copies of the app. See `LocalDatabase.releaseIfTakenBack`.
    private func watchForTakeBack(of db: LocalDatabase, token: UUID) {
        takeBackWatch?.cancel(); takeBackWatch = nil
        #if os(macOS)
        guard db.isShared else { return }
        takeBackWatch = Task { [weak self, weak db] in
            while (try? await Task.sleep(for: .seconds(1), tolerance: .milliseconds(200))) != nil {
                guard let db else { return }
                guard await db.releaseIfTakenBack() else { continue }
                // Not in this task, which opening the Library again cancels.
                Task { await self?.reopenLibrary(token: token) }
                return
            }
        }
        #endif
    }

    /// Goes on in the Library that an older copy of PodList took back, and that both can use from here on.
    private func reopenLibrary(token: UUID) async {
        guard await reopenLibrary(token: token, { try await self.loadDatabase($0, patience: .seconds(60)) }) else { return }
        requestSync()
        editing?.showNotice("Another copy of PodList took over this Library, so it was opened again. Repeat your last change if it’s missing.")
    }

    /// What plays goes on. False if another Library was opened meanwhile, or this one can't open.
    private func reopenLibrary(token old: UUID, keepingOffer: Bool = false, _ open: (String) async throws -> LocalDatabase) async -> Bool {
        guard generation == old, library != nil else { return false }
        var token = old
        let saved = origin
        do {
            let address = try saved.map(ConnectionValidation.address)
            let db = try await open(saved.map { store.databaseID(for: $0) } ?? "standalone")
            // That may yet open another Library. If it doesn't, it leaves this one as it was.
            while connecting { try await Task.sleep(for: .milliseconds(100)) }
            guard generation == old else { return false }
            generation = UUID(); token = generation
            libraryEditing?.endSession(); syncing = false; syncError = nil
            resetFeedRefresh(); feedRefreshIssue = nil; feedRefreshStatus = nil
            syncTask?.cancel(); monitor?.cancel(); ruleTask?.cancel()
            pauseEpisodeSearchIndexing()
            if !keepingOffer { bringOverPreview = nil; bringOverSource = nil; acceptingBringOver = false }
            await bringOver?.suspend()
            guard generation == token else { return false }
            try await install(db: db, address: address, token: token, reopening: true)
            guard generation == token else { return false }
            if isStandalone { libraryEditing?.resumeImport() }
            return true
        } catch {
            guard generation == token else { return false }
            // What this still shows can't be changed or saved.
            disconnect()
            store.currentOrigin = saved ?? "standalone"
            if let saved { serverInput = saved }
            connectionFailed(error, server: saved)
            return false
        }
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
        library?.subscription(id)?.title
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
            return library?.activeSubscription(id) != nil
        }
        return true
    }

    func refreshFeeds(_ target: FeedRefreshTarget) async {
        guard canRefresh(target), let source = libraryEditing?.source else { return }
        let token = generation
        let standalone = isStandalone
        let podcastTitle = if case let .subscription(id) = target { refreshPodcastTitle(id) } else { nil as String? }
        refreshingFeeds = target
        feedRefreshIssue = nil; feedRefreshStatus = nil
        announcements.status(feedRefreshProgress)
        let request = Task<RefreshSummary, any Error> { [weak self] in
            switch target {
            case .all:
                return try await source.refreshAllFeeds { [weak self] completed, total in
                    await self?.reportFeedRefresh(completed: completed, total: total, token: token)
                    #if PODLIST_UI_TOUR
                    if completed == 1, Self.tourDelaysOperations { try? await Task.sleep(for: .seconds(20)) }
                    #endif
                }
            case let .subscription(id):
                return try await source.refreshSubscription(id)
            }
        }
        feedRefreshTask = request
        await runSyncPass {
            var message: String?
            var refreshSummary: RefreshSummary?
            var missingSubscription = false
            var syncFailure: (any Error)?
            do {
                refreshSummary = try await withTaskCancellationHandler { try await request.value } onCancel: { request.cancel() }
            } catch {
                if !feedRefreshCancelling && !Task.isCancelled && !(error is CancellationError) {
                    missingSubscription = error as? FeedRefreshFailure == .subscriptionNotFound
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
                if target == .all && refreshSummary?.failed == 0 && !cancelled && syncError == nil { lastSync = Date() }
            } else if refreshSummary != nil || target == .all || missingSubscription {
                // Earlier publishers may already have changed the catalogue.
                syncFailure = await syncLibrary(forceRefresh: true)
                guard generation == token else { return nil }
            }
            resetFeedRefresh()
            let synced = syncFailure == nil && syncError == nil
            if cancelled {
                let message = "Feed refresh cancelled."
                libraryEditing?.notice = message
            } else if case let .subscription(id) = target, refreshSummary != nil || missingSubscription,
                      synced, let library, library.activeSubscription(id) == nil {
                let status = "You’re no longer subscribed to “\(podcastTitle ?? "this podcast")”."
                feedRefreshStatus = status
                libraryEditing?.notice = status
            } else if let message { feedRefreshIssue = FeedRefreshIssue(target: target, message: message) }
            else if let summary = refreshSummary {
                // A 404 is still a failure unless the pull confirms a peer removal.
                let removed = summary.missingSubscriptionIDs.count { id in
                    synced && library != nil && library?.activeSubscription(id) == nil
                }
                let checked = summary.checked - removed
                let failed = summary.failed - removed
                if failed > 0 {
                    let failure = FeedRefreshMessage.finished(checked: checked, failed: failed, notDue: [], now: 0)
                    feedRefreshIssue = FeedRefreshIssue(target: target, message: failure)
                    return syncFailure
                }
                guard synced else { return syncFailure }
                // A stale client can receive a previous check time for a podcast
                // removed on another device. Only describe feeds still followed.
                let remaining = summary.skipped.filter { library?.activeSubscription($0.subscriptionId) != nil }
                let status: String
                if !remaining.isEmpty {
                    status = FeedRefreshMessage.finished(checked: checked, failed: 0, notDue: remaining.map(\.checkedAt),
                                                         now: Int64(Date().timeIntervalSince1970 * 1000))
                } else if checked == 0 && target == .all {
                    status = "No subscribed podcasts to refresh."
                } else {
                    status = target == .all ? "Feeds refreshed." : "Podcast refreshed."
                }
                feedRefreshStatus = status
                // A pull has no other sign that it finished. The notice expires and also announces it.
                libraryEditing?.notice = status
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
        let heartbeat = PerformanceSignposts.isEnabled ? monitorSyncResponsiveness() : nil
        let failure = await operation()
        if let heartbeat {
            heartbeat.cancel()
            let stall = await heartbeat.value
            PerformanceSignposts.syncResources(stallSeconds: stall, rssBytes: peakRSSBytes())
        }
        guard generation == scheduleToken, automaticSync else { return }
        scheduleSync(after: syncSchedule.finish(after: failure), token: scheduleToken)
    }

    private func syncLibrary(forceRefresh: Bool, restoreImportNotice: Bool = true) async -> (any Error)? {
        if isStandalone, let libraryEditing {
            let token = generation
            syncing = true
            var failure: String?
            do { try await libraryEditing.source.refresh() }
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
        lastLibraryPageReload = nil
        defer {
            if generation == token {
                syncing = false
                lastLibraryPageReload = nil
            }
        }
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
            try await updateLibrary()
            guard generation == token else { return nil }
            if failure == nil { playback?.syncCompleted(); playback?.playing?.tryAgain() }
            playback?.playing?.libraryChanged()
            playback?.refresh()
        } catch { failure = error }
        guard generation == token else { return nil }
        let syncFailure = compatibilityFailure ?? failure
        syncError = syncFailure.map { ConnectionValidation.message(for: $0) }
        if syncFailure == nil {
            lastSync = Date()
            await settlePlayChoices(token: token)
            guard generation == token else { return nil }
            try? await libraryEditing?.initialize()
            if generation == token { libraryEditing?.resumeImport(restorePausedNotice: restoreImportNotice) }
        }
        return syncFailure
    }

    nonisolated private static func audioDirectory(_ key: String) throws -> URL {
        try audioDirectory(key, in: ApplicationStorage.directory())
    }

    nonisolated private static func audioDirectory(_ key: String, in directory: URL) -> URL {
        directory.appendingPathComponent("Audio/" + key, isDirectory: true)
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
        guard let source = bringOverSource, bringOverPreview != nil, !syncing, !connecting, !acceptingBringOver else { return }
        var token = generation
        acceptingBringOver = true
        defer { if generation == token { acceptingBringOver = false } }
        if database?.isShared == true {
            guard let ready = await reopenForBringOver() else { return }
            token = generation
            guard ready else { return }
        }
        guard let database else { return }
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

    /// The shared engine gives this Library back, because a bring-over writes to Swift's own file. The
    /// next launch lends it again once that has finished. A kill in between only leaves the offer open.
    /// False if that was refused or the offer declined meanwhile, and nil if this Library isn't open any more.
    private func reopenForBringOver() async -> Bool? {
        guard let shared = database else { return nil }
        var refusal: (any Error)?
        // Nothing else may start on it until it is open again.
        syncing = true; bringOverError = nil
        syncTask?.cancel(); ruleTask?.cancel(); takeBackWatch?.cancel()
        pauseEpisodeSearchIndexing()
        let reopened = await reopenLibrary(token: generation, keepingOffer: true) { id in
            do {
                let keepingDownloads = downloads != nil
                return try await backgroundTime.during { try await shared.reopenWithoutSharing(keepingDownloads: keepingDownloads) }
            } catch {
                refusal = error
                return try await loadDatabase(id, patience: .seconds(10))
            }
        }
        guard reopened else { return nil }
        guard let refusal else { return bringOverPreview != nil }
        bringOverError = ConnectionValidation.bringOverMessage(for: refusal)
        requestSync()
        return false
    }

    public func requestSync() {
        guard library != nil, automaticSync else { return }
        if syncSchedule.trigger() { scheduleSync(after: SyncSchedule.settle, token: generation) }
    }

    /// Another Device changed something: sync now, and once more after a sync that is running.
    private func syncWanted() {
        guard library != nil, automaticSync else { return }
        if syncSchedule.trigger(urgent: true) { scheduleSync(after: .zero, token: generation) }
    }

    /// A complete sync that starts after this call.
    private func syncAgain() async {
        while syncing { do { try await Task.sleep(for: .milliseconds(50)) } catch { return } }
        await sync()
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
        let now = ContinuousClock.now
        if let last = lastLibraryPageReload, last.duration(to: now) < Self.libraryPageReloadInterval {
            return
        }
        lastLibraryPageReload = now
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
                self.playback?.playing?.tryAgain()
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
            do {
                try await Task.sleep(for: .seconds(2))
                try await database.retryCatalogueStatisticsWhenIdle { @MainActor [weak self] in
                    guard let self, self.generation == token else { return false }
                    return !self.syncing && self.refreshingFeeds == nil && self.playback?.wantsPlayback != true
                }
            } catch is CancellationError {
                return
            } catch {
                LibraryMessages.log(error, operation: "Analyze Episode catalogue")
            }
            await Self.indexPendingEpisodes(in: database, isPlaying: { @MainActor [weak self] in
                self?.playback?.wantsPlayback == true
            })
            if !Task.isCancelled, self?.generation == token { self?.episodeSearchTask = nil }
        }
    }

    @concurrent private nonisolated static func indexPendingEpisodes(
        in database: LocalDatabase,
        isPlaying: @escaping @Sendable () async -> Bool
    ) async {
        do {
            // Rust yields to edits, syncs and playback reports itself.
            try await database.indexSharedSearch()
            while !database.isShared {
                let playing = await isPlaying()
                let batchLimit: Int64 = playing ? 16 : 32
                let byteBudget = playing ? 256 * 1024 : 2 * 1024 * 1024
                let indexed = try await database.indexPendingEpisodes(limit: batchLimit, maxBytes: byteBudget)
                if indexed == 0 { break }
                if playing {
                    try await Task.sleep(for: .milliseconds(15))
                } else {
                    await Task.yield()
                }
            }
        } catch is CancellationError {
        } catch {
            LibraryMessages.log(error, operation: "Index Episode Search")
        }
    }

    public func reloadLocal() async {
        do {
            try await updateLibrary()
            scheduleEpisodeSearchIndexing()
            scheduleRules()
        } catch { syncError = ConnectionValidation.message(for: error) }
    }

    func reloadLocalState() async {
        do { try await updateLibrary(incremental: true) }
        catch { syncError = ConnectionValidation.message(for: error) }
    }

    private func catalogueEdited(token: UUID, refreshPlayback: Bool = true) async {
        guard generation == token else { return }
        await reloadLocal()
        guard generation == token else { return }
        if refreshPlayback { playback?.refresh() }
        requestSync()
    }

    @concurrent private nonisolated static func buildLibrary(_ snapshot: LibrarySnapshot, deviceID: String) async -> LibraryModel {
        PerformanceSignposts.measure("LibraryModelInit") { LibraryModel(snapshot: snapshot, deviceID: deviceID) }
    }

    @ObservationIgnored private var libraryRead: Task<Void, any Error>?
    @ObservationIgnored private var libraryRevision: Int64?

    /// Serialize metadata publication so an older read cannot overwrite newer State.
    private func updateLibrary(incremental: Bool = false) async throws {
        #if PODLIST_STATE_BENCH
        let start = ContinuousClock.now
        defer { StateBenchmarkTrace.current?.add("reload", since: start) }
        #endif
        let interval = PerformanceSignposts.begin("UpdateLibrary")
        defer { PerformanceSignposts.end("UpdateLibrary", interval) }
        guard let database, let library else { return }
        let token = generation
        let previous = libraryRead
        let task = Task { @MainActor [weak self] in
            _ = await previous?.result
            guard let self, self.generation == token else { return }
            let read = PerformanceSignposts.begin("UpdateLibraryRead")
            let update: LibraryMetadataRead
            do {
                defer { PerformanceSignposts.end("UpdateLibraryRead", read) }
                update = try await database.readLibraryUpdate(since: self.libraryRevision, incremental: incremental)
            }
            guard self.generation == token else { return }
            let changed: Bool
            switch update.value {
            case let .snapshot(snapshot):
                changed = PerformanceSignposts.measure("UpdateLibraryPublish") { library.applyLocalState(snapshot) }
            case let .patch(patch):
                let prepared = await library.preparePlaylistChanges(patch.state.playlists)
                guard self.generation == token else { return }
                changed = library.applyLocalChanges(patch, playlists: prepared)
            }
            self.libraryRevision = update.revision
            self.updatePlayChoices(nil)
            if update.affectsDownloads { self.scheduleRules() }
            guard changed else { return }
            let snapshot = library.snapshot
            self.libraryChanged?(database, snapshot.isReady)
            PerformanceSignposts.measure("UpdateLibraryReconcile") {
                self.libraryEditing?.reconcile(snapshot)
            }
        }
        libraryRead = task
        try await task.value
    }
    public func record(_ change: Change) async {
        let name: String = switch change {
        case .setPlaybackSettings: "Playback Settings"
        case .setTrashDays: "Trash Retention"
        case .setFeedRefreshInterval: "Feed Check Interval"
        default: "Library Change"
        }
        _ = await editing?.edit([change], name: name, reload: true)
    }
    /// A landed download answers for the audio: read its ID3 Chapters now, so panes and menus show
    /// them without a request of their own. A failed lookup waits for the next play or download.
    private func resolveDownloadedChapters(_ ids: [String]) {
        guard let database, let downloads, !ids.isEmpty else { return }
        let token = generation, origin = origin.flatMap(URL.init(string:))
        Task { [weak self] in
            var found = false
            for id in ids {
                guard let file = await downloads.stored(id) else { continue }
                found = await (try? ChapterResolver.resolve(episodeID: id, origin: origin, database: database, stored: file)) != nil || found
            }
            guard found, let self, self.generation == token else { return }
            self.playback?.refresh()
        }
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
    func receiveDownloadStatuses(_ statuses: [String: DownloadStatus]) async {
        let previousStatuses = rawDownloadStatuses
        let completed = statuses.keys.sorted().compactMap { id -> (String, Bool)? in
            guard let next = statuses[id], let previous = previousStatuses[id] else { return nil }
            if next.phase == .stored, previous.phase != .stored { return (id, true) }
            if next.phase == .failed, previous.phase != .failed || previous.error == nil { return (id, false) }
            return nil
        }
        let sanitized = statuses.mapValues { status in
            var safe = status
            if status.phase == .failed {
                if let details = status.error { LibraryMessages.logDetails(details, operation: "Download Episode") }
                safe.error = FailureOperation.download.message
            }
            return safe
        }
        updateDownloadStatuses(sanitized)
        for (id, stored) in completed where stored { playback?.downloadLanded(id) }
        if let database, database.isShared {
            Task {
                do { try await database.recordDownloads(statuses) }
                catch { if !(error is CancellationError) { LibraryMessages.log(error, operation: "Record Downloads") } }
            }
        }
        guard !completed.isEmpty else { return }
        resolveDownloadedChapters(completed.compactMap { $0.1 ? $0.0 : nil })
        let token = generation
        let summaries = try? await database?.episodeStore.summaries(ids: completed.map { $0.0 }, generation: 0).value
        guard generation == token else { return }
        let titles = Dictionary(uniqueKeysWithValues: (summaries ?? []).map { ($0.id, $0.title) })
        for (id, stored) in completed {
            let title = titles[id] ?? "Episode"
            if stored {
                editing?.showNotice("Downloaded \(title) on this \(ThisDevice.kind).")
            } else {
                #if os(iOS)
                // The phone has no download sidebar: show the failure in the bar with Retry.
                downloadRetry = .request(id)
                downloadError = nil
                downloadError = "Could not download \(title). Check your connection and retry."
                #else
                announcements.error(nil)
                announcements.error("Could not download \(title). Check your connection and retry.")
                #endif
            }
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
                let audioURL = try await database.episodeStore.audioURL(id).flatMap(URL.init(string:))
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
    // MARK: Other Devices

    /// The windows and car screens that can be seen. iOS lets this app stay connected while there are
    /// any, or while it plays.
    @ObservationIgnored private var screens: Set<String> = []
    public func setOnScreen(_ visible: Bool, _ screen: String = "window") {
        let before = screens.isEmpty
        if visible { screens.insert(screen) } else { screens.remove(screen) }
        if before != screens.isEmpty { playback?.playing?.onScreen(!screens.isEmpty) }
    }

    /// Tests and tours put the rules without a network here.
    @ObservationIgnored var connectPlaying: (@MainActor (LocalDatabase, ServerAddress?, any CorePlayingHost) throws -> any PlayingConnection)?

    @ObservationIgnored private var playingQuestion: PlayingQuestionPanel?

    private func joinOtherDevices(db: LocalDatabase, address: ServerAddress?, token: UUID) {
        let connect = connectPlaying ?? (automaticSync && db.isShared ? { try $0.playing(with: $1, host: $2) } : nil)
        guard let connect, let playback else { return }
        do {
            playback.join(try PlayingDevice(database: { [weak self] in self?.generation == token ? self?.database : nil },
                say: { [weak self] in self?.editing?.showNotice($0) }, sync: { [weak self] in
                    guard let self, self.generation == token else { return }
                    self.syncWanted()
                }) { try connect(db, address, $0) })
            playingQuestion = playback.playing.map(PlayingQuestionPanel.init)
        } catch { LibraryMessages.log(error, operation: "Connect to other Devices") }
        #if os(macOS)
        // A Mac can be reached for as long as it is awake.
        screens = ["mac"]
        #endif
        if !screens.isEmpty { playback.playing?.onScreen(true) }
    }

    private func serverVersion(of db: LocalDatabase) async throws -> Int {
        try await db.getMeta("serverProtocolVersion").flatMap(Int.init) ?? SyncProtocol.legacyVersion
    }

    @ObservationIgnored private var knownServerVersion = SyncProtocol.legacyVersion
    /// When the server was last asked, since this Library was opened.
    @ObservationIgnored private var versionAskedAt: ContinuousClock.Instant?
    @ObservationIgnored private var settlingChoices: Task<Void, Never>?
    private func updatePlayChoices(_ version: Int?) {
        if let version { knownServerVersion = version }
        guard let library else { return }
        // Only a server that shares these can have sent some.
        if library.state.playChoices != nil { knownServerVersion = max(knownServerVersion, PlayChoicesModel.firstVersion) }
        playChoices.update(library.state.playChoices, scope: isStandalone ? .standalone
            : knownServerVersion >= PlayChoicesModel.firstVersion ? .allDevices : .thisDevice)
    }

    /// Carries over what was chosen here before these choices were shared. Only after a complete sync:
    /// before that, this Device can't know what the others chose. What was chosen since the server was
    /// last asked doesn't wait for that (`synced` is false), because it counts for all Devices.
    private func settlePlayChoices(token: UUID, synced: Bool = true) async {
        let earlier = settlingChoices
        let settling = Task { await earlier?.value; await carryPlayChoices(token: token, synced: synced) }
        settlingChoices = settling
        await settling.value
    }

    private func carryPlayChoices(token: UUID, synced: Bool) async {
        guard generation == token, let database, let editing else { return }
        if !isStandalone {
            guard var version = try? await serverVersion(of: database), generation == token else { return }
            if version < PlayChoicesModel.firstVersion {
                // The version is stored only by requests that need it. The server may have been updated since.
                let asked = versionAskedAt.map { $0.duration(to: .now) < .seconds(3600) } ?? false
                guard !asked || playChoices.own != PlayChoices() || library?.state.playChoices != nil else { return }
                guard let answer = try? await client?.health().protocolVersion, generation == token else { return }
                versionAskedAt = .now
                version = answer
            }
            guard version >= PlayChoicesModel.firstVersion else { playChoices.serverIsOlder(); return }
            updatePlayChoices(version)
        }
        do {
            let at = Int64(Date().timeIntervalSince1970 * 1000), chosen = playChoices.chosen
            if chosen != PlayChoices() {
                try await database.recordAll([.setPlayChoices(choices: chosen, ifUnset: false)], at: at)
                await reloadLocalState()
                guard generation == token else { return }
                if playChoices.chosen == chosen { playChoices.forget(chosen) }
                requestSync()
            }
            let own = playChoices.own
            guard synced, own != PlayChoices() else { return }
            let waits = try await database.outbox().contains { if case .setPlayChoices = $0.change { true } else { false } }
            guard isStandalone || !waits, generation == token else { return }
            let settled = try PlayChoices.settle(shared: library?.state.playChoices, own: own)
            if let carry = settled.carry {
                try await database.recordAll([.setPlayChoices(choices: carry, ifUnset: true)], at: at)
                await reloadLocalState()
                guard generation == token else { return }
                requestSync()
                // Until this has come back, another Device's choice can still win.
                guard isStandalone else { return }
            }
            playChoices.forget(own)
            if let notice = PlayChoicesModel.notice(settled.replaced) { editing.showNotice(notice) }
        } catch { LibraryMessages.log(error, operation: "Carry over Play choices") }
    }

    /// A change in Settings.
    func choose(_ choices: PlayChoices) {
        guard library != nil, let editing, playChoices.scope == .allDevices || playChoices.scope == .standalone else {
            // The server may have been updated since it was last asked. While a paired Library opens, nobody knows yet.
            let paired = library != nil || store.currentOrigin.map { $0 != "standalone" } ?? false
            playChoices.keepHere(choices, asking: paired)
            let token = generation
            if library != nil { Task { await settlePlayChoices(token: token, synced: false) } }
            return
        }
        Task {
            guard await editing.edit([.setPlayChoices(choices: choices, ifUnset: false)], name: "Playback Settings") else { return }
            playChoices.forget(choices)
        }
    }

    public func shutdownPlayback() async { await playback?.shutdown() }
    public func disconnect() {
        if library != nil || store.currentOrigin != nil { libraryWillDisconnect?() }
        libraryEditing?.endSession()
        pauseEpisodeSearchIndexing()
        let oldPlayback = playback, oldDownloads = downloads, oldBringOver = bringOver
        cleanupTask = Task { await oldBringOver?.suspend(); await oldPlayback?.shutdown(); await oldDownloads?.suspend() }
        editing = nil; playback = nil; downloads = nil; clearDownloadStatuses(); if downloadError != nil { downloadError = nil }; downloadRetry = nil; ruleTask?.cancel()
        generation = UUID(); session = UUID()
        syncTask?.cancel(); monitor?.cancel(); takeBackWatch?.cancel(); takeBackWatch = nil
        syncTask = nil; syncSchedule = SyncSchedule(); monitor = nil; lastLibraryPageReload = nil
        store.currentOrigin = nil
        database = nil; client = nil; library = nil; libraryEditing = nil; origin = nil; ArtworkImages.shared.origin = nil; ArtworkImages.shared.storedAudio = nil
        bringOver = nil; bringOverSource = nil; acceptingBringOver = false; bringOverPreview = nil; bringOverJob = nil; bringOverError = nil; bringOverAvailable = false
        connecting = false; syncing = false; connectionError = nil; libraryRecovery = nil; keptLibraryFiles = []; syncError = nil; compatibilityFailure = nil; lastSync = nil
        resetFeedRefresh(); feedRefreshIssue = nil; feedRefreshStatus = nil
    }
}
