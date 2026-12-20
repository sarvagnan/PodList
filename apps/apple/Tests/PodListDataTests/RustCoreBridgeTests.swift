import Foundation
import PodListCore
import PodListDomain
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
    @Test("Pure domain functions and Mentions delegate to podlist-core")
    func domainBridgeRoundTrip() throws {
        #expect(coreProtocolVersion() == 12)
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
