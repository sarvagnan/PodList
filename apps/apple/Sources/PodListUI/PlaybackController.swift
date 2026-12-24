import Foundation
import Observation
import PodListCore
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

/// Carries out what `CorePlaybackContract` decides. One queue takes the listener's commands, what the
/// player says, State refreshes and edits, each to its end. In `apply` the contract and the player
/// change together without suspending. Reports are stored after that, before an ended Entry advances.
/// A report that can't be stored is kept, and goes first the next time.
///
/// Sources, skipped intros and outros, local days and which Entry is next are decided here.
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
    @ObservationIgnored private var db: LocalDatabase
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
    @ObservationIgnored private let looksUpChaptersItself: Bool
    @ObservationIgnored private var lookUpChapters: @Sendable (_ episodeID: String, _ stored: URL?) async throws -> [Chapter]
    /// The loaded Episode whose Chapters lookup answered or is running; cleared by a new load.
    @ObservationIgnored private var chaptersLookup: String?
    /// This Episode ended. The next Entry loads once Played is stored, and plays if this is true.
    @ObservationIgnored private var followWaits: Bool?
    private struct Report {
        let changes: [Change]
        let ids: [String]
        let at: Int64
        let isPlaying: Bool
        let urgent: Bool
    }
    /// What the player was doing when something happened, which can be long before the queue gets to it.
    private struct Moment {
        let order: Int
        let opening: Int
        let command: UInt64
        let position: Double
        let duration: Double?
        let playing: Bool
        let seeking: Bool
    }
    @ObservationIgnored private let contract = CorePlaybackContract()
    @ObservationIgnored private var status: CorePlaybackStatus?
    @ObservationIgnored private var unstored: [Report] = []
    /// The newest command the player was given, and the oldest seek that hasn't landed.
    @ObservationIgnored private var taken: UInt64 = 0
    @ObservationIgnored private var unlanded: UInt64?
    @ObservationIgnored private var landing: (command: UInt64, position: Double)?
    @ObservationIgnored private var seekTask: Task<Void, Never>?
    @ObservationIgnored private var moments = 0
    @ObservationIgnored private var lastSampled = 0
    /// Counts items given to the player: a load can go through several sources.
    @ObservationIgnored private var openings = 0
    /// The current item has played, so its Position and duration are its own.
    @ObservationIgnored private var opened = false
    /// The player was told to play and not to pause since.
    @ObservationIgnored private var running = false
    @ObservationIgnored private var audioSpeed = 1.0
    @ObservationIgnored private var stoppedAt: Double?
    /// Where Resume with Context went back to. The contract isn't told until the player gets past it.
    @ObservationIgnored private var replayFrom: Double?
    /// What the contract was last told about the Episode.
    @ObservationIgnored private var loadedRules: (threshold: Double?, duration: Double?) = (nil, nil)
    /// Played by the listener or another Device: only listening is reported from then on.
    @ObservationIgnored private var externallyPlayed = false
    @ObservationIgnored private var sleepDeadline: Double?
    @ObservationIgnored private var chapterStarts: [Double]?
    @ObservationIgnored private var pendingSeekID = 0
    @ObservationIgnored private var pendingSeekTarget: Double?
    @ObservationIgnored private var globalSettings: PlaybackSettings?
    @ObservationIgnored private var episode: Episode?
    @ObservationIgnored private var subscription: Subscription?
    @ObservationIgnored private var playlistID: String?
    @ObservationIgnored private var episodeID: String?
    @ObservationIgnored private var observedPlayed: Played?
    private var position: Double { status?.position ?? 0 }
    private var shownPosition: Double { pendingSeekTarget ?? replayFrom ?? position }
    private var ended: Bool { status?.ended == true }
    private var finished: Bool { externallyPlayed || status?.finished == true }
    @ObservationIgnored private var duration: Double?
    @ObservationIgnored var resumeWithContext: () -> Bool = { ContextReplay.enabled }
    @ObservationIgnored var playPlacement: () -> PlayPlacement = { .preferred }
    @ObservationIgnored private var replay = ContextReplay()
    @ObservationIgnored private var settings = PlaybackSettings(speed: 1, skipIntro: 0, skipOutro: 0, volumeBoost: false)
    @ObservationIgnored private var sleep: SleepTimer? {
        didSet {
            if sleepTimer != sleep { sleepTimer = sleep }
            updateClockTimer()
        }
    }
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
        looksUpChaptersItself = chapters == nil
        lookUpChapters = chapters ?? Self.chapterLookUp(in: database, origin: origin)
        audio.event = { [weak self] event in self?.heard(event) }
        if systemIntegration { system = SystemPlayback(controller: self) }
    }

    private static func chapterLookUp(in db: LocalDatabase, origin: URL?) -> @Sendable (String, URL?) async throws -> [Chapter] {
        { id, stored in try await ChapterResolver.resolve(episodeID: id, origin: origin, database: db, stored: stored) }
    }

    /// This Library was opened again. What plays goes on, and what couldn't be stored meanwhile is stored now.
    func move(to database: LocalDatabase) {
        enqueue {
            $0.db = database
            if $0.looksUpChaptersItself { $0.lookUpChapters = Self.chapterLookUp(in: database, origin: $0.origin) }
            try await $0.send([], urgent: false)
            $0.publish()
        }
        refresh()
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
            $0.expireSleepWithoutEntry()
            try await $0.send([.tick], urgent: false)
            try await $0.checkStopped()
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
            catch { await self.failed(error) }
        }
    }
    public func settle() async {
        var observed: Int
        repeat {
            observed = queuedSequence
            await tail?.value
            await seekTask?.value
        } while observed != queuedSequence || seekTask != nil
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
        let last = sampled(moment())
        audio.pause()
        running = false
        wantsPlayback = false
        loadingAt = nil
        enqueue { controller in
            defer { controller.outputPauses -= 1 }
            try await controller.pauseAudio(last: last)
        }
    }
    public func stop() { enqueue { try await $0.pauseAudio(); $0.unloadAudio(); $0.publish() } }
    public func seek(_ seconds: Double) {
        guard seconds.isFinite else { return }
        if episodeID != nil {
            let target = max(0, min(seconds, duration ?? max(0, seconds)))
            if prepared, seekTask != nil { audio.cancelPendingSeek() }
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
            seek(shownPosition + delta)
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
        try await send(sampled(moment()) + [.setSpeed(speed: speed)]); settings.speed = speed
        publish()
    }
    public func setSleep(_ timer: SleepTimer?) { enqueue { try await $0.applySleep(timer) } }
    public func sleepAfter(minutes: Double) {
        let minutes = max(1, minutes)
        enqueue { try await $0.applySleep(.until(uptime: $0.clock.uptime() + minutes * 60), minutes: minutes) }
    }
    public func sleepAtChapterEnd() { enqueue { try await $0.sleepAtNextChapter() } }
    private func sleepAtNextChapter() async throws {
        try await applySleep(chapters: episode?.chapters.map(\.start) ?? [])
    }
    func cycleSleep() {
        enqueue { try await $0.cycleSleepNow() }
    }
    private func cycleSleepNow() async throws {
        let choice: PlayerControlPolicy.SleepChoice = switch sleep {
        case nil: .off
        case .until: .minutes(sleepMinutes ?? 0)
        case .chapterEnd: .chapter
        case .episodeEnd: .episode
        }
        switch choice.next {
        case .off: try await applySleep(nil)
        case let .minutes(minutes): try await applySleep(.until(uptime: clock.uptime() + minutes * 60), minutes: minutes)
        case .chapter: try await sleepAtNextChapter()
        case .episode: try await applySleep(.episodeEnd)
        }
    }
    func stepSleep(up: Bool) {
        enqueue { controller in
            let time = controller.clock.uptime()
            let timer = PlayerControlPolicy.stepSleep(controller.sleep, uptime: time, up: up)
            let minutes = (controller.sleepMinutes ?? 0) + (up ? 5 : -5)
            try await controller.applySleep(timer, minutes: timer == nil ? nil : max(5, minutes))
        }
    }
    private func applySleep(_ timer: SleepTimer?, minutes: Double? = nil) async throws {
        switch timer {
        case let .until(deadline):
            let seconds = deadline - clock.uptime()
            sleepDeadline = seconds > 0 ? deadline : nil
            try await send([.setSleep(sleep: .after(seconds: seconds))], urgent: false)
            sleepMinutes = sleep == nil ? nil : minutes
        case let .chapterEnd(position): try await applySleep(chapters: position.isFinite ? [position] : [])
        case .episodeEnd, nil:
            sleepDeadline = nil; chapterStarts = nil
            try await send([.setSleep(sleep: timer == nil ? nil : .episodeEnd)], urgent: false)
        }
        publish()
    }
    private func applySleep(chapters starts: [Double]) async throws {
        sleepDeadline = nil; chapterStarts = starts
        try await send([.setSleep(sleep: .chapterEnd(starts: starts))], urgent: false)
        publish()
    }
    public func chapter(_ delta: Int) {
        enqueue { controller in
            let chapters = controller.episode?.chapters ?? []
            try await controller.send(controller.sampled(controller.moment()), urgent: false)
            let position = controller.position
            guard let target = PlayerControlPolicy.chapterTarget(chapters,
                index: PlaybackPolicy.chapterIndex(chapters, position: position), position: position,
                next: delta > 0) else { return }
            try await controller.seekAudio(chapters[target].start, seekID: nil)
        }
    }
    public func playEntry(playlist: String, episode: String) {
        enqueue {
            try await $0.report()
            try await $0.edit([.setActivePlaylist(playlistId: playlist), .setCursor(playlistId: playlist, episodeId: episode)])
            try await $0.follow(force: true, play: true)
            if $0.error == nil { $0.donate(.playInPlaylist(episode, playlist: playlist)) }
        }
    }
    public func playNow(_ id: String) {
        enqueue {
            try await $0.report()
            let activeID = try await $0.db.activePlaylistID(), place = $0.playPlacement(), at = $0.clock.now()
            _ = try await $0.db.reversibleEditWithRevision(at: at, playlistTarget: .id(activeID)) { state in
                guard let playlist = state.playlists.first(where: { $0.id == activeID }) else { return [] }
                return EpisodeActions.addMany([id], playlist: playlist, placement: .now, place: place)
            }
            await $0.changed()
            $0.triggerImmediateSync(at: at)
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
                    try await controller.report()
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
                        controller.error == nil && !controller.finished {
                        try await controller.start()
                    } else if start || (reload && (targetChanged || playedChanged)) {
                        try await controller.follow(force: true, play: start || controller.wantsPlayback, using: after)
                    } else { try await controller.refreshState(using: after) }
                } catch {
                    await controller.failed(error)
                }
                if start { controller.userPlaybackRevision += 1 }
                continuation.resume()
            }
        }
    }

    public func flush() { enqueue { try await $0.report() } }
    public func shutdown() async {
        enqueue { try await $0.send($0.sampled($0.moment()) + [.pause]) }
        audio.cancelPendingSeek()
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
    /// Reports go in the order they were decided. The queue lets only one caller in at a time.
    private func store() async throws {
        while let report = unstored.first {
            do {
                let interval = PerformanceSignposts.begin("PositionReportCommit")
                defer { PerformanceSignposts.end("PositionReportCommit", interval) }
                try await db.recordPlaybackReport(report.changes, at: report.at, ids: report.ids, isPlaying: report.isPlaying)
            } catch {
                guard await db.isLosingLibrary else { throw error }
                return
            }
            unstored.removeFirst()
            for change in report.changes {
                if case let .reportPosition(playlist, episode, _, listenedAt, _) = change,
                   playlist == playlistID, episode == episodeID {
                    reportAt = listenedAt
                    #if PODLIST_UI_TOUR && os(macOS)
                    TourResponseTiming.positionReportCommitted()
                    #endif
                }
            }
            await changed()
            let isPurePeriodicReport = !report.urgent && report.isPlaying && report.changes.allSatisfy {
                switch $0 {
                case .reportPosition, .recordListening: true
                default: false
                }
            }
            if !isPurePeriodicReport {
                triggerImmediateSync(at: report.at)
            } else if let last = lastSyncRequestedAt, report.at - last >= Self.periodicSyncIntervalMillis {
                triggerImmediateSync(at: report.at)
            } else {
                if lastSyncRequestedAt == nil { lastSyncRequestedAt = report.at }
                hasDeferredSync = true
            }
        }
    }

    // MARK: Contract

    /// One turn of the queue. `urgent` is for what the listener did, which syncs at once.
    private func send(_ inputs: [CorePlaybackInput], urgent: Bool = true) async throws {
        let hadEnded = ended, reports = unstored.count
        let advances = apply(inputs, urgent: urgent)
        let quiet = unstored.count == reports
        try await store()
        if quiet && urgent && hasDeferredSync { triggerImmediateSync() }
        // Played is stored, so the Cursor says what is next. Without an advance the listener had
        // paused or fallen asleep: the next Entry waits for them.
        if advances || ended && !hadEnded { followWaits = advances }
        guard unstored.isEmpty, let play = followWaits else { return }
        followWaits = nil
        try await follow(force: true, play: play)
    }

    /// Must not suspend: the player has to take the commands of one input before the next is decided.
    private func apply(_ inputs: [CorePlaybackInput], urgent: Bool) -> Bool {
        let at = clock.now(), audible = wantsPlayback && audio.isPlaying
        var changes: [Change] = [], advances = false
        for input in inputs {
            let answer = contract.apply(at: at, input: input)
            status = answer.status
            for effect in answer.effects {
                switch effect {
                case let .reportPosition(episode, playlist, position, listened):
                    let amounts = amounts(listened, endingAt: at)
                    if !externallyPlayed {
                        changes.append(.reportPosition(playlistId: playlist, episodeId: episode, position: max(0, position),
                                                       listenedAt: at, listening: amounts.isEmpty ? nil : amounts))
                    } else if !amounts.isEmpty { changes.append(.recordListening(amounts: amounts)) }
                case let .recordListening(_, _, listened):
                    let amounts = amounts(listened, endingAt: at)
                    if !amounts.isEmpty { changes.append(.recordListening(amounts: amounts)) }
                case let .markPlayed(episode, playlist):
                    if !externallyPlayed {
                        changes.append(.markPlayed(episodeId: episode, source: .playback(playlistId: playlist)))
                    }
                case .advance: advances = true
                default: perform(effect)
                }
            }
        }
        if !changes.isEmpty {
            unstored.append(Report(changes: changes, ids: changes.map { _ in UUID().uuidString },
                                   at: at, isPlaying: audible, urgent: urgent))
        }
        readStatus()
        return advances
    }

    private func amounts(_ seconds: Double, endingAt at: Int64) -> [ListeningAmount] {
        guard let subscriptionId = episode?.subscriptionId else { return [] }
        return Listening.split(seconds: seconds, endingAt: Double(at), offsetMinutes: clock.offset(at)).map {
            ListeningAmount(day: $0.day, subscriptionId: subscriptionId, seconds: $0.seconds)
        }
    }

    private func perform(_ effect: CorePlaybackEffect) {
        switch effect {
        case let .load(command, _, _, _, _, play):
            taken = command
            if play { open(play: true) } else { unloadAudio() }
        case let .play(command):
            taken = command
            // The pause for the lost output is already on its way.
            guard outputPauses == 0 else { break }
            guard prepared else { open(play: true); break }
            running = true; stoppedAt = nil
            playAudio()
        case let .pause(command):
            taken = command
            running = false; stoppedAt = nil; loadingAt = nil
            audio.pause()
        case let .seek(command, position):
            taken = command
            if prepared { land(command, at: position) }
        case let .setSpeed(command, speed):
            taken = command
            if running, speed != audioSpeed { playAudio() }
        case let .stop(command):
            taken = command
            unloadAudio()
        // AVPlayer retries requests itself, so `Interrupted` is never sent and never answered.
        case .retry: break
        case .reportPosition, .recordListening, .markPlayed, .advance: break
        }
    }

    /// While another copy of the app takes the Library back, nothing can be stored or read. What plays goes on
    /// then, and `move` stores what waits in `unstored` soon.
    private func failed(_ failure: any Error) async {
        if await db.isLosingLibrary { publish() } else { halt(failure) }
    }

    /// Something couldn't be stored or read. What was decided stays in `unstored` for the next try.
    private func halt(_ failure: any Error) {
        pendingSeekTarget = nil
        _ = apply([.pause], urgent: true)
        audio.pause(); running = false; loadingAt = nil
        error = LibraryMessages.failure(failure, operation: .playback)
        publish()
    }

    private func readStatus() {
        let wants = status?.playing == true && outputPauses == 0
        if wantsPlayback != wants { wantsPlayback = wants }
        let next: SleepTimer?
        if let status {
            switch status.sleep {
            case .until: next = sleepDeadline.map { .until(uptime: $0) }
            case let .chapterEnd(position): next = .chapterEnd(position: position)
            // The last Chapter ends with the Episode.
            case .episodeEnd: next = chapterStarts == nil ? .episodeEnd : .chapterEnd(position: .infinity)
            case nil: next = nil
            }
        } else { next = sleepDeadline.map { .until(uptime: $0) } }
        if case .until = next {} else { sleepDeadline = nil; if sleepMinutes != nil { sleepMinutes = nil } }
        if case .chapterEnd = next {} else { chapterStarts = nil }
        if sleep != next { sleep = next }
    }

    /// Reports what hasn't been, without changing anything.
    private func report() async throws { try await send(sampled(moment()) + [.flush]) }

    // MARK: Player

    private func moment() -> Moment {
        moments += 1
        let playing = audio.isPlaying
        if playing && prepared { opened = true }
        return Moment(order: moments, opening: openings, command: unlanded.map { $0 - 1 } ?? taken,
                      position: audio.position, duration: audio.duration, playing: playing, seeking: unlanded != nil)
    }

    /// What the contract should hear of a moment, unless a later one was already heard.
    private func sampled(_ moment: Moment) -> [CorePlaybackInput] {
        guard prepared, running, moment.playing, moment.opening == openings, moment.order > lastSampled else { return [] }
        if let replayFrom, abs(moment.position - replayFrom) < 0.05 { return [] }
        lastSampled = moment.order; replayFrom = nil
        return [state(moment, playing: true)]
    }

    private func state(_ moment: Moment, playing: Bool) -> CorePlaybackInput {
        duration = moment.duration ?? duration
        return .transport(command: moment.command, event: .state(position: .source(seconds: moment.position),
                                                                 duration: moment.duration, playing: playing))
    }

    private func playAudio() {
        audioSpeed = status?.speed ?? settings.speed
        audio.play(speed: audioSpeed)
    }

    private func open(play requested: Bool) {
        guard sources.indices.contains(sourceIndex) else { return }
        let play = requested && outputPauses == 0
        landing = nil; unlanded = nil; stoppedAt = nil
        openings += 1; opened = false
        prepared = true; running = play; loadingAt = play ? clock.uptime() : nil
        audioSpeed = status?.speed ?? settings.speed
        audio.load(sources[sourceIndex], position: replayFrom ?? position, speed: audioSpeed, boost: settings.volumeBoost, play: play)
    }

    /// Opens another item for the same load: a different source, or different settings.
    private func reopen(play: Bool) async throws {
        open(play: play)
        try await send([.transport(command: taken, event: .buffering)], urgent: false)
    }

    private func unloadAudio() {
        landing = nil; unlanded = nil; stoppedAt = nil; loadingAt = nil; replayFrom = nil
        openings += 1; opened = false; prepared = false; running = false
        audio.stop()
    }

    /// Seeks run beside the queue, one at a time, so a slow one can't delay a pause or its report.
    private func land(_ command: UInt64, at position: Double) {
        landing = (command, position)
        if unlanded == nil { unlanded = command }
        guard seekTask == nil else { return }
        seekTask = Task {
            var landed = false
            while let target = landing {
                await audio.seek(target.position)
                landed = landing?.command == target.command
                if landed { landing = nil; unlanded = nil }
            }
            seekTask = nil
            guard landed, opened else { return }
            let moment = moment()
            enqueue { try await $0.seekLanded(moment) }
        }
    }

    private func seekLanded(_ moment: Moment) async throws {
        guard prepared, moment.opening == openings, moment.order > lastSampled, let status else { return }
        lastSampled = moment.order
        var inputs = [state(moment, playing: status.playing)]
        if status.playing && !moment.playing {
            inputs.append(.transport(command: moment.command, event: .buffering))
            loadingAt = clock.uptime()
        }
        try await send(inputs, urgent: false)
        publish()
    }

    /// Runs when it happens. Only what follows from it waits for the queue.
    private func heard(_ event: PlayerAudioEvent) {
        // A paused player can't reach the end.
        if case .ended = event, !running { return }
        let moment = moment()
        enqueue { try await $0.audioEvent(event, moment) }
    }

    private func audioEvent(_ event: PlayerAudioEvent, _ moment: Moment) async throws {
        // Notifications already queued by the adapter can arrive after Pause or an edit.
        // They must never grant playback intent or advance a paused Playlist.
        if case .playing = event, !running { audio.pause(); return }
        guard prepared, moment.opening == openings else { return }
        switch event {
        case .tick, .discontinuity: try await observe(moment)
        case .playing: loadingAt = nil; stoppedAt = nil; try await observe(moment)
        case .waiting:
            guard running else { return }
            loadingAt = clock.uptime(); stoppedAt = nil
            try await send([.transport(command: moment.command, event: .buffering)], urgent: false)
        case .paused:
            guard running, wantsPlayback else { return }
            loadingAt = nil; stoppedAt = clock.uptime()
        case .ended: try await finish(moment)
        case .failure: try await fallback(moment)
        }
        publish()
    }

    private func observe(_ moment: Moment) async throws {
        let sample = sampled(moment)
        guard !sample.isEmpty else { try await send([.tick], urgent: false); return }
        if settings.skipOutro > 0, !moment.seeking, let duration, moment.position >= duration - settings.skipOutro {
            try await send(sample + [.transport(command: moment.command, event: .ended)])
        } else { try await send(sample, urgent: false) }
    }

    /// AVPlayer may already have stopped when its end notification arrives.
    private func finish(_ moment: Moment) async throws {
        lastSampled = max(lastSampled, moment.order)
        try await send([state(moment, playing: moment.playing), .transport(command: moment.command, event: .ended)])
    }

    /// The player stopped by itself. Changing outputs can do that for an instant, so wait a second.
    private func checkStopped() async throws {
        guard running, let stoppedAt, clock.uptime() - stoppedAt >= 1 else { return }
        self.stoppedAt = nil
        let moment = moment()
        guard !moment.playing, !moment.seeking else { return }
        lastSampled = moment.order
        try await send([state(moment, playing: false)])
    }

    private func fallback(_ moment: Moment) async throws {
        // Failed AVPlayerItems can return invalid/zero currentTime; keep the last accepted Position.
        let at = opened && moment.position > 0 && replayFrom == nil ? moment.position : nil
        if at != nil, moment.order > lastSampled {
            lastSampled = moment.order
            try await send([state(moment, playing: wantsPlayback)], urgent: false)
        }
        guard prepared, moment.opening == openings else { return }
        sourceIndex += 1
        if sourceIndex < sources.count { try await reopen(play: wantsPlayback); return }
        try await fail("Could not play the downloaded file, publisher or server audio. Retry playback.", at: at, command: moment.command)
    }

    private func fail(_ message: String, at position: Double? = nil, command: UInt64? = nil) async throws {
        let reason: CoreFailureReason = sources.last?.isFileURL == false ? .network : .media
        let command = command ?? taken
        unloadAudio()
        error = message
        try await send([.transport(command: command, event: .failed(reason: reason, position: position.map { .source(seconds: $0) }))])
        publish()
    }

    // MARK: Entries

    private func refreshState(using fresh: PlaybackRead? = nil) async throws {
        let interval = PerformanceSignposts.begin("PlaybackRefreshState")
        defer { PerformanceSignposts.end("PlaybackRefreshState", interval) }
        let previousSettings = globalSettings.map { PlaybackPolicy.settings($0, override: subscription?.playbackSettings ?? .init()) }
        let latest: PlaybackRead
        if let fresh { latest = fresh } else { latest = try await db.readPlayback(currentID: episodeID) }
        globalSettings = latest.settings
        if let current = latest.current {
            let played = current.played
            if played != nil, played != observedPlayed, !finished { externallyPlayed = true; try await report() }
            observedPlayed = played
            if let fresh = current.episode {
                let oldURL = episode?.audioUrl
                // Listening so far belongs to the Podcast it was for.
                if let old = episode?.subscriptionId, old != fresh.subscriptionId { try await report() }
                episode = fresh; subscription = current.subscription
                let effective = PlaybackPolicy.settings(latest.settings, override: subscription?.playbackSettings ?? .init())
                audio.configure(latest.audioSettings.resolve(fresh.subscriptionId, legacyBoost: effective.volumeBoost))
                if effective != previousSettings {
                    try await send(sampled(moment()) + [effective.speed == status?.speed ? .flush : .setSpeed(speed: effective.speed)])
                    settings = effective
                    if prepared { try await reopen(play: wantsPlayback) }
                }
                duration = audio.duration ?? fresh.duration
                try await updateRules()
                if prepared, oldURL != fresh.audioUrl {
                    try await report()
                    await chooseSources()
                    if sources.isEmpty { try await fail("Audio is unavailable. Retry playback.") }
                    else { try await reopen(play: wantsPlayback) }
                }
            }
        }
        // Sampling while changing metadata can commit another State mutation.
        try await follow(using: latest.current == nil ? latest : nil)
        publish()
    }

    /// The catalogue can come late, and a Podcast's threshold can change.
    private func updateRules() async throws {
        let rules = (threshold: subscription?.playedThreshold, duration: episode?.duration)
        guard status != nil, rules != loadedRules else { return }
        loadedRules = rules
        try await send(sampled(moment()) + [.setDetails(duration: rules.duration, playedThreshold: rules.threshold)], urgent: false)
    }

    private func load(at position: Double) async throws {
        guard let episodeID, let playlistID else { return }
        loadedRules = (subscription?.playedThreshold, episode?.duration)
        try await send([.load(CoreLoadRequest(
            episodeId: episodeID, playlistId: playlistID, position: position, speed: settings.speed,
            duration: loadedRules.duration, playedThreshold: loadedRules.threshold, play: false))], urgent: false)
    }

    private func follow(force: Bool = false, play: Bool = false, using supplied: PlaybackRead? = nil) async throws {
        if !force && PlaybackPolicy.holdLoaded(playing: wantsPlayback, finished: finished, ended: ended) { return }
        let fresh: PlaybackRead
        if let supplied { fresh = supplied } else { fresh = try await db.readPlayback() }
        expireSleepWithoutEntry()
        globalSettings = fresh.settings
        guard let entry = fresh.entry else {
            pendingSeekID += 1; pendingSeekTarget = nil
            try await report()
            let timer = sleepDeadline, minutes = sleepMinutes
            try await send([.stop], urgent: false)
            unloadAudio()
            if display != nil { display = nil }
            replay = ContextReplay()
            episodeID = nil; playlistID = nil; episode = nil; subscription = nil; externallyPlayed = false
            // Stop forgets the Sleep timer, but a timed one goes on into whatever plays next.
            if let timer { try await applySleep(.until(uptime: timer), minutes: minutes) }
            system?.update(nil); return
        }
        if !force, entry.episodeId == episodeID, fresh.playlistID == playlistID, !finished {
            if !wantsPlayback, entry.positionAt > reportAt, abs(position - entry.position) >= 1 {
                replay = ContextReplay(); replayFrom = nil
                try await send([.adoptPosition(position: entry.position)], urgent: false); reportAt = entry.positionAt
            }
            return
        }
        try await report()
        pendingSeekID += 1; pendingSeekTarget = nil
        replay = ContextReplay()
        unloadAudio()
        playlistID = fresh.playlistID; episodeID = entry.episodeId
        episode = fresh.target?.episode
        subscription = fresh.target?.subscription
        settings = PlaybackPolicy.settings(fresh.settings, override: subscription?.playbackSettings ?? .init())
        audio.configure(fresh.audioSettings.resolve(episode?.subscriptionId ?? "", legacyBoost: settings.volumeBoost))
        duration = episode?.duration
        reportAt = entry.positionAt; observedPlayed = fresh.target?.played; externallyPlayed = false
        error = nil
        try await load(at: entry.position)
        chaptersTask?.cancel(); chaptersLookup = nil
        // Intro skipping is applied on Play, so merely opening the app creates no Operation.
        if play { try await begin() }
        publish()
    }
    private func chooseSources() async {
        let stored = if let episodeID { await downloads?.stored(episodeID) } else { nil as URL? }
        sources = PlaybackPolicy.sources(stored: stored, host: episode.flatMap { URL(string: $0.audioUrl) },
            proxy: episodeID.flatMap { id in origin.map { AudioSource.proxy($0, episodeID: id) } })
        sourceIndex = 0
    }
    /// The Episode's download finished. It goes on from the file at once, where it is, so losing
    /// the connection can no longer stop it.
    func downloadLanded(_ id: String) { enqueue { try await $0.playStored(id) } }
    private func playStored(_ id: String) async throws {
        guard streams(id), await downloads?.stored(id) != nil else { return }
        await chooseSources()
        try await send(sampled(moment()), urgent: false)
        guard prepared, id == episodeID, !ended else { return }
        try await reopen(play: wantsPlayback)
        publish()
    }
    private func streams(_ id: String) -> Bool {
        prepared && id == episodeID && !ended && sources.indices.contains(sourceIndex) && !sources[sourceIndex].isFileURL
    }
    /// Plays the loaded Entry, and opens it first if it isn't.
    private func begin() async throws {
        var inputs = sampled(moment())
        if !prepared {
            // A completed download may have arrived since this paused Entry was restored.
            await chooseSources()
            guard !sources.isEmpty else { try await fail("Audio is unavailable. Retry playback."); return }
            let start = PlaybackPolicy.startPosition(position, duration: duration, skipIntro: settings.skipIntro)
            if start != position, replayFrom == nil { inputs.append(.seek(position: start)) }
        }
        guard outputPauses == 0 else { return }
        if !hasDeferredSync { lastSyncRequestedAt = clock.now() }
        try await send(inputs + [.play])
        resolveChapters()
    }
    private func start() async throws {
        // An end whose Played couldn't be stored didn't advance. It does below, once this succeeds.
        try await store()
        if episodeID == nil || ended {
            let state = try await db.readPlayback()
            if state.cursor == nil, let first = state.firstEntryID {
                try await edit([.setCursor(playlistId: state.playlistID, episodeId: first)])
            }
            try await follow(force: true)
        } else { try await follow() }
        guard episodeID != nil else { return }
        guard outputPauses == 0 else { return }
        if error != nil { error = nil }
        audio.refreshContextPreference()
        if !resumeWithContext() { replay = ContextReplay() }
        if !wantsPlayback, resumeWithContext(),
           let target = replay.consume(time: clock.uptime(), position: position,
                floor: max(settings.skipIntro, episode?.chapters.last(where: { $0.start <= position })?.start ?? 0),
                boundaries: audio.speechBoundaries) {
            // Local replay is not a listener-initiated seek. Keep the shared
            // Position intact until we have new playback samples to report.
            if prepared { await audio.seek(target) }
            replayFrom = target
        }
        try await begin(); publish()
    }
    private func pauseAudio(last: [CorePlaybackInput] = []) async throws {
        let remember = resumeWithContext() && audio.isPlaying
        try await send(last + sampled(moment()) + [.pause])
        if remember { replay.remember(time: clock.uptime(), position: position) }
        try await follow(); publish()
    }
    private func seekAudio(_ seconds: Double, seekID: Int?) async throws {
        if let seekID, seekID != pendingSeekID { return }
        guard seconds.isFinite, episodeID != nil else {
            if pendingSeekTarget != nil { pendingSeekTarget = nil; publish() }
            return
        }
        // The contract knows only the player's own duration.
        let target = max(0, min(seconds, duration ?? max(0, seconds)))
        replay = ContextReplay(); replayFrom = nil
        // From here on the contract's Position is the target, also before the seek lands.
        if seekID != nil { pendingSeekTarget = nil }
        try await send(sampled(moment()) + [.seek(position: target)])
        publish()
    }
    private func checkLoading() async throws {
        if running, let loadingAt, clock.uptime() - loadingAt >= 10 { try await fallback(moment()) }
    }
    /// The contract's timers wait for an Entry. One that ran out before that must not stop it.
    private func expireSleepWithoutEntry() {
        guard status == nil, let sleepDeadline, clock.uptime() >= sleepDeadline else { return }
        self.sleepDeadline = nil
        _ = apply([.setSleep(sleep: nil)], urgent: false)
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
        let shownPosition = shownPosition
        let chapters = episode?.chapters ?? []
        let index = PlaybackPolicy.chapterIndex(chapters, position: shownPosition)
        let artwork = index.flatMap { chapters[$0].artwork } ?? episode?.artwork ?? subscription?.artwork
        if chapterIndex != index { chapterIndex = index }
        let next = PlaybackDisplay(episodeID: episodeID, playlistID: playlistID, title: episode?.title ?? "Episode details pending sync",
            podcast: subscription?.title ?? "Podcast details pending sync", position: shownPosition, duration: duration, speed: settings.speed,
            playing: wantsPlayback, buffering: wantsPlayback && status?.buffering == true, chapters: chapters,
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
