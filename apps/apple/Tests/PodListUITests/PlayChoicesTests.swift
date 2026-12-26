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
        func update(to version: Int) { self.version = version }
        func request(method: String, path: String, body: String?) async throws -> String {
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
}
