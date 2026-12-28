import Foundation
import Observation
import PodListAutomation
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

/// The speed of all podcasts, and the own one of the podcast that is loaded.
struct SpeedChoice: Equatable {
    var all = 1.0
    var podcast: String?
    var own: Double?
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
    /// What the Play button goes by: the player here, or another Device while this one controls it.
    public private(set) var wantsPlayback = false
    /// Sound is wanted from this Device.
    @ObservationIgnored private(set) var playsHere = false {
        didSet { updateClockTimer(); showIntent() }
    }
    /// This Device among the others. Nil with a Library that isn't on the shared engine, and on
    /// Apple TV: playback then knows nothing of other Devices.
    public private(set) var playing: PlayingDevice?
    /// Says something once, briefly.
    @ObservationIgnored var notify: (String) -> Void = { _ in }
    /// The speed of all podcasts, and this one's own.
    private(set) var speeds = SpeedChoice()
    public private(set) var userPlaybackRevision = 0
    @ObservationIgnored private let donate: @MainActor (ActionDonation) -> Void
    @ObservationIgnored private var db: LocalDatabase
    @ObservationIgnored private var audio: any PlayerAudio
    @ObservationIgnored private let makeAudio: () -> any PlayerAudio
    /// Loaded silently while another Device still plays.
    private struct Standby {
        let id: UInt64
        let episodeID: String
        let source: URL
        let audio: any PlayerAudio
    }
    @ObservationIgnored private var standby: Standby?
    @ObservationIgnored private var preparing: (id: UInt64, task: Task<Void, Never>)?
    /// A Start is on its way, and no sound has come yet.
    @ObservationIgnored private var starting = false
    /// Playback moved here before this Device's State knew. The Cursor counts again after a sync.
    @ObservationIgnored private var movedHere = false
    @ObservationIgnored private var own: PlaybackDisplay?
    @ObservationIgnored private let clock: PlayerClock
    @ObservationIgnored private let origin: URL?
    @ObservationIgnored private let downloads: DownloadStore?
    @ObservationIgnored private let changed: @MainActor () async -> Void
    @ObservationIgnored private let syncRequested: @MainActor () -> Void
    @ObservationIgnored var checkServerVersion: (@MainActor (Int) async throws -> Void)?
    @ObservationIgnored var syncNow: @MainActor () async -> Void = {}
    /// Periodic playing ReportPosition ticks persist locally every 15s, but only trigger
    /// a network sync push every 60s. Pause, seek, speed, end, flush, and user edits push immediately.
    public static let periodicSyncIntervalMillis: Int64 = 60_000
    @ObservationIgnored private var lastSyncRequestedAt: Int64?
    @ObservationIgnored private var hasDeferredSync = false
    @ObservationIgnored private var queuedSequence = 0
    @ObservationIgnored private var tail: Task<Void, Never>?
    @ObservationIgnored private var timerTask: Task<Void, Never>?
    @ObservationIgnored private var noteChapters: [Chapter] = []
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
    @ObservationIgnored var playlistPlay: () -> PlaylistPlay = { .preferred }
    @ObservationIgnored private var replay = ContextReplay()
    @ObservationIgnored private var settings = PlaybackSettings(speed: 1, skipIntro: 0, skipOutro: 0, volumeBoost: false)
    @ObservationIgnored private var sleep: SleepTimer? {
        didSet {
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
                audio: any PlayerAudio = AVPlayerAudio(), makeAudio: @escaping () -> any PlayerAudio = { AVPlayerAudio() }, clock: PlayerClock = PlayerClock(),
                systemIntegration: Bool = true,
                donate: @escaping @MainActor (ActionDonation) -> Void = { _ in },
                changed: @escaping @MainActor () async -> Void = {},
                syncRequested: @escaping @MainActor () -> Void = {},
                chapters: (@Sendable (_ episodeID: String, _ stored: URL?) async throws -> [Chapter])? = nil) {
        self.donate = donate; db = database; self.origin = origin; self.downloads = downloads; self.audio = audio; self.makeAudio = makeAudio; self.clock = clock; self.changed = changed; self.syncRequested = syncRequested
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
        if playsHere { return true }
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
    public func toggle() {
        if let playing { playing.toggle(playing: playsHere); return }
        enqueue { if $0.playsHere { $0.interrupted = nil; try await $0.pauseAudio() } else { try await $0.start(); $0.donatePlay() } }
    }
    public func play() {
        announcements.error(nil)
        guard let playing else { enqueue { try await $0.start(); $0.donatePlay() }; return }
        if playing.lost != nil, PlayPress.canAsk { playing.choose(.continueHere); return }
        if playing.controlling || episodeID != nil { playing.press(.play); return }
        enqueue { controller in
            if controller.episodeID == nil { try await controller.loadCursor() }
            if controller.episodeID != nil { controller.playing?.press(.play) }
        }
    }
    private func donatePlay() { if playsHere, error == nil { donate(.play) } }
    /// False while the player shows what another Device plays, and doesn't control it. Only Play works
    /// then. A key that shows nothing still means the Episode that is loaded here.
    private var buttonsWork: Bool { playing?.shownOnly != true || !PlayPress.canAsk }
    /// The same, for the look of the buttons.
    var acceptsButtons: Bool { hasDisplay && playing?.shownOnly != true }
    public func pause() {
        interrupted = nil
        if let playing { playing.press(.pause) } else { pauseHere() }
    }
    private func pauseHere() { enqueue { try await $0.pauseAudio() } }

    @ObservationIgnored private var outputPauses = 0

    /// Why this Device fell silent while it played: a call, or sleep. It goes on after that, unless
    /// meanwhile someone paused, the headphones were pulled out or playback moved away.
    @ObservationIgnored var interrupted: CoreResumeReason?
    func interrupt(_ reason: CoreResumeReason) {
        // Nothing to go on with means none from an earlier call either: iOS doesn't always say that one ended.
        let played = playsHere
        fallSilent()
        interrupted = played ? reason : nil
        // What waits to start must not play into the call.
        if !played { playing?.outputLost() }
    }

    /// The headphones are gone. Also while this is silent: after a call it may be about to go on, and
    /// playback may be on its way here.
    func pauseForOutputChange() {
        guard !closed else { return }
        fallSilent()
        playing?.outputLost()
    }
    /// Silence the adapter immediately, before any queued database work.
    /// A pending source load must not start on the replacement route.
    private func fallSilent() {
        guard !closed else { return }
        interrupted = nil
        outputPauses += 1
        let last = silence()
        enqueue { controller in
            defer { controller.outputPauses -= 1 }
            try await controller.pauseAudio(last: last)
        }
    }
    private func silence() -> [CorePlaybackInput] {
        let last = sampled(moment())
        audio.pause()
        running = false
        playsHere = false
        loadingAt = nil
        return last
    }
    public func stop() {
        interrupted = nil
        playing?.press(.pause)
        guard playing?.controlling != true else { return }
        enqueue { try await $0.pauseAudio(); $0.unloadAudio(); $0.publish() }
    }
    public func seek(_ seconds: Double) {
        guard seconds.isFinite, buttonsWork else { return }
        let end = playing?.controlling == true ? seekDuration : duration
        if let playing { playing.press(.seek(position: max(0, min(seconds, end ?? max(0, seconds))))) } else { seekHere(seconds) }
    }
    private func seekHere(_ seconds: Double) {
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
        guard delta.isFinite, buttonsWork else { return }
        if let playing { playing.press(.skip(seconds: delta)) } else { skipHere(delta) }
    }
    private func skipHere(_ delta: Double) {
        if episodeID != nil {
            seekHere(shownPosition + delta)
        } else {
            enqueue { try await $0.seekAudio($0.position + delta, seekID: nil) }
        }
    }
    /// Saved for this podcast if it has its own speed, and for all podcasts otherwise.
    public func setSpeed(_ speed: Double) {
        guard speed.isFinite, Self.speedRange.contains(speed), buttonsWork else { return }
        if playing?.controlling != true { speedAsked = speed }
        if let playing { playing.press(.setSpeed(speed: speed)) } else { speedHere(speed) }
    }
    /// A second press can come before the first is carried out.
    @ObservationIgnored private var speedAsked: Double?
    static let speedRange = 0.5...3.0
    enum SpeedScope { case allPodcasts, thisPodcast }
    func setSpeed(_ speed: Double, for scope: SpeedScope) {
        guard Self.speedRange.contains(speed) else { return }
        if playing?.controlling == true { setSpeed(speed) } else { speedHere(speed, for: scope) }
    }
    /// This podcast goes by the speed of all podcasts again.
    func clearPodcastSpeed() { enqueue { try await $0.applySpeed(nil, for: .thisPodcast) } }
    func cycleSpeed() { setSpeed(PlayerControlPolicy.cycleSpeed(speedAsked ?? displaySpeed)) }
    func stepSpeed(up: Bool) { setSpeed(PlayerControlPolicy.stepSpeed(speedAsked ?? displaySpeed, up: up)) }
    private func speedHere(_ speed: Double, for scope: SpeedScope? = nil) {
        guard speed.isFinite else { return }
        enqueue { try await $0.applySpeed(min(3, max(0.5, speed)), for: scope) }
    }
    private func applySpeed(_ speed: Double?, for scope: SpeedScope?) async throws {
        if speedAsked == speed { speedAsked = nil }
        var global = if let globalSettings { globalSettings } else { try await db.readPlayback().settings }
        let podcast = subscription, own = podcast?.playbackSettings.speed
        let change: Change
        var said: String?, unchanged = false
        if let podcast, scope == .thisPodcast || scope == nil && own != nil {
            var override = podcast.playbackSettings
            override.speed = speed == global.speed ? nil : speed
            // Nothing to save, but a speed that came along with a move ends all the same.
            unchanged = override.speed == own
            subscription?.playbackSettings = override
            change = .setSubscriptionOverrides(subscriptionId: podcast.id, playbackSettings: override, playedThreshold: podcast.playedThreshold)
        } else {
            guard let speed else { return }
            // A speed that came along with a move is saved when it is picked, too.
            unchanged = global.speed == speed
            global.speed = speed
            change = .setPlaybackSettings(settings: global)
            if let podcast, let own { said = "Saved for all podcasts. “\(podcast.title)” keeps its own speed, \(own.formatted())×." }
        }
        let effective = subscription?.playbackSettings.speed ?? global.speed
        globalSettings = global
        if effective != settings.speed {
            try await send(sampled(moment()) + [.setSpeed(speed: effective)]); settings.speed = effective
        }
        publish()
        if !unchanged { try await edit([change]) }
        if let said { notify(said) }
    }
    public func setSleep(_ timer: SleepTimer?) {
        guard buttonsWork else { return }
        if let playing { playing.press(.setSleep(sleep: shared(timer))); return }
        enqueue { try await $0.applySleep(timer) }
    }
    public func sleepAfter(minutes: Double) {
        guard buttonsWork else { return }
        let minutes = max(1, minutes)
        if let playing { playing.press(.setSleep(sleep: .after(remainingSeconds: minutes * 60))) } else { sleepHere(minutes: minutes) }
    }
    private func sleepHere(minutes: Double) {
        enqueue { try await $0.applySleep(.until(uptime: $0.clock.uptime() + minutes * 60), minutes: minutes) }
    }
    public func sleepAtChapterEnd() {
        guard buttonsWork else { return }
        if let playing { playing.press(.setSleep(sleep: .chapterEnd)); return }
        enqueue { try await $0.sleepAtNextChapter() }
    }
    private func sleepAtNextChapter() async throws {
        try await applySleep(chapters: episode?.chapters.map(\.start) ?? [])
    }
    private func shared(_ timer: SleepTimer?) -> CorePlayingSleep? {
        switch timer {
        case let .until(deadline): .after(remainingSeconds: max(0, deadline - clock.uptime()))
        case .chapterEnd: .chapterEnd
        case .episodeEnd: .episodeEnd
        case nil: nil
        }
    }
    private func applySleep(_ timer: CorePlayingSleep?) async throws {
        switch timer {
        case let .after(remaining): try await applySleep(.until(uptime: clock.uptime() + remaining), minutes: remaining / 60)
        case .chapterEnd: try await sleepAtNextChapter()
        case .episodeEnd: try await applySleep(.episodeEnd, minutes: nil)
        case nil: try await applySleep(nil, minutes: nil)
        }
    }
    func cycleSleep() {
        let minutes: Double? = playing?.controlling == true ? sleepTimer.flatMap {
            // The other Device tells what is left, not what was chosen.
            if case let .until(deadline) = $0 { (ceil((deadline - clock.uptime()) / 900) * 15) } else { nil }
        } : sleepMinutes
        let choice: PlayerControlPolicy.SleepChoice = switch sleepTimer {
        case nil: .off
        case .until: .minutes(minutes ?? 0)
        case .chapterEnd: .chapter
        case .episodeEnd: .episode
        }
        switch choice.next {
        case .off: setSleep(nil)
        case let .minutes(minutes): sleepAfter(minutes: minutes)
        case .chapter: sleepAtChapterEnd()
        case .episode: setSleep(.episodeEnd)
        }
    }
    func stepSleep(up: Bool) {
        let timer = PlayerControlPolicy.stepSleep(sleepTimer, uptime: clock.uptime(), up: up)
        if playing != nil { setSleep(timer); return }
        let minutes = (sleepMinutes ?? 0) + (up ? 5 : -5)
        enqueue { try await $0.applySleep(timer, minutes: timer == nil ? nil : max(5, minutes)) }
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
        guard buttonsWork else { return }
        if let playing {
            guard let shown = playing.controlling ? display : own, let target = PlayerControlPolicy.chapterTarget(shown.chapters, index: shown.chapterIndex,
                position: shown.position, next: delta > 0) else { return }
            playing.press(.seek(position: shown.chapters[target].start))
            return
        }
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
        picked(episode, in: playlist) { $0.playEntryHere(playlist: playlist, episode: episode, grant: $1) }
    }
    private func playEntryHere(playlist: String, episode: String, grant: PlayGrant) {
        enqueuePick {
            try await $0.report()
            try await $0.edit([.setActivePlaylist(playlistId: playlist), .setCursor(playlistId: playlist, episodeId: episode)])
            $0.starting = true
            if let place = grant.place { try await $0.playItem(place) } else { try await $0.follow(force: true, play: true) }
            if $0.error == nil { $0.donate(.playInPlaylist(episode, playlist: playlist)) }
        }
    }
    public func playNow(_ id: String) {
        picked(id, in: nil) { $0.playNowHere(id, grant: $1) }
    }
    /// Starts right away without other Devices, and in the same turn as before.
    private func picked(_ id: String, in playlist: String?, _ start: @escaping @MainActor (PlaybackController, PlayGrant) -> Void) {
        guard playing != nil else { start(self, PlayGrant()); return }
        Task {
            guard case let .play(grant) = await self.ask(id, in: playlist) else { return }
            start(self, grant)
            grant.finish()
        }
    }
    /// The rules hear of it when a pick can't be recorded, or this Device would count as playing.
    private func enqueuePick(_ action: @escaping @MainActor (PlaybackController) async throws -> Void) {
        enqueue { controller in
            do { try await action(controller) }
            catch { controller.starting = true; await controller.failed(error) }
            controller.endStart()
        }
    }
    private func playNowHere(_ id: String, grant: PlayGrant) {
        enqueuePick {
            try await $0.report()
            let activeID = try await $0.db.activePlaylistID(), place = $0.playPlacement(), at = $0.clock.now()
            _ = try await $0.db.reversibleEditWithRevision(at: at, playlistTarget: .id(activeID)) { state in
                guard let playlist = state.playlists.first(where: { $0.id == activeID }) else { return [] }
                return EpisodeActions.addMany([id], playlist: playlist, placement: .now, place: place)
            }
            await $0.changed()
            $0.triggerImmediateSync(at: at)
            $0.starting = true
            if let place = grant.place { try await $0.playItem(place) }
            else if $0.episodeID == id && $0.playlistID == activeID && !$0.ended && $0.error == nil { try await $0.start() }
            else { try await $0.follow(force: true, play: true) }
            if $0.error == nil { $0.donate(.playEpisode(id, playlist: activeID)) }
        }
    }
    /// Serialize user edits with reporting and track loads. Flush before capturing an inverse,
    /// then reload only for edits that deliberately change the current playback context.
    /// `grant` comes from `ask`, for a start with other Devices. `place` is where to start instead of at
    /// the Entry's Position.
    func performUserEdit(reload: Bool, start: Bool = false, grant: PlayGrant? = nil, at place: Double? = nil, restorePlayback: Bool? = nil,
                         action: @escaping @MainActor () async throws -> Void) async throws {
        guard !closed else { throw CancellationError() }
        try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, any Error>) in
            defer { grant?.finish() }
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
                        // Sound that isn't here yet needs a press like any other.
                        let press = restorePlayback && controller.playing != nil && !controller.playsHere
                        // Restore directly. Loading with Play and then pausing can briefly emit audio.
                        if targetChanged || !targetIsLoaded || playedChanged {
                            try await controller.follow(force: true, play: restorePlayback && !press, using: after)
                            if press { controller.playing?.press(.play) }
                        } else if press { controller.playing?.press(.play) }
                        else if restorePlayback { try await controller.start() }
                        else { try await controller.pauseAudio() }
                    } else if start, let item = grant?.place {
                        controller.starting = true
                        try await controller.playItem(item)
                    } else if start && !targetChanged && targetIsLoaded && !controller.ended &&
                        controller.error == nil && !controller.finished {
                        controller.starting = true
                        try await controller.start()
                    } else if start || (reload && (targetChanged || playedChanged)) {
                        try await controller.follow(force: true, play: start || controller.playsHere, using: after)
                    } else { try await controller.refreshState(using: after) }
                    if start, let place { try await controller.seekAudio(place, seekID: nil) }
                } catch {
                    await controller.failed(error)
                }
                if start { controller.endStart() }
                if start { controller.userPlaybackRevision += 1 }
                continuation.resume()
            }
        }
    }

    public func flush() { enqueue { try await $0.report() } }
    public func shutdown() async {
        discardStandby()
        enqueue {
            try await $0.send($0.sampled($0.moment()) + [.pause])
            $0.publish()
        }
        audio.cancelPendingSeek()
        await settle()
        closed = true; timerTask?.cancel(); timerTask = nil; chaptersTask?.cancel(); audio.stop(); audio.event = nil
        system?.close(); system = nil
        await playing?.finish(); playing = nil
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
                try await retryWithCurrentServerVersion(checkServerVersion) {
                    try await db.recordPlaybackReport(report.changes, at: report.at, ids: report.ids, isPlaying: report.isPlaying)
                }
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
        let at = clock.now(), audible = playsHere && audio.isPlaying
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
                        changes.append(.finishEntry(episodeId: episode, playlistId: playlist))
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
        if playsHere != wants { playsHere = wants }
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

    // MARK: Other Devices

    /// Presses, and returns when it is done, here or on the Device that this one controls. Throws what
    /// went wrong.
    func carriedOut(_ press: () -> Void) async throws {
        guard let playing else { press(); await settle(); return }
        let done = playing.carriedOut, shown = playing.shown, said = playing.lastMessage.count, remote = playing.controlling
        press()
        // The other Device gets 3 seconds to stop, and this one has to load.
        for step in 0..<600 {
            try await Task.sleep(for: .milliseconds(20))
            // Play while it plays does nothing, and says nothing. A message comes just after its view.
            if step > 50, !remote, playing.idle { break }
            if playing.lastMessage.count != said { throw AutomationFailure(playing.lastMessage.text) }
            if remote ? playing.shown != shown && playing.there?.waiting != true && playing.idle : playing.carriedOut != done && playing.idle || error != nil { break }
        }
        await settle()
    }

    func join(_ device: PlayingDevice?) {
        playing?.stop()
        playing = device
        device?.player = self
        publish()
    }

    func reportToRules(paused: Bool = false) {
        guard let playing, !closed else { return }
        playing.report(item(), playing: playsHere && !paused)
    }

    private func item() -> CorePlayingItem? {
        guard let episodeID else { return nil }
        return CorePlayingItem(episodeId: episodeID, playlistId: playlistID, position: shownPosition, duration: duration,
                               speed: settings.speed, sleep: shared(sleep))
    }

    /// Whether this Episode may play here now. Another Device that plays changes the answer, or a person.
    func ask(_ id: String, in playlist: String?, at place: Double? = nil) async -> PickOutcome {
        guard !Task.isCancelled else { return .dropped }
        guard let playing else { return .play(PlayGrant()) }
        if let there = playing.there, there.controlling, there.device.item.episodeId == id,
           playlist == nil || playlist == there.device.item.playlistId {
            if let place { playing.press(.seek(position: place), exact: true) }
            if !there.playing { playing.press(.play) }
            return .elsewhere
        }
        let read: EntryRead
        do { read = try await db.readEntry(id, in: playlist) }
        catch {
            if !Task.isCancelled, !(error is CancellationError), self.playing === playing {
                // Retry Playback would resume the previously loaded Episode.
                notify(LibraryMessages.failure(error, operation: .playEpisode))
            }
            return .dropped
        }
        guard !Task.isCancelled, self.playing === playing else { return .dropped }
        let effective = PlaybackPolicy.settings(read.settings, override: read.metadata.subscription?.playbackSettings ?? .init())
        let length = read.metadata.episode?.duration
        let position = place ?? PlaybackPolicy.startPosition(read.entry?.position ?? 0, duration: length, skipIntro: effective.skipIntro)
        return await playing.pick(CorePlayingItem(episodeId: id, playlistId: read.playlistID, position: position, duration: length,
                                                  speed: effective.speed, sleep: shared(sleep)), exact: place != nil)
    }

    /// Start without a pick that waits here: what is loaded goes on, playback moved here, or another
    /// Device picked this.
    func startHere(_ item: CorePlayingItem, picked: Bool) {
        starting = true
        enqueue { controller in
            do {
                if picked { try await controller.record(item) }
                if !picked, controller.isLoaded(item) { try await controller.start() } else { try await controller.playItem(item) }
            } catch { await controller.failed(error) }
            controller.endStart()
            controller.donatePlay()
        }
    }

    private func isLoaded(_ item: CorePlayingItem) -> Bool {
        guard let own = self.item() else { return false }
        return (item.playlistId == nil || item.playlistId == own.playlistId) && PlayingDevice.agree(own, item)
    }

    private func endStart() {
        discardStandby()
        guard starting, !playsHere else { return }
        starting = false
        // A call that came in meanwhile isn't a failure.
        if outputPauses == 0 { playing?.startFailed() }
    }

    /// The pick that `grant` allowed couldn't be recorded, so it doesn't play. What played before still may.
    func giveUp(_ grant: PlayGrant?) {
        guard grant?.started == true else { return }
        enqueue { if $0.playsHere { $0.playing?.reportAgain() } else { $0.playing?.startFailed() } }
    }

    /// Records a pick that was made on another Device as one from here would be: from its Playlist if
    /// the Episode is in it, and otherwise put there.
    private func record(_ item: CorePlayingItem) async throws {
        try await report()
        let read = try await db.readEntry(item.episodeId, in: item.playlistId)
        let id = item.episodeId, target = read.playlistID, at = clock.now(), place = playPlacement(), play = playlistPlay()
        _ = try await db.reversibleEditWithRevision(at: at, playlistTarget: .id(target)) { state in
            guard let playlist = state.playlists.first(where: { $0.id == target }) else { return [] }
            return [.setActivePlaylist(playlistId: target)] + (playlist.entries.contains { $0.episodeId == id }
                ? EpisodeActions.playRow(id, in: playlist, play: play)
                : EpisodeActions.addMany([id], playlist: playlist, placement: .now, place: place))
        }
        await changed()
        triggerImmediateSync(at: at)
    }

    /// Plays exactly this: Episode, place, speed and sleep timer. The speed isn't saved.
    private func playItem(_ item: CorePlayingItem) async throws {
        try await store()
        let read = try await db.readEntry(item.episodeId, in: item.playlistId)
        expireSleepWithoutEntry()
        globalSettings = read.settings
        if item.episodeId == episodeID, read.playlistID == playlistID, !ended, !finished {
            replay = ContextReplay(); replayFrom = nil
            var inputs = sampled(moment())
            if item.speed != settings.speed { inputs.append(.setSpeed(speed: item.speed)); settings.speed = item.speed }
            if abs(position - item.position) >= 0.05 { inputs.append(.seek(position: item.position)) }
            if !inputs.isEmpty { try await send(inputs) }
        } else {
            try await load(item.episodeId, playlist: read.playlistID, metadata: read.metadata, settings: read.settings,
                           audioSettings: read.audioSettings, at: item.position, speed: item.speed, reportedAt: clock.now())
        }
        if !PlayingDevice.same(shared(sleep), item.sleep) { try await applySleep(item.sleep) }
        movedHere = true
        if error != nil { error = nil }
        audio.refreshContextPreference()
        try await begin(exactly: true)
        publish()
    }

    /// The Cursor from before a move doesn't count any more.
    func syncCompleted() { movedHere = false }

    func prepare(_ id: UInt64, _ item: CorePlayingItem) {
        discardStandby()
        preparing = (id, Task {
            let ready = await self.getReady(id, item)
            guard !Task.isCancelled else { ready?.audio.stop(); return }
            self.preparing = nil; self.standby = ready
            if ready != nil { self.playing?.prepared(id) } else { self.playing?.prepareFailed(id) }
        })
    }

    private func getReady(_ id: UInt64, _ item: CorePlayingItem) async -> Standby? {
        var read = try? await db.readEntry(item.episodeId, in: item.playlistId)
        if read?.metadata.episode == nil {
            await syncNow()
            read = try? await db.readEntry(item.episodeId, in: item.playlistId)
        }
        guard let read, let episode = read.metadata.episode else { return nil }
        let settings = PlaybackPolicy.settings(read.settings, override: read.metadata.subscription?.playbackSettings ?? .init())
        let candidates = PlaybackPolicy.sources(stored: await downloads?.stored(item.episodeId), host: URL(string: episode.audioUrl),
                                                proxy: origin.map { AudioSource.proxy($0, episodeID: item.episodeId) })
        for source in candidates where !Task.isCancelled {
            let audio = makeAudio()
            audio.configure(read.audioSettings.resolve(episode.subscriptionId, legacyBoost: settings.volumeBoost))
            audio.load(source, position: item.position, speed: item.speed, boost: settings.volumeBoost, play: false)
            if await audio.getReady(within: .seconds(10)) { return Standby(id: id, episodeID: item.episodeId, source: source, audio: audio) }
            audio.stop()
        }
        return nil
    }

    func abandon(_ id: UInt64) {
        if preparing?.id == id || standby?.id == id { discardStandby() }
    }

    /// Playback moved away. Silent at once, and then everything that a pause does.
    func yieldPlayback() {
        interrupted = nil
        outputPauses += 1
        let last = silence()
        enqueue { controller in
            defer { controller.outputPauses -= 1 }
            let timer = controller.shared(controller.sleep)
            do { try await controller.send(last + [.pause]) } catch { await controller.failed(error) }
            var item = controller.item()
            item?.sleep = timer
            controller.playing?.yielded(item)
            controller.starting = false
            try await controller.applySleep(nil as CorePlayingSleep?)
            controller.triggerImmediateSync()
            try await controller.follow()
            controller.publish()
        }
    }

    /// What a button does here. None of these starts sound.
    func carryOut(_ button: CorePlayingButton) {
        switch button {
        case .pause: interrupted = nil; pauseHere()
        case let .seek(position): seekHere(position)
        case let .skip(seconds): skipHere(seconds)
        case .next: skipHere(30)
        case .previous: skipHere(-15)
        case let .setSpeed(speed): speedHere(speed)
        case let .setSleep(timer): enqueue { try await $0.applySleep(timer) }
        case .play, .playEntry: break
        }
    }

    /// The end of a call, or a wake. `playing` decides whether this Device goes on.
    func goOn(after reason: CoreResumeReason) { playing?.wantsToResume(reason) }

    /// Returns once the Device that plays this Playlist, if it is another one, has paused. False when
    /// the Rewind was dropped, which the player says.
    func prepareRewind(_ playlistID: String) async -> Bool { await playing?.askRewind(playlistID) ?? true }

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
        if play, let standby, standby.episodeID == episodeID, standby.source == sources[sourceIndex] {
            takeOver(standby)
            return
        }
        audio.load(sources[sourceIndex], position: replayFrom ?? position, speed: audioSpeed, boost: settings.volumeBoost, play: play)
    }

    /// The player that got ready while another Device played becomes the one here.
    private func takeOver(_ ready: Standby) {
        standby = nil
        audio.event = nil; audio.stop()
        audio = ready.audio
        audio.event = { [weak self] event in self?.heard(event) }
        let place = replayFrom ?? position, speed = audioSpeed
        guard abs(audio.position - place) >= 0.05 else { audio.play(speed: speed); return }
        // The other Device played on meanwhile. Not a moment of the old place may be heard.
        let opening = openings
        Task {
            await ready.audio.seek(place)
            guard opening == openings, running else { return }
            ready.audio.play(speed: speed)
        }
    }

    private func discardStandby() {
        preparing?.task.cancel(); preparing = nil
        standby?.audio.stop(); standby = nil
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
        case .playing: if playsHere { interrupted = nil }; loadingAt = nil; stoppedAt = nil; starting = false; try await observe(moment)
        case .waiting:
            guard running else { return }
            loadingAt = clock.uptime(); stoppedAt = nil
            try await send([.transport(command: moment.command, event: .buffering)], urgent: false)
        case .paused:
            guard running, playsHere else { return }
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
            try await send([state(moment, playing: playsHere)], urgent: false)
        }
        guard prepared, moment.opening == openings else { return }
        sourceIndex += 1
        if sourceIndex < sources.count { try await reopen(play: playsHere); return }
        try await fail("Could not play the downloaded file, publisher or server audio. Retry playback.", at: at, command: moment.command)
    }

    private func fail(_ message: String, at position: Double? = nil, command: UInt64? = nil) async throws {
        let reason: CoreFailureReason = sources.last?.isFileURL == false ? .network : .media
        let command = command ?? taken
        unloadAudio()
        error = message
        try await send([.transport(command: command, event: .failed(reason: reason, position: position.map { .source(seconds: $0) }))])
        publish()
        if starting { starting = false; playing?.startFailed() }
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
                if oldURL != fresh.audioUrl { noteChapters = [] }
                if fresh.chapters.isEmpty { episode?.chapters = noteChapters }
                let effective = PlaybackPolicy.settings(latest.settings, override: subscription?.playbackSettings ?? .init())
                audio.configure(latest.audioSettings.resolve(fresh.subscriptionId, legacyBoost: effective.volumeBoost))
                if effective != previousSettings {
                    // A speed that came along with a move stays until the saved one changes.
                    let speed = effective.speed == previousSettings?.speed ? settings.speed : effective.speed
                    let boosts = effective.volumeBoost != settings.volumeBoost
                    try await send(sampled(moment()) + [speed == status?.speed ? .flush : .setSpeed(speed: speed)])
                    settings = effective; settings.speed = speed
                    if prepared, boosts { try await reopen(play: playsHere) }
                }
                duration = audio.duration ?? fresh.duration
                try await updateRules()
                if prepared, oldURL != fresh.audioUrl {
                    try await report()
                    await chooseSources()
                    if sources.isEmpty { try await fail("Audio is unavailable. Retry playback.") }
                    else { try await reopen(play: playsHere) }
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
        // Only a threshold reached by this player leaves local audio to finish.
        // A synced Played mark suppresses duplicate reports, but a paused Mac
        // must follow the new cursor even while the remote player is mirrored.
        if !force && PlaybackPolicy.holdLoaded(playing: playsHere, finished: status?.finished == true, ended: ended) { return }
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
            replay = ContextReplay()
            episodeID = nil; playlistID = nil; episode = nil; subscription = nil; externallyPlayed = false
            // Stop forgets the Sleep timer, but a timed one goes on into whatever plays next.
            if let timer { try await applySleep(.until(uptime: timer), minutes: minutes) }
            publish(); return
        }
        if !force, movedHere, entry.episodeId != episodeID || fresh.playlistID != playlistID { return }
        movedHere = false
        if !force, entry.episodeId == episodeID, fresh.playlistID == playlistID, !finished {
            if !playsHere, entry.positionAt > reportAt, abs(position - entry.position) >= 1 {
                replay = ContextReplay(); replayFrom = nil
                try await send([.adoptPosition(position: entry.position)], urgent: false); reportAt = entry.positionAt
            }
            return
        }
        try await load(entry.episodeId, playlist: fresh.playlistID, metadata: fresh.target, settings: fresh.settings,
                       audioSettings: fresh.audioSettings, at: entry.position, reportedAt: entry.positionAt)
        // Intro skipping is applied on Play, so merely opening the app creates no Operation.
        if play { try await begin() }
        publish()
    }
    /// Replaces what is loaded, paused.
    private func load(_ id: String, playlist: String, metadata: PlaybackRead.Metadata?, settings global: PlaybackSettings,
                      audioSettings: AudioSettings, at position: Double, speed: Double? = nil, reportedAt: Int64) async throws {
        try await report()
        pendingSeekID += 1; pendingSeekTarget = nil
        replay = ContextReplay()
        unloadAudio()
        playlistID = playlist; episodeID = id
        episode = metadata?.episode
        noteChapters = []
        if episode?.chapters.isEmpty == true,
           let detail = try? await db.episodeStore.detail(id).value,
           detail.episode.audioUrl == episode?.audioUrl {
            noteChapters = detail.episode.chapters
            episode?.chapters = noteChapters
        }
        subscription = metadata?.subscription
        settings = PlaybackPolicy.settings(global, override: subscription?.playbackSettings ?? .init())
        if let speed { settings.speed = speed }
        audio.configure(audioSettings.resolve(episode?.subscriptionId ?? "", legacyBoost: settings.volumeBoost))
        duration = episode?.duration
        reportAt = reportedAt; observedPlayed = metadata?.played; externallyPlayed = false
        error = nil
        try await load(at: position)
        chaptersTask?.cancel(); chaptersLookup = nil
    }
    /// State has to say where the Cursor is before anything can be asked about it.
    private func loadCursor() async throws {
        let state = try await db.readPlayback()
        if state.cursor == nil, let first = state.firstEntryID {
            try await edit([.setCursor(playlistId: state.playlistID, episodeId: first)])
        }
        try await follow(force: true)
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
        try await reopen(play: playsHere)
        publish()
    }
    private func streams(_ id: String) -> Bool {
        prepared && id == episodeID && !ended && sources.indices.contains(sourceIndex) && !sources[sourceIndex].isFileURL
    }
    /// Plays the loaded Entry, and opens it first if it isn't.
    private func begin(exactly: Bool = false) async throws {
        var inputs = sampled(moment())
        if !prepared {
            // A completed download may have arrived since this paused Entry was restored.
            await chooseSources()
            guard !sources.isEmpty else { try await fail("Audio is unavailable. Retry playback."); return }
            if let standby, standby.episodeID == episodeID, let index = sources.firstIndex(of: standby.source) { sourceIndex = index }
            let start = exactly ? position : PlaybackPolicy.startPosition(position, duration: duration, skipIntro: settings.skipIntro)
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
        if episodeID == nil || ended { try await loadCursor() } else { try await follow() }
        guard episodeID != nil else { return }
        guard outputPauses == 0 else { return }
        if error != nil { error = nil }
        audio.refreshContextPreference()
        if !resumeWithContext() { replay = ContextReplay() }
        if !playsHere, resumeWithContext(),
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
    /// answer, even none, stands for this load; a failure is retried at the next play. It asks nobody
    /// about an Episode with a saved answer.
    private func resolveChapters() {
        guard let id = episodeID, chaptersLookup != id else { return }
        chaptersLookup = id
        let downloads = downloads, lookUp = lookUpChapters
        chaptersTask = Task { [weak self] in
            let stored = await downloads?.stored(id)
            do {
                _ = try await lookUp(id, stored)
                // Without Chapters it may have a cover.
                if !Task.isCancelled { self?.refresh() }
            } catch {
                if self?.chaptersLookup == id { self?.chaptersLookup = nil }
            }
        }
    }
    private func publish() {
        reportToRules()
        let trimmed = Int(audio.trimmedSeconds)
        if trimmedSeconds != trimmed { trimmedSeconds = trimmed }
        if let episodeID, let playlistID {
            let shownPosition = shownPosition
            let chapters = episode?.chapters ?? []
            let artwork = PlaybackPolicy.artwork(chapters, position: shownPosition, episode: episode?.artwork, podcast: subscription?.artwork)
            own = PlaybackDisplay(episodeID: episodeID, playlistID: playlistID, title: episode?.title ?? "Episode details pending sync",
                podcast: subscription?.title ?? "Podcast details pending sync", position: shownPosition, duration: duration, speed: settings.speed,
                playing: playsHere, buffering: playsHere && status?.buffering == true, chapters: chapters,
                artwork: artwork.flatMap { URL(string: $0.url) }, sleep: sleep)
        } else { own = nil }
        show()
    }

    /// What the player's buttons and labels show: this Device's own Episode, or that of the one that plays.
    func show() {
        let next = playing?.mirror ?? own
        let timer = playing?.controlling == true ? next?.sleep : sleep
        if sleepTimer != timer { sleepTimer = timer }
        publishSleep()
        showIntent()
        let nextSpeeds = SpeedChoice(all: globalSettings?.speed ?? 1, podcast: subscription?.title, own: subscription?.playbackSettings.speed)
        if speeds != nextSpeeds { speeds = nextSpeeds }
        let index = next?.chapterIndex
        if display?.episodeID == next?.episodeID, chapterIndex != index { chapterIndex = index }
        let device = playing?.there.flatMap { $0.controlling ? $0.device.name : nil }
        guard display != next || systemDevice != device else { return }
        if display?.episodeID != next?.episodeID { chapterIndex = nil }
        if display != next { display = next }
        if chapterIndex != index { chapterIndex = index; display = next }
        systemDevice = device
        system?.update(playing?.controlling == true ? next : own, on: device)
    }
    /// The Device that the system's Now Playing display names. This one's own Episode can look the same.
    @ObservationIgnored private(set) var systemDevice: String?

    private func showIntent() {
        let wants = playing?.view.moving == true || playing?.playsThere ?? playsHere
        if wantsPlayback != wants { wantsPlayback = wants }
    }

    private func publishSleep() {
        let next: PlaybackSleepValue
        switch sleepTimer {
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
