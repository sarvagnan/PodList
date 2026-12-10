import Foundation
import Testing
import PodListDomain
import struct PodListDomain.Operation
@testable import PodListData

private func milliseconds(_ duration: Duration) -> Double {
    let parts = duration.components
    return Double(parts.seconds) * 1_000.0 + Double(parts.attoseconds) / 1e15
}

private func buildRealisticRSSFeed(itemCount: Int) -> String {
    let dates = [
        "Mon, 09 Nov 2026 10:00:00 +0000",
        "Tue, 10 Nov 2026 14:30:00 GMT",
        "Wed, 11 Nov 2026 08:15:22 -0500",
        "Thu, 12 Nov 2026 18:00:00 -0800",
        "Fri, 13 Nov 2026 21:45:10 +0200",
        "2026-11-14T12:00:00Z",
        "2026-11-15T12:34:56.789Z",
        "Sat, 14 Nov 2026 06:05:00 PDT",
    ]
    var parts: [String] = []
    parts.reserveCapacity(itemCount + 2)
    parts.append("""
    <?xml version="1.0" encoding="UTF-8"?>
    <rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
    <channel>
    <title>Performance Benchmark Podcast</title>
    <link>https://example.test/podcast</link>
    <description>A realistic feed with thousands of episodes.</description>
    <itunes:author>PodList Bench</itunes:author>
    <itunes:image href="https://example.test/art.jpg"/>
    """)
    for i in 0..<itemCount {
        let date = dates[i % dates.count]
        let desc = i.isMultiple(of: 10)
            ? "Episode \(i) discusses Swift &amp; SQLite performance &mdash; deep dive into indexing."
            : "Episode \(i) discusses systems engineering, databases, audio playback, and clean architecture."
        parts.append("""
        <item>
        <guid>guid-\(i)</guid>
        <title>Episode \(i): Systems &amp; Performance Deep Dive</title>
        <description>\(desc)</description>
        <pubDate>\(date)</pubDate>
        <itunes:duration>01:02:03</itunes:duration>
        <link>https://example.test/episodes/\(i)</link>
        <enclosure url="https://example.test/audio/\(i).mp3" type="audio/mpeg" length="12345678"/>
        </item>
        """)
    }
    parts.append("</channel></rss>")
    return parts.joined(separator: "\n")
}

private func seedLargeDatabase(path: String, episodes: Int, played: Int) async throws -> Int64 {
    let db = try LocalDatabase(path: path)
    let feeds = 20
    var state = State.initial()
    state.playlists = (0..<6).map { index in
        let start = index * 100
        let entries = (start..<start + 100).map {
            Entry(episodeId: "ep-\($0)", position: $0 == 0 ? 120 : 0, positionAt: 1_700_000_000_000)
        }
        return Playlist(
            id: index == 0 ? defaultPlaylistId : "playlist-\(index)",
            name: index == 0 ? "Default" : "Playlist \(index)",
            isDefault: index == 0,
            clearOnPlayed: index.isMultiple(of: 2),
            entries: entries,
            cursor: index == 0 ? "ep-0" : nil,
            history: [],
            timeline: []
        )
    }
    state.views = [
        .init(id: "unplayed", name: "Unplayed", filter: .init(played: .unplayed), sort: .publishedDesc, limit: nil)
    ]
    let subsMap = Dictionary(uniqueKeysWithValues: (0..<feeds).map { ("feed-\($0)", 60.0) })
    state.listeningLog = Dictionary(uniqueKeysWithValues: (0..<365).map { day in
        let y = 2025 + day / 336
        let rem = day % 336
        let m = rem / 28 + 1
        let d = rem % 28 + 1
        return (String(format: "%04d-%02d-%02d", y, m, d), subsMap)
    })
    state.episodeStates.reserveCapacity(played)
    for i in 0..<played {
        let id = "ep-\(i)"
        let source: PlayedSource = i.isMultiple(of: 2) ? .user : .playback(playlistId: defaultPlaylistId)
        state.episodeStates[id] = EpisodeState(
            episodeId: id,
            played: Played(at: 1_700_000_000_000 + Int64(i), source: source),
            starred: i < 1_000
        )
    }
    try await db.saveState(state)
    let cursor: Int64 = 100
    try await db.saveConfirmed(state, cursor: cursor)
    try await db.execute("""
        WITH RECURSIVE ids(n) AS (SELECT 0 UNION ALL SELECT n + 1 FROM ids WHERE n + 1 < ?)
        INSERT INTO subscription (id, feed_url, title, title_folded, subscribed_at)
        SELECT 'feed-' || n, 'https://example.test/feed/' || n, 'Podcast ' || n, 'podcast ' || n, 0 FROM ids
        """, [.integer(Int64(feeds))])
    for start in stride(from: 0, to: episodes, by: 5_000) {
        let end = min(start + 5_000, episodes)
        try await db.execute("""
            WITH RECURSIVE ids(n) AS (SELECT ? UNION ALL SELECT n + 1 FROM ids WHERE n + 1 < ?)
            INSERT INTO episode (id, subscription_id, guid, title, title_folded, description, published, duration, audio_url)
            SELECT 'ep-' || n, 'feed-' || (n % ?), 'guid-' || n, 'Episode ' || n, 'episode ' || n,
                   '', n, 3600, 'https://example.test/audio/' || n FROM ids
            """, [.integer(Int64(start)), .integer(Int64(end)), .integer(Int64(feeds))])
    }
    try await db.truncateCheckpoint()
    return cursor
}

@Test func macPerformanceBenchmarks() async throws {
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent("podlist-perf-\(UUID())")
    try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: dir) }
    let dbPath = dir.appendingPathComponent("library.sqlite").path

    let episodes = 25_000
    let played = 25_000
    let baseCursor = try await seedLargeDatabase(path: dbPath, episodes: episodes, played: played)

    // Warm one reopen so one-time migrations (if any) are already recorded,
    // then measure steady-state app launch reopen latency.
    do {
        _ = try LocalDatabase(path: dbPath)
    }

    // (a) LocalDatabase.init reopen latency (average of 3 reopens)
    let initStart = ContinuousClock.now
    var reopened: LocalDatabase?
    for _ in 0..<3 {
        reopened = nil
        reopened = try LocalDatabase(path: dbPath)
    }
    let initAvgMs = milliseconds(initStart.duration(to: .now)) / 3.0
    let db = try #require(reopened)

    // (b1) 50x idle commitPull
    let idleStart = ContinuousClock.now
    for _ in 0..<50 {
        try await db.commitPull(PullPage(cursor: baseCursor, snapshot: nil, operations: []), sent: [])
    }
    let idlePullMs = milliseconds(idleStart.duration(to: .now))

    // (b2) 50x 1-op ReportPosition commitPull
    let rpStart = ContinuousClock.now
    for i in 1...50 {
        let op = Operation(
            id: "bench-rp-\(i)",
            deviceId: "other-device",
            sequence: Int64(i),
            recordedAt: 1_700_000_000_000 + Int64(i) * 15_000,
            change: .reportPosition(
                playlistId: defaultPlaylistId,
                episodeId: "ep-0",
                position: 120.0 + Double(i) * 15.0,
                listenedAt: 1_700_000_000_000 + Int64(i) * 15_000,
                listening: [ListeningAmount(day: "2026-12-10", subscriptionId: "feed-0", seconds: 15)]
            )
        )
        try await db.commitPull(PullPage(cursor: baseCursor + Int64(i), snapshot: nil, operations: [op]), sent: [])
    }
    let rpPullMs = milliseconds(rpStart.duration(to: .now))
    let latestPosition = try await db.loadState().playlists.first(where: { $0.id == defaultPlaylistId })?.entries.first?.position
    #expect(latestPosition == 120.0 + 50.0 * 15.0)

    // (c) LibrarySnapshot.episodeFacts() via readLibraryMetadata() on 25k played episodes
    let factsStart = ContinuousClock.now
    let snapshot = try await db.readLibraryMetadata()
    let factsMs = milliseconds(factsStart.duration(to: .now))
    #expect(snapshot.state.episodeStates.count == played)

    // (d) FeedParser.parse on 2,000-item RSS XML feed
    let xml = buildRealisticRSSFeed(itemCount: 2_000)
    let feedStart = ContinuousClock.now
    let parsed = try FeedParser.parse(xml)
    let feedMs = milliseconds(feedStart.duration(to: .now))
    #expect(parsed.episodes.count == 2_000)
    #expect(parsed.episodes.allSatisfy { $0.published > 0 })

    // (e) EpisodeSearchIndex.indexPendingEpisodes on 5,000 episodes
    let searchPath = dir.appendingPathComponent("search.sqlite").path
    let searchDB = try LocalDatabase(path: searchPath)
    try await searchDB.execute("""
        INSERT INTO subscription (id, feed_url, title, title_folded, subscribed_at)
        VALUES ('s0', 'https://example.test/s0', 'Podcast Zero', 'podcast zero', 0)
        """)
    let shortNote = "Exploring Swift concurrency, SQLite WAL checkpoints, and FTS5 trigram indexing in Café conversations."
    let longNote = String(repeating: "Detailed show notes discussing distributed sync protocols, audio chapters, and résumé highlights. ", count: 30)
    try await searchDB.execute("""
        WITH RECURSIVE ids(n) AS (SELECT 0 UNION ALL SELECT n + 1 FROM ids WHERE n + 1 < 5000)
        INSERT INTO episode (id, subscription_id, guid, title, title_folded, description, published, duration, audio_url)
        SELECT 'se-' || n, 's0', 'sg-' || n, 'Episode ' || n, 'episode ' || n, '', n, 1800, 'https://example.test/a/' || n FROM ids
        """)
    try await searchDB.execute("""
        WITH RECURSIVE ids(n) AS (SELECT 0 UNION ALL SELECT n + 1 FROM ids WHERE n + 1 < 5000)
        INSERT INTO episode_notes (episode_id, title_folded, description, description_folded, search_pending)
        SELECT 'se-' || n, '', CASE WHEN (n % 5) = 0 THEN ?1 ELSE ?2 END, '', 1 FROM ids
        """, [.text(longNote), .text(shortNote)])
    let searchStart = ContinuousClock.now
    var totalIndexed = 0
    while true {
        let count = try await searchDB.indexPendingEpisodes(limit: 256)
        if count == 0 { break }
        totalIndexed += count
    }
    let searchMs = milliseconds(searchStart.duration(to: .now))
    #expect(totalIndexed == 5_000)

    print(String(format: "[BENCH] (a) LocalDatabase.init reopen (25k played): %.2f ms", initAvgMs))
    print(String(format: "[BENCH] (b1) 50x idle commitPull (25k played): %.2f ms", idlePullMs))
    print(String(format: "[BENCH] (b2) 50x 1-op ReportPosition commitPull (25k played): %.2f ms", rpPullMs))
    print(String(format: "[BENCH] (c) LibrarySnapshot.readLibraryMetadata / episodeFacts (25k played): %.2f ms", factsMs))
    print(String(format: "[BENCH] (d) FeedParser.parse (2,000 items): %.2f ms", feedMs))
    print(String(format: "[BENCH] (e) EpisodeSearchIndex.indexPendingEpisodes (5,000 episodes): %.2f ms", searchMs))
}

@Test func idleCommitPullPerformsZeroWritesAndZeroRevisionBumps() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.ensureState()
    try await db.commitPull(PullPage(cursor: 5, snapshot: .initial(), operations: []), sent: [])
    let revBefore = await db.libraryRevision()
    let writesBefore = try #require(try await db.query("SELECT total_changes() AS count").first?["count"]?.int)
    for _ in 0..<10 {
        try await db.commitPull(PullPage(cursor: 5, snapshot: nil, operations: []), sent: [])
    }
    let revAfter = await db.libraryRevision()
    let writesAfter = try #require(try await db.query("SELECT total_changes() AS count").first?["count"]?.int)
    #expect(revAfter == revBefore)
    #expect(writesAfter == writesBefore)
}

@Test func fastPlayedCoderMatchesProtocolJSON() throws {
    let samples: [Played] = [
        Played(at: 0, source: .user),
        Played(at: 1_700_000_000_000, source: .user),
        Played(at: -42, source: .user),
        Played(at: 1_700_000_000_123, source: .playback(playlistId: defaultPlaylistId)),
        Played(at: 999, source: .playback(playlistId: "commute-list")),
        Played(at: 123, source: .playback(playlistId: #"quoted"and\slash"#)),
    ]
    for played in samples {
        let fast = try ProtocolJSON.encodePlayed(played)
        let canonical = try ProtocolJSON.encode(played)
        #expect(fast == canonical)
        #expect(try ProtocolJSON.decodePlayed(from: fast, playedAt: played.at) == played)
        #expect(try ProtocolJSON.decodePlayed(from: fast, playedAt: nil) == played)
    }
    // Unexpected shapes (reordered keys, whitespace) fall back to JSONDecoder cleanly.
    let reordered = #" { "source" : { "_tag" : "User" } , "at" : 42 } "#
    #expect(try ProtocolJSON.decodePlayed(from: reordered) == Played(at: 42, source: .user))
}
