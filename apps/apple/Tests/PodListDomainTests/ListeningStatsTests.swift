import ProtocolTestSupport
import Foundation
import Testing
@testable import PodListDomain

@Test func statsDistinguishTimelinePositionsFromMeasuredPartialListening() throws {
    let now = ISO8601DateFormatter().date(from: "2026-11-11T12:00:00Z")!
    let at = Int64(now.timeIntervalSince1970 * 1000)
    var state = StateRules.apply(State.initial(), change: .addEntry(playlistId: defaultPlaylistId, episodeId: "episode", placement: .last), at: at)
    // The UI-tour fixture reports 12:34 without measured Listening amounts.
    state = StateRules.apply(state, change: .reportPosition(playlistId: defaultPlaylistId, episodeId: "episode", position: 754, listenedAt: at), at: at)
    #expect(!state.playlists[0].timeline.isEmpty)
    #expect(state.listeningLog == nil)
    #expect(ListeningStats(log: state.listeningLog ?? [:], played: [], now: now).isEmpty)
    // Even a fraction of a second of measured partial listening counts today.
    state = StateRules.apply(state, change: .recordListening(amounts: [.init(day: "2026-11-11", subscriptionId: "s", seconds: 0.5)]), at: at)
    let stats = ListeningStats(log: try #require(state.listeningLog), played: [], now: now, timeZone: TimeZone(secondsFromGMT: 0)!)
    #expect(!stats.isEmpty)
    #expect(stats.totals.map(\.seconds) == [0.5, 0.5, 0.5])
    #expect(stats.totals.allSatisfy { $0.finished == 0 })
    #expect(stats.days.last?.seconds == 0.5 && stats.streak == 1)
}

@Test func statsUsePermanentLogMondayWeeksAndOnlyPlaybackFinishedFacts() {
    let zone = TimeZone(secondsFromGMT: 0)!
    let now = ISO8601DateFormatter().date(from: "2026-11-11T12:00:00Z")!
    let log: ListeningLog = ["2026-11-08": ["a": 100], "2026-11-09": ["a": 60], "2026-11-10": ["b": 120], "2026-11-12": ["a": 50], "2026-10-31": ["a": 10]]
    let at = Int64(now.timeIntervalSince1970 * 1000)
    let stats = ListeningStats(log: log, played: [.init(at: at, source: .playback(playlistId: "p")), .init(at: at, source: .user), .init(at: at + 1000, source: .playback(playlistId: "p"))], now: now, timeZone: zone)
    #expect(stats.totals.map(\.seconds) == [180, 280, 340])
    #expect(stats.totals.map(\.finished) == [1, 1, 1])
    #expect(stats.streak == 3)
    #expect(stats.days.count == 30 && stats.days.last?.seconds == 0)
    #expect(stats.podcasts.first?.id == "a" && stats.podcasts.first?.seconds == 220)
    #expect(ListeningStats(log: [:], played: [], now: now, timeZone: zone).streak == 0)
}
@Test func statsCalendarFollowsViewingDeviceAndStreakMayEndToday() {
    let now = ISO8601DateFormatter().date(from: "2026-11-01T00:30:00Z")!
    let at = Int64(now.timeIntervalSince1970 * 1000)
    let stats = ListeningStats(log: ["2026-10-31": ["x": 10], "2026-10-30": ["x": 20]], played: [.init(at: at, source: .playback(playlistId: "p"))], now: now, timeZone: TimeZone(secondsFromGMT: -7 * 3600)!)
    #expect(stats.streak == 2)
    #expect(stats.totals[1].seconds == 30 && stats.totals[1].finished == 1)
    #expect(stats.days.last?.seconds == 10)
    #expect(ListeningStats(log: [:], played: [], now: now).totals.allSatisfy { $0.finished == 0 })
}

@Test(arguments: try Fixtures.document("listening-stats.json")["cases"].array)
func sharedListeningStats(_ vector: JSON) throws {
    let f = try Fixtures.document("listening-stats.json")
    let now = try #require(ISO8601DateFormatter().date(from: vector["localNow"].string + "Z"))
    let at = Int64(now.timeIntervalSince1970 * 1000)
    let ids = Set(f["episodes"].array.map { $0["id"].string })
    let rows = try f["facts"].array.map { row in
        let played = try Played(at: at + row["offsetMillis"].int, source: row["source"].decode())
        return (row["episodeId"].string, EpisodeState(episodeId: row["episodeId"].string, played: played, starred: false))
    }
    let played = ListeningStats.playedForStoredEpisodes(Dictionary(uniqueKeysWithValues: rows), ids: ids)
    let stats = try ListeningStats(log: f["log"].decode(), played: played, now: now, timeZone: TimeZone(secondsFromGMT: 0)!)
    let expected = vector["expected"]
    #expect(stats.totals.map(\.seconds) == expected["totals"].array.map { $0["seconds"].double })
    #expect(stats.totals.map(\.finished) == expected["totals"].array.map { Int($0["finished"].int) })
    #expect(stats.streak == Int(expected["streak"].int))
    #expect(stats.days.map(\.seconds) == expected["days"].array.map { $0["seconds"].double })
    #expect(stats.days.map { String(ISO8601DateFormatter().string(from: $0.date).prefix(10)) } == expected["days"].array.map { $0["day"].string })
    #expect(stats.podcasts.map(\.id) == expected["podcasts"].array.map { $0.array[0].string })
    #expect(stats.podcasts.map(\.seconds) == expected["podcasts"].array.map { $0.array[1].double })
}
