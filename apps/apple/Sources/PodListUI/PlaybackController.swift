import Foundation
import Observation
import PodListDomain
import PodListData

public struct PlaybackDisplay: Equatable, Sendable {
    public struct Metadata: Equatable, Sendable {
        public var title: String, podcast: String
        public var artwork: URL?
    }
    public var episodeID: String, playlistID: String, title: String, podcast: String
    public var position: Double, duration: Double?, speed: Double
    public var playing: Bool, buffering: Bool
    public var chapters: [Chapter]
    public var artwork: URL?
    public var sleep: SleepTimer?
    public var metadata: Metadata { Metadata(title: title, podcast: podcast, artwork: artwork) }
    public var chapterIndex: Int? { PlaybackPolicy.chapterIndex(chapters, position: position) }
    public var chapter: Chapter? { chapterIndex.map { chapters[$0] } }
}

struct PlaybackChapterNavigation: Equatable {
    var title = ""
    var canGoBack = false
    var canGoForward = false
}

struct PlaybackPositionText: Equatable {
    let elapsed: String
    let remaining: String

    init(position: Double, duration: Double?) {
        elapsed = Presentation.time(position)
        remaining = duration.map { "−" + Presentation.time($0 - position) } ?? "—"
    }
}

struct PlaybackSleepValue: Equatable {
    var title = "Sleep Off"
    var description = "Off"
    var active = false

    var compactTitle: String {
        switch title {
        case "Sleep Off": "Off"
        case "End of Chapter": "Chapter"
        case "End of Episode": "Episode"
        default: title
        }
    }
}

/// One serialized event stream covers audio, State refreshes, commands and lifecycle flushes.
/// Accounting advances only after recordAll commits, so failed writes retain the listening tail.
@MainActor @Observable
public final class PlaybackController {
    public private(set) var display: PlaybackDisplay? {
        didSet {
            let nextHasDisplay = display != nil
            if hasDisplay != nextHasDisplay { hasDisplay = nextHasDisplay }
            let nextEpisodeID = display?.episodeID
            if displayedEpisodeID != nextEpisodeID { displayedEpisodeID = nextEpisodeID }
            let nextQueueTarget = display.map { PlaybackQueueTarget(playlistID: $0.playlistID, episodeID: $0.episodeID) }
            if queueTarget != nextQueueTarget { queueTarget = nextQueueTarget }
            let nextMetadata = display?.metadata
            if metadata != nextMetadata { metadata = nextMetadata }
            if oldValue?.podcast != display?.podcast {
                let nextInitials = display.map { Presentation.initials($0.podcast) } ?? ""
                if artworkInitials != nextInitials { artworkInitials = nextInitials }
            }
            let nextSeekDuration = display?.duration
            if seekDuration != nextSeekDuration { seekDuration = nextSeekDuration }
            let nextDisplaySpeed = display?.speed ?? 1
            if displaySpeed != nextDisplaySpeed { displaySpeed = nextDisplaySpeed }
            if oldValue?.speed != display?.speed {
                let nextSpeedTitle = "\(displaySpeed.formatted())×"
                if speedTitle != nextSpeedTitle { speedTitle = nextSpeedTitle }
            }
            if oldValue?.chapters != display?.chapters {
                chapterRows = ChapterRow.rows(display?.chapters ?? [])
                chapterSelection = chapterRows.map { LibraryValue($0.index == chapterIndex) }
            }
            if let display {
                let nextNav = PlaybackChapterNavigation(
                    title: chapterIndex.map { chapterRows[$0].title } ?? "Chapters",
                    canGoBack: PlayerControlPolicy.chapterTarget(display.chapters, index: chapterIndex, position: display.position, next: false) != nil,
                    canGoForward: PlayerControlPolicy.chapterTarget(display.chapters, index: chapterIndex, position: display.position, next: true) != nil)
                if chapterNavigation != nextNav { chapterNavigation = nextNav }
                let elapsedChanged = oldValue?.position.rounded(.down) != display.position.rounded(.down)
                let remaining = display.duration.map { max(0, $0 - display.position).rounded(.down) }
                let previousRemaining = oldValue.flatMap { previous in
                    previous.duration.map { max(0, $0 - previous.position).rounded(.down) }
                }
                if elapsedChanged || previousRemaining != remaining {
                    let nextPositionText = PlaybackPositionText(position: display.position, duration: display.duration)
                    if positionText != nextPositionText { positionText = nextPositionText }
                }
            } else {
                if chapterIndex != nil { chapterIndex = nil }
                let emptyNav = PlaybackChapterNavigation()
                if chapterNavigation != emptyNav { chapterNavigation = emptyNav }
            }
        }
    }
    // Stored projections keep presence and metadata readers independent of position ticks.
    public private(set) var sleepMinutes: Double?
    public private(set) var hasDisplay = false
    private(set) var displayedEpisodeID: String?
    public private(set) var metadata: PlaybackDisplay.Metadata?
    private(set) var artworkInitials = ""
    private(set) var chapterRows: [ChapterRow] = []
    private(set) var chapterSelection: [LibraryValue<Bool>] = []
    private(set) var chapterIndex: Int? {
        didSet {
            guard oldValue != chapterIndex else { return }
            if let oldValue, chapterSelection.indices.contains(oldValue) { chapterSelection[oldValue].set(false) }
            if let chapterIndex, chapterSelection.indices.contains(chapterIndex) { chapterSelection[chapterIndex].set(true) }
        }
    }
    private(set) var queueTarget: PlaybackQueueTarget?
    private(set) var chapterNavigation = PlaybackChapterNavigation()
    private(set) var seekDuration: Double?
    private(set) var positionText = PlaybackPositionText(position: 0, duration: nil)
    private(set) var displaySpeed = 1.0
    private(set) var speedTitle = "1×"
    private(set) var trimmedSeconds = 0
    private(set) var sleepValue = PlaybackSleepValue()
    private(set) var sleepTimer: SleepTimer?
    @ObservationIgnored private var sleepDisplaySeconds: Double?
    public private(set) var error: String? { didSet { announcements.error(error) } }
    @ObservationIgnored let announcements = FeedbackAnnouncements()
    public private(set) var wantsPlayback = false {
        didSet { updateClockTimer() }
    }
    public private(set) var userPlaybackRevision = 0
    @ObservationIgnored private let donate: @MainActor (ActionDonation) -> Void
    @ObservationIgnored private let db: LocalDatabase
    @ObservationIgnored private let audio: any PlayerAudio
    @ObservationIgnored private let clock: PlayerClock
    @ObservationIgnored private let origin: URL?
    @ObservationIgnored private let downloads: DownloadStore?
    @ObservationIgnored private let changed: @MainActor () async -> Void
    @ObservationIgnored private let syncRequested: @MainActor () -> Void
    /// Periodic playing ReportPosition ticks persist locally every 15s, but only trigger
    /// a network sync push every 60s. Pause, seek, speed, end, flush, and user edits push immediately.
    public static let periodicSyncIntervalMillis: Int64 = 60_000
    @ObservationIgnored private var lastSyncRequestedAt: Int64?
    @ObservationIgnored private var hasDeferredSync = false
    @ObservationIgnored private var queuedSequence = 0
    @ObservationIgnored private var tail: Task<Void, Never>?
    @ObservationIgnored private var timerTask: Task<Void, Never>?
    @ObservationIgnored private var chaptersTask: Task<Void, Never>?
    @ObservationIgnored private let lookUpChapters: @Sendable (_ episodeID: String, _ stored: URL?) async throws -> [Chapter]
    /// The loaded Episode whose Chapters lookup answered or is running; cleared by a new load.
    @ObservationIgnored private var chaptersLookup: String?
    private struct PendingReport {
        let session: ListeningSession
        let changes: [Change]
        let ids: [String]
        let at: Int64
        let isPlaying: Bool
        let periodic: Bool
    }
    @ObservationIgnored private var pendingSeekID = 0
    @ObservationIgnored private var pendingSeekTarget: Double?
    @ObservationIgnored private var pendingReport: PendingReport?
    @ObservationIgnored private var session: ListeningSession?
    @ObservationIgnored private var globalSettings: PlaybackSettings?
    @ObservationIgnored private var episode: Episode?
    @ObservationIgnored private var subscription: Subscription?
    @ObservationIgnored private var playlistID: String?
    @ObservationIgnored private var episodeID: String?
    @ObservationIgnored private var observedPlayed: Played?
    @ObservationIgnored private var position = 0.0
    @ObservationIgnored private var duration: Double?
    @ObservationIgnored var resumeWithContext: () -> Bool = { ContextReplay.enabled }
    @ObservationIgnored private var replay = ContextReplay()
    @ObservationIgnored private var settings = PlaybackSettings(speed: 1, skipIntro: 0, skipOutro: 0, volumeBoost: false)
    @ObservationIgnored private var sleep: SleepTimer? {
        didSet {
            if sleepTimer != sleep { sleepTimer = sleep }
            updateClockTimer()
        }
    }
    @ObservationIgnored private var ended = false
    @ObservationIgnored private var sources: [URL] = []
    @ObservationIgnored private var sourceIndex = 0
    @ObservationIgnored private var prepared = false
    @ObservationIgnored private var loadingAt: Double?
    @ObservationIgnored private var reportAt: Int64 = 0
    @ObservationIgnored private var closed = false
    @ObservationIgnored private var system: SystemPlayback?

    public init(database: LocalDatabase, origin: URL?, downloads: DownloadStore? = nil,
                audio: any PlayerAudio = AVPlayerAudio(), clock: PlayerClock = PlayerClock(),
                systemIntegration: Bool = true,
                donate: @escaping @MainActor (ActionDonation) -> Void = { _ in },
                changed: @escaping @MainActor () async -> Void = {},
                syncRequested: @escaping @MainActor () -> Void = {},
                chapters: (@Sendable (_ episodeID: String, _ stored: URL?) async throws -> [Chapter])? = nil) {
        self.donate = donate; db = database; self.origin = origin; self.downloads = downloads; self.audio = audio; self.clock = clock; self.changed = changed; self.syncRequested = syncRequested
        lookUpChapters = chapters ?? { id, stored in
            try await ChapterResolver.resolve(episodeID: id, origin: origin, database: database, stored: stored)
        }
        audio.event = { [weak self] event in self?.enqueue { try await $0.audioEvent(event) } }
        if systemIntegration { system = SystemPlayback(controller: self) }
    }

    private var needsClockTimer: Bool {
        guard !closed else { return false }
        if wantsPlayback { return true }
        if case .until = sleep { return true }
        return false
    }

    var isClockTimerActive: Bool { timerTask != nil }

    private func updateClockTimer() {
        if needsClockTimer {
            guard timerTask == nil else { return }
            timerTask = Task { [weak self] in
                while !Task.isCancelled {
                    do { try await Task.sleep(for: .seconds(0.5)) } catch { return }
                    guard let self else { return }
                    self.pollPlaybackClock()
                }
            }
        } else {
            timerTask?.cancel()
            timerTask = nil
        }
    }

    func pollPlaybackClock() {
        enqueue {
            try await $0.checkBoundary(audioEnded: false)
            try await $0.checkLoading()
            $0.publish()
        }
    }
    private func enqueue(_ action: @escaping @MainActor (PlaybackController) async throws -> Void) {
        queuedSequence += 1
        let previous = tail
        tail = Task { [weak self] in
            await previous?.value
            guard let self, !self.closed else { return }
            do { try await action(self) }
            catch { self.pendingSeekTarget = nil; self.audio.pause(); self.wantsPlayback = false; self.error = LibraryMessages.failure(error, operation: .playback); self.publish() }
        }
    }
    public func settle() async {
        var observed: Int
        repeat { observed = queuedSequence; await tail?.value } while observed != queuedSequence
    }
    public func refresh() {
        let interval = PerformanceSignposts.begin("PlaybackRefresh")
        defer { PerformanceSignposts.end("PlaybackRefresh", interval) }
        enqueue { try await $0.refreshState() }
    }
    public func toggle() { enqueue { if $0.wantsPlayback { try await $0.pauseAudio() } else { try await $0.start(); $0.donatePlay() } } }
    public func play() { announcements.error(nil); enqueue { try await $0.start(); $0.donatePlay() } }
    private func donatePlay() { if wantsPlayback, error == nil { donate(.play) } }
    public func pause() { enqueue { try await $0.pauseAudio() } }

    @ObservationIgnored private var outputPauses = 0

    /// Silence the adapter immediately, before any queued database work.
    /// A pending source load must not start on the replacement route.
    func pauseForOutputChange() {
        guard !closed else { return }
        outputPauses += 1
        audio.pause()
        wantsPlayback = false
        loadingAt = nil
        enqueue { controller in
            defer { controller.outputPauses -= 1 }
            try await controller.pauseAudio()
        }
    }
    public func stop() { enqueue { try await $0.pauseAudio(); $0.audio.stop(); $0.prepared = false; $0.publish() } }
    public func seek(_ seconds: Double) {
        guard seconds.isFinite else { return }
        if episodeID != nil {
            let target = max(0, min(seconds, duration ?? max(0, seconds)))
            if prepared, pendingSeekTarget != nil { audio.cancelPendingSeek() }
            pendingSeekID += 1
            let seekID = pendingSeekID
            pendingSeekTarget = target
            publish()
            enqueue { try await $0.seekAudio(target, seekID: seekID) }
        } else {
            enqueue { try await $0.seekAudio(seconds, seekID: nil) }
        }
    }
    public func skip(_ delta: Double) {
        guard delta.isFinite else { return }
        if episodeID != nil {
            seek((pendingSeekTarget ?? position) + delta)
        } else {
            enqueue { try await $0.seekAudio($0.position + delta, seekID: nil) }
        }
    }
    public func setSpeed(_ speed: Double) {
        guard speed.isFinite, (0.25...4).contains(speed) else { return }
        enqueue { try await $0.applySpeed(speed) }
    }
    func cycleSpeed() {
        enqueue { try await $0.applySpeed(PlayerControlPolicy.cycleSpeed($0.settings.speed)) }
    }
    func stepSpeed(up: Bool) {
        enqueue { try await $0.applySpeed(PlayerControlPolicy.stepSpeed($0.settings.speed, up: up)) }
    }
    private func applySpeed(_ speed: Double) async throws {
        guard speed != settings.speed else { return }
        try await sample(); try await event(.speed(speed)); settings.speed = speed
        if wantsPlayback && outputPauses == 0 { audio.play(speed: speed) }
        publish()
    }
    public func setSleep(_ timer: SleepTimer?) { enqueue { $0.applySleep(timer) } }
    public func sleepAfter(minutes: Double) {
        let minutes = max(1, minutes)
        enqueue { $0.applySleep(.until(uptime: $0.clock.uptime() + minutes * 60), minutes: minutes) }
    }
    public func sleepAtChapterEnd() { enqueue { $0.applySleep($0.chapterEndTimer) } }
    private var chapterEndTimer: SleepTimer {
        .chapterEnd(position: episode?.chapters.first { $0.start > position }?.start ?? .infinity)
    }
    func cycleSleep() {
        enqueue { $0.cycleSleepNow() }
    }
    private func cycleSleepNow() {
        let choice: PlayerControlPolicy.SleepChoice = switch sleep {
        case nil: .off
        case .until: .minutes(sleepMinutes ?? 0)
        case .chapterEnd: .chapter
        case .episodeEnd: .episode
        }
        switch choice.next {
        case .off: applySleep(nil)
        case let .minutes(minutes): applySleep(.until(uptime: clock.uptime() + minutes * 60), minutes: minutes)
        case .chapter: applySleep(chapterEndTimer)
        case .episode: applySleep(.episodeEnd)
        }
    }
    func stepSleep(up: Bool) {
        enqueue { controller in
            let time = controller.clock.uptime()
            let timer = PlayerControlPolicy.stepSleep(controller.sleep, uptime: time, up: up)
            let minutes = (controller.sleepMinutes ?? 0) + (up ? 5 : -5)
            controller.applySleep(timer, minutes: timer == nil ? nil : max(5, minutes))
        }
    }
    private func applySleep(_ timer: SleepTimer?, minutes: Double? = nil) {
        sleep = timer; sleepMinutes = minutes; publish()
    }
    public func chapter(_ delta: Int) {
        enqueue { controller in
            let chapters = controller.episode?.chapters ?? []
            let position = controller.prepared && controller.audio.isPlaying ? controller.audio.position : controller.position
            guard let target = PlayerControlPolicy.chapterTarget(chapters,
                index: PlaybackPolicy.chapterIndex(chapters, position: position), position: position,
                next: delta > 0) else { return }
            try await controller.seekAudio(chapters[target].start, seekID: nil)
        }
    }
    public func playEntry(playlist: String, episode: String) {
        enqueue {
            try await $0.sample(); try await $0.event(.flush)
            try await $0.edit([.setActivePlaylist(playlistId: playlist), .setCursor(playlistId: playlist, episodeId: episode)])
            try await $0.follow(force: true, play: true)
            if $0.error == nil { $0.donate(.playInPlaylist(episode, playlist: playlist)) }
        }
    }
    public func playNow(_ id: String) {
        enqueue {
            try await $0.sample(); try await $0.event(.flush)
            let activeID = try await $0.db.activePlaylistID()
            try await $0.edit([.addEntry(playlistId: activeID, episodeId: id, placement: .now)])
            if $0.episodeID == id && $0.playlistID == activeID && !$0.ended && $0.error == nil { try await $0.start() }
            else { try await $0.follow(force: true, play: true) }
            if $0.error == nil { $0.donate(.playEpisode(id, playlist: activeID)) }
        }
    }
    /// Serialize user edits with reporting and track loads. Flush before capturing an inverse,
    /// then reload only for edits that deliberately change the current playback context.
    public func performUserEdit(reload: Bool, start: Bool = false, restorePlayback: Bool? = nil,
                                action: @escaping @MainActor () async throws -> Void) async throws {
        guard !closed else { throw CancellationError() }
        try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, any Error>) in
            enqueue { controller in
                let before: PlaybackRead
                do {
                    try await controller.sample(); try await controller.event(.flush)
                    before = try await controller.db.readPlayback(currentID: controller.episodeID)
                    try await action()
                } catch { continuation.resume(throwing: error); return }
                // Audio failure after a successful durable edit must not make the form retry it.
                do {
                    let after = try await controller.db.readPlayback(currentID: controller.episodeID)
                    let targetChanged = before.entry != after.entry || (after.entry != nil && before.playlistID != after.playlistID)
                    let playedChanged = before.current?.played != after.current?.played
                    // Sync can advance the cursor while the playing device holds its loaded Entry.
                    let targetIsLoaded = after.entry?.episodeId == controller.episodeID && after.playlistID == controller.playlistID
                    if let restorePlayback {
                        // Restore directly. Loading with Play and then pausing can briefly emit audio.
                        if targetChanged || !targetIsLoaded || playedChanged {
                            try await controller.follow(force: true, play: restorePlayback, using: after)
                        } else if restorePlayback { try await controller.start() }
                        else { try await controller.pauseAudio() }
                    } else if start && !targetChanged && targetIsLoaded && !controller.ended &&
                        controller.error == nil && controller.session?.finished == false {
                        try await controller.start()
                    } else if start || (reload && (targetChanged || playedChanged)) {
                        try await controller.follow(force: true, play: start || controller.wantsPlayback, using: after)
                    } else { try await controller.refreshState(using: after) }
                } catch {
                    controller.audio.pause(); controller.wantsPlayback = false
                    controller.error = LibraryMessages.failure(error, operation: .playback); controller.publish()
                }
                if start { controller.userPlaybackRevision += 1 }
                continuation.resume()
            }
        }
    }

    public func flush() { enqueue { try await $0.sample(); try await $0.event(.flush) } }
    public func shutdown() async {
        enqueue { try await $0.sample(); try await $0.event(.pause) }
        await settle()
        closed = true; timerTask?.cancel(); timerTask = nil; chaptersTask?.cancel(); audio.stop(); audio.event = nil
        system?.close(); system = nil
    }
    private func triggerImmediateSync(at: Int64? = nil) {
        lastSyncRequestedAt = at ?? clock.now()
        hasDeferredSync = false
        syncRequested()
    }
    private func edit(_ changes: [Change]) async throws {
        guard !changes.isEmpty else { return }
        let at = clock.now()
        try await db.recordAll(changes, at: at)
        await changed()
        triggerImmediateSync(at: at)
    }
    private func commitPendingReport() async throws {
        guard let pending = pendingReport else { return }
        do {
            let interval = PerformanceSignposts.begin("PositionReportCommit")
            defer { PerformanceSignposts.end("PositionReportCommit", interval) }
            try await db.recordPlaybackReport(pending.changes, at: pending.at, ids: pending.ids, isPlaying: pending.isPlaying)
        }
        session = pending.session; pendingReport = nil
        for change in pending.changes {
            if case let .reportPosition(_, _, _, listenedAt, _) = change {
                reportAt = listenedAt
                #if PODLIST_UI_TOUR && os(macOS)
                TourResponseTiming.positionReportCommitted()
                #endif
            }
        }
        await changed()
        let isPurePeriodicReport = pending.periodic && pending.isPlaying && pending.changes.allSatisfy {
            switch $0 {
            case .reportPosition, .recordListening: true
            default: false
            }
        }
        if !isPurePeriodicReport {
            triggerImmediateSync(at: pending.at)
        } else if let last = lastSyncRequestedAt, pending.at - last >= Self.periodicSyncIntervalMillis {
            triggerImmediateSync(at: pending.at)
        } else {
            if lastSyncRequestedAt == nil { lastSyncRequestedAt = pending.at }
            hasDeferredSync = true
        }
    }
    private func event(_ event: ListeningSession.Event, periodic: Bool = false) async throws {
        try await commitPendingReport()
        guard var candidate = session else { return }
        let at = clock.now()
        if case .play = event, !hasDeferredSync { lastSyncRequestedAt = at }
        let changes = candidate.accept(event, at: at, offsetMinutes: clock.offset(at))
        if changes.isEmpty {
            session = candidate
            if !periodic && hasDeferredSync {
                switch event {
                case .pause, .failure, .seek, .speed, .ended, .flush, .externalPlayed:
                    triggerImmediateSync(at: at)
                default: break
                }
            }
            return
        }
        pendingReport = PendingReport(session: candidate, changes: changes, ids: changes.map { _ in UUID().uuidString },
                                      at: at, isPlaying: wantsPlayback && audio.isPlaying, periodic: periodic)
        try await commitPendingReport()
    }
    private func sample(periodic: Bool = false) async throws {
        guard prepared, audio.isPlaying else { return }
        position = audio.position; duration = audio.duration ?? duration
        try await event(.position(seconds: position, duration: duration), periodic: periodic)
    }
    private func refreshState(using fresh: PlaybackRead? = nil) async throws {
        let interval = PerformanceSignposts.begin("PlaybackRefreshState")
        defer { PerformanceSignposts.end("PlaybackRefreshState", interval) }
        let previousSettings = globalSettings.map { PlaybackPolicy.settings($0, override: subscription?.playbackSettings ?? .init()) }
        let latest: PlaybackRead
        if let fresh { latest = fresh } else { latest = try await db.readPlayback(currentID: episodeID) }
        globalSettings = latest.settings
        if let current = latest.current {
            let played = current.played
            if played != nil, played != observedPlayed, session?.finished != true { try await event(.externalPlayed) }
            observedPlayed = played
            if let fresh = current.episode {
                let oldURL = episode?.audioUrl
                episode = fresh; subscription = current.subscription
                try await event(.metadata(subscriptionId: fresh.subscriptionId, threshold: subscription?.playedThreshold))
                let effective = PlaybackPolicy.settings(latest.settings, override: subscription?.playbackSettings ?? .init())
                audio.configure(latest.audioSettings.resolve(fresh.subscriptionId, legacyBoost: effective.volumeBoost))
                if effective != previousSettings {
                    try await sample(); try await event(.speed(effective.speed)); settings = effective
                    if prepared { loadSource(play: wantsPlayback) }
                }
                duration = audio.duration ?? fresh.duration
                if prepared, oldURL != fresh.audioUrl {
                    try await sample(); try await event(.flush); try await event(.discontinuity)
                    await chooseSources(); loadSource(play: wantsPlayback)
                }
            }
        }
        // Sampling while changing metadata can commit another State mutation.
        try await follow(using: latest.current == nil ? latest : nil)
        publish()
    }
    private func follow(force: Bool = false, play: Bool = false, using supplied: PlaybackRead? = nil) async throws {
        if !force && PlaybackPolicy.holdLoaded(playing: wantsPlayback, finished: session?.finished == true, ended: ended) { return }
        let fresh: PlaybackRead
        if let supplied { fresh = supplied } else { fresh = try await db.readPlayback() }
        expireSleepWithoutEntry()
        globalSettings = fresh.settings
        guard let entry = fresh.entry else {
            pendingSeekID += 1; pendingSeekTarget = nil
            try await event(.flush); audio.stop(); prepared = false; wantsPlayback = false
            if display != nil { display = nil }
            if case .until = sleep {} else { sleep = nil; sleepMinutes = nil }
            replay = ContextReplay()
            episodeID = nil; playlistID = nil; session = nil; system?.update(nil); return
        }
        if !force, entry.episodeId == episodeID, fresh.playlistID == playlistID, session?.finished == false {
            if !wantsPlayback, entry.positionAt > reportAt, abs(position - entry.position) >= 1 {
                replay = ContextReplay()
                position = entry.position; if prepared { await audio.seek(position) }
                try await event(.remotePosition(seconds: position, listenedAt: entry.positionAt)); reportAt = entry.positionAt
            }
            return
        }
        try await event(.flush)
        pendingSeekID += 1; pendingSeekTarget = nil
        replay = ContextReplay()
        audio.stop(); prepared = false
        playlistID = fresh.playlistID; episodeID = entry.episodeId
        episode = fresh.target?.episode
        subscription = fresh.target?.subscription
        settings = PlaybackPolicy.settings(fresh.settings, override: subscription?.playbackSettings ?? .init())
        audio.configure(fresh.audioSettings.resolve(episode?.subscriptionId ?? "", legacyBoost: settings.volumeBoost))
        position = entry.position; duration = episode?.duration
        session = ListeningSession(playlistId: fresh.playlistID, episodeId: entry.episodeId, subscriptionId: episode?.subscriptionId,
            initialPosition: position, initialSpeed: settings.speed, initialDuration: duration, threshold: subscription?.playedThreshold, initialAt: clock.now())
        reportAt = entry.positionAt; observedPlayed = fresh.target?.played
        ended = false; error = nil
        if case .until = sleep {} else { sleep = nil }
        await chooseSources(); wantsPlayback = play
        chaptersTask?.cancel(); chaptersLookup = nil
        // Intro skipping is applied on Play, so merely opening the app creates no Operation.
        if play { try await prepareAndPlay(); resolveChapters() }
        publish()
    }
    private func chooseSources() async {
        let stored = if let episodeID { await downloads?.stored(episodeID) } else { nil as URL? }
        sources = PlaybackPolicy.sources(stored: stored, host: episode.flatMap { URL(string: $0.audioUrl) },
            proxy: episodeID.flatMap { id in origin.map { AudioSource.proxy($0, episodeID: id) } })
        sourceIndex = 0
    }
    private func loadSource(play requested: Bool) {
        let play = requested && outputPauses == 0
        guard sources.indices.contains(sourceIndex) else { error = "Audio is unavailable. Retry playback."; wantsPlayback = false; return }
        prepared = true; wantsPlayback = play; loadingAt = play ? clock.uptime() : nil
        audio.load(sources[sourceIndex], position: position, speed: settings.speed, boost: settings.volumeBoost, play: play)
    }
    private func prepareAndPlay() async throws {
        let start = PlaybackPolicy.startPosition(position, duration: duration, skipIntro: settings.skipIntro)
        if start != position { try await event(.seek(seconds: start)); position = start }
        // A completed download may have arrived since this paused Entry was restored.
        await chooseSources(); loadSource(play: true)
    }
    private func start() async throws {
        if error != nil { try await follow(force: true, play: true); return }
        if episodeID == nil || ended {
            let state = try await db.readPlayback()
            if state.cursor == nil, let first = state.firstEntryID {
                try await edit([.setCursor(playlistId: state.playlistID, episodeId: first)])
            }
            try await follow(force: true)
        } else { try await follow() }
        guard episodeID != nil else { return }
        guard outputPauses == 0 else { return }
        audio.refreshContextPreference()
        if !resumeWithContext() { replay = ContextReplay() }
        if !wantsPlayback, resumeWithContext(),
           let target = replay.consume(time: clock.uptime(), position: position,
                floor: max(settings.skipIntro, episode?.chapters.last(where: { $0.start <= position })?.start ?? 0),
                boundaries: audio.speechBoundaries) {
            // Local replay is not a listener-initiated seek. Keep the shared
            // Position intact until we have new playback samples to report.
            try await event(.discontinuity)
            position = target
            if prepared { await audio.seek(target) }
        }
        wantsPlayback = true
        if prepared { audio.play(speed: settings.speed) } else { try await prepareAndPlay() }
        resolveChapters(); publish()
    }
    private func pauseAudio() async throws {
        let remember = resumeWithContext() && audio.isPlaying
        try await sample(); try await event(.pause)
        if remember { replay.remember(time: clock.uptime(), position: position) }
        wantsPlayback = false; audio.pause(); loadingAt = nil
        try await follow(); publish()
    }
    private func seekAudio(_ seconds: Double, seekID: Int?) async throws {
        if let seekID, seekID != pendingSeekID { return }
        guard seconds.isFinite, episodeID != nil else {
            if let seekID, seekID == pendingSeekID { pendingSeekTarget = nil; publish() }
            return
        }
        let target = max(0, min(seconds, duration ?? max(0, seconds)))
        let activeID: Int
        if let seekID {
            activeID = seekID
        } else {
            pendingSeekID += 1
            activeID = pendingSeekID
            pendingSeekTarget = target
            publish()
        }
        replay = ContextReplay()
        try await sample()
        if activeID != pendingSeekID { return }
        try await event(.seek(seconds: target)); position = target
        if prepared { await audio.seek(target) }
        if activeID != pendingSeekID { return }
        pendingSeekTarget = nil
        try await event(.discontinuity); publish()
    }
    private func audioEvent(_ value: PlayerAudioEvent) async throws {
        // Notifications already queued by the adapter can arrive after Pause or an edit.
        // They must never grant playback intent or advance a paused Playlist.
        if case .playing = value, !wantsPlayback { audio.pause(); return }
        guard prepared else { return }
        switch value {
        case .tick: try await sample(periodic: true); try await checkBoundary(audioEnded: false)
        case .playing:
            guard wantsPlayback else { audio.pause(); return }
            position = audio.position; duration = audio.duration ?? duration; loadingAt = nil
            try await event(.discontinuity); try await event(.position(seconds: position, duration: duration)); try await event(.play)
        case .waiting: try await event(.flush); try await event(.discontinuity); loadingAt = clock.uptime()
        case .paused: try await event(.flush); try await event(.discontinuity)
        case .discontinuity: try await event(.flush); try await event(.discontinuity)
        case .ended:
            guard wantsPlayback else { return }
            position = audio.position; duration = audio.duration ?? duration
            try await event(.position(seconds: position, duration: duration)); try await checkBoundary(audioEnded: true)
        case .failure: try await fallback()
        }
        publish()
    }
    private func fallback() async throws {
        let wanted = wantsPlayback
        // Failed AVPlayerItems can return invalid/zero currentTime; keep the last accepted Position.
        if audio.position > 0 { position = audio.position }
        try await event(.failure); sourceIndex += 1
        if sourceIndex < sources.count { loadSource(play: wanted) }
        else { error = "Could not play the downloaded file, publisher or server audio. Retry playback."; wantsPlayback = false; loadingAt = nil; audio.pause() }
    }
    private func checkLoading() async throws {
        if wantsPlayback, let loadingAt, clock.uptime() - loadingAt >= 10 { try await fallback() }
    }
    private func expireSleepWithoutEntry() {
        guard episodeID == nil || ended, case let .until(deadline) = sleep, clock.uptime() >= deadline else { return }
        sleep = nil
        sleepMinutes = nil
    }

    private func checkBoundary(audioEnded: Bool) async throws {
        expireSleepWithoutEntry()
        let timedSleep: Bool = if case .until = sleep { true } else { false }
        guard episodeID != nil, !ended, wantsPlayback || timedSleep else { return }
        let decision = PlaybackPolicy.boundary(position: position, duration: duration, skipOutro: wantsPlayback ? settings.skipOutro : 0, ended: audioEnded, sleep: sleep, uptime: clock.uptime())
        guard decision != .continue else { return }
        let episodeEnd = audioEnded || (wantsPlayback && settings.skipOutro > 0 && duration.map { position >= $0 - settings.skipOutro } == true)
        if episodeEnd { try await event(.ended); ended = true }
        wantsPlayback = false; audio.pause(); loadingAt = nil
        try await event(.pause)
        if decision == .sleep { sleep = nil; sleepMinutes = nil; if episodeEnd { try await follow(force: true) } }
        else { try await follow(force: true, play: true) }
    }
    /// Called when playback starts, never on a paused load: a lookup can reach the publisher. An
    /// answer, even none, stands for this load; a failure is retried at the next play.
    private func resolveChapters() {
        guard let id = episodeID, episode?.chapters.isEmpty != false, chaptersLookup != id else { return }
        chaptersLookup = id
        let downloads = downloads, lookUp = lookUpChapters
        chaptersTask = Task { [weak self] in
            let stored = await downloads?.stored(id)
            do {
                let chapters = try await lookUp(id, stored)
                guard !chapters.isEmpty, !Task.isCancelled else { return }
                self?.refresh()
            } catch {
                if self?.chaptersLookup == id { self?.chaptersLookup = nil }
            }
        }
    }
    private func publish() {
        let trimmed = Int(audio.trimmedSeconds)
        if trimmedSeconds != trimmed { trimmedSeconds = trimmed }
        publishSleep()
        guard let episodeID, let playlistID else { return }
        let shownPosition = pendingSeekTarget ?? position
        let chapters = episode?.chapters ?? []
        let index = PlaybackPolicy.chapterIndex(chapters, position: shownPosition)
        let artwork = index.flatMap { chapters[$0].artwork } ?? episode?.artwork ?? subscription?.artwork
        if chapterIndex != index { chapterIndex = index }
        let next = PlaybackDisplay(episodeID: episodeID, playlistID: playlistID, title: episode?.title ?? "Episode details pending sync",
            podcast: subscription?.title ?? "Podcast details pending sync", position: shownPosition, duration: duration, speed: settings.speed,
            playing: wantsPlayback, buffering: wantsPlayback && loadingAt != nil, chapters: chapters,
            artwork: artwork.flatMap { URL(string: $0.url) }, sleep: sleep)
        guard display != next else { return }
        display = next
        system?.update(display)
    }

    private func publishSleep() {
        let next: PlaybackSleepValue
        switch sleep {
        case let .until(deadline):
            let seconds = ceil(max(0, deadline - clock.uptime()))
            guard seconds != sleepDisplaySeconds else { return }
            sleepDisplaySeconds = seconds
            let countdown = Presentation.time(seconds)
            next = PlaybackSleepValue(title: countdown, description: "\(countdown) remaining", active: true)
        case .chapterEnd:
            sleepDisplaySeconds = nil
            next = PlaybackSleepValue(title: "End of Chapter", description: "End of Chapter", active: true)
        case .episodeEnd:
            sleepDisplaySeconds = nil
            next = PlaybackSleepValue(title: "End of Episode", description: "End of Episode", active: true)
        case nil:
            sleepDisplaySeconds = nil
            next = PlaybackSleepValue()
        }
        if sleepValue != next { sleepValue = next }
    }
}
