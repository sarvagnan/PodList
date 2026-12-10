import Foundation
import Synchronization
import Testing
import PodListDomain
import struct PodListDomain.Operation
@testable import PodListData

@Test func coalescedOutboxEchoReconcilesRewindTimelineAcrossRestart() async throws {
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent("podlist-coalesce-\(UUID())")
    try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: dir) }
    let path = dir.appendingPathComponent("library.sqlite").path

    let baseTime: Int64 = 1_700_000_000_000
    var initial = State.initial()
    initial = StateRules.apply(initial, change: .addEntry(playlistId: defaultPlaylistId, episodeId: "ep-1", placement: .last), at: baseTime)
    initial = StateRules.apply(initial, change: .setCursor(playlistId: defaultPlaylistId, episodeId: "ep-1"), at: baseTime)

    let coalescedBatch: [Operation]
    do {
        let db = try LocalDatabase(path: path)
        try await db.commitPull(PullPage(cursor: 10, snapshot: initial, operations: []), sent: [])

        // Two ReportPosition ops 75s apart: local state records two distinct rewind points.
        try await db.record(
            .reportPosition(playlistId: defaultPlaylistId, episodeId: "ep-1", position: 100, listenedAt: baseTime + 10_000,
                            listening: [ListeningAmount(day: "2026-12-10", subscriptionId: "sub-1", seconds: 15)]),
            at: baseTime + 10_000,
            id: "rp-1"
        )
        try await db.record(
            .reportPosition(playlistId: defaultPlaylistId, episodeId: "ep-1", position: 175, listenedAt: baseTime + 85_000,
                            listening: [ListeningAmount(day: "2026-12-10", subscriptionId: "sub-1", seconds: 15)]),
            at: baseTime + 85_000,
            id: "rp-2"
        )

        let localBeforeCoalesce = try await db.loadState()
        let beforeTimeline = try #require(localBeforeCoalesce.playlists.first(where: { $0.id == defaultPlaylistId })).timeline
        #expect(beforeTimeline.count >= 2)

        // Coalesce collapses both into a single ReportPosition op, then simulate a failed pull & restart.
        coalescedBatch = try await db.coalesceOutbox()
        #expect(coalescedBatch.count == 1)
    }

    // Reopen after simulated restart: outbox is already coalesced, but marker persists.
    let reopened = try LocalDatabase(path: path)
    let resent = try await reopened.coalesceOutbox()
    #expect(resent == coalescedBatch)

    // Server echoes the coalesced single operation back.
    try await reopened.commitPull(PullPage(cursor: 11, snapshot: nil, operations: resent), sent: resent)

    let confirmed = try #require(try await reopened.confirmedState())
    let local = try await reopened.loadState()
    #expect(local == confirmed)
    let confirmedTimeline = try #require(confirmed.playlists.first(where: { $0.id == defaultPlaylistId })).timeline
    let localTimeline = try #require(local.playlists.first(where: { $0.id == defaultPlaylistId })).timeline
    #expect(localTimeline == confirmedTimeline)
}

@Test func downgradeAndReupgradeWithUncompactedConfirmedDeltaPreservesAllChanges() async throws {
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent("podlist-downgrade-\(UUID())")
    try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: dir) }
    let path = dir.appendingPathComponent("library.sqlite").path

    let op1 = Operation(id: "op-1", deviceId: "other", sequence: 1, recordedAt: 100, change: .setStar(episodeId: "ep-1", starred: true))
    let op2 = Operation(id: "op-2", deviceId: "other", sequence: 2, recordedAt: 200, change: .setStar(episodeId: "ep-2", starred: true))
    let op3 = Operation(id: "op-3", deviceId: "other", sequence: 3, recordedAt: 300, change: .setStar(episodeId: "ep-3", starred: true))

    do {
        let db = try LocalDatabase(path: path)
        // Compact baseline at cursor 10.
        try await db.commitPull(PullPage(cursor: 10, snapshot: .initial(), operations: []), sent: [])
        #expect(try await db.getMeta("userCursor") == "10")
        #expect(try await db.userCursor() == 10)

        // Incremental remote pulls store ops in confirmedDelta and advance userCursorDelta,
        // while keeping userCursor at the compacted cursor (10) for older clients.
        try await db.commitPull(PullPage(cursor: 11, snapshot: nil, operations: [op1]), sent: [])
        try await db.commitPull(PullPage(cursor: 12, snapshot: nil, operations: [op2]), sent: [])

        #expect(try await db.getMeta("userCursor") == "10")
        #expect(try await db.getMeta("userCursorDelta") == "12")
        #expect(try await db.userCursor() == 12)
        #expect(try await db.confirmedState()?.episodeStates["ep-1"]?.starred == true)
        #expect(try await db.confirmedState()?.episodeStates["ep-2"]?.starred == true)
    }

    // Simulate downgrade: an older client reads userCursor (= 10), pulls since=10, receives op1, op2, op3
    // up to cursor 13, writes confirmedState and userCursor=13, leaving confirmedDelta/userCursorDelta intact.
    do {
        let legacySQL = try SQLite(path: path)
        let legacyCursor = try legacySQL.query("SELECT value FROM sync_meta WHERE key = 'userCursor'").first?["value"]?.string
        #expect(legacyCursor == "10")
        let baseRaw = try #require(legacySQL.query("SELECT value FROM sync_meta WHERE key = 'confirmedState'").first?["value"]?.string)
        let base = try ProtocolJSON.decode(State.self, from: baseRaw)
        let legacyReplayed = StateRules.replay(base, operations: [op1, op2, op3]).state
        try legacySQL.transaction {
            try legacySQL.execute("UPDATE sync_meta SET value = ? WHERE key = 'confirmedState'", [.text(try ProtocolJSON.encodeCompact(legacyReplayed))])
            try legacySQL.execute("UPDATE sync_meta SET value = '13' WHERE key = 'userCursor'")
        }
    }

    // Re-upgrade to new client: stale confirmedDelta/userCursorDelta must be cleared, cursor is 13,
    // and confirmedState reflects op1, op2, op3 without losing or duplicating changes.
    let upgraded = try LocalDatabase(path: path)
    #expect(try await upgraded.userCursor() == 13)
    #expect(try await upgraded.getMeta("confirmedDelta") == nil)
    #expect(try await upgraded.getMeta("userCursorDelta") == nil)
    let confirmed = try #require(try await upgraded.confirmedState())
    #expect(confirmed.episodeStates["ep-1"]?.starred == true)
    #expect(confirmed.episodeStates["ep-2"]?.starred == true)
    #expect(confirmed.episodeStates["ep-3"]?.starred == true)

    // Idle pull reconciles local tables cleanly after the external legacy writer updated confirmedState.
    try await upgraded.commitPull(PullPage(cursor: 13, snapshot: nil, operations: []), sent: [])
    #expect(try await upgraded.loadState().episodeStates["ep-3"]?.starred == true)
}

@Test func canonicalEquivalentNFCAndNFDEpisodeIDsDoNotTrap() async throws {
    let nfc = "caf\u{00E9}"
    let nfd = "cafe\u{0301}"
    #expect(nfc == nfd)
    #expect(Array(nfc.utf8) != Array(nfd.utf8))

    // Direct rowsToState with duplicate canonical keys from SQLite must not trap.
    let db = try LocalDatabase(path: ":memory:")
    try await db.ensureState()
    try await db.execute(
        "INSERT INTO episode_state (episode_id, played_at, played_source, starred) VALUES (?, NULL, NULL, 1), (?, NULL, NULL, 0)",
        [.text(nfc), .text(nfd)]
    )
    let loaded = try await db.loadState()
    #expect(loaded.episodeStates[nfc] != nil)

    // Remote commitPull with canonically equivalent NFC and NFD episode IDs must reconcile cleanly.
    try await db.commitPull(PullPage(cursor: 1, snapshot: .initial(), operations: []), sent: [])
    let opNFC = Operation(id: "op-nfc", deviceId: "other", sequence: 1, recordedAt: 10, change: .setStar(episodeId: nfc, starred: true))
    let opNFD = Operation(id: "op-nfd", deviceId: "other", sequence: 2, recordedAt: 20, change: .setStar(episodeId: nfd, starred: false))
    try await db.commitPull(PullPage(cursor: 2, snapshot: nil, operations: [opNFC]), sent: [])
    #expect(try await db.loadState().episodeStates[nfc]?.starred == true)
    try await db.commitPull(PullPage(cursor: 3, snapshot: nil, operations: [opNFD]), sent: [])
    #expect(try await db.loadState().episodeStates[nfc]?.starred != true)
    #expect(try await db.loadState() == (try await db.confirmedState()))
}

@Test func idleCommitPullReconcilesUnsyncedTablesAfterSaveConfirmedAndReopen() async throws {
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent("podlist-idle-sync-\(UUID())")
    try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: dir) }
    let path = dir.appendingPathComponent("library.sqlite").path

    let confirmed = StateRules.apply(.initial(), change: .setStar(episodeId: "ep-remote", starred: true), at: 100)
    do {
        let db = try LocalDatabase(path: path)
        try await db.saveState(.initial())
        try await db.saveConfirmed(confirmed, cursor: 5)
        // Local tables do not yet have ep-remote starred.
        #expect(try await db.loadState().episodeStates["ep-remote"]?.starred != true)
    }

    // Reopen and perform an idle pull at cursor 5: must NOT take the idle shortcut!
    let reopened = try LocalDatabase(path: path)
    try await reopened.commitPull(PullPage(cursor: 5, snapshot: nil, operations: []), sent: [])
    #expect(try await reopened.loadState().episodeStates["ep-remote"]?.starred == true)
}

@Test func launchRepairScansNewLocalOperationRowsInsertedByOlderWriter() async throws {
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent("podlist-launch-repair-\(UUID())")
    try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: dir) }
    let path = dir.appendingPathComponent("standalone.sqlite").path

    do {
        let db = try LocalDatabase(path: path, standalone: true)
        try await db.ensureState()
        #expect(try await db.getMeta("launchRepairVersion") == "1")
    }

    // Simulate an older writer inserting an invalid download-rule local_operation row (keepAtMost = 0).
    let badOp = """
    {"id":"legacy-bad-rule","deviceId":"dev","sequence":1,"recordedAt":100,"change":{"_tag":"SetDownloadRule","rule":{"subscriptionId":"s1","deviceId":"dev","mode":"allNew","keepAtMost":0,"since":100}}}
    """
    do {
        let sql = try SQLite(path: path)
        try sql.execute("INSERT INTO local_operation (id, operation) VALUES ('legacy-bad-rule', ?)", [.text(badOp)])
    }

    // Reopening must scan rows with seq > launchRepairMaxLocalSeq and repair keepAtMost=0 -> nil.
    let reopened = try LocalDatabase(path: path, standalone: true)
    let raw = try #require(try await reopened.query("SELECT operation FROM local_operation WHERE id = 'legacy-bad-rule'").first?["operation"]?.string)
    let decoded = try ProtocolJSON.decode(Operation.self, from: raw)
    guard case let .setDownloadRule(rule) = decoded.change else {
        Issue.record("Expected setDownloadRule operation")
        return
    }
    #expect(rule.keepAtMost == nil)
}

@Test func externalWriteInvalidatesSyncCacheInsideCommitPullLock() async throws {
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent("podlist-dataversion-\(UUID())")
    try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: dir) }
    let path = dir.appendingPathComponent("library.sqlite").path

    let db = try LocalDatabase(path: path)
    try await db.commitPull(PullPage(cursor: 1, snapshot: .initial(), operations: []), sent: [])
    #expect(try await db.confirmedState()?.episodeStates.isEmpty == true)

    // External connection updates confirmedState & userCursor directly.
    let updated = StateRules.apply(.initial(), change: .setStar(episodeId: "ext-ep", starred: true), at: 50)
    let ext = try SQLite(path: path)
    try ext.transaction {
        try ext.execute("UPDATE sync_meta SET value = ? WHERE key = 'confirmedState'", [.text(try ProtocolJSON.encodeCompact(updated))])
        try ext.execute("UPDATE sync_meta SET value = '2' WHERE key = 'userCursor'")
    }

    // commitPull must detect PRAGMA data_version change inside its write transaction and reconcile.
    try await db.commitPull(PullPage(cursor: 2, snapshot: nil, operations: []), sent: [])
    #expect(try await db.confirmedState()?.episodeStates["ext-ep"]?.starred == true)
    #expect(try await db.loadState().episodeStates["ext-ep"]?.starred == true)
}

private actor MultiFeedPublisher: PublisherReader {
    var xmlByHost: [String: String]
    init(_ xmlByHost: [String: String]) { self.xmlByHost = xmlByHost }
    func setXML(_ xml: String, for host: String) { xmlByHost[host] = xml }
    func read(_ url: URL) async throws -> Data { Data((xmlByHost[url.host ?? ""] ?? "").utf8) }
    func readFeed(_ url: URL, etag: String?, lastModified: String?) async throws -> PublisherResponse {
        PublisherResponse(data: Data((xmlByHost[url.host ?? ""] ?? "").utf8))
    }
}

@Test func commitFeedPollFailureDoesNotCancelOtherDueFeeds() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.ensureState()
    let feedA = "<rss><channel><title>Feed A</title><item><guid>a1</guid><title>A1</title><enclosure url='https://a.example/1.mp3'/></item></channel></rss>"
    let feedB = "<rss><channel><title>Feed B</title><item><guid>b1</guid><title>B1</title><enclosure url='https://b.example/1.mp3'/></item></channel></rss>"
    let publisher = MultiFeedPublisher(["a.example": feedA, "b.example": feedB])
    let clock = Mutex<Int64>(1_000)
    let library = PodcastLibrary(database: db, publisher: publisher, now: { clock.withLock { $0 } })
    let subA = try await library.subscribe("https://a.example/rss")
    let subB = try await library.subscribe("https://b.example/rss")

    // Feed A publishes a new episode on poll, and a trigger aborts its episode INSERT during commitFeedPoll.
    await publisher.setXML(
        "<rss><channel><title>Feed A Updated</title><item><guid>a1</guid><title>A1</title><enclosure url='https://a.example/1.mp3'/></item><item><guid>a2</guid><title>A2</title><enclosure url='https://a.example/2.mp3'/></item></channel></rss>",
        for: "a.example"
    )
    try await db.execute("""
        CREATE TEMP TRIGGER fail_feed_a BEFORE INSERT ON episode
        WHEN new.subscription_id = '\(subA.id)'
        BEGIN SELECT RAISE(ABORT, 'simulated feed A commit failure'); END
        """)

    clock.withLock { $0 += FeedPolling.minimumInterval }
    let summary = try await library.refreshAllFeeds()
    #expect(summary.failed == 1)
    #expect(summary.updated == 1)
    #expect(try await db.feedPollState(subA.id).failures == 1)
    #expect(try await db.feedPollState(subB.id).failures == 0)
}

@Test func episodeSearchIndexRespectsByteBudget() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.execute("""
        INSERT INTO subscription (id, feed_url, title, title_folded, subscribed_at)
        VALUES ('s0', 'https://example.test/s0', 'Podcast', 'podcast', 0)
        """)
    let bigDesc = String(repeating: "a", count: 40_000)
    for i in 0..<10 {
        try await db.execute("""
            INSERT INTO episode (id, subscription_id, guid, title, title_folded, description, published, duration, audio_url)
            VALUES (?, 's0', ?, ?, ?, '', ?, 1800, 'https://example.test/a.mp3')
            """, [.text("ep-\(i)"), .text("g-\(i)"), .text("Ep \(i)"), .text("ep \(i)"), .integer(Int64(i))])
        try await db.execute("""
            INSERT INTO episode_notes (episode_id, title_folded, description, description_folded, search_pending)
            VALUES (?, '', ?, '', 1)
            """, [.text("ep-\(i)"), .text(bigDesc)])
    }
    // 100 KB byte budget with 40 KB descriptions should stop after 3 episodes instead of indexing all 10 at once.
    let firstBatch = try await db.indexPendingEpisodes(limit: 32, maxBytes: 100_000)
    #expect(firstBatch == 3)
    var total = firstBatch
    while true {
        let count = try await db.indexPendingEpisodes(limit: 32, maxBytes: 100_000)
        if count == 0 { break }
        total += count
    }
    #expect(total == 10)
}

@Test func isoFractionalTimestampsTruncateExactMillisecondsWithoutRoundingIntoNextSecond() throws {
    func parseDate(_ date: String) throws -> Int64 {
        let xml = "<rss><channel><title>T</title><item><guid>g</guid><pubDate>\(date)</pubDate><enclosure url='https://example.test/a.mp3'/></item></channel></rss>"
        return try #require(FeedParser.parse(xml).episodes.first?.published)
    }

    // 2026-01-01T00:00:00Z = 1_767_225_600 s
    let base2026: Int64 = 1_767_225_600_000
    #expect(try parseDate("2026-01-01T00:00:00.999999999Z") == base2026 + 999)
    #expect(try parseDate("2026-01-01T00:00:00.5Z") == base2026 + 500)
    #expect(try parseDate("2026-01-01T00:00:00.05Z") == base2026 + 50)
    #expect(try parseDate("2026-01-01T00:00:00.005Z") == base2026 + 5)
    #expect(try parseDate("2026-01-01T00:00:00.0009Z") == base2026)

    // Pre-epoch floor truncation: 1969-12-31T23:59:59Z is -1000 ms.
    #expect(try parseDate("1969-12-31T23:59:59.500Z") == -500)
    #expect(try parseDate("1969-12-31T23:59:59.1239Z") == -877)
    #expect(try parseDate("1969-12-31T23:59:59.999999999Z") == -1)
}
