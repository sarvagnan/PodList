import Foundation
import PodListCore
import PodListDomain
import struct PodListDomain.Operation
import ProtocolTestSupport
import Synchronization
import Testing
@testable import PodListData

/// What the screens use, on a Library that Rust has. Most tests run the same steps on a second copy of
/// the profile that stays with Swift, and expect the same answers. All of them are synthetic.
@Suite("The screens on a Library in the shared engine")
struct SharedLibraryScreensTests {
    typealias Profile = RustUpgradeProfile

    private final class Secrets: CoreSecretsStore {
        func read(account: String) throws -> String? { nil }
        func write(account: String, secret: String) throws {}
        func delete(account: String) throws {}
    }

    private struct Pair {
        let profile: Profile, other: Profile
        let shared: LocalDatabase, swift: LocalDatabase
        var both: [LocalDatabase] { [shared, swift] }
    }

    private static func open(_ profile: Profile) async throws -> LocalDatabase {
        try await LocalDatabase.openShared(profile.handoff, secrets: Secrets())
    }

    private static func pair(standalone: Bool = false) async throws -> Pair {
        let profile = try Profile(standalone: standalone)
        try await profile.populate()
        let other = try profile.crashCopy()
        return try await Pair(profile: profile, other: other, shared: open(profile), swift: LocalDatabase(path: other.path, standalone: standalone))
    }

    /// Every list a screen can show, as titles in order with the facts of each row.
    private static func reading(_ db: LocalDatabase) async throws -> [String] {
        let now = Profile.now, store = db.episodeStore
        func view(_ filter: ViewFilter, _ sort: ViewSort = .publishedDesc, limit: Int64? = nil) -> EpisodeListQuery {
            .view(View(id: "v", name: "v", filter: filter, sort: sort, limit: limit), now: now)
        }
        let lists: [(String, EpisodeListQuery)] = [
            ("all", view(.init())), ("oldest", view(.init(), .publishedAsc)), ("short", view(.init(), .durationAsc, limit: 5)),
            ("starred", view(.init(starred: true))), ("played", view(.init(played: .played))),
            ("unplayed", view(.init(played: .unplayed))), ("progress", view(.init(played: .inProgress))),
            ("loose", view(.init(notInAnyPlaylist: true))), ("text", view(.init(text: "marmalade"))),
            ("within", .view(View(id: "v", name: "v", filter: .init(played: .unplayed), sort: .publishedDesc, limit: 20), now: now, search: "strasse")),
            ("search", .search("quasarberry")), ("accent", .search("caj dil")), ("dense", .search("notes")), ("none", .search("zzzz")),
            ("playlist", .playlist(Profile.morning)), ("found", .playlist(Profile.morning, search: "notes 6")),
            ("default", .playlist(defaultPlaylistId)), ("history", .history(Profile.morning)),
            ("podcast", .podcast("sub-a")), ("in podcast", .podcast("sub-a", search: "hlubine")),
        ]
        var result: [String] = []
        for (name, list) in lists {
            let first = try await store.firstScreen(list, size: 50, generation: 0).value
            let order = try await store.order(list, generation: 0).value
            let count = try await store.count(list, generation: 0).value
            let rows = try await store.summaries(list, rowIDs: order, generation: 0).value
            #expect(rows.map(\.id) == first.map(\.id), "\(name)")
            result.append("\(name) \(count) " + rows.map { "\($0.id)/\($0.title)/\($0.podcast)/\($0.played)/\($0.starred)/\($0.inProgress)/\($0.entryPosition ?? -1)/\($0.hasChapters)" }.joined(separator: ","))
        }
        let snapshot = try await db.readLibraryMetadata()
        result += snapshot.subscriptions.map { "\($0)" } + ["\(snapshot.isReady)", "\(snapshot.podcastLinks.sorted { $0.key < $1.key })"]
        for id in ["episode-2", Profile.packedNotesEpisode] { result.append("\(try await store.detail(id).value as Any)") }
        return result
    }

    private static func recorded(_ db: LocalDatabase) async throws -> [Operation] {
        if await !db.standalone { return try await db.outbox() }
        return try await db.query("SELECT operation FROM local_operation ORDER BY seq")
            .map { try ProtocolJSON.decode(Operation.self, from: $0["operation"]!.string!) }
    }

    /// What each Operation does. Only the ids that a client makes up differ between the two.
    private static func steps(_ db: LocalDatabase) async throws -> [String] {
        try await recorded(db).map { "\($0.sequence) \($0.recordedAt) \($0.change)" }
    }

    // MARK: Reading

    @Test("Every list, count and search answers as before, before and after Rust has indexed the Library", arguments: [false, true])
    func browsing(standalone: Bool) async throws {
        let pair = try await Self.pair(standalone: standalone)
        let expected = try await Self.reading(pair.swift)
        #expect(try await Self.reading(pair.shared) == expected)
        #expect(try await pair.shared.loadState() == pair.swift.loadState())
        #expect(try pair.shared.shared!.library.core.searchIndexProgress().waiting == UInt64(Profile.episodes.count))
        let revision = await pair.shared.libraryRevision()
        try await pair.shared.indexSharedSearch()
        #expect(try pair.shared.shared!.library.core.searchIndexProgress().waiting == 0)
        #expect(try await Self.reading(pair.shared) == expected)
        // Indexing changes nothing that a screen shows, so none of them reads again.
        guard case let .changes(_, changes) = await pair.shared.libraryChanges(since: revision) else { Issue.record("The journal was reset"); return }
        #expect(changes.isEmpty)
    }

    @Test("The queries that avoid a slow view still contain what is replaced, and use an index")
    func plans() async throws {
        let pair = try await Self.pair()
        let now = Profile.now
        let queries = [ViewQuery.compile(filter: .init(played: .played), sort: .publishedDesc, limit: nil, now: now, mode: .ids),
                       ViewQuery.compile(filter: .init(played: .inProgress), sort: .publishedDesc, limit: nil, now: now, mode: .ids)]
            + Array(repeating: ViewQuery.searchPredicate("marmalade"), count: 3)
        #expect(queries.count == SharedLibraryTables.translations.count)
        for (query, translation) in zip(queries, SharedLibraryTables.translations) { #expect(query.sql.contains(translation.0)) }
        let playlist = ViewQuery.playlistIDs(Profile.morning, search: nil)
        let plan = try await pair.shared.query("EXPLAIN QUERY PLAN " + playlist.sql, playlist.params).compactMap { $0["detail"]?.string }
        #expect(plan.contains { $0.contains("SEARCH x USING") } && !plan.contains { $0.hasPrefix("SCAN") }, "\(plan)")
        let search = ViewQuery.compile(filter: .init(text: "marmalade"), sort: .publishedDesc, limit: nil, now: now, mode: .ids)
        let steps = try await pair.shared.query("EXPLAIN QUERY PLAN " + search.sql, search.params).compactMap { $0["detail"]?.string }
        #expect(!steps.contains { $0 == "SCAN e" || $0 == "SCAN episode" }, "\(steps)")
        #expect(!steps.contains { $0.hasPrefix("SEARCH e") && $0.contains("(id=?)") }, "Finds an Episode by its id for each candidate: \(steps)")
    }

    // MARK: Editing

    @Test("Edits, Undo and Redo give the same State, history, names and Entries as Swift", arguments: [false, true])
    func editing(standalone: Bool) async throws {
        let pair = try await Self.pair(standalone: standalone)
        let steps: [[Change]] = [
            [.setStar(episodeId: "episode-14", starred: true), .setStar(episodeId: "episode-5", starred: false)],
            [.markPlayed(episodeId: Profile.sharedEpisode, source: .user)],
            [.markUnplayed(episodeId: "episode-8")],
            [.addEntry(playlistId: Profile.morning, episodeId: "episode-13", placement: .next)],
            [.moveEntry(playlistId: Profile.morning, episodeId: "episode-13", after: "episode-6")],
            [.createPlaylist(playlistId: "new", name: "New", clearOnPlayed: false), .addEntry(playlistId: "new", episodeId: "episode-9", placement: .last)],
            [.renamePlaylist(playlistId: Profile.morning, name: "Morning")],
            [.deleteView(viewId: "view")],
            [.setSubscriptionOverrides(subscriptionId: "sub-a", playbackSettings: .init(speed: 2), playedThreshold: 45)],
            [.deletePlaylist(playlistId: Profile.morning)],
        ]
        for (index, changes) in steps.enumerated() {
            let at = Int64(1_000 + index * 10), context = Comment(rawValue: "\(changes)")
            let before = try await pair.shared.loadState()
            var inverses: [[Change]] = []
            for db in pair.both { inverses.append(try await db.reversibleEdit(at: at) { _ in changes }) }
            #expect(inverses[0] == inverses[1], context)
            #expect(try await pair.shared.loadState() == pair.swift.loadState(), context)
            #expect(try await pair.shared.loadState() != before || changes[0].isOverride, context)
            #expect(try await Self.reading(pair.shared) == Self.reading(pair.swift), context)
            var redo: [LocalDatabase.ReversedEdit] = []
            for db in pair.both { redo.append(try await db.reverseEdit(inverses[0], at: at + 3)) }
            #expect(redo[0].inverse == redo[1].inverse && redo[0].restoredPlaylistNames == redo[1].restoredPlaylistNames, context)
            #expect("\(redo[0].restoredEntries)" == "\(redo[1].restoredEntries)", context)
            #expect(try await pair.shared.loadState() == pair.swift.loadState(), context)
            for db in pair.both { _ = try await db.reverseEdit(redo[0].inverse, at: at + 6) }
            #expect(try await pair.shared.loadState() == pair.swift.loadState(), context)
        }
        #expect(try await Self.steps(pair.shared) == Self.steps(pair.swift))
        try await pair.shared.handBack()
        let returned = try pair.profile.openSwift()
        #expect(try await returned.loadState() == pair.swift.loadState())
        #expect(try await Self.steps(returned) == Self.steps(pair.swift))
    }

    @Test("Undoing a deleted Playlist whose name is taken restores it under a free one, and says which", arguments: [false, true])
    func restoredNames(standalone: Bool) async throws {
        let pair = try await Self.pair(standalone: standalone)
        var results: [LocalDatabase.ReversedEdit] = []
        for db in pair.both {
            let undo = try await db.reversibleEdit(at: 1_000) { _ in [.deletePlaylist(playlistId: Profile.morning)] }
            _ = try await db.record(.createPlaylist(playlistId: "taken", name: "Ráno", clearOnPlayed: false), at: 1_010)
            results.append(try await db.reverseEdit(undo, at: 1_020))
        }
        #expect(results[0].restoredPlaylistNames == ["Ráno 2"] && results[1].restoredPlaylistNames == ["Ráno 2"])
        #expect(!results[0].restoredEntries.isEmpty && "\(results[0].restoredEntries)" == "\(results[1].restoredEntries)")
        #expect(results[0].inverse == results[1].inverse)
        #expect(try await pair.shared.loadState() == pair.swift.loadState())
        #expect(try await Self.steps(pair.shared) == Self.steps(pair.swift))
    }

    @Test("An edit that the server is too old for says so in the type that the Playlist screen retries on")
    func oldServer() async throws {
        let pair = try await Self.pair()
        let change = Change.purgePlaylist(playlistId: Profile.morning), minimum = try SyncProtocol.minimumVersion(change)
        for db in pair.both {
            _ = try await db.record(.deletePlaylist(playlistId: Profile.morning), at: 1_000)
            let before = try await (db.loadState(), Self.steps(db))
            try await db.setMeta("serverProtocolVersion", String(SyncProtocol.legacyVersion))
            await #expect(throws: ServerVersionRequired(minimum: minimum)) { try await db.record(change, at: 1_010) }
            #expect(try await db.loadState() == before.0)
            #expect(try await Self.steps(db) == before.1)
            // As after `checkServerVersion`.
            try await db.setMeta("serverProtocolVersion", String(SyncProtocol.version))
            _ = try await db.record(change, at: 1_010)
        }
        #expect(try await pair.shared.loadState() == pair.swift.loadState())
    }

    @Test("A step that fails partway records nothing", arguments: [false, true])
    func failedSteps(standalone: Bool) async throws {
        let pair = try await Self.pair(standalone: standalone)
        let before = try await (pair.shared.loadState(), Self.steps(pair.shared), pair.shared.libraryRevision())
        await #expect(throws: DatabaseFailure.self) {
            try await pair.shared.reversibleEdit(at: 1_000) { _ in
                [.setStar(episodeId: "episode-14", starred: true), .createPlaylist(playlistId: "bad", name: "Default", clearOnPlayed: false)]
            }
        }
        // Rust refuses this one.
        await #expect(throws: DatabaseFailure.self) {
            try await pair.shared.recordAll([.setStar(episodeId: "episode-14", starred: true), .setStar(episodeId: "episode-15", starred: true)],
                                            at: 1_000, ids: ["same", "same"])
        }
        #expect(try await pair.shared.loadState() == before.0)
        #expect(try await Self.steps(pair.shared) == before.1)
        #expect(await pair.shared.libraryRevision() == before.2)
    }

    @Test("Playback reports land in the Playlist, and an open list keeps its rows and hears only what changed")
    func playback() async throws {
        let pair = try await Self.pair()
        let list = EpisodeListQuery.playlist(Profile.morning)
        let rows = try await pair.shared.episodeStore.order(list, generation: 0)
        let revision = await pair.shared.libraryRevision()
        for tick in 0..<5 {
            for db in pair.both {
                try await db.recordPlaybackReport([.reportPosition(playlistId: Profile.morning, episodeId: Profile.sharedEpisode, position: 480 + Double(tick), listenedAt: 2_000 + Int64(tick),
                    listening: [.init(day: "2025-10-09", subscriptionId: "sub-a", seconds: 15)])], at: 2_000 + Int64(tick), isPlaying: true)
            }
        }
        #expect(try await pair.shared.loadState() == pair.swift.loadState())
        let after = try await pair.shared.episodeStore.order(list, generation: 0)
        #expect(after.value == rows.value && after.episodeListRevision == rows.episodeListRevision)
        guard case let .changes(_, changes) = await pair.shared.libraryChanges(since: revision) else { Issue.record("The journal was reset"); return }
        #expect(changes.count == 5 && !changes.contains { $0.catalogueNeedsReload || $0.affectsEpisodeRows || $0.spotlightChanged })
        guard case .patch = try await pair.shared.readLibraryUpdate(since: revision).value else { Issue.record("The whole Library was read again"); return }
        _ = try await pair.shared.record(.removeEntry(playlistId: Profile.morning, episodeId: Profile.sharedEpisode), at: 2_100)
        let left = try await pair.shared.episodeStore.order(list, generation: 0)
        #expect(left.value == Array(rows.value.dropFirst()) && left.episodeListRevision > rows.episodeListRevision)
    }

    // MARK: Ownership

    @Test("A write that skips Rust is refused, whatever it is, and Swift's own file stays as it was")
    func guarded() async throws {
        let profile = try Profile()
        try await profile.populate()
        let db = try await Self.open(profile)
        let swift = try profile.contents(), state = try await db.loadState(), steps = try await Self.steps(db)
        for sql in ["UPDATE episode SET title = 'x' WHERE id = 'episode-1'", "UPDATE episode SET chapters = '[]'", "DELETE FROM episode",
                    "INSERT INTO outbox (id, operation) VALUES ('x', '{}')", "INSERT INTO local_operation (id, operation) VALUES ('x', '{}')", "DELETE FROM outbox",
                    "UPDATE sync_meta SET value = '0' WHERE key = 'nextSequence'", "DELETE FROM sync_meta WHERE key = 'nativeProfile'",
                    "UPDATE sync_meta SET key = 'spotlightX' WHERE key = 'userCursor'",
                    "INSERT INTO sync_meta VALUES ('bringOver', '{}')", "UPDATE playlist SET doc = '{}'", "DELETE FROM setting",
                    "DELETE FROM entry_index", "DELETE FROM feed_state", "DELETE FROM feed_poll", "UPDATE subscription SET title = 'x'"] {
            await #expect(throws: DatabaseFailure.self, "\(sql)") { try await db.execute(sql) }
        }
        await #expect(throws: DatabaseFailure.self) { try await db.saveState(.initial()) }
        await #expect(throws: DatabaseFailure.self) { try await db.upsertLibrary(subscriptions: Profile.subscriptions.map { var sub = $0; sub.title = "x"; return sub }, episodes: []) }
        #expect(try await db.loadState() == state)
        #expect(try await Self.steps(db) == steps)
        #expect(try profile.contents() == swift)
        #expect(throws: LibraryLent.self) { try profile.openSwift() }
    }

    @Test("Handing back stops the index and refuses every later write through the old handle")
    func handingBack() async throws {
        let profile = try Profile()
        try await profile.populate()
        let db = try await Self.open(profile)
        _ = try await db.record(.setStar(episodeId: "episode-14", starred: true), at: 1_000)
        let started = AsyncStream<Void>.makeStream(), session = try #require(db.shared)
        // Something that ends only when it is told to, as an index or a sync does.
        let work = Task {
            try await session.run { _, token in
                started.continuation.yield()
                while !token.isCancelled() { usleep(1_000) }
                usleep(20_000)
                // The return must not have begun.
                return SharedLibraryHandoff.exists(profile.handoff.copy)
            }
        }
        for await _ in started.stream { break }
        try await db.handBack()
        #expect(try await work.value)
        await #expect(throws: SharedLibraryClosed.self) { try await db.record(.setStar(episodeId: "episode-15", starred: true), at: 1_010) }
        await #expect(throws: SharedLibraryClosed.self) { try await db.indexSharedSearch() }
        #expect(!SharedLibraryHandoff.exists(profile.handoff.copy))
        let returned = try profile.openSwift()
        #expect(try await returned.loadState().episodeStates["episode-14"]?.starred == true)
        #expect(try await returned.loadState().episodeStates["episode-15"]?.starred != true)
        #expect(try await returned.query("SELECT name FROM sqlite_master WHERE name GLOB 'shared_*'").isEmpty)
    }

    @Test("A handle from before a return can't write to the next loan's copy")
    func staleHandle() async throws {
        let profile = try Profile()
        try await profile.populate()
        let old = try await Self.open(profile)
        try await old.handBack()
        let new = try await Self.open(profile)
        #expect(new !== old)
        await #expect(throws: (any Error).self) { try await old.record(.setStar(episodeId: "episode-15", starred: true), at: 1_010) }
        try? await old.setMeta("serverProtocolVersion", "3")
        #expect(try await new.getMeta("serverProtocolVersion") == String(SyncProtocol.version))
        #expect(try await new.loadState().episodeStates["episode-15"]?.starred != true)
    }

    @Test("Cancelling the index keeps what it did, and the next open finishes it")
    func interruptedIndex() async throws {
        let profile = try Profile()
        try await profile.populate()
        do {
            let db = try await Self.open(profile)
            let task = Task { try await db.indexSharedSearch() }
            task.cancel()
            await #expect(throws: CancellationError.self) { try await task.value }
        }
        let db = try await Self.open(profile)
        try await db.indexSharedSearch()
        #expect(try db.shared!.library.core.searchIndexProgress().waiting == 0)
    }

    @Test("The process can end at any time while the screens use Rust's file, and nothing recorded is lost", arguments: [false, true])
    func interruptedTrial(sharingAgain: Bool) async throws {
        let profile = try Profile()
        try await profile.populate()
        let db = try await Self.open(profile)
        _ = try await db.record(.setStar(episodeId: "episode-14", starred: true), at: 1_000)
        try await db.saveChapters([Chapter(start: 1, title: "One", artwork: nil, url: nil)], episodeID: "episode-4", fetchedAt: 5, chaptersURL: nil, audioURL: "https://cdn.example/4.mp3")
        let state = try await db.loadState()
        let crashed = try profile.crashCopy()
        // Its own files name each other, so this is the same Library after a crash.
        let next = sharingAgain ? try await Self.open(crashed) : try await LocalDatabase.open(crashed.handoff, sharing: false, secrets: Secrets())
        #expect(next.isShared == sharingAgain)
        #expect(try await next.loadState() == state)
        #expect(try await next.readEpisode(id: "episode-4")?.chapters.map(\.title) == ["One"])
        #expect(try await Self.steps(next) == Self.steps(db))
        #expect(SharedLibraryHandoff.exists(crashed.handoff.copy) == sharingAgain)
    }

    @Test("A Library that can't be shared opens as before, with everything in it", arguments: [false, true])
    func declined(standalone: Bool) async throws {
        let profile = try Profile(standalone: standalone)
        try await profile.populate()
        let plain = try profile.crashCopy(), reasons = Mutex<[String]>([])
        var handoff = profile.handoff
        handoff.freeSpace = { _ in 0 }
        let db = try await LocalDatabase.open(handoff, sharing: true, secrets: Secrets()) { error in reasons.withLock { $0.append("\(error)") } }
        #expect(!db.isShared && reasons.withLock { $0 }.count == 1)
        #expect(!SharedLibraryHandoff.exists(handoff.copy))
        _ = try plain.openSwift()
        // Each open starts a new revision, and the attempt opened it more than once.
        #expect(try profile.contents().changed(from: plain.contents()) == ["library_revision"])
        _ = try await db.record(.setStar(episodeId: "episode-14", starred: true), at: 1_000)
    }

    // MARK: Changes from elsewhere

    @Test("A sync brings State, Podcasts and Episodes to open screens, and sends what was queued once")
    func syncing() async throws {
        let pair = try await Self.pair()
        var new = Profile.episodes[0]
        new = Episode(id: "episode-new", subscriptionId: "sub-a", guid: "guid-new", title: "Brand new", description: "Fresh marmalade", published: Profile.now + 1,
                      duration: 60, audioUrl: "https://cdn.example/new.mp3", artwork: nil, chapters: [], audioUpdatedAt: nil, websiteUrl: new.websiteUrl)
        var podcast = Profile.subscriptions[0]
        podcast.title = "Tea renamed"
        let page = LibraryPage(cursor: 920, subscriptions: [podcast], episodes: [new], more: false)
        let remote = Operation(id: "remote-late", deviceId: "other-device", sequence: 6, recordedAt: 950, change: .setStar(episodeId: "episode-11", starred: true))
        for db in pair.both { _ = try await db.record(.setStar(episodeId: "episode-14", starred: true), at: 900, id: "queued-star") }
        let pages = Mutex(0), revision = await pair.shared.libraryRevision()
        let updates = await pair.shared.subscribeToLibraryChanges()
        var servers: [RustUpgradeServer] = []
        for db in pair.both {
            let server = try RustUpgradeServer(library: page, remote: [remote])
            let client = SyncClient(db: db, transport: HttpTransport(address: server.api.address), onLibraryPage: { if db.isShared { pages.withLock { $0 += 1 } } })
            for _ in 0..<2 { try await client.sync() }
            servers.append(server)
        }
        #expect(servers[0].pushed == servers[1].pushed && !servers[0].pushed.isEmpty)
        #expect(pages.withLock { $0 } > 0)
        #expect(try await pair.shared.loadState() == pair.swift.loadState())
        #expect(try await Self.reading(pair.shared) == Self.reading(pair.swift))
        #expect(try await pair.shared.outbox().isEmpty)
        for await _ in updates.updates { break }
        guard case let .changes(through, changes) = await pair.shared.libraryChanges(since: revision) else { Issue.record("The journal was reset"); return }
        let row = try await pair.shared.episodeStore.identities(ids: ["episode-new"], generation: 0).value[0].rowID
        #expect(Set(changes.flatMap(\.insertedEpisodes)) == [row] && changes.contains { $0.catalogueNeedsReload })
        #expect(through == changes.last?.revision)
        try await pair.shared.handBack()
        #expect(try await pair.profile.openSwift().loadState() == pair.swift.loadState())
    }

    @Test("A server that can't be reached, refuses this Device or is too new fails as before, and keeps the queue")
    func syncFailures() async throws {
        let profile = try Profile()
        try await profile.populate()
        let db = try await Self.open(profile)
        let queued = try await Self.steps(db)
        let closed = try { try RustUpgradeServer(library: LibraryPage(cursor: 920, subscriptions: [], episodes: [], more: false), remote: []).api.address }()
        await #expect { try await SyncClient(db: db, transport: HttpTransport(address: closed)).sync() } throws: { SyncClient.isTransientNetworkFailure($0) }
        let unpaired = try LoopbackAPI { _ in (401, ["X-PodList-Pairing": "required"], Data()) }
        await #expect { try await SyncClient(db: db, transport: HttpTransport(address: unpaired.address)).sync() } throws: { ($0 as? HttpFailure)?.status == 401 }
        let newer = try LoopbackAPI { _ in (426, ["Content-Type": "application/json"], Data(#"{"_tag":"UpdateRequired","minimumProtocolVersion":99}"#.utf8)) }
        await #expect { try await SyncClient(db: db, transport: HttpTransport(address: newer.address)).sync() } throws: {
            ($0 as? SyncCompatibilityFailure)?._tag == "UpdateRequired"
        }
        let older = try LoopbackAPI { request in
            let json = ["Content-Type": "application/json"]
            guard !request.head.contains("/api/health") else { return (200, json, Data(#"{"status":"ok","protocolVersion":12,"release":null}"#.utf8)) }
            return (422, json, Data(#"{"_tag":"UnsupportedOperation","serverProtocolVersion":7}"#.utf8))
        }
        await #expect(throws: SyncCompatibilityFailure("UnsupportedOperation", serverProtocolVersion: 7)) {
            try await SyncClient(db: db, transport: HttpTransport(address: older.address)).sync()
        }
        #expect(try await Self.steps(db) == queued)
        _ = try await db.record(.setStar(episodeId: "episode-14", starred: true), at: 900)
    }

    @Test("What Rust refuses for a version arrives in the types that the screens act on")
    func versionErrors() {
        func failure(_ error: CoreFfiError) -> (any Error)? {
            do { try SharedLibrary.failures { throw error }; return nil } catch { return error }
        }
        #expect(failure(.ServerTooOld(minimumVersion: 9, serverVersion: 7, detail: "")) as? ServerVersionRequired == .init(minimum: 9))
        // Nobody said which version it needs, so there is none to ask the server for.
        #expect(failure(.ServerTooOld(minimumVersion: nil, serverVersion: 7, detail: "")) as? SyncCompatibilityFailure == .init("UnsupportedOperation", serverProtocolVersion: 7))
        #expect(failure(.UpdateRequired(minimumVersion: 13, detail: "")) as? SyncCompatibilityFailure == .init("UpdateRequired", minimumProtocolVersion: 13))
        #expect((failure(.Message(detail: "x")) as? DatabaseFailure)?.description == "x")
    }

    @Test("Handing back in the middle of a sync stops it, and the next sync sends the queue")
    func handingBackDuringSync() async throws {
        let profile = try Profile()
        try await profile.populate()
        let db = try await Self.open(profile)
        let queued = try await Self.steps(db), session = try #require(db.shared)
        let asked = AsyncStream<Void>.makeStream()
        // Answers only once the hand-back has begun, however long that takes on a busy computer.
        let slow = try LoopbackAPI { _ in
            asked.continuation.yield()
            for _ in 0..<30_000 where !session.isClosed { usleep(1_000) }
            usleep(100_000)
            return (503, [:], Data())
        }
        let sync = Task { try await SyncClient(db: db, transport: HttpTransport(address: slow.address)).sync() }
        for await _ in asked.stream { break }
        try await db.handBack()
        await #expect(throws: CancellationError.self) { try await sync.value }
        #expect(try await Self.steps(profile.openSwift()) == queued)
    }

    @Test("Spotlight hears of stars, Entries, Playlists and synced Episodes, once each")
    func spotlight() async throws {
        let profile = try Profile()
        try await profile.populate()
        do {
            let db = try profile.openSwift()
            try await db.commitSpotlightCheckpoint("one", through: .max)
        }
        let db = try await Self.open(profile)
        #expect(try await db.spotlightChanges().isEmpty)
        _ = try await db.recordAll([.setStar(episodeId: "episode-14", starred: true), .renamePlaylist(playlistId: Profile.morning, name: "Morning"),
                                    .addEntry(playlistId: Profile.morning, episodeId: "episode-20", placement: .last)], at: 1_000)
        var podcast = Profile.subscriptions[1]
        podcast.author = "Someone"
        let server = try RustUpgradeServer(library: LibraryPage(cursor: 920, subscriptions: [podcast], episodes: [], more: false), remote: [])
        try await SyncClient(db: db, transport: HttpTransport(address: server.api.address)).sync()
        let changes = try await db.spotlightChanges()
        #expect(Set(changes.map(\.id)) == ["episode-14", "episode-20", Profile.morning, "https://b.example/feed"])
        #expect(changes.first { $0.id == Profile.morning }?.record?.title == "Morning")
        try await db.commitSpotlightCheckpoint("two", through: changes.map(\.sequence).max())
        try await db.recordPlaybackReport([.reportPosition(playlistId: Profile.morning, episodeId: "episode-20", position: 5, listenedAt: 1_100)], at: 1_100, isPlaying: true)
        #expect(try await db.spotlightChanges().isEmpty)
        #expect(try await db.spotlightCheckpoint() == "two")
    }

    @Test("An edit stops an index build, and waits for one that goes on past the limit for a lock", .timeLimit(.minutes(2)))
    func editDuringIndexBuild() async throws {
        // The last build has to take longer than a lock may, which is two seconds. Machines differ in how much work that is.
        for size in [4_000, 8_000, 16_000, 32_000] where try await longestWaitDuringBuild(size) > .seconds(2) { return }
        Issue.record("No build went on for longer than a lock may take")
    }

    /// Edits while a sync builds an index over `size` bytes a term, and returns the longest wait.
    private func longestWaitDuringBuild(_ size: Int) async throws -> Duration {
        let profile = try Profile(), broken = Mutex(true)
        let server = try LoopbackAPI { request in
            func json(_ text: String) -> LoopbackAPI.Answer { (200, ["Content-Type": "application/json"], Data(text.utf8)) }
            let path = String(request.head.split(separator: " ")[1])
            if path == "/api/health" { return json(#"{"status":"ok","protocolVersion":12,"release":null}"#) }
            if path == "/api/devices" { return json(String(decoding: request.body, as: UTF8.self)) }
            if path == "/api/sync/push" { return json(#"{"cursor":1,"accepted":1}"#) }
            if path.hasPrefix("/api/sync/pull") { return json(#"{"cursor":1,"snapshot":null,"operations":[]}"#) }
            let since = path.split(separator: "=").last.flatMap { Int($0) } ?? 0
            guard path.hasPrefix("/api/library/changes"), since < 100 || !broken.withLock({ $0 }) else { return (503, [:], Data()) }
            let end = min(150, since + 50)
            let episodes = (since..<max(since, end)).map { index in
                Episode(id: "new-\(index)", subscriptionId: "sub-a", guid: "new-\(index)", title: "Episode \(index)", description: "Notes",
                        published: 1_000_000 - Int64(index), duration: 60, audioUrl: "https://cdn.example/\(index).mp3",
                        artwork: nil, chapters: [], audioUpdatedAt: nil, websiteUrl: nil)
            }
            let page = LibraryPage(cursor: Int64(end), subscriptions: [Profile.subscriptions[0]], episodes: episodes, more: end < 150)
            return (try? ProtocolJSON.encode(page)).map(json) ?? (500, [:], Data())
        }
        let db = try await Self.open(profile)
        let client = SyncClient(db: db, transport: HttpTransport(address: server.address))
        await #expect(throws: HttpFailure.self) { try await client.sync() }
        broken.withLock { $0 = false }
        // The next sync builds what this lists.
        let slow = Array(repeating: "length(replace(title || hex(zeroblob(\(size))), '0', '11'))", count: 400).joined(separator: " + ")
        try SQLite(path: profile.handoff.copy, create: false)
            .execute("INSERT INTO importing_index VALUES ('slow', ?)", [.text("CREATE INDEX slow ON episode (\(slow))")])
        func left() async throws -> [String] {
            try await db.query("SELECT name FROM main.importing_index WHERE name NOT IN (SELECT name FROM main.sqlite_schema)")
                .compactMap { $0["name"]?.string }
        }
        #expect(try await left().count > 1, "The import has set no index aside")
        let ended = Mutex(false)
        let syncing = Task {
            defer { ended.withLock { $0 = true } }
            try await client.sync()
        }
        while !ended.withLock({ $0 }), try await Self.episodeCount(db) != 150 { try await Task.sleep(for: .milliseconds(5)) }
        while !ended.withLock({ $0 }), try await left() != ["slow"] { try await Task.sleep(for: .milliseconds(5)) }
        try await Task.sleep(for: .milliseconds(100))
        var waits: [Duration] = []
        while !ended.withLock({ $0 }) {
            let started = ContinuousClock.now
            _ = try await db.record(.setStar(episodeId: "new-\(waits.count % 150)", starred: true), at: 1_000 + Int64(waits.count))
            waits.append(.now - started)
            try await Task.sleep(for: .milliseconds(20))
        }
        print("Swift edits during an index build waited", waits.map { Int($0 / .milliseconds(1)) }, "ms")
        try await syncing.value
        #expect(waits.prefix(10).allSatisfy { $0 < .seconds(1) })
        #expect(try await db.initialCatalogueComplete())
        try await db.handBack()
        return waits.max() ?? .zero
    }

    // MARK: Chapters, Downloads and feeds

    @Test("Chapters are saved for the audio they were read from, and come back with the Library")
    func chapters() async throws {
        let profile = try Profile()
        try await profile.populate()
        let db = try await Self.open(profile)
        let revision = await db.libraryRevision(), chapter = Chapter(start: 1, title: "One", artwork: nil, url: nil)
        try await db.saveChapters([chapter], episodeID: "episode-4", fetchedAt: 5, chaptersURL: nil, audioURL: "https://cdn.example/other.mp3")
        #expect(try await db.readEpisode(id: "episode-4")?.chapters.isEmpty == true)
        try await db.saveChapters([chapter], episodeID: "episode-4", fetchedAt: 5, chaptersURL: nil, audioURL: "https://cdn.example/4.mp3")
        #expect(try await db.readEpisode(id: "episode-4")?.chapters == [chapter])
        guard case let .changes(_, changes) = await db.libraryChanges(since: revision) else { Issue.record("The journal was reset"); return }
        #expect(changes.contains { !$0.updatedEpisodes.isEmpty })
        try await db.handBack()
        #expect(try await profile.openSwift().readEpisode(id: "episode-4")?.chapters == [chapter])
    }

    private static func episodeCount(_ db: LocalDatabase) async throws -> Int64? {
        try await db.query("SELECT count(*) AS count FROM episode").first?["count"]?.int
    }

    private struct Publisher: PublisherReader {
        let feed: String
        func read(_ url: URL) async throws -> Data { Data(feed.utf8) }
    }

    @Test("Bringing one Episode adds only that one, without subscribing, and leaves a known Podcast's others alone")
    func oneEpisode() async throws {
        let pair = try await Self.pair(standalone: true)
        func item(_ guid: String) -> String {
            """
            <item><title>Item \(guid)</title><guid>\(guid)</guid><pubDate>Mon, 06 Oct 2025 10:00:00 GMT</pubDate><description>Notes about persimmon</description>
            <podcast:chapters url="https://cdn.example/\(guid).json" type="application/json+chapters"/>
            <enclosure url="https://cdn.example/\(guid).mp3" length="1" type="audio/mpeg"/></item>
            """
        }
        let feed = """
            <rss version="2.0" xmlns:podcast="https://podcastindex.org/namespace/1.0"><channel><title>New show</title>\(item("one"))\(item("two"))</channel></rss>
            """
        let server = try RustUpgradeServer(library: LibraryPage(cursor: 1, subscriptions: [], episodes: [], more: false), remote: [], feeds: ["/feed": ("\"new\"", feed)])
        let address = server.origin + "/feed"
        for db in pair.both {
            let revision = await db.libraryRevision(), before = try #require(try await Self.episodeCount(db))
            let library = PodcastLibrary(database: db, publisher: Publisher(feed: feed))
            let id = try await library.bringEpisode(address, guid: "two")
            #expect(try await Self.episodeCount(db) == before + 1)
            #expect(try await db.readEpisode(id: id)?.title == "Item two")
            #expect(try await db.query("SELECT chapters_url FROM episode WHERE id = ?", [.text(id)]).first?["chapters_url"]?.string == "https://cdn.example/two.json")
            let podcast = try #require(try await db.readSubscription(feedURL: address))
            #expect(podcast.title == "New show" && podcast.unsubscribedAt != nil)
            #expect(try await db.readSubscriptions(activeOnly: true).map(\.id) == ["sub-a"])
            #expect(try await library.bringEpisode(address, guid: "two") == id)
            guard case let .changes(_, changes) = await db.libraryChanges(since: revision) else { Issue.record("The journal was reset"); return }
            #expect(changes.contains { !$0.insertedEpisodes.isEmpty })
            await #expect(throws: (any Error).self) { try await library.bringEpisode(address, guid: "gone") }
            #expect(try await Self.episodeCount(db) == before + 1)
            _ = try await db.record(.addEntry(playlistId: Profile.morning, episodeId: id, placement: .last), at: 1_000)
        }
        try await pair.shared.handBack()
        let returned = try pair.profile.openSwift(), podcast = try #require(try await returned.readSubscription(feedURL: address))
        let id = try #require(try await returned.episodeID(subscriptionID: podcast.id, guid: "two"))
        #expect(podcast.unsubscribedAt != nil)
        #expect(try await returned.loadState().playlists.first { $0.id == Profile.morning }?.entries.last?.episodeId == id)
    }

    /// A feed on this computer that can change between two checks. Swift reads it directly, and Rust over HTTP.
    private final class Feed: PublisherReader {
        private let xml = Mutex("")
        func publish(_ items: String...) {
            xml.withLock {
                $0 = """
                    <rss version="2.0" xmlns:podcast="https://podcastindex.org/namespace/1.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
                    <channel><title>New show</title>\(items.joined())</channel></rss>
                    """
            }
        }
        func read(_ url: URL) async throws -> Data { data }
        var data: Data { Data(xml.withLock { $0 }.utf8) }

        static func item(_ guid: String, title: String? = nil, seconds: Int = 600) -> String {
            """
            <item><title>\(title ?? "Item " + guid)</title><guid>\(guid)</guid><pubDate>Mon, 06 Oct 2025 10:00:00 GMT</pubDate>
            <itunes:duration>\(seconds)</itunes:duration><podcast:chapters url="https://cdn.example/\(guid).json" type="application/json+chapters"/>
            <enclosure url="https://cdn.example/\(guid).mp3" length="1" type="audio/mpeg"/></item>
            """
        }
        /// What a feed check decides about each Episode.
        static func episodes(_ db: LocalDatabase, _ address: String) async throws -> [String] {
            try await db.query("""
                SELECT e.guid, e.title, e.duration, e.chapters, e.chapters_url, e.chapters_fetched_at, e.audio_updated_at IS NOT NULL AS replaced
                FROM episode e JOIN subscription s ON s.id = e.subscription_id WHERE s.feed_url = ? ORDER BY e.guid
                """, [.text(address)]).map { row in
                    let chapters = try ProtocolJSON.decode([Chapter].self, from: row["chapters"]?.string ?? "[]").map { "\($0.start) \($0.title)" }
                    return (["\(chapters)"] + ["guid", "title", "duration", "chapters_url", "chapters_fetched_at", "replaced"].map { "\(row[$0] ?? .null)" }).joined(separator: "|")
                }
        }
    }

    @Test("A feed check keeps the chapters of each Episode, and marks one whose recording was replaced")
    func feedCheck() async throws {
        let pair = try await Self.pair(standalone: true), feed = Feed()
        feed.publish(Feed.item("one"), Feed.item("two"))
        let server = try LoopbackAPI { _ in (200, ["Content-Type": "application/rss+xml"], feed.data) }
        let address = server.address.origin.absoluteString + "/feed", chapter = Chapter(start: 1, title: "One", artwork: nil, url: nil)
        for db in pair.both {
            let library = PodcastLibrary(database: db, publisher: feed)
            let podcast = try await library.subscribe(address)
            for guid in ["one", "two"] {
                let id = try #require(try await db.episodeID(subscriptionID: podcast.id, guid: guid))
                try await db.saveChapters([chapter], episodeID: id, fetchedAt: 5, chaptersURL: "https://cdn.example/\(guid).json", audioURL: "https://cdn.example/\(guid).mp3")
            }
        }
        // Both are due again.
        try SQLite(path: pair.profile.handoff.copy).execute("UPDATE feed_poll SET checked_at = 0")
        try await pair.swift.execute("UPDATE feed_state SET checked_at = 0")
        feed.publish(Feed.item("one"), Feed.item("two", seconds: 900), Feed.item("three"))
        for db in pair.both {
            let podcast = try #require(try await db.readSubscription(feedURL: address))
            #expect(try await PodcastLibrary(database: db, publisher: feed).refreshSubscription(podcast.id).updated == 1)
        }
        let expected = try await Feed.episodes(pair.swift, address), checked = try await Feed.episodes(pair.shared, address)
        #expect(expected.count == 3 && expected[0].contains("One") && expected[2].hasSuffix("integer(1)"), "\(expected)")
        #expect(checked == expected)
    }

    @Test("A feed that repeats a GUID can be added, and the last item with it counts")
    func repeatedGUID() async throws {
        let pair = try await Self.pair(standalone: true), feed = Feed()
        feed.publish(Feed.item("one", title: "First"), Feed.item("one", title: "Second"))
        let server = try LoopbackAPI { _ in (200, ["Content-Type": "application/rss+xml"], feed.data) }
        let address = server.address.origin.absoluteString + "/feed"
        _ = try await PodcastLibrary(database: pair.swift, publisher: feed).subscribe(address)
        let expected = try await pair.swift.query("SELECT title FROM episode WHERE guid = 'one'").map { $0["title"]?.string }
        #expect(expected == ["Second"])
        _ = try await PodcastLibrary(database: pair.shared, publisher: feed).subscribe(address)
        #expect(try await pair.shared.query("SELECT title FROM episode WHERE guid = 'one'").map { $0["title"]?.string } == expected)
    }

    @Test("A Download that finishes or is deleted while the screens use Rust's file is right after the return")
    func downloads() async throws {
        let profile = try Profile()
        try await profile.populate()
        let db = try await Self.open(profile)
        let store = try profile.downloads(), audio = profile.directory.appendingPathComponent("new.mp3")
        try Data(repeating: 3, count: 48).write(to: audio)
        try await db.recordDownloads(store.statuses())
        // Deleted and fetched again: the return must not take it for one that Rust deleted.
        try await store.remove("episode-10")
        try await db.recordDownloads(store.statuses())
        try await store.importStored(audio, id: "episode-10", bytes: 48)
        try await store.importStored(audio, id: "episode-20", bytes: 48)
        try await store.remove("episode-1")
        try await db.recordDownloads(store.statuses())
        await store.suspend()
        #expect(Set(try RustUpgradeTests.downloads(db.shared!.library.core).keys) == ["episode-10", "episode-20"])
        try await db.handBack()
        let files = try AudioFiles(directory: profile.audio)
        #expect(files.stored("episode-10", bytes: 48) != nil && files.stored("episode-20", bytes: 48) != nil && files.stored("episode-1", bytes: 64) == nil)
    }

    @Test("A Library stays with Swift only while something is being brought to it, and what a kill left of accepting that is dropped")
    func bringingOver() async throws {
        let paired = try Profile()
        try await paired.populate()
        do {
            let swift = try paired.openSwift()
            try await swift.saveBringOver(BringOverJob())
        }
        let before = try paired.contents()
        #expect(throws: SharedLibraryHandoff.Refused.self) { try paired.handoff.lend() }
        #expect(try paired.contents() == before && !SharedLibraryHandoff.exists(paired.handoff.unfinished))
        do {
            var job = BringOverJob()
            job.complete = true
            try await paired.openSwift().saveBringOver(job)
        }
        try paired.handoff.lend()
        try await paired.handoff.takeBack()

        do {
            let swift = try paired.openSwift()
            try await swift.execute("DELETE FROM sync_meta WHERE key = 'bringOver'")
            try await swift.setMeta("bringOverCapture", "killed")
        }
        try paired.handoff.lend()
        try await paired.handoff.takeBack()
        let swift = try paired.openSwift()
        #expect(try await swift.getMeta("bringOverCapture") == nil)
        #expect(try await swift.query("SELECT 1 FROM bring_over_episodes").isEmpty)
    }

    @Test("An app that takes its Library back while it runs keeps the Downloads that only it knows")
    func reopeningKeepsDownloads() async throws {
        let profile = try Profile()
        try await profile.populate()
        let shared = try await Self.open(profile), downloads = try profile.downloads()
        let audio = profile.directory.appendingPathComponent("again.mp3")
        try Data(repeating: 9, count: 32).write(to: audio)
        // Rust heard that this Download is gone, but not yet that it was fetched again.
        try await downloads.remove("episode-1")
        try await shared.recordDownloads(downloads.statuses())
        try await downloads.importStored(audio, id: "episode-1", bytes: 32)
        try await shared.record(.setStar(episodeId: "episode-15", starred: true), at: 1_000)

        let swift = try await shared.reopenWithoutSharing(keepingDownloads: true)
        #expect(!swift.isShared && !SharedLibraryHandoff.exists(profile.handoff.copy))
        #expect(try await swift.loadState().episodeStates["episode-15"]?.starred == true)
        #expect(await downloads.stored("episode-1") != nil)
        #expect(try await DownloadManifest(profile.audio).statuses == downloads.statuses())
        // It is open for a bring-over, and shared again once that is done.
        try await swift.saveBringOver(BringOverJob())
        #expect(try await swift.bringOverJob()?.complete == false)
    }

    @Test("What was added to a Library on this Device while Rust had it can still be brought to a server")
    func bringingOverShared() async throws {
        let paired = try Profile(), alone = try Profile(standalone: true), feed = Feed()
        try await paired.populate()
        try await alone.openSwift().ensureState()
        let source = try await Self.open(alone)
        feed.publish(Feed.item("one"))
        let server = try LoopbackAPI { _ in (200, ["Content-Type": "application/rss+xml"], feed.data) }
        let podcast = try await PodcastLibrary(database: source, publisher: feed).subscribe(server.address.origin.absoluteString + "/feed")
        let id = try #require(try await source.episodeID(subscriptionID: podcast.id, guid: "one"))
        _ = try await source.record(.setStar(episodeId: id, starred: true), at: 1_000)

        #expect(try await source.hasBringOverData(downloads: []))
        let destination = try paired.openSwift(), preview = try await destination.bringOverPreview(from: source, downloads: [])
        #expect(preview.addedSubscriptions == 1 && preview.addedEpisodes == 1 && preview.starred == 1)
        try await destination.beginBringOver(from: source, downloads: [])
        let saved = try await destination.savedBringOverSnapshot(), state = try await source.loadState()
        #expect(saved.subscriptions.map(\.id) == [podcast.id] && saved.state == state && saved.operations.count == 1)
        #expect(try await destination.stagedBringOverEpisodes(podcast.id).map(\.id) == [id])
    }
}

private extension Change {
    /// These change a Podcast, not State.
    var isOverride: Bool { if case .setSubscriptionOverrides = self { true } else { false } }
}
