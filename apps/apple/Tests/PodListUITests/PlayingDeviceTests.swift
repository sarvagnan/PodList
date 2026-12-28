import Foundation
import PodListCore
import PodListData
import PodListDomain
@testable import PodListUI
import Testing

/// A player with a Playlist of a and b, among other Devices.
@MainActor final class PlayingBench {
    let db: LocalDatabase, player: PlaybackController, audio: FakeAudio, clock: FakePlayerClock, editing: PlaylistEditingModel
    var hub: FakeHub!
    var standbys: [FakeAudio] = []
    var said: [String] = []
    var playable = true
    var asked: [PlayingDevice.Question?] = []
    var inFront = true

    init(clear: Bool = false, place: PlayPlacement = .beforeCurrent, play: PlaylistPlay = .keep, connect: Bool = true, now: Int64 = 1_000_000) async throws {
        db = try LocalDatabase(path: ":memory:")
        try await db.setMeta("serverProtocolVersion", String(SyncProtocol.version))
        var state = State.initial()
        state.playlists[0].clearOnPlayed = clear
        state.playlists[0].entries = [.init(episodeId: "a", position: 5, positionAt: 0), .init(episodeId: "b", position: 10, positionAt: 0)]
        state.playlists[0].cursor = "a"
        state.playbackSettings = .init(speed: 1, skipIntro: 0, skipOutro: 0, volumeBoost: false)
        var sub = subscription(); sub.playedThreshold = nil; sub.playbackSettings = .init()
        try await db.saveState(state)
        var first = episode(duration: 100)
        first.chapters = [Chapter(start: 0, title: "One", artwork: nil, url: nil), Chapter(start: 50, title: "Two", artwork: nil, url: nil)]
        try await db.upsertLibrary(subscriptions: [sub], episodes: [first, episode("b", duration: 100), episode("c", duration: 100)])
        let audio = FakeAudio(), clock = FakePlayerClock(now: now)
        self.audio = audio; self.clock = clock
        weak var bench: PlayingBench?
        let made = PlaybackController(database: db, origin: URL(string: "https://server")!, audio: audio, makeAudio: {
            let next = FakeAudio(); next.ready = bench?.playable ?? true; bench?.standbys.append(next); return next
        }, clock: clock.clock, systemIntegration: false)
        player = made
        editing = PlaylistEditingModel(database: db, drafts: PlaylistDrafts(scope: UUID().uuidString, defaults: UserDefaults(suiteName: "PlayingDeviceTests")!),
                                       player: { made })
        bench = self
        player.notify = { bench?.editing.showNotice($0) }
        player.playPlacement = { place }; player.playlistPlay = { play }
        let db = db
        player.join(try PlayingDevice(database: { db }, clock: clock.clock, say: { bench?.said.append($0) }) {
            let hub = FakeHub(host: $0, clock: clock); bench?.hub = hub; return hub
        })
        player.playing!.canShowQuestion = { bench?.inFront ?? false }
        player.playing!.showQuestion = { bench?.asked.append($0) }
        player.playing!.onScreen(true)
        player.refresh(); await player.settle()
        if connect { hub.connect() }
        await settle()
    }
    var playing: PlayingDevice { player.playing! }
    /// The rules answer over the main queue, and the player works through its own queue.
    func settle() async {
        for _ in 0..<6 {
            await withCheckedContinuation { done in DispatchQueue.main.async { done.resume() } }
            for _ in 0..<20 { await Task.yield() }
            await player.settle()
            try? await Task.sleep(for: .milliseconds(4))
        }
    }
    func until(_ met: () -> Bool) async { for _ in 0..<200 where !met() { await settle() } }
    var state: State { get async throws { try await db.loadState() } }
    var order: [String] { get async throws { try await state.playlists[0].entries.map(\.episodeId) } }
    func pick(_ id: String) async { _ = await editing.add([id], placement: .now) }
    /// The one that sounds, of the player and those that got ready.
    var sounding: [FakeAudio] { ([audio] + standbys).filter(\.isPlaying) }
}

/// The player here among other Devices: the real rules, with a server and another Device that answer
/// at once. See docs/design/playing-across-devices.md.
@MainActor @Suite("Playing across Devices")
struct PlayingDeviceTests {
    @Test func aPressStartsAtOnceWhenNothingPlaysElsewhere() async throws {
        let bench = try await PlayingBench()
        bench.player.play(); await bench.settle()
        #expect(bench.audio.isPlaying && bench.player.wantsPlayback && bench.audio.loads.count == 1)
        #expect(bench.standbys.isEmpty)
        #expect(bench.hub.owner == "here" && bench.hub.playing)
        bench.player.toggle(); await bench.settle()
        #expect(!bench.audio.isPlaying && !bench.hub.playing)
        await bench.player.shutdown()
    }

    /// Or the others show it as playing until it counts as lost.
    @Test func quittingWhilePlayingWaitsUntilThePauseIsSaid() async throws {
        let bench = try await PlayingBench()
        bench.player.play(); await bench.settle()
        await bench.player.shutdown()
        #expect(bench.hub.owner == "here" && !bench.hub.playing && bench.hub.finished)
        guard case let .player(_, playing)? = bench.hub.events.last else { Issue.record("the last word is that it paused"); return }
        #expect(!playing)
    }

    /// The library waits up to 30 seconds between attempts, and starts anew when it hears this.
    @Test func aNetworkThatComesBackIsTriedAtOnce() async throws {
        let bench = try await PlayingBench()
        let before = bench.hub.events.count
        bench.playing.tryAgain()
        #expect(bench.hub.events.count == before, "the connection stands")
        bench.hub.disconnects(); await bench.settle()
        #expect(!bench.playing.view.available)
        bench.playing.tryAgain()
        #expect(bench.hub.events.last == .onScreen(visible: true))
        bench.playing.onScreen(false)
        let away = bench.hub.events.count
        bench.playing.tryAgain()
        #expect(bench.hub.events.count == away, "nobody looks, so the phone may rest")
        await bench.player.shutdown()
    }

    @Test func offlineItPlaysAtOnceToo() async throws {
        let bench = try await PlayingBench(connect: false)
        bench.player.play(); await bench.settle()
        #expect(bench.audio.isPlaying && bench.hub.owner == nil)
        bench.hub.connect(); await bench.settle()
        #expect(bench.hub.owner == "here" && bench.audio.isPlaying)
        await bench.player.shutdown()
    }

    @Test func aQuickSecondPressPauses() async throws {
        let bench = try await PlayingBench()
        bench.player.toggle(); bench.player.toggle(); await bench.settle()
        #expect(bench.sounding.isEmpty && !bench.player.wantsPlayback)
        await bench.player.shutdown()
    }

    @Test func aToggleRightAfterPausePlays() async throws {
        let bench = try await PlayingBench()
        bench.player.play(); await bench.settle()
        bench.player.pause(); bench.player.toggle(); await bench.settle()
        #expect(bench.audio.isPlaying && bench.player.wantsPlayback)
        await bench.player.shutdown()
    }

    @Test func pausingAnotherDeviceRevealsTheSyncedEpisodeAfterItClearedThePreviousOne() async throws {
        let bench = try await PlayingBench(clear: true)
        try await bench.db.upsertLibrary(subscriptions: [], episodes: [episode("b", title: "Beta", duration: 100)])
        #expect(bench.player.display?.episodeID == "a")
        bench.hub.pixelPlays("b", at: 40)
        await bench.settle()
        #expect(bench.playing.watching && bench.player.display?.episodeID == "b")
        // The other Device crossed the Played threshold on a, then listened to b.
        try await bench.db.recordAll([
            .markPlayed(episodeId: "a", source: .playback(playlistId: "default")),
            .reportPosition(playlistId: "default", episodeId: "b", position: 40, listenedAt: 9000, listening: nil)
        ], at: 9000)
        let before = try await bench.db.outbox()
        #expect(try await bench.order == ["b"])
        bench.player.syncCompleted()
        bench.playing.libraryChanged()
        bench.player.refresh()
        await bench.settle()
        bench.hub.pixelPlays("b", at: 40, playing: false)
        await bench.settle()
        #expect(bench.playing.mirror == nil)
        #expect(bench.player.display?.episodeID == "b" && bench.player.display?.title == "Beta")
        #expect(bench.player.display?.position == 40)
        #expect(bench.sounding.isEmpty)
        #expect(try await bench.db.outbox() == before)
        await bench.player.shutdown()
    }

    @Test func aRemoteEpisodeGetsItsCorrectedTitleAfterCatalogueSync() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("b", at: 40)
        await bench.until { bench.player.display?.episodeID == "b" && bench.player.display?.title == "Alpha" }
        #expect(bench.player.display?.title == "Alpha")
        try await bench.db.upsertLibrary(subscriptions: [], episodes: [episode("b", title: "Corrected", duration: 100)])
        bench.playing.libraryChanged()
        await bench.until { bench.player.display?.title == "Corrected" }
        #expect(bench.player.display?.title == "Corrected")
        #expect(bench.player.display?.episodeID == "b" && bench.sounding.isEmpty)
        await bench.player.shutdown()
    }

    @Test func dismissingAResumeOfferLeavesTheCurrentPositionAlone() async throws {
        let bench = try await PlayingBench()
        bench.player.play(); await bench.settle()
        let before = bench.player.display?.position
        bench.hub.offers("a", at: 90)
        await bench.settle()
        let choice = try #require(bench.playing.status?.dismiss)
        bench.playing.choose(choice)
        await bench.settle()
        #expect(bench.playing.status?.dismiss == nil)
        #expect(bench.player.display?.position == before && bench.audio.isPlaying)
        await bench.player.shutdown()
    }

    @Test func aDisconnectedMirrorFollowsTheSyncedCursorAndReconnects() async throws {
        let bench = try await PlayingBench()
        try await bench.db.upsertLibrary(subscriptions: [], episodes: [episode("b", title: "Beta", duration: 100)])
        bench.hub.pixelPlays("a", at: 20)
        await bench.settle()
        #expect(bench.playing.watching && bench.player.display?.episodeID == "a")
        bench.hub.disconnects()
        await bench.settle()
        try await bench.db.record(.setCursor(playlistId: "default", episodeId: "b"), at: bench.clock.clock.now())
        bench.player.syncCompleted()
        bench.playing.libraryChanged()
        bench.player.refresh()
        await bench.settle()
        #expect(bench.player.display?.episodeID == "b" && bench.player.display?.title == "Beta")
        bench.hub.pixelPlays("b", at: 30)
        bench.hub.connect()
        await bench.settle()
        #expect(bench.playing.watching && bench.player.display?.episodeID == "b")
        #expect(bench.player.display?.title == "Beta" && bench.sounding.isEmpty)
        await bench.player.shutdown()
    }

    @Test func theBarShowsTheOtherDeviceAndPlayAsks() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("b", at: 40, speed: 1.5); await bench.until { bench.player.display?.title == "b" || bench.player.display?.episodeID == "b" }
        let there = try #require(bench.playing.there)
        #expect(there.device.name == "Pixel" && there.playing && !there.controlling && there.canControl)
        #expect(bench.player.display?.episodeID == "b" && bench.player.display?.position == 40 && bench.player.displaySpeed == 1.5)
        #expect(!bench.player.wantsPlayback)
        bench.player.play(); await bench.settle()
        #expect(bench.playing.view.question?.sameEpisode == false)
        await bench.until { !bench.asked.isEmpty }
        #expect(bench.asked == [.init(title: "Pixel is playing", message: "“Alpha” is playing there. Where should “Alpha” play?", answers: [
            .init(title: "Play Here", choice: .playHere), .init(title: "Play on Pixel", choice: .playThere), .init(title: "Cancel", choice: .cancel)])])
        #expect(bench.sounding.isEmpty)
        bench.playing.choose(.cancel); await bench.settle()
        #expect(bench.playing.view.question == nil && bench.hub.owner == "pixel" && bench.sounding.isEmpty)
        #expect(bench.asked.count == 2 && bench.asked.last == .some(nil))
        await bench.player.shutdown()
    }

    @Test func aMoveTakesPlaceSpeedAndTimer() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("b", at: 40, speed: 1.5, sleep: ["_tag": "After", "remainingSeconds": 600.0]); await bench.settle()
        bench.playing.choose(.moveHere); await bench.until { !bench.sounding.isEmpty }
        let ready = try #require(bench.standbys.first)
        #expect(bench.standbys.count == 1 && ready.isPlaying && bench.audio.loads.isEmpty)
        #expect(ready.loads.first.map { $0.1 == 40 && $0.2 == 1.5 } == true)
        #expect(bench.player.display?.episodeID == "b" && bench.player.display?.speed == 1.5)
        #expect(bench.player.display?.sleep == .until(uptime: 1600))
        #expect(bench.player.wantsPlayback && bench.hub.owner == "here" && bench.playing.there == nil)
        // The other Device's speed isn't saved as this one's.
        #expect(try await bench.state.playbackSettings.speed == 1)
        await bench.player.shutdown()
    }

    /// The server gives playback to this Device at once, and then waits up to 3 seconds for the other's place.
    @Test func whileMovingItStaysWhereTheOtherDeviceWas() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("b", at: 40); await bench.settle()
        bench.hub.pixelTakesLongToStop()
        bench.playing.choose(.moveHere); await bench.until { bench.playing.there == nil }
        #expect(bench.playing.view.moving && bench.sounding.isEmpty)
        #expect(bench.player.display?.episodeID == "b" && bench.player.display?.position == 40)
        let press = Task { try await bench.player.carriedOut {} }
        await bench.settle()
        bench.hub.pixelHasStopped(); try await press.value
        #expect(bench.sounding.count == 1 && bench.player.display?.episodeID == "b" && bench.player.display?.playing == true)
        await bench.player.shutdown()
    }

    @Test func aMoveThatCannotPlayLeavesTheOtherDeviceAlone() async throws {
        let bench = try await PlayingBench()
        bench.playable = false
        bench.hub.pixelPlays("b", at: 40); await bench.settle()
        bench.playing.choose(.moveHere); await bench.until { !bench.said.isEmpty }
        #expect(bench.said == ["This Episode can’t be played here"])
        #expect(bench.hub.owner == "pixel" && bench.hub.playing && bench.sounding.isEmpty)
        #expect(!bench.player.wantsPlayback && bench.playing.there?.playing == true)
        await bench.player.shutdown()
    }

    @Test func anotherEpisodePickedHereStopsTheOtherDevice() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("b", at: 40); await bench.settle()
        let picking = Task { await bench.pick("c") }
        await bench.until { bench.playing.view.question != nil }
        #expect(try await bench.order == ["a", "b"])
        bench.playing.choose(.playHere); await picking.value; await bench.until { !bench.sounding.isEmpty }
        #expect(bench.sounding.count == 1 && bench.player.display?.episodeID == "c")
        #expect(try await bench.order == ["c", "a", "b"])
        #expect(bench.hub.owner == "here" && bench.hub.item["episodeId"] as? String == "c")
        await bench.player.shutdown()
    }

    @Test func aPickThatIsCancelledChangesNothing() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("b", at: 40); await bench.settle()
        let picking = Task { await bench.pick("c") }
        await bench.until { bench.playing.view.question != nil }
        bench.playing.choose(.cancel); await picking.value; await bench.settle()
        #expect(try await bench.order == ["a", "b"])
        #expect(bench.sounding.isEmpty && bench.hub.owner == "pixel" && !bench.editing.busy)
        await bench.player.shutdown()
    }

    @Test func cancellingPlayNowBeforeTheEntryReadDoesNotGrantLocalPlayback() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("b", at: 40); await bench.settle()
        let picking = Task { await bench.editing.add(["c"], placement: .now) }
        picking.cancel()
        #expect(await picking.value == nil)
        await bench.settle()
        #expect(try await bench.order == ["a", "b"])
        #expect(bench.sounding.isEmpty && bench.hub.owner == "pixel")
        #expect(bench.player.error == nil && bench.editing.status == nil && bench.playing.view.question == nil)
        await bench.player.shutdown()
    }

    @Test func anEntryReadFailureReportsTheErrorWithoutGrantingLocalPlayback() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("b", at: 40); await bench.settle()
        try await bench.db.execute("CREATE TEMP VIEW episode AS SELECT * FROM unavailable_fixture")
        #expect(await bench.editing.add(["c"], placement: .now) == nil)
        try await bench.db.execute("DROP VIEW temp.episode")
        await bench.settle()
        #expect(bench.editing.status == FailureOperation.playEpisode.message)
        #expect(bench.player.error == nil && bench.playing.view.question == nil)
        #expect(try await bench.order == ["a", "b"])
        #expect(bench.sounding.isEmpty && bench.hub.owner == "pixel")
        await bench.player.shutdown()
    }

    @Test func aFailedPlayNowDoesNotOfferToRetryThePausedEpisode() async throws {
        let bench = try await PlayingBench()
        try await bench.db.execute("CREATE TEMP VIEW episode AS SELECT * FROM unavailable_fixture")
        await bench.pick("c")
        try await bench.db.execute("DROP VIEW temp.episode")
        #expect(bench.player.display?.episodeID == "a" && bench.sounding.isEmpty)
        #expect(bench.player.error == nil && !bench.editing.canRetry)
        #expect(bench.editing.status == FailureOperation.playEpisode.message)
        await bench.pick("c")
        await bench.settle()
        #expect(bench.player.display?.episodeID == "c" && bench.sounding.count == 1)
        await bench.player.shutdown()
    }

    @Test func aPickCanPlayOverThere() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("b", at: 40); await bench.settle()
        let picking = Task { await bench.pick("c") }
        await bench.until { bench.playing.view.question != nil }
        bench.playing.choose(.playThere); await picking.value; await bench.settle()
        #expect(try await bench.order == ["a", "b"])
        #expect(bench.hub.owner == "pixel" && bench.hub.item["episodeId"] as? String == "c")
        #expect(bench.playing.controlling && bench.player.wantsPlayback && bench.sounding.isEmpty)
        await bench.player.shutdown()
    }

    @Test func whileControllingEveryButtonWorksTheOtherDevice() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("a", at: 20); await bench.settle()
        bench.playing.choose(.control); await bench.until { bench.playing.controlling && bench.player.chapterRows.count == 2 }
        #expect(bench.player.wantsPlayback)
        bench.player.skip(30); await bench.settle()
        #expect(bench.player.display?.position == 50)
        bench.player.chapter(-1); await bench.settle()
        #expect(bench.player.display?.position == 0)
        bench.player.setSpeed(2); await bench.settle()
        #expect(bench.player.displaySpeed == 2)
        bench.player.toggle(); await bench.settle()
        #expect(!bench.player.wantsPlayback && !bench.hub.playing)
        #expect(bench.hub.commands.map { $0["_tag"] as! String } == ["Skip", "Seek", "SetSpeed", "Pause"])
        #expect(bench.sounding.isEmpty)
        #expect(try await bench.state.playbackSettings.speed == 1)
        bench.playing.choose(.releaseControl); await bench.settle()
        #expect(!bench.playing.controlling)
        await bench.player.shutdown()
    }

    @Test func aSkipShowsBeforeTheOtherDeviceAnswers() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("a", at: 20); await bench.settle()
        bench.playing.choose(.control); await bench.settle()
        bench.hub.pixelIsSilent()
        bench.player.skip(30); bench.player.skip(30)
        #expect(bench.player.display?.position == 80)
        await bench.settle()
        #expect(bench.playing.there?.waiting == true && bench.player.display?.position == 80)
        bench.clock.advance(7); bench.hub.tick(); await bench.settle()
        // Once for each button.
        #expect(bench.said == ["Pixel didn’t answer", "Pixel didn’t answer"])
        await bench.player.shutdown()
    }

    @Test func toldToStopItPausesAndSaysWhere() async throws {
        let bench = try await PlayingBench()
        bench.player.play(); await bench.settle()
        bench.player.setSleep(.episodeEnd); await bench.settle()
        bench.clock.advance(5); bench.audio.tick(10); await bench.settle()
        bench.hub.pixelPlays("a", at: 10); await bench.settle()
        #expect(!bench.audio.isPlaying && !bench.player.wantsPlayback)
        #expect(bench.said == ["Now playing on Pixel"])
        let yielded = bench.hub.events.compactMap { if case let .yielded(item) = $0 { item } else { nil } }
        #expect(yielded.count == 1 && yielded.first?.position == 10 && yielded.first?.sleep == .episodeEnd)
        #expect(try await bench.state.playlists[0].entries[0].position == 10)
        // Playing on is only shown, and nothing here starts by itself.
        bench.audio.event?(.playing); await bench.settle()
        #expect(bench.sounding.isEmpty)
        await bench.player.shutdown()
    }

    @Test func headphonesCannotAskSoPlaybackMovesHere() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("a", at: 40); await bench.settle()
        PlayPress.$canAsk.withValue(false) { bench.player.play() }
        await bench.until { !bench.sounding.isEmpty }
        #expect(bench.playing.view.question == nil && bench.hub.owner == "here")
        #expect(bench.player.display?.episodeID == "a" && bench.player.display?.position == 40)
        await bench.player.shutdown()
    }

    @Test func withoutAWindowThereIsNoQuestion() async throws {
        let bench = try await PlayingBench()
        bench.inFront = false
        bench.hub.pixelPlays("b", at: 40); await bench.settle()
        bench.player.play(); await bench.until { !bench.sounding.isEmpty }
        #expect(bench.playing.view.question == nil && bench.hub.owner == "here")
        await bench.player.shutdown()
    }

    /// "Play" goes on with what is loaded here, which may be another Episode.
    @Test func headphonesPlayWhatIsLoadedHere() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("b", at: 40); await bench.settle()
        PlayPress.$canAsk.withValue(false) { bench.player.play() }
        await bench.until { !bench.sounding.isEmpty }
        #expect(bench.hub.owner == "here" && bench.player.display?.episodeID == "a" && bench.player.display?.position == 5)
        await bench.player.shutdown()
    }

    @Test func aCallEndsAndPlaybackIsStillHere() async throws {
        let bench = try await PlayingBench()
        bench.player.play(); await bench.settle()
        bench.player.pauseForOutputChange(); await bench.settle()
        #expect(!bench.audio.isPlaying)
        bench.player.goOn(after: .interruption); await bench.settle()
        #expect(bench.audio.isPlaying)
        await bench.player.shutdown()
    }

    @Test func aCallEndsAfterPlaybackMoved() async throws {
        let bench = try await PlayingBench()
        bench.player.play(); await bench.settle()
        bench.player.pauseForOutputChange(); await bench.settle()
        bench.hub.pixelPlays("a", at: 30); await bench.settle()
        bench.player.goOn(after: .interruption); await bench.settle()
        #expect(bench.sounding.isEmpty)
        await bench.player.shutdown()
    }

    @Test func theOtherDeviceWorksThisOne() async throws {
        let bench = try await PlayingBench()
        bench.player.play(); await bench.settle()
        bench.hub.pixelPresses(["_tag": "Pause"], episode: "a"); await bench.settle()
        #expect(!bench.audio.isPlaying && !bench.hub.playing)
        bench.hub.pixelPresses(["_tag": "Play"], episode: "a"); await bench.settle()
        #expect(bench.audio.isPlaying && bench.hub.playing)
        bench.hub.pixelPresses(["_tag": "SetSpeed", "speed": 2.0], episode: "a"); await bench.settle()
        #expect(bench.player.displaySpeed == 2)
        await bench.player.shutdown()
    }

    /// Recorded here as a pick here would be.
    @Test func anEpisodePickedOnTheOtherDevicePlaysHere() async throws {
        let bench = try await PlayingBench(play: .top)
        bench.player.play(); await bench.settle()
        let item: FakeHub.Object = ["episodeId": "c", "playlistId": NSNull(), "position": 12.0, "duration": 100.0, "speed": 1.0, "sleep": NSNull()]
        bench.hub.pixelPresses(["_tag": "PlayEntry", "item": item], episode: "a"); await bench.settle()
        #expect(bench.audio.isPlaying && bench.player.display?.episodeID == "c" && bench.player.display?.position == 12)
        #expect(try await bench.order == ["c", "a", "b"])
        await bench.player.shutdown()
    }

    @Test func rewindWaitsUntilTheOtherDeviceHasPaused() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("b", at: 40); await bench.settle()
        #expect(await bench.player.prepareRewind("default"))
        #expect(bench.hub.owner == "here" && !bench.hub.playing && bench.sounding.isEmpty)
        await bench.player.shutdown()
    }

    /// The app was suspended meanwhile. Nobody expects that Rewind any more.
    @Test func aRewindThatWaitedTooLongIsDroppedAndSaysSo() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("a", at: 40); await bench.settle()
        bench.hub.pixelTakesLongToStop()
        let editing = bench.editing
        let late = Task { await editing.rewind("default", to: 0) }
        await bench.until { bench.hub.requests.contains("Take") }
        let before = try await bench.state
        bench.clock.advance(6); bench.hub.tick()
        #expect(await late.value == false)
        await bench.settle()
        #expect(bench.said == ["Pixel didn’t answer"])
        #expect(try await bench.state == before, "nothing was recorded")
        // The next one doesn't run the old one first.
        bench.hub.pixelPlays("b", at: 40); await bench.settle()
        #expect(await bench.player.prepareRewind("another"), "that Playlist plays nowhere")
        await bench.player.shutdown()
    }

    @Test func everyRewindThatWaitsEndsOnce() async throws {
        let bench = try await PlayingBench()
        let player = bench.player
        func rewind() -> Task<Bool, Never> { Task { await player.prepareRewind("default") } }
        bench.hub.pixelPlays("a", at: 40); await bench.settle()
        bench.hub.pixelTakesLongToStop()
        let both = [rewind(), rewind()]
        await bench.settle()
        #expect(bench.hub.requests.filter { $0 == "Take" }.count == 1)
        bench.hub.pixelHasStopped()
        for one in both { #expect(await one.value) }
        // Another Library opens, or the app quits.
        bench.hub.pixelPlays("a", at: 40); await bench.settle()
        let last = rewind()
        await bench.settle()
        await player.shutdown()
        #expect(await last.value == false)
    }

    @Test func anEntryPlaysOnceItsQuestionIsAnswered() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("a", at: 40); await bench.settle()
        bench.player.playEntry(playlist: "default", episode: "b"); await bench.until { bench.playing.view.question != nil }
        #expect(try await bench.state.playlists[0].cursor == "a")
        bench.playing.choose(.playHere); await bench.until { !bench.sounding.isEmpty }
        #expect(try await bench.state.playlists[0].cursor == "b")
        #expect(bench.player.display?.episodeID == "b" && bench.player.display?.position == 10)
        await bench.player.shutdown()
    }

    @Test func automationIsToldThatTheOtherDeviceDidNotAnswer() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("a", at: 40); await bench.settle()
        bench.playing.choose(.control); await bench.settle()
        bench.hub.pixelIsSilent()
        let result = Task { try await bench.player.carriedOut { bench.player.pause() } }
        await bench.until { !bench.hub.commands.isEmpty }
        await bench.settle()
        bench.clock.advance(7); bench.hub.tick()
        await #expect(throws: (any Error).self) { try await result.value }
        await bench.player.shutdown()
    }

    @Test func automationIsAnsweredOnceItPlaysHere() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("a", at: 40); await bench.settle()
        try await PlayPress.$canAsk.withValue(false) { try await bench.player.carriedOut { bench.player.play() } }
        #expect(bench.player.display?.playing == true && bench.player.display?.position == 40 && bench.sounding.count == 1)
        await bench.player.shutdown()
    }

    @Test func aLostDeviceGoesOnHere() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("b", at: 40); await bench.settle()
        bench.hub.pixelIsLost(for: 60); await bench.until { bench.player.display?.title == "b" || bench.playing.lost != nil }
        #expect(bench.playing.status?.title == "Pixel stopped answering")
        #expect(bench.player.display?.episodeID == "b" && bench.player.display?.position == 40 && !bench.player.acceptsButtons)
        // Play means what the player shows.
        bench.player.toggle(); await bench.until { !bench.sounding.isEmpty }
        #expect(bench.player.display?.episodeID == "b" && bench.player.display?.position == 40 && bench.hub.owner == "here")
        await bench.player.shutdown()
    }

    @Test func buttonsForAnotherDevicesEpisodeDoNothingHere() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("b", at: 40); await bench.settle()
        bench.player.skip(30); bench.player.seek(70); bench.player.setSpeed(2); bench.player.setSleep(.episodeEnd); await bench.settle()
        #expect(bench.hub.commands.isEmpty)
        #expect(!bench.hub.events.contains { if case .press = $0 { true } else { false } })
        // A headphone button means the Episode that is loaded here.
        PlayPress.$canAsk.withValue(false) { bench.player.skip(30) }
        await bench.settle()
        bench.hub.pixelPlays("b", at: 40, playing: false); await bench.settle()
        #expect(bench.player.display?.episodeID == "a" && bench.player.display?.position == 35)
        await bench.player.shutdown()
    }

    @Test func aJumpIsOfferedAndTaken() async throws {
        let bench = try await PlayingBench()
        bench.player.play(); await bench.settle()
        bench.hub.offers("a", at: 90); await bench.settle()
        let status = try #require(bench.playing.status)
        #expect(status.title == "Pixel was at 1:30" && status.actions.map(\.title) == ["Jump to 1:30"] && status.dismiss == .dismissJump)
        bench.playing.choose(.jump); await bench.settle()
        #expect(bench.player.display?.position == 90 && bench.playing.status == nil && bench.audio.isPlaying)
        await bench.player.shutdown()
    }

    @Test func anOlderAppIsOnlyMentioned() async throws {
        let bench = try await PlayingBench()
        bench.hub.olderAppPlayed("b", at: 50, secondsAgo: 120); await bench.settle()
        #expect(bench.player.playedElsewhere(now: .now) == nil, "the player shows another Episode")
        bench.hub.olderAppPlayed("a", at: 50, secondsAgo: 120); await bench.settle()
        let now = Date(timeIntervalSince1970: Double(bench.clock.clock.now()) / 1000)
        #expect(bench.playing.status == nil)
        #expect(bench.player.playedElsewhere(now: now)?.hasPrefix("Played on Tablet ") == true)
        #expect(bench.player.display?.episodeID == "a" && bench.player.acceptsButtons)
        await bench.player.shutdown()
    }

    // MARK: Calls and sleep

    @Test func aCallPausesAndPlaybackGoesOnAfterIt() async throws {
        let bench = try await PlayingBench(), system = SystemPlayback(controller: bench.player)
        bench.player.play(); await bench.settle()
        for _ in 0..<2 {
            system.pauses(.interruption); await bench.settle()
            #expect(bench.sounding.isEmpty)
            system.goesOn(); await bench.settle()
            #expect(bench.sounding.count == 1)
        }
        await bench.player.shutdown()
    }

    @Test func pausedDuringACallItStaysSilent() async throws {
        for press in [{ $0.pause() }, { $0.stop() }] as [@MainActor (PlaybackController) -> Void] {
            let bench = try await PlayingBench(), system = SystemPlayback(controller: bench.player)
            bench.player.play(); await bench.settle()
            system.pauses(.interruption); await bench.settle()
            PlayPress.$canAsk.withValue(false) { press(bench.player) }; await bench.settle()
            system.goesOn(); await bench.settle()
            #expect(bench.sounding.isEmpty)
            await bench.player.shutdown()
        }
    }

    @Test func headphonesPulledOutDuringACallLeaveItSilent() async throws {
        let bench = try await PlayingBench(), system = SystemPlayback(controller: bench.player)
        bench.player.play(); await bench.settle()
        system.pauses(.interruption); await bench.settle()
        // What the audio session's route change does.
        bench.player.pauseForOutputChange(); await bench.settle()
        system.goesOn(); await bench.settle()
        #expect(bench.sounding.isEmpty)
        await bench.player.shutdown()
    }

    /// The call is over, but whether this Device goes on isn't decided before the server answers.
    @Test func headphonesPulledOutJustAfterACallLeaveItSilent() async throws {
        let pull: @MainActor (PlaybackController, SystemPlayback) -> Void = { player, _ in player.pauseForOutputChange() }
        let call: @MainActor (PlaybackController, SystemPlayback) -> Void = { _, system in system.pauses(.interruption) }
        for (what, sounds) in [(nil, 1), (pull, 0), (call, 0)] as [((@MainActor (PlaybackController, SystemPlayback) -> Void)?, Int)] {
            let bench = try await PlayingBench(), system = SystemPlayback(controller: bench.player)
            bench.player.play(); await bench.settle()
            system.pauses(.interruption); await bench.settle()
            bench.hub.disconnect(); await bench.settle()
            system.goesOn(); await bench.settle()
            #expect(bench.sounding.isEmpty)
            what?(bench.player, system); await bench.settle()
            bench.hub.connect(); await bench.settle()
            #expect(bench.sounding.count == sounds)
            await bench.player.shutdown()
        }
    }

    @Test func headphonesPulledOutEndAMove() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("a", at: 40); await bench.settle()
        bench.hub.pixelTakesLongToStop()
        bench.playing.choose(.moveHere)
        await bench.until { bench.hub.requests.contains("Take") }
        bench.player.pauseForOutputChange(); await bench.settle()
        #expect(!bench.playing.view.moving)
        bench.hub.pixelHasStopped(); await bench.settle()
        #expect(bench.sounding.isEmpty)
        await bench.player.shutdown()
    }

    @Test func headphonesPulledOutHereDoNotPauseWhatIsControlled() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("a", at: 40); await bench.settle()
        bench.playing.choose(.control); await bench.settle()
        bench.player.pauseForOutputChange(); await bench.settle()
        #expect(bench.hub.commands.isEmpty && bench.playing.controlling && bench.player.wantsPlayback)
        await bench.player.shutdown()
    }

    /// The same Bluetooth headphones have another name while they carry the call.
    @Test func headphonesThatCarryTheCallAreNotGone() {
        #expect(SystemPlayback.sameOutput(["00:11:22-tacl"], ["00:11:22-tsco"]))
        #expect(!SystemPlayback.sameOutput(["00:11:22-tacl"], ["Speaker"]))
        #expect(!SystemPlayback.sameOutput(["Wired Headphones"], ["Built-In Receiver"]))
        #expect(!SystemPlayback.sameOutput([], ["Speaker"]))
    }

    /// iOS doesn't say it when another app never gives the sound back.
    @Test func aCallThatNeverEndedStartsNothingAfterALaterOne() async throws {
        let bench = try await PlayingBench(), system = SystemPlayback(controller: bench.player)
        bench.player.play(); await bench.settle()
        system.pauses(.interruption); await bench.settle()
        system.pauses(.interruption); await bench.settle()
        system.goesOn(); await bench.settle()
        #expect(bench.sounding.isEmpty, "it was silent before the later call")
        // Played by hand, and paused by hand before the next one.
        bench.player.play(); await bench.settle()
        system.pauses(.interruption); await bench.settle()
        bench.player.play(); await bench.settle()
        #expect(bench.sounding.count == 1)
        bench.player.pause(); await bench.settle()
        system.pauses(.interruption); await bench.settle()
        system.goesOn(); await bench.settle()
        #expect(bench.sounding.isEmpty)
        await bench.player.shutdown()
    }

    /// The first end arrives after playback went on by hand, and the sleep timer or the Playlist ended it.
    @Test func aLateEndOfACallStartsNothing() async throws {
        let bench = try await PlayingBench(), system = SystemPlayback(controller: bench.player)
        bench.player.play(); await bench.settle()
        system.pauses(.interruption); await bench.settle()
        bench.player.play(); await bench.settle()
        bench.player.sleepAfter(minutes: 1); await bench.settle()
        bench.clock.advance(61); bench.audio.tick(66); await bench.settle()
        #expect(bench.sounding.isEmpty)
        system.goesOn(); await bench.settle()
        #expect(bench.sounding.isEmpty)
        await bench.player.shutdown()
    }

    // MARK: While controlling

    @Test func aSecondPressWhileControllingMeansTheOpposite() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("a", at: 20); await bench.settle()
        bench.playing.choose(.control); await bench.settle()
        bench.hub.pixelIsSilent()
        bench.player.toggle()
        #expect(!bench.player.wantsPlayback, "at once")
        await bench.settle()
        #expect(bench.playing.there?.waiting == true && bench.playing.there?.playing == true)
        #expect(!bench.player.wantsPlayback && bench.player.display?.playing == false)
        // Also when the other Device takes its time.
        bench.clock.advance(3); bench.hub.tick(); await bench.settle()
        #expect(!bench.player.wantsPlayback)
        bench.player.toggle(); await bench.settle()
        #expect(bench.player.wantsPlayback && bench.player.display?.playing == true)
        #expect(bench.hub.commands.map { $0["_tag"] as! String } == ["Pause", "Play"])
        await bench.player.shutdown()
    }

    @Test func aPressThatIsNotAnsweredIsTakenBack() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("a", at: 20); await bench.settle()
        bench.playing.choose(.control); await bench.settle()
        bench.hub.pixelIsSilent()
        bench.player.toggle(); await bench.settle()
        bench.clock.advance(7); bench.hub.tick(); await bench.settle()
        #expect(bench.said == ["Pixel didn’t answer"] && bench.player.wantsPlayback)
        await bench.player.shutdown()
    }

    /// Paused there and here at the same place, only the Device's name differs.
    @Test func afterControlTheSystemNoLongerNamesTheOtherDevice() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("a", at: 5); await bench.settle()
        bench.playing.choose(.control); await bench.until { bench.playing.controlling && bench.player.chapterRows.count == 2 }
        #expect(bench.player.systemDevice == "Pixel")
        bench.player.toggle(); await bench.settle()
        let shown = bench.player.display
        #expect(shown?.playing == false)
        bench.playing.choose(.releaseControl); await bench.settle()
        #expect(!bench.playing.controlling && bench.player.display == shown, "nothing else changed")
        #expect(bench.player.systemDevice == nil)
        await bench.player.shutdown()
    }

    /// What the other Device does with it is up to the rules.
    @Test func theSameEpisodeFromAnotherPlaylistIsAnotherPick() async throws {
        let bench = try await PlayingBench()
        try await bench.db.recordAll([.createPlaylist(playlistId: "commute", name: "Commute", clearOnPlayed: false),
                                      .addEntry(playlistId: "commute", episodeId: "a", placement: .last)], at: 1)
        bench.hub.pixelPlays("a", at: 20); await bench.settle()
        bench.playing.choose(.control); await bench.settle()
        func picks() -> [CorePlayingItem] {
            bench.hub.events.compactMap { if case let .press(.playEntry(item), _, _) = $0 { item } else { nil } }
        }
        // From the Playlist that plays there, it only goes on.
        bench.player.playEntry(playlist: "default", episode: "a"); await bench.settle()
        #expect(picks().isEmpty)
        bench.player.playEntry(playlist: "commute", episode: "a"); await bench.settle()
        #expect(picks().map(\.playlistId) == ["commute"] && picks().map(\.episodeId) == ["a"])
        #expect(bench.sounding.isEmpty)
        await bench.player.shutdown()
    }

    // MARK: Another server, and failures

    @Test func anotherServerDoesNotWaitForTheOldOne() async throws {
        let bench = try await PlayingBench()
        bench.hub.stopTakes = 1
        let start = ContinuousClock.now
        bench.player.join(nil)
        #expect(start.duration(to: .now) < .milliseconds(500))
        for _ in 0..<200 where !bench.hub.stopped { try await Task.sleep(for: .milliseconds(20)) }
        #expect(bench.hub.stopped)
        await bench.player.shutdown()
    }

    @Test func aStartFromTheOldConnectionPlaysNothing() async throws {
        let bench = try await PlayingBench()
        bench.player.play()
        // After the main thread got the Start, and before it was carried out.
        DispatchQueue.main.async { MainActor.assumeIsolated { bench.player.join(nil) } }
        await bench.settle()
        #expect(bench.player.playing == nil && bench.sounding.isEmpty)
        await bench.player.shutdown()
    }

    @Test func aPickThatCannotBeRecordedDoesNotCountAsPlaying() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("a", at: 40); await bench.settle()
        let picking = Task { await bench.editing.playFromHere(playlistID: "default", episodeID: "b") }
        await bench.until { bench.playing.view.question != nil }
        try await bench.db.recordAll([.removeEntry(playlistId: "default", episodeId: "b")], at: 1)
        bench.playing.choose(.playHere)
        #expect(await picking.value == false)
        await bench.settle()
        #expect(bench.sounding.isEmpty && bench.hub.owner == "here" && !bench.hub.playing)
        #expect(bench.hub.events.contains { if case .startFailed = $0 { true } else { false } })
        await bench.player.shutdown()
    }

    /// What played here before still does.
    @Test func aPickThatCannotBeRecordedLeavesWhatPlays() async throws {
        let bench = try await PlayingBench()
        bench.player.play(); await bench.settle()
        try await bench.db.recordAll([.removeEntry(playlistId: "default", episodeId: "b")], at: 1)
        #expect(await bench.editing.playFromHere(playlistID: "default", episodeID: "b") == false)
        await bench.settle()
        #expect(bench.audio.isPlaying && bench.hub.playing && bench.hub.item["episodeId"] as? String == "a")
        await bench.player.shutdown()
    }

    @Test func sameAsAllPodcastsEndsASpeedThatCameWithAMove() async throws {
        let bench = try await PlayingBench()
        bench.hub.pixelPlays("b", at: 40, speed: 1.5); await bench.settle()
        bench.playing.choose(.moveHere); await bench.until { !bench.sounding.isEmpty }
        #expect(bench.player.displaySpeed == 1.5)
        bench.player.clearPodcastSpeed(); await bench.settle()
        #expect(bench.player.displaySpeed == 1 && bench.hub.item["speed"] as? Double == 1)
        #expect(try await bench.state.playbackSettings.speed == 1)
        await bench.player.shutdown()
    }
}
