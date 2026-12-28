import Foundation
import Observation
import PodListCore
import PodListData
import PodListDomain

/// `CorePlaying`, or the rules without a network in tests.
protocol PlayingConnection: AnyObject, Sendable {
    func send(event: CorePlayingEvent)
    func stop()
    func finish(waitMillis: UInt32)
}
extension CorePlaying: PlayingConnection {}

enum PlayPress {
    /// False when no question can be shown: media keys, the lock screen, the car, Siri, MCP.
    @TaskLocal static var canAsk = true
}

/// Playback can start only after this. Until `finish`, no later effect is carried out.
@MainActor final class PlayGrant {
    /// Where to play if that isn't where a pick here would play.
    let place: CorePlayingItem?
    /// The rules said `Start`, and count this Device as playing.
    let started: Bool
    private var finished = false
    private var waiting: CheckedContinuation<Void, Never>?

    init(place: CorePlayingItem? = nil, started: Bool = false) { self.place = place; self.started = started }
    func finish() { finished = true; waiting?.resume(); waiting = nil }
    fileprivate func wait() async {
        guard !finished else { return }
        await withCheckedContinuation { waiting = $0 }
    }
}

enum PickOutcome {
    case play(PlayGrant)
    /// It plays without recording a pick: here, moved from another Device, or over there.
    case elsewhere
    case dropped
}

/// This Device among the others of its Library: one plays at a time. The rules are in the shared
/// library. See "What an app has to do" in docs/design/playing-across-devices.md.
@MainActor @Observable
public final class PlayingDevice {
    typealias Connect = (any CorePlayingHost) throws -> any PlayingConnection

    private(set) var view = CorePlayingView(available: false, bar: .nothing, question: nil, moving: false, offer: nil)
    /// What the other Device plays, as the player's buttons and labels show it.
    @ObservationIgnored private(set) var mirror: PlaybackDisplay?
    @ObservationIgnored weak var player: PlaybackController?
    @ObservationIgnored private var link: (any PlayingConnection)?
    @ObservationIgnored private let database: () -> LocalDatabase?
    @ObservationIgnored private let clock: PlayerClock
    @ObservationIgnored private let say: (String) -> Void
    @ObservationIgnored private let sync: () -> Void
    @ObservationIgnored private var effects: Task<Void, Never>?
    @ObservationIgnored private var pick: Pick?
    @ObservationIgnored private var rewinds: [(playlistID: String, answer: CheckedContinuation<Bool, Never>)] = []
    @ObservationIgnored private var sent: (item: CorePlayingItem?, playing: Bool, at: Int64)?
    /// Count what was done and shown for a press here, for callers that report the result.
    @ObservationIgnored private(set) var carriedOut = 0
    @ObservationIgnored private var toCarryOut = 0
    /// What the rules asked for is done.
    var idle: Bool { carriedOut == toCarryOut && !view.moving }
    @ObservationIgnored private(set) var shown = 0
    @ObservationIgnored private(set) var lastMessage: (count: Int, text: String) = (0, "")
    /// The last Play or Pause, until its effect is seen. A second press soon after means the opposite.
    @ObservationIgnored private var intent: (play: Bool, at: Double)?
    /// What a button here should do over there, shown until that Device has answered.
    @ObservationIgnored private var expected: (position: Double?, speed: Double?, sleep: CorePlayingSleep??, at: Double)?
    @ObservationIgnored private var details: (episodeID: String, episode: Episode?, subscription: Subscription?)?
    @ObservationIgnored private var reading: Task<Void, Never>?
    @ObservationIgnored private var ticking: Task<Void, Never>?
    @ObservationIgnored private var visible = false

    init(database: @escaping () -> LocalDatabase?, clock: PlayerClock = PlayerClock(), say: @escaping (String) -> Void = { _ in },
         sync: @escaping () -> Void = {}, connect: Connect) throws {
        self.database = database; self.clock = clock; self.say = say; self.sync = sync
        link = try connect(PlayingRelay { [weak self] in self?.hear($0) })
    }

    /// Before the app quits. If it played, the others have to hear that it paused, also on a slow
    /// network. That can take this long, so it doesn't hold up the main thread.
    func finish() async {
        guard let link else { return }
        self.link = nil
        await Task.detached { link.finish(waitMillis: 3_000) }.value
        stop()
    }

    /// Nothing reaches the player after this. The server still hears that it paused, which can take a
    /// second, so that doesn't hold up the main thread either.
    func stop() {
        if let link { Task.detached { link.stop() } }
        link = nil
        ask(nil)
        reading?.cancel(); ticking?.cancel(); ticking = nil
        drop(); rewinds.forEach { $0.answer.resume(returning: false) }; rewinds = []
    }

    // MARK: What the other Device plays

    struct There {
        let device: CorePlayingOther
        let playing, controlling, canControl, waiting: Bool
    }
    var there: There? {
        guard case let .playingOn(device, playing, controlling, canControl, waiting) = view.bar else { return nil }
        return There(device: device, playing: playing, controlling: controlling, canControl: canControl, waiting: waiting)
    }
    /// It played, and doesn't answer any more. The player shows where it was, and Play goes on from there.
    var lost: CorePlayingOther? {
        guard case let .lost(device) = view.bar, player?.playsHere != true else { return nil }
        return device
    }
    private var subject: CorePlayingOther? { there?.device ?? lost }
    /// The player shows another Device's Episode, and its buttons don't work that Device.
    var shownOnly: Bool { watching || lost != nil }
    /// The buttons here work the other Device.
    var controlling: Bool { there?.controlling == true }
    /// While controlling, whether the other Device plays, or will once it has done what was pressed.
    var playsThere: Bool? { there.flatMap { $0.controlling ? pressed ?? $0.playing : nil } }
    private var pressed: Bool? {
        intent.flatMap { there?.waiting == true || clock.uptime() - $0.at < 2 ? $0.play : nil }
    }
    /// Another Device plays, and the buttons here don't work it.
    var watching: Bool { there?.controlling == false }

    /// Titles and Chapters come from the Library here, which may still have to sync them.
    private func readDetails(refresh: Bool = false) {
        guard let id = subject?.item.episodeId else { return }
        guard refresh || details?.episodeID != id || details?.episode == nil, let database = database() else { return }
        reading?.cancel()
        reading = Task { [weak self] in
            guard let read = try? await database.readEntry(id, in: nil), let self, !Task.isCancelled,
                  self.subject?.item.episodeId == id else { return }
            self.details = (id, read.metadata.episode, read.metadata.subscription)
            self.reflect()
        }
    }

    func libraryChanged() {
        // A catalogue pull may correct a title or chapters without changing
        // the remote Entry. Keep the old display until the new read completes.
        if subject == nil { details = nil }
        else { readDetails(refresh: true) }
    }

    private func reflect() {
        defer { player?.show() }
        guard let device = subject else {
            // On its way here, it stays where the other Device was.
            if !view.moving { mirror = nil }
            return
        }
        let item = device.item, now = clock.now(), plays = there?.playing == true
        let known = details?.episodeID == item.episodeId ? details : nil
        let elapsed = Double(max(0, now - device.asOf)) / 1000
        if let expected, clock.uptime() - expected.at > 6 { self.expected = nil }
        let duration = item.duration ?? known?.episode?.duration
        let speed = expected?.speed ?? item.speed
        var position = item.position + (plays ? elapsed * item.speed : 0)
        if let expected, let place = expected.position {
            position = place + (plays ? (clock.uptime() - expected.at) * speed : 0)
        }
        position = max(0, min(position, duration ?? position))
        let chapters = known?.episode?.chapters ?? []
        let artwork = PlaybackPolicy.artwork(chapters, position: position, episode: known?.episode?.artwork, podcast: known?.subscription?.artwork)
        let sleep: SleepTimer? = switch expected?.sleep ?? item.sleep {
        case let .after(remaining): .until(uptime: sleepUntil(remaining, elapsed: elapsed))
        case .chapterEnd: PlaybackPolicy.chapterSleep(chapters, position: position)
        case .episodeEnd: .episodeEnd
        case nil: nil
        }
        mirror = PlaybackDisplay(episodeID: item.episodeId, playlistID: item.playlistId ?? "",
            title: known?.episode?.title ?? "Episode details pending sync", podcast: known?.subscription?.title ?? "Podcast details pending sync",
            position: position, duration: duration, speed: speed,
            playing: playsThere == true, buffering: false, chapters: chapters,
            artwork: artwork.flatMap { URL(string: $0.url) }, sleep: sleep)
    }

    @ObservationIgnored private var sleepDeadline: (remaining: Double, asOf: Int64, uptime: Double)?
    /// The same number at every tick, or each would look like another timer.
    private func sleepUntil(_ remaining: Double, elapsed: Double) -> Double {
        let asOf = subject?.asOf ?? 0
        if let known = sleepDeadline, known.remaining == remaining, known.asOf == asOf { return known.uptime }
        let uptime = clock.uptime() + remaining - (expected?.sleep == nil ? elapsed : 0)
        sleepDeadline = (remaining, asOf, uptime)
        return uptime
    }

    private func updateTicking() {
        guard there?.playing == true, visible else { ticking?.cancel(); ticking = nil; return }
        guard ticking == nil else { return }
        ticking = Task { [weak self] in
            while !Task.isCancelled {
                do { try await Task.sleep(for: .seconds(0.5)) } catch { return }
                self?.reflect()
            }
        }
    }

    // MARK: What happens here

    func onScreen(_ visible: Bool) {
        self.visible = visible
        link?.send(event: .onScreen(visible: visible))
        updateTicking()
        if visible { reflect() }
    }

    /// The server can probably be reached again, so don't wait for the next attempt, which can be 30 seconds away.
    func tryAgain() {
        if visible, !view.available { link?.send(event: .onScreen(visible: true)) }
    }

    /// At every change, at a jump, and every 10 seconds.
    func report(_ item: CorePlayingItem?, playing: Bool) {
        let now = clock.now()
        if let sent, sent.playing == playing, playing == false || now - sent.at < 10_000 {
            let elapsed = playing ? Double(now - sent.at) / 1000 : 0
            switch (sent.item, item) {
            case (nil, nil): return
            case let (old?, new?):
                var same = new
                same.position = old.position; same.sleep = old.sleep
                if same == old, abs(old.position + elapsed * old.speed - new.position) < 1.5, Self.same(old.sleep, new.sleep, elapsed: elapsed) { return }
            default: break
            }
        }
        sent = (item, playing, now)
        link?.send(event: .player(item: item, playing: playing))
    }

    static func same(_ old: CorePlayingSleep?, _ new: CorePlayingSleep?, elapsed: Double = 0) -> Bool {
        if case let .after(a) = old, case let .after(b) = new { return abs(a - elapsed - b) < 2 }
        return old == new
    }

    func press(_ button: CorePlayingButton, exact: Bool = false) {
        // A Pause that hasn't taken effect yet counts already, or the rules would drop this Play.
        player?.reportToRules(paused: button == .play && intent.map { !$0.play && clock.uptime() - $0.at < 2 } == true)
        if button == .play || button == .pause { intent = (button == .play, clock.uptime()) }
        if button == .pause { player?.interrupted = nil }
        link?.send(event: .press(button: button, canAsk: PlayPress.canAsk && canShowQuestion(), exact: exact))
        expect(button)
        if controlling { reflect() }
    }

    func toggle(playing here: Bool) {
        if view.moving { press(.pause); return }
        let wanted = pressed ?? playsThere ?? here
        if wanted { press(.pause) } else { player?.play() }
        intent = (!wanted, clock.uptime())
    }

    private func expect(_ button: CorePlayingButton) {
        guard controlling, let shown = mirror else { return }
        var next = expected ?? (nil, nil, nil, 0)
        // Everything counts from the newest press.
        if next.position != nil { next.position = shown.position }
        switch button {
        case let .seek(position): next.position = position
        case let .skip(seconds): next.position = max(0, shown.position + seconds)
        case .next: next.position = shown.position + 30
        case .previous: next.position = max(0, shown.position - 15)
        case let .setSpeed(speed): next.speed = speed
        case let .setSleep(sleep): next.sleep = .some(sleep); sleepDeadline = nil
        default: return
        }
        next.at = clock.uptime()
        expected = next
    }

    func choose(_ choice: CorePlayingChoice) {
        ask(nil)
        player?.reportToRules()
        link?.send(event: .choose(choice: choice))
    }

    /// What was reported last may not be what the rules go by.
    func reportAgain() { sent = nil; player?.reportToRules() }

    func prepared(_ id: UInt64) { link?.send(event: .prepared(id: id)) }
    func prepareFailed(_ id: UInt64) { link?.send(event: .prepareFailed(id: id)) }
    func startFailed() { link?.send(event: .startFailed(needsClick: false)) }
    func yielded(_ item: CorePlayingItem?) {
        guard let item = item ?? sent?.item else { return }
        sent = (item, false, clock.now())
        link?.send(event: .yielded(item: item))
    }
    func wantsToResume(_ reason: CoreResumeReason) {
        player?.reportToRules()
        link?.send(event: .wantsToResume(reason: reason))
    }

    /// The headphones are gone. What waits to start, after a call or on its way here, would come out
    /// of the speaker. Never pauses a Device that is controlled.
    func outputLost() {
        ask(nil)
        player?.reportToRules()
        link?.send(event: .outputLost)
    }

    /// Returns when the Rewind can be recorded: the Device that plays this Playlist has paused. False
    /// when that took too long, or this Library closes: then nothing may be recorded.
    func askRewind(_ playlistID: String) async -> Bool {
        guard let link else { return true }
        return await withCheckedContinuation {
            rewinds.append((playlistID, $0))
            link.send(event: .wantsToRewind(playlistId: playlistID))
        }
    }
    private func endRewind(_ playlistID: String, _ goesOn: Bool) {
        guard let index = rewinds.firstIndex(where: { $0.playlistID == playlistID }) else { return }
        rewinds.remove(at: index).answer.resume(returning: goesOn)
    }

    // MARK: Picks

    @MainActor private final class Pick {
        #if os(macOS)
        let sheet = PlayingQuestionSheet.current
        #endif
        let item: CorePlayingItem
        var asked = false
        let answer: CheckedContinuation<PickOutcome, Never>
        init(_ item: CorePlayingItem, _ answer: CheckedContinuation<PickOutcome, Never>) { self.item = item; self.answer = answer }
    }

    #if os(macOS)
    var questionSheet: PlayingQuestionSheet? { pick?.sheet }
    #endif

    /// An Episode was picked. Returns once it may play here, or won't.
    func pick(_ item: CorePlayingItem, exact: Bool) async -> PickOutcome {
        #if os(macOS)
        if let sheet = PlayingQuestionSheet.current {
            guard sheet.window != nil else { return .dropped }
            sheet.playing = self
        }
        #endif
        drop()
        guard link != nil else { return .play(PlayGrant()) }
        return await withCheckedContinuation { answer in
            let pick = Pick(item, answer)
            self.pick = pick
            #if os(macOS)
            if let previous = view.question, asking != nil {
                // Close the old alert even if both Episodes have the same title.
                // For an identical pick the rules may send no new view at all.
                ask(nil)
                if previous.here == item, PlayPress.canAsk, canShowQuestion() {
                    pick.asked = true
                    prepareToAsk(previous)
                }
            }
            #endif
            press(.playEntry(item: item), exact: exact)
            Task { [weak self] in
                try? await Task.sleep(for: .seconds(3))
                guard let self, self.pick === pick, !pick.asked else { return }
                self.drop()
            }
        }
    }

    private func drop(_ outcome: PickOutcome = .dropped) {
        pick?.answer.resume(returning: outcome); pick = nil
    }

    // MARK: What the rules say

    fileprivate func hear(_ word: PlayingRelay.Word) {
        guard link != nil else { return }
        switch word {
        case let .effect(effect):
            let previous = effects
            toCarryOut += 1
            effects = Task {
                await previous?.value
                await self.carryOut(effect)
                self.carriedOut += 1
            }
        case let .view(next): show(next)
        case .sync: sync()
        }
    }

    private func show(_ next: CorePlayingView) {
        let before = view
        shown += 1
        if view != next { view = next }
        // The button shows what was pressed until the other Device has done it.
        if there.map({ $0.controlling && $0.waiting }) != true { intent = nil }
        if before.there?.id != next.there?.id || !Self.sameEntry(before.there?.item, next.there?.item) { expected = nil }
        if case .playingOn(_, _, _, _, false) = next.bar { expected = nil }
        if let pick {
            if next.question != nil || next.moving { pick.asked = true }
            else if pick.asked || controlling {
                // After the effects of the same step, such as its Start.
                let previous = effects
                effects = Task {
                    await previous?.value
                    if self.pick === pick { self.drop(self.controlling ? .elsewhere : .dropped) }
                }
            }
        }
        if let question = next.question {
            if question != before.question { prepareToAsk(question) }
        } else { ask(nil) }
        readDetails()
        updateTicking()
        reflect()
    }

    private func carryOut(_ effect: CorePlayingEffect) async {
        guard link != nil else { return }
        switch effect {
        case let .rewind(playlistID): endRewind(playlistID, true); return
        case let .rewindDropped(playlistID): endRewind(playlistID, false); return
        default: break
        }
        guard let player else { return }
        switch effect {
        case let .prepare(id, item): player.prepare(id, item)
        case let .start(item, picked):
            intent = nil
            guard let pick else { player.startHere(item, picked: picked); return }
            self.pick = nil
            let mine = Self.sameEntry(pick.item, item)
            guard picked, mine else {
                player.startHere(item, picked: picked)
                pick.answer.resume(returning: mine ? .elsewhere : .dropped)
                return
            }
            let grant = PlayGrant(place: Self.agree(pick.item, item) ? nil : item, started: true)
            pick.answer.resume(returning: .play(grant))
            await grant.wait()
        case let .abandon(id): player.abandon(id)
        case .pauseAndReport: player.yieldPlayback()
        case let .do(button): intent = nil; player.carryOut(button)
        case .rewind, .rewindDropped: break
        case let .tell(message):
            let text = message.text
            lastMessage = (lastMessage.count + 1, text)
            say(text)
        }
    }

    /// The same Episode in another Playlist has a place of its own.
    private static func sameEntry(_ a: CorePlayingItem?, _ b: CorePlayingItem?) -> Bool {
        a?.episodeId == b?.episodeId && a?.playlistId == b?.playlistId
    }
    static func agree(_ a: CorePlayingItem, _ b: CorePlayingItem) -> Bool {
        a.episodeId == b.episodeId && abs(a.position - b.position) < 1 && abs(a.speed - b.speed) < 0.001 && same(a.sleep, b.sleep)
    }

    // MARK: The question

    /// "Move here, or Control?", with the names of what it is about.
    struct Question: Equatable {
        struct Answer: Equatable { let title: String; let choice: CorePlayingChoice }
        let title: String, message: String
        let answers: [Answer]
    }
    /// Whether a window is in front to show a question, and what shows it. Nil closes it.
    @ObservationIgnored var canShowQuestion: () -> Bool = { false }
    @ObservationIgnored var showQuestion: (Question?) -> Void = { _ in }
    @ObservationIgnored private(set) var question: Question?
    @ObservationIgnored private var asking: Task<Void, Never>?

    private func prepareToAsk(_ question: CorePlayingQuestion) {
        asking?.cancel()
        asking = Task { [weak self] in
            let database = self?.database()
            func title(_ id: String) async -> String? {
                (try? await database?.readEntry(id, in: nil))?.metadata.episode.map { "“\($0.title)”" }
            }
            let there = await title(question.there.episodeId)
            let here = question.sameEpisode ? nil : await title(question.here.episodeId)
            guard let self, !Task.isCancelled else { return }
            self.ask(.about(question, here: here, there: there, canControl: self.there?.canControl == true))
        }
    }

    private func ask(_ next: Question?) {
        if next == nil { asking?.cancel(); asking = nil }
        guard question != next else { return }
        question = next
        showQuestion(next)
    }
}

extension PlayingDevice.Question {
    static func about(_ question: CorePlayingQuestion, here: String?, there: String?, canControl: Bool) -> Self {
        let name = question.name, cancel = Answer(title: "Cancel", choice: .cancel)
        if question.sameEpisode {
            return Self(title: "Playing on \(name)", message: there ?? "This Episode plays there.",
                        answers: [Answer(title: "Move Here", choice: .moveHere)]
                            + (canControl ? [Answer(title: "Control \(name)", choice: .control)] : []) + [cancel])
        }
        return Self(title: "\(name) is playing", message: "\(there ?? "Another Episode") is playing there. Where should \(here ?? "this Episode") play?",
                    answers: [Answer(title: "Play Here", choice: .playHere)]
                        + (canControl ? [Answer(title: "Play on \(name)", choice: .playThere)] : []) + [cancel])
    }
}

private extension CorePlayingView {
    var there: CorePlayingOther? {
        if case let .playingOn(device, _, _, _, _) = bar { device } else { nil }
    }
}

extension CorePlayingMessage {
    var text: String {
        switch self {
        case let .moved(name): "Now playing on \(name)"
        case .cannotPlayHere: "This Episode can’t be played here"
        case let .cannotPlayThere(name): "\(name) can’t play this Episode"
        case let .needsClick(name): "Click Play in \(name) first"
        case let .changed(name): "\(name) is playing something else now"
        case let .noAnswer(name): name.isEmpty ? "The other Device didn’t answer" : "\(name) didn’t answer"
        }
    }
}

/// Hands every call to the main thread in the same order.
final class PlayingRelay: CorePlayingHost, Sendable {
    enum Word: Sendable { case effect(CorePlayingEffect), view(CorePlayingView), sync }
    private let deliver: @MainActor @Sendable (Word) -> Void
    init(_ deliver: @escaping @MainActor @Sendable (Word) -> Void) { self.deliver = deliver }

    private func hop(_ word: Word) {
        let deliver = deliver
        DispatchQueue.main.async { MainActor.assumeIsolated { deliver(word) } }
    }
    func perform(effect: CorePlayingEffect) { hop(.effect(effect)) }
    func show(view: CorePlayingView) { hop(.view(view)) }
    func syncWanted() { hop(.sync) }
}
