import Foundation
import PodListCore
import PodListDomain
@testable import PodListData
@testable import PodListUI
import Testing

/// The app with `-useSharedLibrary YES`. Each test has a temporary directory, and none of them uses the
/// app's own.
@MainActor @Suite("The app on the shared engine, when asked")
struct SharedLibraryOptInTests {
    /// Nothing listens there, so every sync fails at once.
    private static let origin = "http://127.0.0.1:9"

    private final class Folder: Sendable {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("PodListOptIn-" + UUID().uuidString)
        deinit { try? FileManager.default.removeItem(at: url) }
        func path(_ id: String) -> String { url.appendingPathComponent(id + ".sqlite").path }
        func leftovers() throws -> [String] { try FileManager.default.contentsOfDirectory(atPath: url.path).filter { $0.contains(".rust") } }

        func handoff(_ id: String) -> SharedLibraryHandoff {
            .init(library: path(id), audio: url.appendingPathComponent("Audio/" + id), standalone: id == "standalone")
        }

        /// The app has used this Library before, and has quit.
        func populate(_ id: String) async throws {
            let db = try await ApplicationModel.openDatabase(id, in: url, rehearsing: false, sharing: false)
            try await db.saveState(fixtureState())
            try await db.setMeta("serverProtocolVersion", String(SyncProtocol.version))
            try await db.upsertLibrary(subscriptions: [subscription(), subscription("t", title: "Talk")],
                                       episodes: [episode(), episode("b", title: "Beta", published: 200), episode("t1", subscriptionID: "t")],
                                       cursor: id == "standalone" ? nil : 3, catalogueComplete: true)
        }
        @MainActor func app(_ store: MemoryConnectionStore, sharing: Bool, automaticSync: Bool = false) -> ApplicationModel {
            ApplicationModel(store: store, automaticSync: automaticSync, databaseFactory: { [url] in
                try await ApplicationModel.openDatabase($0, in: url, rehearsing: false, sharing: sharing, secrets: NoKeychain())
            })
        }
    }

    private static func paired(_ folder: Folder) async throws -> MemoryConnectionStore {
        let store = MemoryConnectionStore()
        store.currentOrigin = origin
        try await folder.populate(store.databaseID(for: origin))
        return store
    }

    private static func wait(_ condition: () throws -> Bool) async throws {
        for _ in 0..<2_400 where try !condition() { try await Task.sleep(for: .milliseconds(25)) }
        try #require(try condition())
    }

    @Test("It is off unless asked for")
    func off() async throws {
        #expect(!UserDefaults.standard.bool(forKey: ApplicationModel.sharingKey))
        let folder = Folder(), store = try await Self.paired(folder)
        let db = try await ApplicationModel.openDatabase(store.databaseID(for: Self.origin), in: folder.url)
        #expect(!db.isShared)
        #expect(try folder.leftovers() == [])
    }

    @Test("Edits, Undo, search and a failed sync work, and the next launch without it opens the same Library")
    func trial() async throws {
        let folder = Folder(), store = try await Self.paired(folder)
        let app = folder.app(store, sharing: true)
        await app.start()
        #expect(app.connectionError == nil && app.syncError != nil)
        let db = try #require(app.database), editing = try #require(app.editing), library = try #require(app.libraryEditing)
        #expect(db.isShared)
        #expect(throws: LibraryLent.self) { try LocalDatabase(path: folder.path(store.databaseID(for: Self.origin))) }

        #expect(await editing.setStar(["a"], starred: true))
        #expect(app.library?.state.episodeStates["a"]?.starred == true)
        #expect(await editing.markPlayed(["a"], played: true))
        #expect(app.library?.state.episodeStates["a"]?.played != nil)
        await library.undo()
        #expect(library.error == nil && app.library?.state.episodeStates["a"]?.played == nil)
        await library.redo()
        #expect(library.error == nil && app.library?.state.episodeStates["a"]?.played != nil)
        await library.undo()
        let before = try await db.episodeStore.order(.search("alpha"), generation: 0).value
        #expect(!before.isEmpty)
        try await db.indexSharedSearch()
        #expect(try await db.episodeStore.order(.search("alpha"), generation: 0).value == before)

        // It ends without giving anything back, as when it is killed.
        let state = try await db.loadState()
        let next = folder.app(store, sharing: false)
        await next.start()
        #expect(next.connectionError == nil && next.database?.isShared == false)
        #expect(try await next.database?.loadState() == state)
        #expect(next.library?.state.episodeStates["a"]?.starred == true)
        #expect(try folder.leftovers() == [])
        // What still has the old handle can't change anything.
        #expect(await !editing.setStar(["b"], starred: false))
        #expect(try await next.database?.loadState() == state)
    }

    // MARK: Another copy of the app

    @Test("A Library that another copy uses says to quit that one")
    func inUse() {
        let text = ConnectionValidation.message(for: SharedLibraryHandoff.Refused(.inUse, "Details for the log"))
        #expect(text == "Another copy of PodList is using this Library. Quit it, then try again.")
        #expect(ConnectionValidation.message(for: LibraryLent()) == text)
    }

    /// A take-back in this process skips the lock, as one by an older build does.
    @Test("The app goes on by itself when an older copy takes the Library back, and the same player with it", arguments: [false, true])
    func takenBack(olderStaysOpen: Bool) async throws {
        let folder = Folder(), store = try await Self.paired(folder), id = store.databaseID(for: Self.origin)
        let app = folder.app(store, sharing: true)
        await app.start()
        let old = try #require(app.database), player = try #require(app.playback)
        #expect(old.isShared)
        #expect(await app.editing?.setStar(["a"], starred: true) == true)

        try await folder.handoff(id).takeBack()
        let older = olderStaysOpen ? try SQLite(path: folder.path(id), create: false) : nil
        _ = try older?.libraryRevision()
        try await Self.wait { app.database !== old && app.editing?.status != nil }
        let db = try #require(app.database)
        // With the older copy there, both go on without the shared engine.
        #expect(db.isShared == !olderStaysOpen)
        #expect(app.connectionError == nil && app.origin == Self.origin && app.playback === player)
        #expect(app.library?.state.episodeStates["a"]?.starred == true)
        #expect(app.editing?.status?.contains("Another copy of PodList") == true)
        #expect(await app.editing?.setStar(["b"], starred: false) == true)
        #expect(app.library?.state.episodeStates["b"]?.starred != true)
        #expect(try await db.loadState().episodeStates["b"]?.starred != true)
        withExtendedLifetime(older) {}
    }

    @Test("A Library that was taken back and can't open again says why, and is still the one that the next launch opens")
    func takenBackAndLost() async throws {
        let folder = Folder(), store = try await Self.paired(folder), handoff = folder.handoff(store.databaseID(for: Self.origin))
        let app = folder.app(store, sharing: true)
        await app.start()
        try await handoff.takeBack()
        try handoff.lend()
        try SharedLibraryHandoff.remove(handoff.copy)
        try await Self.wait { app.library == nil }
        #expect(app.connectionError?.contains("Nothing was deleted") == true && app.libraryRecovery != nil)
        #expect(store.currentOrigin == Self.origin && app.serverInput == Self.origin)
        await app.openWithoutLatestChanges()
        #expect(app.library != nil && app.libraryRecovery == nil)
    }

    @Test("What plays while an older copy takes the Library back goes on, and its Position arrives")
    func playingMeanwhile() async throws {
        let folder = Folder(), store = try await Self.paired(folder), id = store.databaseID(for: Self.origin)
        // Long enough that it doesn't become Played.
        try await ApplicationModel.openDatabase(id, in: folder.url, rehearsing: false, sharing: false)
            .upsertLibrary(subscriptions: [], episodes: [episode(duration: 3_000)])
        let db = try await ApplicationModel.openDatabase(id, in: folder.url, rehearsing: false, sharing: true, secrets: NoKeychain())
        let audio = FakeAudio(), clock = FakePlayerClock(now: 1_000_000)
        audio.duration = 3_000
        let player = PlaybackController(database: db, origin: URL(string: Self.origin), audio: audio, clock: clock.clock, systemIntegration: false,
                                        chapters: { _, _ in [] })
        player.refresh(); await player.settle()
        #expect(player.display?.episodeID == "a")
        player.play(); await player.settle()
        #expect(audio.isPlaying)

        try await folder.handoff(id).takeBack()
        for _ in 0..<4 {
            clock.advance(10); audio.tick(audio.position + 10); await player.settle()
            // The other copy's window comes to the front, and something asks for the current state.
            player.flush(); player.refresh(); await player.settle()
        }
        let reached = audio.position
        #expect(player.error == nil && player.wantsPlayback && audio.isPlaying)
        #expect(await db.releaseIfTakenBack())
        let next = try await ApplicationModel.openDatabase(id, in: folder.url, rehearsing: false, sharing: false)
        func position() async throws -> Double? { try await next.loadState().playlists[0].entries.first { $0.episodeId == "a" }?.position }
        let before = try #require(try await position())
        player.move(to: next); await player.settle()
        let after = try #require(try await position())
        #expect(before < reached - 20 && after > before && after >= reached - 20)
        #expect(player.error == nil && player.wantsPlayback && audio.isPlaying && audio.loads.count == 1)
        await player.shutdown()
        #expect(try await position() == reached)
    }

    @Test("An Episode that ends while an older copy takes the Library back becomes Played, and the next one plays")
    func endingMeanwhile() async throws {
        let folder = Folder(), store = try await Self.paired(folder), id = store.databaseID(for: Self.origin)
        var state = fixtureState()
        state.playlists[0].entries = [.init(episodeId: "a", position: 0, positionAt: 0), .init(episodeId: "t1", position: 0, positionAt: 0)]
        try await ApplicationModel.openDatabase(id, in: folder.url, rehearsing: false, sharing: false).saveState(state)
        let db = try await ApplicationModel.openDatabase(id, in: folder.url, rehearsing: false, sharing: true, secrets: NoKeychain())
        let audio = FakeAudio(), clock = FakePlayerClock(now: 1_000_000)
        let player = PlaybackController(database: db, origin: URL(string: Self.origin), audio: audio, clock: clock.clock, systemIntegration: false,
                                        chapters: { _, _ in [] })
        player.refresh(); await player.settle(); player.play(); await player.settle()
        #expect(player.display?.episodeID == "a" && audio.isPlaying)

        try await folder.handoff(id).takeBack()
        clock.advance(100); audio.position = 100; audio.isPlaying = false; audio.event?(.ended); await player.settle()
        #expect(player.error == nil && audio.loads.count == 1)
        #expect(await db.releaseIfTakenBack())
        let next = try await ApplicationModel.openDatabase(id, in: folder.url, rehearsing: false, sharing: false)
        player.move(to: next); await player.settle()
        #expect(try await next.loadState().episodeStates["a"]?.played != nil)
        #expect(player.display?.episodeID == "t1" && player.error == nil && audio.isPlaying && audio.loads.count == 2)
        await player.shutdown()
    }

    @Test("The search index is made in the background after each open, until nothing waits")
    func indexes() async throws {
        let folder = Folder(), store = try await Self.paired(folder)
        for _ in 0..<2 {
            let app = folder.app(store, sharing: true, automaticSync: true)
            await app.start()
            let database = try #require(app.database), shared = try #require(database.shared)
            try await Self.wait { try shared.library.core.searchIndexProgress().waiting == 0 }
            app.disconnect()
            store.currentOrigin = Self.origin
            try await database.handBack()
        }
        // The app has also looked for a Library on this Device to bring over.
        #expect(try folder.leftovers().allSatisfy { $0.hasPrefix("standalone") })
    }

    @Test("A Library without a server works the same way, also when it is new")
    func standalone() async throws {
        for new in [false, true] {
            let folder = Folder(), store = MemoryConnectionStore()
            store.currentOrigin = "standalone"
            if !new { try await folder.populate("standalone") }
            let app = folder.app(store, sharing: true)
            await app.start()
            #expect(app.connectionError == nil && app.library != nil)
            let db = try #require(app.database), library = try #require(app.libraryEditing)
            #expect(db.isShared)
            #expect(app.library?.state.views.isEmpty == false)
            try await library.saveView(.init(id: "mine", name: "Mine", filter: .init(starred: true), sort: .publishedDesc, limit: nil))
            #expect(app.library?.state.views.contains { $0.id == "mine" } == true)
            await library.undo()
            #expect(library.error == nil && app.library?.state.views.contains { $0.id == "mine" } == false)
            await library.redo()
            let state = try await db.loadState()

            let next = folder.app(store, sharing: false)
            await next.start()
            #expect(next.connectionError == nil && next.database?.isShared == false)
            #expect(try await next.database?.loadState() == state)
            #expect(next.library?.state.views.contains { $0.id == "mine" } == true)
            #expect(try folder.leftovers() == [])
        }
    }

    @Test("A server’s Library stays with Swift while the one on this Device can be brought to it")
    func bringOver() async throws {
        let folder = Folder(), store = try await Self.paired(folder)
        try await folder.populate("standalone")
        let app = folder.app(store, sharing: true)
        await app.start()
        #expect(app.connectionError == nil && app.library != nil && app.database?.isShared == false)
        // Only the other one is lent, to look at what could be brought over.
        #expect(try folder.leftovers().allSatisfy { $0.hasPrefix("standalone") })
        #expect(app.bringOverAvailable && app.bringOverError == nil)
    }
}

private final class NoKeychain: CoreSecretsStore {
    func read(account: String) throws -> String? { nil }
    func write(account: String, secret: String) throws {}
    func delete(account: String) throws {}
}
