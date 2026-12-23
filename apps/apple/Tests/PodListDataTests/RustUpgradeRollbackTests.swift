import Foundation
import PodListCore
import PodListDomain
import struct PodListDomain.Operation
import Synchronization
import Testing
@testable import PodListData

/// Lends populated Libraries to the real CoreLibrary and takes them back: after edits, a sync, a
/// failure at every step, and when the two sides disagree.
@Suite("Rolling a Library back from Rust to Swift")
struct RustUpgradeRollbackTests {
    typealias Profile = RustUpgradeProfile
    typealias Handoff = RustUpgradeHandoff
    private struct Interrupted: Error {}

    private static let evening = "evening"
    private static let longNotes = String(repeating: "Nové poznámky o čaji. ", count: 400) + "Tamarind"

    private static func populated(standalone: Bool) async throws -> Profile {
        let profile = try Profile(standalone: standalone)
        try await profile.populate()
        try relaunch(profile)
        return profile
    }

    /// Swift notes how far it has checked `local_operation` when it opens a Library. Comparisons start after that.
    private static func relaunch(_ profile: Profile) throws { _ = try profile.openSwift() }

    /// Handing the copy back to Rust writes `nativeProfile` again, on another row.
    private static func lentContents(_ profile: Profile) throws -> RustUpgradeContents {
        var contents = try profile.lentContents()
        contents.tables["sync_meta"] = contents.tables["sync_meta"]?.map { $0.filter { $0.key != "rowid" } }
            .sorted { $0["key"]!.string! < $1["key"]!.string! }
        return contents
    }

    private static func sequences(_ contents: RustUpgradeContents) -> [String: Int64] {
        Dictionary(uniqueKeysWithValues: (contents.tables["sqlite_sequence"] ?? []).compactMap { row in
            row["seq"]?.int.flatMap { $0 > 0 ? (row["name"]!.string!, $0) : nil }
        })
    }

    /// Everything but the bytes of downloads.json, whose key order varies.
    private static func contents(_ profile: Profile) throws -> RustUpgradeContents {
        var contents = try profile.contents().unfenced
        contents.files["downloads.json"] = nil
        return contents
    }

    private static func notes(_ contents: RustUpgradeContents) -> [String: Row] {
        Dictionary(uniqueKeysWithValues: (contents.tables["episode_notes"] ?? []).map { ($0["episode_id"]!.string!, $0) })
    }

    private static func rustState(_ profile: Profile) throws -> State {
        try profile.withLent { try ProtocolJSON.decode(State.self, from: $0.loadStateJson()) }
    }

    /// Edits that don't need a server.
    private static func edit(_ profile: Profile) throws {
        let device = try #require(try profile.lentContents().meta("deviceId"))
        let changes: [Change] = [
            .setStar(episodeId: "episode-10", starred: true),
            .reportPosition(playlistId: Profile.morning, episodeId: Profile.sharedEpisode, position: 512.5, listenedAt: 900,
                            listening: [.init(day: "2025-10-10", subscriptionId: "sub-a", seconds: 42)]),
            .createPlaylist(playlistId: evening, name: "Večer", clearOnPlayed: false),
            .addEntry(playlistId: evening, episodeId: "episode-5", placement: .last),
            .markUnplayed(episodeId: "episode-8"),
        ]
        try profile.withLent { rust in
            for change in changes { _ = try RustUpgradeTests.record(change, with: rust, device: device, standalone: profile.standalone) }
        }
    }

    // MARK: Changes come back

    @Test("Taking back an unedited Library leaves Swift's rows, packed notes and search index as they were", arguments: [false, true])
    func unchanged(standalone: Bool) async throws {
        let profile = try await Self.populated(standalone: standalone)
        let before = try profile.contents()
        let (confirmed, cursor) = try await { let db = try profile.openSwift(); return try await (db.confirmedState(), db.userCursor()) }()
        try profile.handoff.lend()
        try profile.withLent { _ in }
        try await profile.handoff.takeBack()

        let after = try profile.contents()
        #expect(Set(after.changed(from: before)).isSubset(of: ["sync_meta", "library_revision", "sqlite_sequence"]))
        // SQLite may add a zero for a table it inserted nothing into.
        #expect(Self.sequences(after) == Self.sequences(before))
        #expect(after.integrity == ["ok"] && after.foreignKeyProblems == 0)
        #expect(Self.notes(after).values.contains { if case .blob = $0["description_folded"] { true } else { false } })
        let db = try profile.openSwift()
        // The confirmed delta is folded in, so the same State and cursor are now stored without one.
        #expect(try await db.confirmedState() == confirmed)
        #expect(try await db.userCursor() == cursor)
        #expect(after.meta("confirmedDelta") == nil && (standalone || before.meta("confirmedDelta") != nil))
        #expect(try FileManager.default.contentsOfDirectory(atPath: profile.directory.path).filter { $0.contains(".rust") } == [])
    }

    @Test("A paired Library keeps Rust's edits, sync and Downloads, and Swift syncs on from there")
    func pairedChanges() async throws {
        let profile = try await Self.populated(standalone: false)
        let before = try profile.contents()
        let pending = try await profile.openSwift().outbox()
        try profile.handoff.lend()
        try Self.edit(profile)

        // The server sends new notes for one Episode, a new title for another, and a new Podcast.
        var renotes = Profile.episodes[2], retitled = Profile.episodes[4], added = Profile.episodes[0]
        renotes.description = Self.longNotes
        retitled.title = "Díl o mandarince"
        (added.id, added.guid, added.subscriptionId) = ("episode-new", "guid-new", "sub-c")
        added.description = "Marmalade on a new Podcast"
        let podcast = Subscription(id: "sub-c", feedUrl: "https://c.example/feed", title: "Třetí", author: nil, description: nil, artwork: nil,
                                   subscribedAt: 30, unsubscribedAt: nil, playedThreshold: nil, playbackSettings: .init())
        let server = try RustUpgradeServer(
            library: LibraryPage(cursor: 920, subscriptions: [podcast], episodes: [renotes, retitled, added], more: false),
            remote: [Operation(id: "remote-late", deviceId: "other-device", sequence: 6, recordedAt: 950,
                               change: .setStar(episodeId: "episode-11", starred: true))])
        let device = try #require(before.meta("deviceId"))
        try Data(repeating: 9, count: 32).write(to: AudioFiles(directory: profile.audio).target("episode-6"))
        try profile.withLent { rust in
            _ = try rust.syncServerAs(origin: server.origin, deviceName: "Test", deviceKind: "desktop",
                                      userAgent: "PodList Test", allowInsecureLocalhost: true)
            // Made after the sync, so it is still queued when Swift takes over.
            _ = try RustUpgradeTests.record(.setStar(episodeId: "episode-12", starred: true), with: rust, device: device)
            try rust.recordDownload(episodeId: "episode-6", manual: true, bytes: 32, savedAt: 1)
            try rust.recordDownload(episodeId: "episode-10", manual: true, bytes: 64, savedAt: 1)
            // No file: the failed Download must stay failed.
            try rust.recordDownload(episodeId: "episode-7", manual: true, bytes: 64, savedAt: 1)
            try rust.deleteDownload(episodeId: "episode-1")
        }
        let state = try Self.rustState(profile)
        try await profile.handoff.takeBack()

        let after = try profile.contents()
        #expect(after.integrity == ["ok"] && after.foreignKeyProblems == 0)
        // Only the changed Episodes wait for the index. The rest keep their rows, packed notes included.
        let (old, new) = (Self.notes(before), Self.notes(after))
        let changed: Set = ["episode-2", "episode-4", "episode-new"]
        #expect(Set(new.keys) == Set(old.keys).union(["episode-new"]))
        for (id, row) in new where !changed.contains(id) { #expect(row == old[id]) }
        #expect(changed.allSatisfy { new[$0]?["search_pending"] == .integer(1) })
        #expect(after.tables["feed_state"] == before.tables["feed_state"])
        #expect(after.tables["episode"]?.allSatisfy { $0["description"] == .text("") && $0["description_folded"] == .text("") } == true)

        let db = try profile.openSwift()
        #expect(try await db.loadState() == state)
        #expect(state.episodeStates["episode-11"]?.starred == true && state.playlists.contains { $0.id == Self.evening })
        #expect(try await db.userCursor() == server.cursor)
        #expect(try await db.catalogueProgress().cursor == 920)
        #expect(try await db.readEpisode(id: "episode-2")?.description == Self.longNotes)
        for indexed in [false, true] {
            if indexed { while try await db.indexPendingEpisodes(limit: 256) > 0 {} }
            for (text, ids) in [("tamarind", ["episode-2"]), ("quasarberry", ["episode-3"]), ("mandarince", ["episode-4"]), ("třetí marmalade", ["episode-new"])] {
                #expect(try await RustUpgradeTests.swiftIDs(db, .init(text: text)) == ids, "\(text), indexed \(indexed)")
            }
        }
        let packed = try await db.query("SELECT typeof(description_folded) AS type FROM episode_notes WHERE episode_id = 'episode-2'")
        #expect(packed.first?["type"] == .text("blob"))

        let manifest = try DownloadManifest(profile.audio)
        #expect(manifest.statuses["episode-1"] == nil && manifest.statuses["episode-10"]?.manual == true)
        #expect(manifest.statuses["episode-6"] == DownloadStatus(phase: .stored, manual: true, received: 32, total: 32))
        #expect(manifest.statuses["episode-7"] == DownloadStatus(phase: .failed, manual: true, error: "timed out"))
        #expect(manifest.statuses["episode-9"]?.phase == .transferring && manifest.sources["episode-9"]?.count == 1)
        #expect(manifest.legacySince == ["sub-a": 80])
        #expect(try await profile.downloads().stored("episode-6") != nil)

        // Swift carries on: one more edit, then a sync that sends only what Rust hadn't.
        let sentByRust = server.pushed
        #expect(Array(sentByRust.prefix(pending.count)) == pending)
        try await db.record(.setStar(episodeId: "episode-13", starred: true), at: 960)
        let queued = try await db.outbox(), expected = try await db.loadState(), requests = server.paths.count
        try await SyncClient(db: db, transport: HttpTransport(address: server.api.address)).sync()
        #expect(server.paths.dropFirst(requests).contains("/api/library/changes?since=920"))
        #expect(Array(server.pushed.dropFirst(sentByRust.count)) == queued)
        #expect(server.pushed.map(\.sequence) == Array(0..<Int64(server.pushed.count)))
        #expect(try await db.loadState() == expected)
        #expect(try await db.outbox().isEmpty)
        #expect(try await db.userCursor() == server.cursor)
    }

    @Test("A standalone Library keeps Rust's edits and feeds, and can then be brought over to a server")
    func standaloneChanges() async throws {
        let profile = try await Self.populated(standalone: true)
        let before = try profile.contents()
        try profile.handoff.lend()
        try Self.edit(profile)
        let device = try #require(before.meta("deviceId"))
        let server = try RustUpgradeServer(library: LibraryPage(cursor: 1, subscriptions: [], episodes: [], more: false), remote: [], feeds: [
            "/feed": ("\"new\"", """
                <rss version="2.0"><channel><title>Místní</title><item><title>První</title><guid>local-1</guid>
                <pubDate>Mon, 06 Oct 2025 10:00:00 GMT</pubDate><description>Notes about persimmon</description>
                <enclosure url="https://cdn.example/local.mp3" length="1" type="audio/mpeg"/></item></channel></rss>
                """)
        ])
        try profile.withLent { rust in
            for change: Change in [
                .setSubscriptionOverrides(subscriptionId: "sub-a", playbackSettings: .init(speed: 1.8), playedThreshold: 12),
                .markSubscriptionPlayed(subscriptionId: "sub-b"),
            ] { _ = try RustUpgradeTests.record(change, with: rust, device: device, standalone: true) }
            _ = try rust.subscribeStandaloneFeedJson(feedUrl: server.origin + "/feed")
        }
        // As Rust records a check that succeeds. The feed itself isn't reachable from a test.
        try SQLite(path: profile.handoff.copy).execute("UPDATE feed_poll SET checked_at = 990, failures = 0, etag = '\"later\"' WHERE subscription_id = 'sub-a'")
        let state = try Self.rustState(profile)
        try await profile.handoff.takeBack()

        let db = try profile.openSwift()
        #expect(try await db.loadState() == state)
        #expect(try await db.feedPollState("sub-a") == FeedPollState(etag: "\"later\"", lastModified: "Mon", checkedAt: 990, failures: 0, lastError: nil))
        #expect(try await db.readSubscription(id: "sub-a")?.playbackSettings.speed == 1.8)
        #expect(try await RustUpgradeTests.swiftIDs(db, .init(text: "persimmon")).count == 1)
        let local = try #require(try await db.readSubscription(feedURL: server.origin + "/feed"))
        #expect(try await db.feedPollState(local.id).etag == "\"new\"")

        // One sequence for each request, and the same one for the Episodes that a Podcast marked.
        try await db.record(.setStar(episodeId: "episode-14", starred: true), at: 960)
        let log = try await db.query("SELECT operation FROM local_operation ORDER BY seq").map { try ProtocolJSON.decode(Operation.self, from: $0["operation"]!.string!) }
        #expect(Array(log.prefix(13).map(\.id)) == before.tables["local_operation"]?.compactMap { $0["id"]?.string })
        var sequences: [Int64] = []
        for operation in log where sequences.last != operation.sequence { sequences.append(operation.sequence) }
        #expect(sequences == Array(0..<Int64(sequences.count)))
        #expect(log.count(where: { if case .markPlayed = $0.change { $0.id.contains(":episode-") } else { false } }) == 4)

        // Bring-over replays that log into a paired Library that already has the same Podcasts.
        let paired = try LocalDatabase(path: ":memory:")
        try await paired.ensureState()
        try await paired.setMeta("serverProtocolVersion", String(SyncProtocol.version))
        try await paired.upsertLibrary(subscriptions: db.readSubscriptions(), episodes: db.episodeRecords(where: "1").map(\.episode), cursor: 1, catalogueComplete: true)
        let downloads = try await profile.downloads().bringOverDownloads()
        #expect(downloads.map(\.episodeID) == ["episode-1", "episode-10"])
        try await paired.beginBringOver(from: db, downloads: downloads)
        let snapshot = try await paired.savedBringOverSnapshot()
        #expect(snapshot.operations == log)
        _ = try await paired.queueBringOver(snapshot, ids: paired.bringOverIDs(snapshot))
        let (source, copy) = try await (db.loadState(), paired.loadState())
        #expect(copy.playlists == source.playlists && copy.episodeStates == source.episodeStates)
        #expect(copy.views == source.views && copy.listeningLog == source.listeningLog)
    }

    @Test("A Library can be lent again, and neither step repeats itself", arguments: [false, true])
    func again(standalone: Bool) async throws {
        let profile = try await Self.populated(standalone: standalone)
        for _ in 0..<2 {
            try profile.handoff.lend()
            try Self.edit(profile)
            let lent = try Self.lentContents(profile)
            try profile.handoff.lend()
            #expect(try Self.lentContents(profile).changed(from: lent) == [])
            let state = try Self.rustState(profile)
            try await profile.handoff.takeBack()
            #expect(try await profile.openSwift().loadState() == state)
            let returned = try profile.contents()
            try await profile.handoff.takeBack()
            #expect(try profile.contents() == returned)
        }
        let queue = try #require(try profile.contents().tables[standalone ? "local_operation" : "outbox"])
        let sequences = try queue.map { try ProtocolJSON.decode(Operation.self, from: $0["operation"]!.string!).sequence }
        #expect(sequences == Array(0..<Int64(sequences.count)))
    }

    // MARK: Interruptions

    @Test("Lending that fails or crashes leaves Swift's Library alone, and can be repeated", arguments: Handoff.LendStep.allCases)
    func interruptedLoan(at step: Handoff.LendStep) async throws {
        let profile = try await Self.populated(standalone: false)
        let before = try profile.contents(), state = try await profile.openSwift().loadState()
        var crashed: Profile?
        var handoff = profile.handoff
        // Few enough for several groups, so that some have their notes and others don't.
        handoff.rowsAtOnce = 5
        handoff.pagesAtOnce = 3
        #expect(throws: Interrupted.self) {
            try handoff.lend { reached, storage in
                // With almost no cache, unfinished work reaches the disk as it would in a large Library.
                if reached == .guarded {
                    try storage.execute("PRAGMA cache_size = 4")
                }
                guard reached == step else { return }
                crashed = try profile.crashCopy()
                throw Interrupted()
            }
        }
        #expect(!Handoff.exists(profile.handoff.unfinished))
        // Only a copy that got its name survives a failure. It is whole, and Swift doesn't open meanwhile.
        #expect(Handoff.exists(profile.handoff.copy) == (step == .published))
        if step != .published { #expect(try profile.contents() == before) }

        let crash = try #require(crashed)
        #expect(Handoff.exists(crash.handoff.unfinished) == ![.fenced, .published].contains(step))
        #expect(Handoff.exists(crash.handoff.unfinished + "-journal") == ![.fenced, .guarded, .committed, .published].contains(step))
        // Half a conversion never passes for a Library. A whole one does, even before it gets its name.
        let opened = Handoff.exists(crash.handoff.unfinished)
            && (try? CoreLibrary.open(dbPath: crash.handoff.unfinished, secrets: RustUpgradeSecrets())) != nil
        #expect(opened == (step == .committed))
        #expect(throws: LibraryLent.self) { try crash.openSwift() }

        // The app was started again without a trial.
        let settled = try crash.crashCopy()
        try await settled.handoff.settle()
        #expect(try await settled.openSwift().loadState() == state)
        #expect(!Handoff.exists(settled.handoff.copy) && !Handoff.exists(settled.handoff.unfinished))
        if step != .published { #expect(try settled.contents() == before) }

        for profile in [profile, crash] {
            #expect(try profile.contents().unfenced == before.unfenced)
            try profile.handoff.lend()
            #expect(try Self.rustState(profile) == state)
        }
    }

    @Test("A full disk stops the conversion and leaves nothing behind")
    func fullDisk() async throws {
        let profile = try await Self.populated(standalone: true)
        let before = try profile.contents()
        let error = #expect(throws: DatabaseFailure.self) {
            try profile.handoff.lend { step, storage in
                if step == .guarded { try storage.execute("PRAGMA max_page_count = \(storage.number("PRAGMA page_count") + 2)") }
            }
        }
        #expect(error?.description.contains("full") == true)
        #expect(try profile.contents() == before && !Handoff.exists(profile.handoff.unfinished))
        try profile.handoff.lend()
    }

    @Test("Taking back that fails or crashes loses no edit on either side", arguments: Handoff.ReturnStep.allCases, [false, true])
    func interruptedReturn(at step: Handoff.ReturnStep, standalone: Bool) async throws {
        let lent = try await Self.populated(standalone: standalone)
        try lent.handoff.lend()
        try Self.edit(lent)
        try lent.withLent { try $0.deleteDownload(episodeId: "episode-1") }
        let (before, state) = try (Self.contents(lent), Self.rustState(lent))
        let whole = try lent.crashCopy()
        try await whole.handoff.takeBack()
        try Self.relaunch(whole)
        let expected = try Self.contents(whole)

        let crashed = Mutex<Profile?>(nil)
        await #expect(throws: Interrupted.self) {
            try await lent.handoff.takeBack { reached in
                guard reached == step else { return }
                let copy = try lent.crashCopy()
                crashed.withLock { $0 = copy }
                throw Interrupted()
            }
        }
        let crash = try #require(crashed.withLock { $0 })
        let committed = [.committed, .downloads, .released].contains(step)
        for profile in [lent, crash] {
            #expect(Handoff.exists(profile.handoff.copy))
            #expect(try Self.contents(profile).tables["local_operation"] == (committed ? expected : before).tables["local_operation"])
            if !committed { #expect(try Self.contents(profile).changed(from: before) == []) }
        }
        // Swift stays out until its Downloads are back too.
        for profile in [lent, crash] { #expect(((try? profile.openSwift()) != nil) == (step == .released)) }
        // A refused return hands the copy back to Rust. A crash leaves it with neither until one side goes on.
        #expect((try? Self.rustState(lent)) == (committed ? nil : state))
        #expect((try? Self.rustState(crash)) == nil)
        if !committed {
            let resumed = try crash.crashCopy()
            try resumed.handoff.lend()
            #expect(try Self.rustState(resumed) == state)
        }
        for (profile, takeBack) in [(lent, false), (crash, true)] {
            if takeBack { try await profile.handoff.takeBack() } else { try await profile.handoff.settle() }
            try Self.relaunch(profile)
            #expect(try Self.contents(profile).changed(from: expected) == [])
            #expect(try DownloadManifest(profile.audio) == DownloadManifest(whole.audio))
            #expect(!Handoff.exists(profile.handoff.copy))
            #expect(try await profile.openSwift().loadState() == state)
        }
    }

    // MARK: Refusals

    @Test("An edit by a CoreLibrary that is still open is refused once Swift takes the Library back")
    func lateWrite() async throws {
        let profile = try await Self.populated(standalone: false)
        try profile.handoff.lend()
        let device = try #require(try profile.lentContents().meta("deviceId"))
        let rust = try CoreLibrary.open(dbPath: profile.handoff.copy, secrets: RustUpgradeSecrets())
        _ = try RustUpgradeTests.record(.setStar(episodeId: "episode-10", starred: true), with: rust, device: device)
        try await profile.handoff.takeBack { step in
            guard step == .frozen else { return }
            let error = #expect(throws: CoreFfiError.self) {
                try RustUpgradeTests.record(.setStar(episodeId: "episode-11", starred: true), with: rust, device: device)
            }
            #expect(error.map { "\($0)".contains("changed hands") } == true)
            #expect(throws: CoreFfiError.self) { try rust.recordDownload(episodeId: "episode-11", manual: true, bytes: 1, savedAt: 1) }
        }
        let state = try await profile.openSwift().loadState()
        #expect(state.episodeStates["episode-10"]?.starred == true && state.episodeStates["episode-11"] == nil)
    }

    @Test("Lending waits for Swift to close the Library and finish a bring-over")
    func unsettled() async throws {
        let profile = try await Self.populated(standalone: false)
        do {
            let db = try profile.openSwift()
            #expect(throws: DatabaseFailure.self) { try profile.handoff.lend() }
            try await db.saveBringOver(BringOverJob())
        }
        #expect(throws: Handoff.Refused.self) { try profile.handoff.lend() }
        #expect(!Handoff.exists(profile.handoff.copy) && !Handoff.exists(profile.handoff.unfinished))
    }

    @Test("A return is refused, and both Libraries kept, when either side isn't what was lent", arguments: [
        ("missing 1 episode rows", false, "DELETE FROM episode WHERE id = 'episode-20'"),
        ("moved backwards", false, "UPDATE sync_meta SET value = '1' WHERE key = 'nextSequence'"),
        ("moved backwards", false, "UPDATE sync_meta SET value = '900' WHERE key = 'libraryCursor'"),
        ("isn't a number", false, "UPDATE sync_meta SET value = 'x' WHERE key = 'userCursor'"),
        ("another Device", false, "UPDATE sync_meta SET value = 'other' WHERE key = 'deviceId'"),
        ("already uses sequence", false, "UPDATE outbox SET operation = json_set(operation, '$.sequence', 99) WHERE seq = (SELECT max(seq) FROM outbox)"),
        ("missing or repeated", true, "DELETE FROM local_operation WHERE seq = 15"),
        ("by Rust is missing", true, "DELETE FROM local_operation WHERE seq = (SELECT max(seq) FROM local_operation)"),
        ("Older standalone edits changed", true, "DELETE FROM local_operation WHERE seq = 2"),
        ("as a paired one", true, "INSERT INTO sync_meta VALUES ('registered', 'true')"),
    ])
    func refusedReturn(_ reason: String, standalone: Bool, damage: String) async throws {
        let profile = try await Self.populated(standalone: standalone)
        try profile.handoff.lend()
        try Self.edit(profile)
        try SQLite(path: profile.handoff.copy).execute(damage)
        let (swift, rust) = try (profile.contents(), Self.lentContents(profile))
        let error = await #expect(throws: Handoff.Refused.self) { try await profile.handoff.takeBack() }
        #expect(error?.description.contains(reason) == true, "\(String(describing: error))")
        #expect(try profile.contents() == swift)
        #expect(try Self.lentContents(profile).changed(from: rust) == [])
    }
}
