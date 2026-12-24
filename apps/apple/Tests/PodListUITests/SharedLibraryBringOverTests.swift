import Foundation
import PodListCore
@testable import PodListData
import PodListDomain
import struct PodListDomain.Operation
@testable import PodListUI
import ProtocolTestSupport
import Synchronization
import Testing

/// Two Libraries on one Device with `-useSharedLibrary YES`, and a server that both engines sync with.
@MainActor @Suite("Keeping a Library apart, or bringing it to a server, on the shared engine")
struct SharedLibraryBringOverTests {
    @Test("Both Libraries stay on the shared engine when they are kept apart, and the offer stays")
    func keptApart() async throws {
        let world = try await World(), alone = try await world.standaloneState()
        let app = try await world.connected()
        #expect(app.database?.isShared == true)
        #expect(app.bringOverPreview?.mergedEpisodes == 1 && app.bringOverPreview?.starred == 1)
        app.declineBringOver()
        #expect(await app.editing?.setStar(["b"], starred: true) == true)
        try await world.quit(app)
        for _ in 0..<2 {
            let next = world.app()
            await next.start()
            #expect(next.database?.isShared == true && next.syncError == nil)
            #expect(next.bringOverAvailable && next.bringOverPreview == nil && next.bringOverJob == nil)
            #expect(next.library?.state.episodeStates["b"]?.starred == true)
            try await world.quit(next)
        }
        #expect(try await world.standaloneState() == alone)
        #expect(world.server.imports.isEmpty)
    }

    @Test("Bringing a Library over works later, with edits that weren’t sent, and the next launch shares the result")
    func broughtOverLater() async throws {
        let world = try await World(), alone = try await world.standaloneState()
        let first = try await world.connected()
        first.declineBringOver()
        try await world.quit(first)

        let app = world.app()
        await app.start()
        #expect(await app.editing?.setStar(["b"], starred: true) == true)
        #expect(app.database?.isShared == true)
        await app.offerBringOver()
        await app.acceptBringOver()
        #expect(app.database?.isShared == false)
        #expect(app.bringOverError == nil && app.bringOverPreview == nil && !app.bringOverAvailable)
        #expect(app.bringOverJob?.complete == true && app.connectionError == nil && app.origin == world.server.origin)
        try world.checkServer()
        #expect(await app.editing?.setStar(["t1"], starred: true) == true)
        let state = try await #require(app.database).loadState()
        #expect(state.episodeStates["t1"]?.starred == true)
        try await world.quit(app)

        let next = world.app()
        await next.start()
        #expect(next.database?.isShared == true && next.syncError == nil && next.bringOverJob?.complete == true)
        #expect(try await next.database?.loadState() == state)
        try await world.quit(next)
        let without = world.app(sharing: false)
        await without.start()
        #expect(without.database?.isShared == false)
        #expect(try await without.database?.loadState() == state)
        try await world.quit(without)
        #expect(try await world.standaloneState() == alone)
        try world.checkServer()
    }

    @Test("A bring-over that was cut off goes on at the next launch, with the option or without it", arguments: [true, false])
    func interrupted(sharing: Bool) async throws {
        let world = try await World()
        let app = try await world.connected()
        #expect(await app.editing?.setStar(["b"], starred: true) == true)
        #expect(app.database?.isShared == true)
        world.server.set(offline: true)
        await app.acceptBringOver()
        #expect(app.bringOverError != nil && app.bringOverPreview == nil)
        #expect(try await app.database?.bringOverJob()?.complete == false)
        try await world.quit(app)

        let next = world.app(sharing: sharing)
        await next.start()
        #expect(next.database?.isShared == false && next.bringOverJob?.complete == false)
        #expect(next.library?.state.episodeStates["b"]?.starred == true)
        world.server.set(offline: false)
        await next.sync(forceRefresh: true)
        #expect(next.bringOverJob?.complete == true && next.bringOverError == nil && next.syncError == nil)
        try world.checkServer()
        let state = try await #require(next.database).loadState()
        try await world.quit(next)

        let last = world.app()
        await last.start()
        #expect(last.database?.isShared == true)
        #expect(try await last.database?.loadState() == state)
        try await world.quit(last)
        try world.checkServer()
    }

    @Test("What a kill left of accepting a bring-over doesn’t keep the Library from the shared engine or from another try")
    func killedWhileAccepting() async throws {
        let world = try await World()
        let first = try await world.connected()
        first.declineBringOver()
        try await world.quit(first)
        do {
            let swift = try await world.open(world.id, sharing: false)
            try await swift.setMeta("bringOverCapture", "killed")
            try await swift.execute("INSERT INTO bring_over_episodes VALUES ('local-s', '[]')")
        }
        let app = world.app()
        await app.start()
        #expect(app.database?.isShared == true && app.bringOverAvailable)
        await app.offerBringOver()
        await app.acceptBringOver()
        #expect(app.bringOverError == nil && app.bringOverJob?.complete == true)
        try await world.quit(app)
        try world.checkServer(starred: ["a"])
    }

    #if os(macOS)
    @Test("If another copy of the app uses the Library, it stays as it is, and bringing over works once that one has quit")
    func refused() async throws {
        let world = try await World()
        let app = try await world.connected()
        let other = open(world.path(world.id) + ".in-use", O_RDWR)
        try #require(other >= 0 && flock(other, LOCK_SH | LOCK_NB) == 0)
        await app.acceptBringOver()
        #expect(app.bringOverError?.contains("Another copy of PodList") == true && app.bringOverPreview != nil)
        #expect(app.database?.isShared == true && app.connectionError == nil && !app.syncing)
        #expect(await app.editing?.setStar(["b"], starred: true) == true)
        #expect(world.server.imports.isEmpty)
        flock(other, LOCK_UN)
        close(other)
        await app.acceptBringOver()
        #expect(app.bringOverError == nil && app.bringOverJob?.complete == true)
        try await world.quit(app)
        try world.checkServer()
    }
    #endif
}

@MainActor private final class World {
    let folder = FileManager.default.temporaryDirectory.appendingPathComponent("PodListBringOver-" + UUID().uuidString)
    let server: Server
    let store = MemoryConnectionStore()
    var id: String { store.databaseID(for: server.origin) }

    /// This Device already has a Library without a server.
    init() async throws {
        server = try Server()
        let db = try await ApplicationModel.openDatabase("standalone", in: folder, rehearsing: false, sharing: false)
        try await db.ensureState()
        var science = subscription(), alpha = episode()
        (science.id, alpha.id, alpha.subscriptionId) = ("local-s", "local-a", "local-s")
        try await db.upsertLibrary(subscriptions: [science, subscription("mine", title: "Mine")],
                                   episodes: [alpha, episode("m1", subscriptionID: "mine", title: "Mu")])
        for change: Change in [
            .setStar(episodeId: "local-a", starred: true),
            .createPlaylist(playlistId: "walk", name: "Walk", clearOnPlayed: true),
            .addEntry(playlistId: "walk", episodeId: "m1", placement: .last),
            .reportPosition(playlistId: "walk", episodeId: "m1", position: 45, listenedAt: 1_000,
                            listening: [.init(day: "2026-12-24", subscriptionId: "mine", seconds: 12)]),
        ] { try await db.record(change, at: 1_000) }
    }

    deinit { try? FileManager.default.removeItem(at: folder) }

    func path(_ id: String) -> String { folder.appendingPathComponent(id + ".sqlite").path }

    func open(_ id: String, sharing: Bool) async throws -> LocalDatabase {
        try await ApplicationModel.openDatabase(id, in: folder, rehearsing: false, sharing: sharing, secrets: NoKeychain())
    }

    func app(sharing: Bool = true) -> ApplicationModel {
        ApplicationModel(store: store, automaticSync: false, databaseFactory: { [folder] in
            try await ApplicationModel.openDatabase($0, in: folder, rehearsing: false, sharing: sharing, secrets: NoKeychain())
        })
    }

    /// The app has just connected to the server from the Library on this Device.
    func connected() async throws -> ApplicationModel {
        let app = app()
        await app.startStandalone()
        #expect(app.database?.isShared == true)
        app.serverInput = server.origin
        await app.connect()
        try #require(app.connectionError == nil && app.syncError == nil && app.origin == server.origin)
        return app
    }

    /// The next `start` opens the same Library. Lending one needs its file alone, and unlike a real quit
    /// this doesn't end the process, so it waits until nothing in here has the file open.
    func quit(_ app: ApplicationModel) async throws {
        let origin = store.currentOrigin
        weak let database = app.database
        app.disconnect()
        store.currentOrigin = origin
        for _ in 0..<500 where database != nil { try await Task.sleep(for: .milliseconds(10)) }
        #expect(database == nil)
    }

    /// Takes that Library back, as a launch without the option does.
    func standaloneState() async throws -> State {
        let db = try await open("standalone", sharing: false)
        #expect(try await db.readSubscriptions().count == 2)
        // The app adds its first Views to a Library that has none.
        var state = try await db.loadState()
        state.views = []
        return state
    }

    /// Everything from both sides, each once.
    func checkServer(starred: Set<String> = ["a", "b"]) throws {
        let (state, operations) = server.state()
        #expect(Set(operations.map(\.id)).count == operations.count)
        #expect(Set(state.episodeStates.filter { $0.value.starred }.keys).isSuperset(of: starred))
        let mine = try #require(server.episodeID(guid: "guid-m1"))
        let walk = state.playlists.filter { $0.name == "Walk" }
        #expect(walk.count == 1 && walk.first?.entries.map(\.episodeId) == [mine] && walk.first?.entries.first?.position == 45)
        #expect(state.listeningLog?["2026-12-24"]?.values.reduce(0, +) == 12)
        #expect(Set(server.imports) == ["https://example.com/s", "https://example.com/mine"])
    }
}

/// Podcasts are matched by address and Episodes by GUID, and Operations count once, as on the real one.
private final class Server: Sendable {
    private struct Content {
        var podcasts = [subscription(), subscription("t", title: "Talk")]
        var episodes = [episode(), episode("b", title: "Beta", published: 200), episode("t1", subscriptionID: "t")]
        var operations: [Operation] = []
        var cursor: Int64 = 3
        var imports: [String] = []
        var offline = false
    }
    private final class Box: Sendable { let content = Mutex(Content()) }
    private let box = Box()
    private let api: LoopbackAPI
    var origin: String { "http://127.0.0.1:\(api.port)" }
    var imports: [String] { box.content.withLock { $0.imports } }

    init() throws {
        api = try LoopbackAPI { [box] request in
            let line = request.head.split(separator: " "), path = String(line[1])
            return box.content.withLock { content in
                guard !content.offline else { return (503, [:], Data()) }
                do {
                    let answer = try Self.answer(path, request.body, &content)
                    return (200, ["Content-Type": "application/json"], Data(answer.utf8))
                } catch { return (404, [:], Data()) }
            }
        }
    }

    func set(offline: Bool) { box.content.withLock { $0.offline = offline } }
    func episodeID(guid: String) -> String? { box.content.withLock { $0.episodes.first { $0.guid == guid }?.id } }
    func state() -> (State, [Operation]) {
        let operations = box.content.withLock { $0.operations }
        return (StateRules.replay(.initial(), operations: operations).state, operations)
    }

    private static func answer(_ path: String, _ body: Data, _ content: inout Content) throws -> String {
        let since = path.split(separator: "=").last.flatMap { Int64($0) } ?? 0, text = String(decoding: body, as: UTF8.self)
        struct Push: Codable { let operations: [Operation] }
        switch path {
        case "/api/health": return #"{"status":"ok","protocolVersion":12,"release":null}"#
        case "/api/devices": return text
        case "/api/sync/push":
            let pushed = try ProtocolJSON.decode(Push.self, from: text).operations, known = Set(content.operations.map(\.id))
            content.operations += pushed.filter { !known.contains($0.id) }
            return #"{"cursor":\#(content.operations.count),"accepted":\#(pushed.count)}"#
        case "/api/subscriptions/bring-over":
            var sent = try JSONSerialization.jsonObject(with: body) as! [String: [[String: Any]]]
            for var podcast in sent["subscriptions"]! {
                let feed = podcast["feedUrl"] as! String
                content.imports.append(feed)
                guard !content.podcasts.contains(where: { $0.feedUrl == feed }) else { continue }
                podcast["id"] = "server-podcast-\(content.podcasts.count)"
                content.podcasts.append(try JSONDecoder().decode(Subscription.self, from: JSONSerialization.data(withJSONObject: podcast)))
            }
            for var item in sent.removeValue(forKey: "episodes")! {
                let podcast = content.podcasts.first { $0.feedUrl == item["feedUrl"] as? String }!
                guard !content.episodes.contains(where: { $0.subscriptionId == podcast.id && $0.guid == item["guid"] as? String }) else { continue }
                (item["id"], item["subscriptionId"]) = ("server-episode-\(content.episodes.count)", podcast.id)
                content.episodes.append(try JSONDecoder().decode(Episode.self, from: JSONSerialization.data(withJSONObject: item)))
            }
            content.cursor += 1
            return ""
        case let path where path.hasPrefix("/api/sync/pull"):
            return try ProtocolJSON.encode(PullPage(cursor: Int64(content.operations.count), snapshot: nil,
                                                    operations: Array(content.operations.dropFirst(Int(since)))))
        case let path where path.hasPrefix("/api/library/changes"):
            let news = since < content.cursor
            return try ProtocolJSON.encode(LibraryPage(cursor: content.cursor, subscriptions: news ? content.podcasts : [],
                                                       episodes: news ? content.episodes : [], more: false))
        default: throw URLError(.badURL)
        }
    }
}
