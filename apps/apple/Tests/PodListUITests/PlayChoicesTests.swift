import Foundation
import PodListData
import PodListDomain
@testable import PodListUI
import Testing

/// The Play choices that all Devices share: docs/protocol/client-duties.md, "Play choices".
@MainActor @Suite("Play choices")
struct PlayChoicesTests {
    private static func defaults() -> UserDefaults { UserDefaults(suiteName: "PodListPlayChoices-" + UUID().uuidString)! }

    /// Applies what is pushed, as a server does. `pushed` has only the Play choices.
    private actor Server: SyncTransport {
        var version: Int, state: State, pushed: [Change] = []
        private var seen = Set<String>()
        init(version: Int, choices: PlayChoices? = nil) {
            self.version = version
            state = State.initial(); state.playChoices = choices
        }
        /// `choices` are another Device's.
        func update(to version: Int, choices: PlayChoices? = nil) { self.version = version; if let choices { state.playChoices = choices } }
        var asked = 0, offline = false
        func cut(_ offline: Bool) { self.offline = offline }
        func request(method: String, path: String, body: String?) async throws -> String {
            if path == "/api/health" { asked += 1 }
            if offline { throw URLError(.notConnectedToInternet) }
            switch path {
            case "/api/health": return #"{"status":"ok","protocolVersion":\#(version)}"#
            case "/api/devices": return body!
            case "/api/sync/push":
                struct Push: Decodable { let operations: [PodListDomain.Operation] }
                let operations = try ProtocolJSON.decode(Push.self, from: body!).operations
                pushed += operations.filter { !seen.contains($0.id) }.map(\.change).filter { if case .setPlayChoices = $0 { true } else { false } }
                (state, seen) = { ($0.state, $0.applied) }(StateRules.replay(state, operations: operations, applied: seen))
                return #"{"accepted":\#(operations.count),"cursor":\#(8 + seen.count)}"#
            case let p where p.hasPrefix("/api/sync/pull"):
                return try ProtocolJSON.encode(PullPage(cursor: Int64(8 + seen.count), snapshot: state, operations: []))
            default: return try ProtocolJSON.encode(LibraryPage(cursor: 9, subscriptions: [], episodes: [], more: false))
            }
        }
    }

    private func connected(_ server: Server, _ defaults: UserDefaults) async throws -> ApplicationModel {
        let db = try LocalDatabase(path: ":memory:")
        let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db },
                                   transportFactory: { _ in server }, defaults: defaults)
        app.serverInput = "https://example.com"
        await app.connect()
        return app
    }

    /// Launches again with the same Library.
    private func relaunched(_ server: Server, _ db: LocalDatabase, _ defaults: UserDefaults) -> ApplicationModel {
        let store = MemoryConnectionStore(); store.currentOrigin = "https://example.com"
        return ApplicationModel(store: store, automaticSync: false, databaseFactory: { _ in db }, transportFactory: { _ in server }, defaults: defaults)
    }
    private func until(_ met: () async -> Bool) async throws { for _ in 0..<200 where await !met() { try await Task.sleep(for: .milliseconds(5)) } }
    private static let others = PlayChoices(playPlacement: .beforeCurrent, playlistPlay: .top)

    @Test func aChoiceMadeHereIsCarriedOverOnce() async throws {
        let defaults = Self.defaults()
        defaults.set("top", forKey: PlayPlacement.preference)
        let server = Server(version: 13)
        let app = try await connected(server, defaults)
        #expect(app.playChoices.placement == .top && app.playChoices.scope == .allDevices)
        await app.sync()
        #expect(await server.pushed == [.setPlayChoices(choices: PlayChoices(playPlacement: .top), ifUnset: true)])
        await app.sync()
        #expect(app.playChoices.own == PlayChoices() && app.playChoices.placement == .top)
        #expect(app.editing?.status == nil)
        #expect(await server.pushed.count == 1)
        app.disconnect()
    }

    @Test func anotherDevicesChoiceWinsAndIsToldOnce() async throws {
        let defaults = Self.defaults()
        defaults.set("top", forKey: PlayPlacement.preference)
        defaults.set(true, forKey: ContextReplay.preference)
        let server = Server(version: 13, choices: PlayChoices(playPlacement: .beforeCurrent, resumeContext: false))
        let app = try await connected(server, defaults)
        await app.sync()
        #expect(app.playChoices.placement == .beforeCurrent && !app.playChoices.resumeContext)
        #expect(app.editing?.status == "Play puts an Episode is now “Before the current Episode” and Resume with context is now off, as on your other devices.")
        #expect(app.playChoices.own == PlayChoices())
        #expect(await server.pushed.isEmpty)
        app.disconnect()
    }

    @Test func aDefaultThatNobodyTouchedIsNotCarried() async throws {
        let server = Server(version: 13)
        let app = try await connected(server, Self.defaults())
        await app.sync()
        #expect(await server.pushed.isEmpty)
        #expect(app.playChoices.placement == .beforeCurrent && app.playChoices.playlistPlay == .keep && !app.playChoices.resumeContext)
        app.disconnect()
    }

    @Test func anOlderServerLeavesTheChoiceOnThisDevice() async throws {
        let defaults = Self.defaults(), server = Server(version: 12)
        let app = try await connected(server, defaults)
        #expect(app.playChoices.scope == .thisDevice)
        app.choose(PlayChoices(playlistPlay: .top))
        #expect(app.playChoices.playlistPlay == .top && defaults.string(forKey: PlaylistPlay.preference) == "top")
        await app.sync()
        #expect(await server.pushed.isEmpty && app.syncError == nil)
        // The server is updated: the choice comes along.
        await server.update(to: 13)
        await app.sync(); await app.sync(); await app.sync()
        #expect(app.playChoices.scope == .allDevices && app.playChoices.playlistPlay == .top)
        #expect(await server.pushed == [.setPlayChoices(choices: PlayChoices(playlistPlay: .top), ifUnset: true)])
        #expect(defaults.string(forKey: PlaylistPlay.preference) == nil)
        app.disconnect()
    }

    @Test func aChangeIsMadeForAllDevices() async throws {
        let server = Server(version: 13)
        let app = try await connected(server, Self.defaults())
        app.choose(PlayChoices(resumeContext: true))
        for _ in 0..<200 where !app.playChoices.resumeContext { try await Task.sleep(for: .milliseconds(5)) }
        #expect(app.playChoices.resumeContext)
        await app.sync()
        #expect(await server.pushed == [.setPlayChoices(choices: PlayChoices(resumeContext: true), ifUnset: false)])
        app.disconnect()
    }

    // MARK: The server is updated while this app knows the older one

    @Test func anUpdateIsNoticedAtTheNextLaunch() async throws {
        let db = try LocalDatabase(path: ":memory:"), server = Server(version: 12), defaults = Self.defaults()
        let before = relaunched(server, db, defaults)
        await before.start()
        #expect(before.playChoices.scope == .thisDevice)
        await before.sync(); await before.sync()
        #expect(await server.asked == 1, "once, and not at every sync")
        await before.shutdownPlayback()
        await server.update(to: 13)
        let after = relaunched(server, db, defaults)
        await after.start()
        #expect(after.playChoices.scope == .allDevices)
        #expect(after.playChoices.help("Help.") == "Help. The same on all your devices.")
        await after.shutdownPlayback()
    }

    @Test func anotherDevicesChoiceShowsThatTheServerWasUpdated() async throws {
        let server = Server(version: 12), app = try await connected(server, Self.defaults())
        await server.update(to: 13, choices: Self.others)
        await app.sync()
        #expect(app.playChoices.scope == .allDevices && app.playChoices.playlistPlay == .top)
        // The version is known for edits, too.
        app.choose(PlayChoices(playlistPlay: .keep))
        try await until { app.playChoices.playlistPlay == .keep }
        await app.sync()
        #expect(await server.pushed == [.setPlayChoices(choices: PlayChoices(playlistPlay: .keep), ifUnset: false)])
        app.disconnect()
    }

    @Test func aChoiceMadeBeforeTheUpdateIsNoticedCountsForAllDevices() async throws {
        let defaults = Self.defaults(), server = Server(version: 12), app = try await connected(server, defaults)
        await server.update(to: 13, choices: Self.others)
        app.choose(PlayChoices(playPlacement: .top))
        #expect(app.playChoices.placement == .top)
        try await until { app.playChoices.scope == .allDevices && app.playChoices.own == PlayChoices() }
        #expect(app.playChoices.placement == .top)
        await app.sync(); await app.sync()
        #expect(await server.pushed == [.setPlayChoices(choices: PlayChoices(playPlacement: .top), ifUnset: false)])
        #expect(app.playChoices.placement == .top && app.playChoices.playlistPlay == .top && app.editing?.status == nil)
        app.disconnect()
    }

    /// The choice waits for the server, also when the app is quit meanwhile. One from before stays one that can lose.
    @Test func aChoiceMadeOfflineBeforeTheUpdateIsNoticedIsKept() async throws {
        let db = try LocalDatabase(path: ":memory:"), server = Server(version: 12), defaults = Self.defaults()
        defaults.set("keep", forKey: PlaylistPlay.preference)
        let before = relaunched(server, db, defaults)
        await before.start()
        await server.update(to: 13, choices: Self.others); await server.cut(true)
        before.choose(PlayChoices(playPlacement: .top))
        await before.sync()
        #expect(before.playChoices.placement == .top)
        await before.shutdownPlayback()
        await server.cut(false)
        let after = relaunched(server, db, defaults)
        await after.start()
        #expect(after.playChoices.placement == .top)
        await after.sync(); await after.sync()
        #expect(await server.pushed == [.setPlayChoices(choices: PlayChoices(playPlacement: .top), ifUnset: false)])
        #expect(after.playChoices.placement == .top && after.playChoices.playlistPlay == .top && after.playChoices.own == PlayChoices())
        await after.shutdownPlayback()
    }
}
