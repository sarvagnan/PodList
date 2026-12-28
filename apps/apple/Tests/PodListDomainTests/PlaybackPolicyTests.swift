import ProtocolTestSupport
import Foundation
import Testing
import PodListDomain

@Test func playbackAdvancesFromReducedCursorWithAndWithoutClearOnPlayed() {
    for clear in [true, false] {
        var state = State.initial()
        state.playlists[0].clearOnPlayed = clear
        state.playlists[0].entries = [.init(episodeId: "a", position: 70, positionAt: 0), .init(episodeId: "b", position: 20, positionAt: 0)]
        state.playlists[0].cursor = "a"
        state = StateRules.apply(state, change: .markPlayed(episodeId: "a", source: .playback(playlistId: state.activePlaylistId)), at: 1)
        #expect(PlaybackPolicy.target(state)?.entry.episodeId == "b")
        #expect(PlaybackPolicy.target(state)?.entry.position == 20)
        #expect(state.playlists[0].entries.count == (clear ? 1 : 2))
        #expect(state.playlists[0].history.first?.episodeId == "a")
        state = StateRules.apply(state, change: .markPlayed(episodeId: "b", source: .playback(playlistId: state.activePlaylistId)), at: 2)
        #expect(PlaybackPolicy.target(state) == nil)
    }
}
@Test func thresholdAndIntroOutroHaveDistinctBoundaries() {
    #expect(PlayedRules.isFinished(position: 70, duration: 100, threshold: nil))
    #expect(!PlayedRules.isFinished(position: 99, duration: 100, threshold: 0))
    #expect(PlayedRules.isFinished(position: 0, duration: 20, threshold: nil))
    #expect(!PlayedRules.isFinished(position: 100, duration: nil, threshold: nil))
    #expect(PlaybackPolicy.startPosition(0, duration: 100, skipIntro: 10) == 10)
    #expect(PlaybackPolicy.startPosition(0, duration: 5, skipIntro: 10) == 0)
    #expect(PlaybackPolicy.startPosition(20, duration: nil, skipIntro: 10) == 20)
    #expect(PlaybackPolicy.boundary(position: 75, duration: 100, skipOutro: 0, ended: false, sleep: nil, uptime: 0) == .continue)
    #expect(PlaybackPolicy.boundary(position: 100, duration: 100, skipOutro: 0, ended: false, sleep: nil, uptime: 0) == .continue)
    #expect(PlaybackPolicy.boundary(position: 90, duration: 100, skipOutro: 10, ended: false, sleep: nil, uptime: 0) == .advance)
    #expect(PlaybackPolicy.boundary(position: 0, duration: nil, skipOutro: 0, ended: true, sleep: nil, uptime: 0) == .advance)
}
@Test func sleepWinsBeforeAdvancingAndUsesMonotonicDuration() {
    #expect(PlaybackPolicy.boundary(position: 90, duration: 100, skipOutro: 10, ended: false, sleep: .episodeEnd, uptime: 0) == .sleep)
    #expect(PlaybackPolicy.boundary(position: 30, duration: 100, skipOutro: 0, ended: false, sleep: .chapterEnd(position: 30), uptime: 0) == .sleep)
    #expect(PlaybackPolicy.boundary(position: 1, duration: nil, skipOutro: 0, ended: false, sleep: .until(uptime: 10), uptime: 10) == .sleep)
    #expect(PlaybackPolicy.boundary(position: 1, duration: nil, skipOutro: 0, ended: false, sleep: .until(uptime: 10), uptime: 9) == .continue)
}
@Test func loadedEntryHoldSourcesSettingsAndChapterArtwork() {
    #expect(PlaybackPolicy.holdLoaded(playing: true, finished: false, ended: false))
    #expect(PlaybackPolicy.holdLoaded(playing: false, finished: true, ended: false))
    #expect(!PlaybackPolicy.holdLoaded(playing: false, finished: true, ended: true))
    #expect(!PlaybackPolicy.holdLoaded(playing: false, finished: false, ended: false))
    let file = URL(fileURLWithPath: "/audio"), host = URL(string: "https://host/audio")!, proxy = URL(string: "https://server/proxy")!
    #expect(PlaybackPolicy.sources(stored: file, host: host, proxy: proxy) == [file])
    #expect(PlaybackPolicy.sources(stored: nil, host: host, proxy: proxy) == [host, proxy])
    #expect(PlaybackPolicy.sources(stored: nil, host: nil, proxy: proxy) == [proxy])
    #expect(PlaybackPolicy.sources(stored: nil, host: host, proxy: host) == [host])
    let settings = PlaybackSettings(speed: 1.5, skipIntro: 10, skipOutro: 5, volumeBoost: true)
    #expect(PlaybackPolicy.settings(settings, override: .init(speed: 2, skipOutro: 0)) == .init(speed: 2, skipIntro: 10, skipOutro: 0, volumeBoost: true))
    let chapters = [Chapter(start: 0, title: "One", artwork: nil, url: nil), Chapter(start: 60, title: "Two", artwork: .init(url: "chapter"), url: nil)]
    #expect(PlaybackPolicy.artwork(chapters, position: 70, episode: .init(url: "episode"), podcast: .init(url: "podcast"))?.url == "chapter")
    #expect(PlaybackPolicy.artwork(chapters, position: 5, episode: .init(url: "episode"), podcast: nil)?.url == "episode")
    #expect(PlaybackPolicy.chapterSleep(chapters, position: 5) == .chapterEnd(position: 60))
    #expect(PlaybackPolicy.chapterSleep(chapters, position: 70) == .episodeEnd)
}

@Test(arguments: try Fixtures.document("playback-sessions.json")["sessions"].array)
func sharedPlaybackSession(_ vector: JSON) throws {
    let initial = try Fixtures.document("playback-sessions.json")["initial"]
    var session = ListeningSession(playlistId: "default", episodeId: "e2", subscriptionId: "s",
        initialPosition: initial["position"].double, initialSpeed: initial["speed"].double, initialDuration: initial["duration"].double)
    var sleep: SleepTimer?
    var playing = false
    for step in vector["steps"].array {
        let event: ListeningSession.Event
        switch step["action"].string {
        case "play": event = .play; playing = true
        case "pause": event = .pause; playing = false
        case "position": event = .position(seconds: step["position"].double, duration: initial["duration"].double)
        case "seek": event = .seek(seconds: step["position"].double)
        case "speed": event = .speed(step["position"].double)
        case "hidden", "changeEntry": event = .flush
        case "cursor":
            #expect(PlaybackPolicy.holdLoaded(playing: playing, finished: session.finished, ended: false))
            continue
        case "sleep": sleep = .episodeEnd; continue
        case "ended":
            event = .ended
            let boundary = PlaybackPolicy.boundary(position: 100, duration: 100, skipOutro: 0, ended: true, sleep: sleep, uptime: 0)
            #expect(boundary == (vector["endAction"].string == "advance" ? .advance : .sleep))
        default: Issue.record("Unknown playback action"); return
        }
        let changes = session.accept(event, at: step["at"].int, offsetMinutes: 0)
        // The playback contract names the effect MarkPlayed. v14 records that effect as FinishEntry.
        let reports = try step["reports"].decode([String].self).map { $0 == "MarkPlayed" ? "FinishEntry" : $0 }
        #expect(try changes.map { try JSON.encoded($0)["_tag"].string } == reports)
        if session.finished && step["action"].string == "position" {
            #expect(PlaybackPolicy.holdLoaded(playing: playing, finished: true, ended: false))
            #expect(PlaybackPolicy.boundary(position: step["position"].double, duration: 100, skipOutro: 0, ended: false, sleep: sleep, uptime: 0) == .continue)
        }
    }
}

@Test(arguments: try Fixtures.document("playback-sessions.json")["sources"].array)
func sharedSourceOrder(_ vector: JSON) throws {
    func url(_ key: String) -> URL? { vector[key].nullableString.flatMap(URL.init(string:)) }
    #expect(try PlaybackPolicy.sources(stored: url("stored"), host: url("host"), proxy: url("proxy")).map(\.absoluteString) == vector["expected"].decode([String].self))
}

@Test(arguments: try Fixtures.document("artwork.json")["cases"].array)
func sharedArtworkResolution(_ vector: JSON) throws {
    let chapters = try Fixtures.document("artwork.json")["chapters"].decode([Chapter].self)
    let position = vector["position"].nullableDouble
    let resolved = PlaybackPolicy.artwork(position == nil ? [] : chapters, position: position ?? 0,
        episode: vector["episode"].nullableString.map(Artwork.init(url:)),
        podcast: vector["podcast"].nullableString.map(Artwork.init(url:)))
    #expect(resolved?.url == vector["expected"].nullableString)
}
