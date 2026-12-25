import Foundation
import PodListCore
import PodListDomain
import ProtocolTestSupport
import Testing

private final class InMemoryCoreSecrets: CoreSecretsStore, @unchecked Sendable {
    private var map: [String: String] = [:]
    private let lock = NSLock()

    func read(account: String) throws -> String? {
        lock.withLock { map[account] }
    }

    func write(account: String, secret: String) throws {
        lock.withLock { map[account] = secret }
    }

    func delete(account: String) throws {
        lock.withLock { _ = map.removeValue(forKey: account) }
    }
}

@Suite("Rust Core UniFFI Bridge")
struct RustCoreBridgeTests {
    @Test("Play choices from before they were shared follow the shared rules",
          arguments: try Fixtures.document("play-choices.json")["cases"].array)
    func playChoices(_ vector: JSON) throws {
        let expected = vector["expected"]
        let settled = try PlayChoices.settle(shared: vector["shared"] == .null ? nil : vector["shared"].decode(),
                                             own: vector["own"].decode())
        #expect(try settled.carry == (expected["carry"] == .null ? nil : expected["carry"].decode()))
        #expect(try settled.now == expected["now"].decode())
        #expect(settled.replaced.count == expected["replaced"].array.count)
    }

    @Test("The Playing Device follows the shared rules",
          arguments: try Fixtures.document("playing-device.json")["cases"].array)
    func playingDevice(_ vector: JSON) throws {
        let device = try Fixtures.document("playing-device.json")["device"]
        let rules = CorePlayingRules(deviceId: device["deviceId"].string, instance: device["instance"].string)
        for (index, step) in vector["steps"].array.enumerated() {
            let input = step.object.filter { $0.key == "event" || $0.key == "news" }
            let encoded = String(decoding: try JSONEncoder().encode(JSON.object(input)), as: UTF8.self)
            let answer = try rules.stepJson(at: step["at"].int, input: encoded)
            let actual = try JSONDecoder().decode(JSON.self, from: Data(answer.utf8))
            #expect(same(actual["effects"], step["effects"]), "step \(index) of \(vector["name"].string)")
            #expect(same(actual["requests"], step["requests"]), "step \(index) of \(vector["name"].string)")
            for (key, expected) in step.object["view"]?.object ?? [:] {
                #expect(same(actual["view"][key], expected), "step \(index) of \(vector["name"].string): \(key)")
            }
        }
    }

    /// Positions are the result of a calculation.
    private func same(_ a: JSON, _ b: JSON) -> Bool {
        switch (a, b) {
        case let (.number(a), .number(b)): abs(a - b) < 1e-6
        case let (.array(a), .array(b)): a.count == b.count && zip(a, b).allSatisfy(same)
        case let (.object(a), .object(b)):
            a.count == b.count && a.allSatisfy { key, value in b[key].map { same(value, $0) } ?? false }
        default: a == b
        }
    }

    @Test("A press on a Standalone Device just plays here", .timeLimit(.minutes(1)))
    func playingWithoutAServer() async throws {
        final class Host: CorePlayingHost, Sendable {
            let effects: AsyncStream<CorePlayingEffect>.Continuation
            init(_ effects: AsyncStream<CorePlayingEffect>.Continuation) { self.effects = effects }
            func perform(effect: CorePlayingEffect) { effects.yield(effect) }
            func show(view _: CorePlayingView) {}
            func syncWanted() {}
        }
        let (effects, continuation) = AsyncStream.makeStream(of: CorePlayingEffect.self)
        let library = try CoreLibrary.openInMemory(secrets: InMemoryCoreSecrets())
        let playing = try library.playing(server: nil, deviceId: "mac", host: Host(continuation))
        let item = CorePlayingItem(episodeId: "e", playlistId: nil, position: 12, duration: nil, speed: 1.5,
                                   sleep: .after(remainingSeconds: 60))
        playing.send(event: .press(button: .playEntry(item: item), canAsk: true, exact: false))
        var iterator = effects.makeAsyncIterator()
        #expect(await iterator.next() == .start(item: item, picked: true))
        #expect(playing.view().available == false)
        playing.stop()
    }

    @Test("Pure domain functions and Mentions delegate to podlist-core")
    func domainBridgeRoundTrip() throws {
        #expect(coreProtocolVersion() == 13)
        #expect(Mentions.fold("Café Résumé") == "cafe resume")
        #expect(Mentions.fold("Straße") == "strasse")
        #expect(coreRequiredProtocolVersion(tags: ["SetAudioSettings"]) == 12)
        #expect(coreIsFinished(position: 95, duration: 100, threshold: 10))

        let linkJson = coreParsePodlistLinkJson(raw: "podlist://playlist/morning")
        #expect(linkJson?.contains("\"playlist\"") == true)
        #expect(linkJson?.contains("\"morning\"") == true)

        let opmlXml = try coreWriteOpmlXml(
            podcastsJson: #"[{"feedUrl":"https://example.com/feed.xml","title":"Deep Field"}]"#
        )
        let parsedOpml = try coreParseOpmlBytesJson(bytes: Data(opmlXml.utf8))
        #expect(parsedOpml.contains("Deep Field"))
        #expect(parsedOpml.contains("https://example.com/feed.xml"))
    }

    @Test("Stateful CoreLibrary SQLite store and host secrets callback work across UniFFI")
    func statefulCoreLibraryRoundTrip() throws {
        let secrets = InMemoryCoreSecrets()
        let library = try CoreLibrary.openInMemory(secrets: secrets)

        let stateAfterStar = try library.recordEditJson(
            deviceId: "mac-test-1",
            changeJson: #"{"_tag":"SetStar","episodeId":"ep-99","starred":true}"#,
            at: 1_700_000_000_000,
            standalone: true
        )
        #expect(stateAfterStar.contains("\"ep-99\""))
        #expect(stateAfterStar.contains("\"starred\":true"))

        let reloaded = try library.loadStateJson()
        #expect(reloaded.contains("\"ep-99\""))

        let exportedOpml = try library.exportOpmlXml()
        #expect(exportedOpml.contains("<opml"))
    }
}
