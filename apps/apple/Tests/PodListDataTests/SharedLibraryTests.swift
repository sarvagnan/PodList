import Foundation
import PodListCore
import PodListDomain
import struct PodListDomain.Operation
import Synchronization
import Testing
@testable import PodListData

/// The Swift client of a Library that Rust owns, on populated test profiles that started at schema v4.
@Suite("A Library in the shared engine")
struct SharedLibraryTests {
    typealias Profile = RustUpgradeProfile

    /// The Keychain items of one app, without the Keychain.
    private final class Secrets: CoreSecretsStore {
        private let items = Mutex<[String: String]>([:])
        var accounts: Set<String> { items.withLock { Set($0.keys) } }
        func read(account: String) throws -> String? { items.withLock { $0[account] } }
        func write(account: String, secret: String) throws { items.withLock { $0[account] = secret } }
        func delete(account: String) throws { items.withLock { _ = $0.removeValue(forKey: account) } }
    }

    private static func populated(standalone: Bool = false) async throws -> Profile {
        let profile = try Profile(standalone: standalone)
        try await profile.populate()
        return profile
    }

    @Test("An old Library is upgraded in place, and each cold launch goes on where the last one stopped", arguments: [false, true])
    func launches(standalone: Bool) async throws {
        let profile = try await Self.populated(standalone: standalone)
        let state = try await profile.openSwift().loadState()
        let first = try await SharedLibrary.open(profile.handoff, secrets: Secrets())
        #expect(try first.state() == state)
        try first.edit(.setStar(episodeId: "episode-14", starred: true), at: 900)
        for launch in 0..<3 {
            let library = try await SharedLibrary.open(profile.handoff, secrets: Secrets())
            #expect(try library.state().episodeStates["episode-14"]?.starred == true)
            try library.edit(.createPlaylist(playlistId: "launch-\(launch)", name: "Launch \(launch)", clearOnPlayed: false), at: 910)
        }
        try await first.giveBack()
        let returned = try await profile.openSwift().loadState()
        #expect(returned.playlists.count(where: { $0.id.hasPrefix("launch-") }) == 3 && returned.episodeStates["episode-14"]?.starred == true)
        #expect(throws: CoreFfiError.self) { try first.edit(.setStar(episodeId: "episode-15", starred: true), at: 920) }
    }

    @Test("A Library that was never opened before starts in the shared engine", arguments: [false, true])
    func freshLibrary(standalone: Bool) async throws {
        let profile = try Profile(standalone: standalone)
        let library = try await SharedLibrary.open(profile.handoff, secrets: Secrets())
        try library.edit(.createPlaylist(playlistId: "new", name: "New", clearOnPlayed: true), at: 900)
        try await library.giveBack()
        #expect(try await profile.openSwift().loadState().playlists.contains { $0.id == "new" })
    }

    @Test("Undo and Redo restore what an edit changed, and still do after the Library returns", arguments: [false, true])
    func undo(standalone: Bool) async throws {
        let profile = try await Self.populated(standalone: standalone)
        let library = try await SharedLibrary.open(profile.handoff, secrets: Secrets())
        for change: Change in [
            .setStar(episodeId: "episode-10", starred: true),
            .markPlayed(episodeId: Profile.sharedEpisode, source: .user),
            .markUnplayed(episodeId: "episode-8"),
            .removeEntry(playlistId: Profile.morning, episodeId: "episode-6"),
            .addEntry(playlistId: Profile.morning, episodeId: "episode-13", placement: .next),
            .deleteView(viewId: "view"),
            .deletePlaylist(playlistId: Profile.morning),
        ] {
            let context = Comment(rawValue: "\(change)")
            // As Swift would leave it. Each Operation has its own time, so only what a person sees is compared.
            let before = try library.state()
            let undo = try library.edit(change, at: 1_000)
            let edited = try library.state()
            #expect(Self.visible(edited) != Self.visible(before) && !undo.isEmpty, context)
            #expect(edited == StateRules.apply(before, change: change, at: 1_000), context)
            let redo = try library.undo(undo, at: 1_010)
            #expect(Self.visible(try library.state()).joined(separator: "\n") == Self.visible(before).joined(separator: "\n"), context)
            let again = try library.undo(redo, at: 1_020)
            #expect(Self.visible(try library.state()).joined(separator: "\n") == Self.visible(edited).joined(separator: "\n"), context)
            try library.undo(again, at: 1_030)
            #expect(Self.visible(try library.state()).joined(separator: "\n") == Self.visible(before).joined(separator: "\n"), context)
        }
        if standalone {
            let speed = { try library.podcasts().first { $0.id == "sub-a" }?.playbackSettings.speed }
            let undo = try library.edit(.setSubscriptionOverrides(subscriptionId: "sub-a", playbackSettings: .init(speed: 2), playedThreshold: nil), at: 1_040)
            #expect(try speed() == 2)
            try library.undo(undo, at: 1_050)
            #expect(try speed() == 1.4)
        }
        let undo = try library.edit(.setStar(episodeId: "episode-11", starred: true), at: 1_100)
        try await library.giveBack()
        let db = try profile.openSwift()
        try await db.recordAll(undo.map(\.change), at: 1_110)
        #expect(try await db.loadState().episodeStates["episode-11"]?.starred != true)
    }

    @Test("A step of several edits is recorded, undone and redone whole, with the caller's ids", arguments: [false, true])
    func steps(standalone: Bool) async throws {
        let profile = try await Self.populated(standalone: standalone)
        let library = try await SharedLibrary.open(profile.handoff, secrets: Secrets())
        let before = try library.state()
        let changes: [Change] = [
            .setStar(episodeId: "episode-14", starred: true),
            .markPlayed(episodeId: Profile.sharedEpisode, source: .user),
            .createPlaylist(playlistId: "step", name: "Step", clearOnPlayed: false),
            .addEntry(playlistId: "step", episodeId: "episode-14", placement: .last),
            .deletePlaylist(playlistId: Profile.morning),
        ]
        let ids = changes.indices.map { "step-\($0)" }
        let undo = try library.edit(changes, ids: ids, at: 1_000)
        let edited = try library.state()
        #expect(edited == changes.reduce(before) { StateRules.apply($0, change: $1, at: 1_000) })
        let undoIDs = undo.indices.map { "undo-\($0)" }
        let redo = try library.undo(undo, ids: undoIDs, at: 1_010)
        #expect(Self.visible(try library.state()) == Self.visible(before))
        try library.undo(library.undo(redo, at: 1_020), at: 1_030)
        #expect(Self.visible(try library.state()) == Self.visible(before))

        try await library.giveBack()
        let db = try profile.openSwift()
        let recorded = try await Self.recorded(db, standalone: standalone)
        let step = recorded.filter { $0.id.hasPrefix("step-") }, undone = recorded.filter { $0.id.hasPrefix("undo-") }
        #expect(step.map(\.id) == ids && step.map(\.change) == changes)
        #expect(undone.map(\.id) == undoIDs)
        #expect(Self.visible(try await db.loadState()) == Self.visible(before))
    }

    @Test("A step that fails partway changes nothing, and neither does an Undo", arguments: [false, true])
    func failedSteps(standalone: Bool) async throws {
        let profile = try await Self.populated(standalone: standalone)
        let library = try await SharedLibrary.open(profile.handoff, secrets: Secrets())
        let star = Change.setStar(episodeId: "episode-14", starred: true)
        let sequence = { try library.core.getMeta(key: "nextSequence") }
        func fails(_ write: () throws -> Void) throws {
            let before = try (library.state(), sequence())
            #expect(throws: (any Error).self) { try write() }
            #expect(try library.state() == before.0)
            #expect(try sequence() == before.1)
        }
        try fails { try library.edit([star, .createPlaylist(playlistId: "bad", name: "Default", clearOnPlayed: false)], at: 1_000) }
        try fails { try library.edit([star, .setStar(episodeId: "episode-15", starred: true)], ids: ["same", "same"], at: 1_000) }
        try fails { try library.edit([star], ids: [], at: 1_000) }

        let undo = try library.edit([.createPlaylist(playlistId: "first", name: "First", clearOnPlayed: false),
                                     .renamePlaylist(playlistId: "first", name: "Second"), star], ids: ["a", "b", "c"], at: 1_010)
        try fails { try library.edit([.setStar(episodeId: "episode-15", starred: true), .setStar(episodeId: "episode-16", starred: true)], ids: ["d", "a"], at: 1_020) }
        // The Star would go back first, and then the name that is taken by now.
        try library.edit(.createPlaylist(playlistId: "taken", name: "First", clearOnPlayed: false), at: 1_030)
        try fails { try library.undo(Array(undo.prefix(2)), at: 1_040) }
        // As a whole it deletes the Playlist, so the old name is never seen.
        try library.undo(undo, at: 1_050)
        let state = try library.state()
        #expect(state.playlists.contains { $0.id == "taken" } && !state.playlists.contains { $0.id == "first" })
        #expect(state.episodeStates["episode-14"]?.starred != true)
        try await library.giveBack()
        #expect(try await profile.openSwift().loadState() == state)
    }

    private static func recorded(_ db: LocalDatabase, standalone: Bool) async throws -> [Operation] {
        if !standalone { return try await db.outbox() }
        return try await db.query("SELECT operation FROM local_operation ORDER BY seq")
            .map { try ProtocolJSON.decode(Operation.self, from: $0["operation"]!.string!) }
    }

    private static func visible(_ state: State) -> [String] {
        let playlists = state.playlists.map { playlist in
            "\(playlist.id) \(playlist.entries.map { "\($0.episodeId)@\($0.position)" })"
        }
        let episodes = state.episodeStates.filter { $0.value.starred == true || $0.value.played != nil }
            .map { "\($0.key) \($0.value.starred == true) \($0.value.played != nil)" }.sorted()
        return playlists + episodes + state.views.map(\.id).sorted()
    }

    @Test("Edits made offline survive launches and are sent once, in order, after the server is back")
    func reconnect() async throws {
        let profile = try await Self.populated()
        let pending = try await profile.openSwift().outbox()
        // Nothing listens on this port any more.
        let closed = try { try RustUpgradeServer(library: LibraryPage(cursor: 920, subscriptions: [], episodes: [], more: false), remote: []).api.address }()
        let stars = ["episode-14", "episode-15", "episode-16"]
        for id in stars {
            let library = try await SharedLibrary.open(profile.handoff, secrets: Secrets())
            try library.edit(.setStar(episodeId: id, starred: true), at: 900)
            #expect(throws: CoreFfiError.self) { try library.sync(with: closed, deviceName: "Test") }
            #expect(try library.state().episodeStates[id]?.starred == true)
        }
        let server = try RustUpgradeServer(
            library: LibraryPage(cursor: 920, subscriptions: [], episodes: [], more: false),
            remote: [Operation(id: "remote-late", deviceId: "other-device", sequence: 6, recordedAt: 950,
                               change: .setStar(episodeId: "episode-11", starred: true))])
        let library = try await SharedLibrary.open(profile.handoff, secrets: Secrets())
        for _ in 0..<2 { try library.sync(with: server.api.address, deviceName: "Test") }
        let sent = server.pushed
        #expect(Array(sent.prefix(pending.count)) == pending)
        #expect(sent.dropFirst(pending.count).map(\.change) == stars.map { .setStar(episodeId: $0, starred: true) })
        #expect(sent.map(\.sequence) == Array(0..<Int64(sent.count)))
        let state = try library.state()
        #expect((stars + ["episode-11"]).allSatisfy { state.episodeStates[$0]?.starred == true })
        try await library.giveBack()
        let db = try profile.openSwift()
        #expect(try await db.loadState() == state)
        #expect(try await db.outbox().isEmpty)
        try await SyncClient(db: db, transport: HttpTransport(address: server.api.address)).sync()
        #expect(server.pushed.count == sent.count)
    }

    @Test("Downloads that finish or are deleted while Rust has the Library are right on both sides")
    func downloads() async throws {
        let profile = try await Self.populated()
        let library = try await SharedLibrary.open(profile.handoff, secrets: Secrets())
        try library.update(downloads: DownloadManifest(profile.audio).statuses)
        #expect(try RustUpgradeTests.downloads(library.core) == ["episode-1": true, "episode-10": false])

        let audio = profile.directory.appendingPathComponent("new.mp3")
        try Data(repeating: 3, count: 48).write(to: audio)
        let store = try profile.downloads()
        try await store.importStored(audio, id: "episode-20", bytes: 48)
        try await store.remove("episode-1")
        let statuses = await store.statuses().filter { $0.value.phase == .stored }
        for _ in 0..<2 { try library.update(downloads: statuses) }
        #expect(try RustUpgradeTests.downloads(library.core) == ["episode-10": false, "episode-20": true])
        await store.suspend()
        let manifest = try DownloadManifest(profile.audio)
        try await library.giveBack()
        #expect(try DownloadManifest(profile.audio) == manifest)
        #expect(try AudioFiles(directory: profile.audio).stored("episode-20", bytes: 48) != nil)
    }

    @Test("A standalone Library and a paired one on the same Mac keep their own edits, credentials and Downloads")
    func isolation() async throws {
        let (standalone, paired) = try await (Self.populated(standalone: true), Self.populated())
        let secrets = (Secrets(), Secrets())
        let untouched = try paired.contents()
        let alone = try await SharedLibrary.open(standalone.handoff, secrets: secrets.0)
        try alone.edit(.setStar(episodeId: "episode-14", starred: true), at: 900)
        // One of them in the shared engine doesn't keep Swift from the other.
        #expect(try await paired.openSwift().loadState().episodeStates["episode-14"]?.starred != true)
        #expect(try paired.contents().changed(from: untouched).allSatisfy { $0 == "sync_meta" })

        let server = try RustUpgradeServer(library: LibraryPage(cursor: 920, subscriptions: [], episodes: [], more: false), remote: [])
        #expect(throws: SharedLibraryHandoff.Refused.self) { try alone.sync(with: server.api.address, deviceName: "Test") }
        #expect(server.pushed.isEmpty && secrets.0.accounts.isEmpty)

        let other = try await SharedLibrary.open(paired.handoff, secrets: secrets.1)
        try other.sync(with: server.api.address, deviceName: "Test")
        try other.core.deleteDownload(episodeId: "episode-1")
        #expect(try alone.state().episodeStates["episode-14"]?.starred == true)
        #expect(server.pushed.allSatisfy { $0.change != .setStar(episodeId: "episode-14", starred: true) })
        try await other.giveBack()
        #expect(try AudioFiles(directory: standalone.audio).stored("episode-1", bytes: 64) != nil)
        try await alone.giveBack()
        #expect(try await standalone.openSwift().loadState().episodeStates["episode-14"]?.starred == true)
        #expect(try await paired.openSwift().loadState().episodeStates["episode-14"]?.starred != true)
    }

    // MARK: Rehearsals

    @Test("A rehearsal finds both clients read the same Library, and leaves it with Swift", arguments: [false, true])
    func rehearsal(standalone: Bool) async throws {
        let profile = try await Self.populated(standalone: standalone)
        let state = try await profile.openSwift().loadState()
        #expect(try await profile.handoff.rehearse().differences == [])
        #expect(try await profile.openSwift().loadState() == state)
        #expect(try FileManager.default.contentsOfDirectory(atPath: profile.directory.path).filter { $0.contains(".rust") || $0.contains(".abandoned") } == [])
    }

    /// A paired app also opens the Standalone Library, to see whether it can be brought over.
    @Test("A Library that nobody used yet can be rehearsed", arguments: [false, true])
    func rehearsalOfAnEmptyLibrary(standalone: Bool) async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let handoff = SharedLibraryHandoff(library: directory.appendingPathComponent("new.sqlite").path, audio: directory.appendingPathComponent("Audio"), standalone: standalone)
        #expect(try await handoff.rehearse().differences == [])
        #expect(try await handoff.rehearse().differences == [])
        #expect(try !FileManager.default.contentsOfDirectory(atPath: directory.path).contains { $0.contains(".rust") || $0.contains(".abandoned") })
    }

    @Test("A rehearsal that can't run leaves the Library open to Swift, and never deletes a copy from a real loan")
    func failedRehearsal() async throws {
        let profile = try await Self.populated()
        let backup = try profile.crashCopy()
        let before = try profile.contents()
        var handoff = profile.handoff
        handoff.freeSpace = { _ in 0 }
        await #expect(throws: SharedLibraryHandoff.Refused.self) { try await handoff.rehearse() }
        #expect(try profile.contents() == before)

        try profile.handoff.lend()
        try SharedLibraryHandoff.remove(profile.path)
        for file in ["", "-wal"] where SharedLibraryHandoff.exists(backup.path + file) {
            try FileManager.default.copyItem(atPath: backup.path + file, toPath: profile.path + file)
        }
        let copy = try profile.lentContents()
        await #expect(throws: SharedLibraryHandoff.Refused.self) { try await profile.handoff.rehearse() }
        #expect(try profile.lentContents() == copy)
        _ = try profile.openSwift()
    }
}
