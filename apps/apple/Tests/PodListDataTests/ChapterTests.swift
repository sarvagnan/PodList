import Foundation
import Testing
import ProtocolTestSupport
import PodListDomain
@testable import PodListData

private func id3Tag(version: UInt8 = 3) -> Data {
    func big(_ n: Int) -> [UInt8] { [UInt8((n >> 24) & 255), UInt8((n >> 16) & 255), UInt8((n >> 8) & 255), UInt8(n & 255)] }
    func safe(_ n: Int) -> [UInt8] { [UInt8((n >> 21) & 127), UInt8((n >> 14) & 127), UInt8((n >> 7) & 127), UInt8(n & 127)] }
    func frame(_ name: String, _ body: [UInt8]) -> [UInt8] { Array(name.utf8) + (version == 4 ? safe(body.count) : big(body.count)) + [0, 0] + body }
    let title = frame("TIT2", [3] + Array("Chapter Two".utf8))
    let body = Array("id".utf8) + [0] + big(60_000) + big(120_000) + big(0) + big(0) + title
    let chapter = frame("CHAP", body)
    return Data(Array("ID3".utf8) + [version, 0, 0] + safe(chapter.count) + chapter)
}
@Test(arguments: try Fixtures.document("id3-chapters.json")["cases"].array)
func sharedID3ChapterProbe(_ vector: JSON) throws {
    let data = try #require(Data(base64Encoded: vector["base64"].string))
    #expect(try ID3Chapters.parse(data) == vector["chapters"].decode([Chapter].self))
}

private struct ChapterTransport: SyncTransport {
    var offline: Bool
    func request(method: String, path: String, body: String?) async throws -> String {
        if offline { throw URLError(.notConnectedToInternet) }
        #expect(path == "/api/episodes/e/chapters")
        return #"[{"start":0,"title":"Server chapter","artwork":null,"url":null}]"#
    }
}
@Test func chapterResolutionUsesServerThenLocalID3Offline() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let origin = URL(string: "https://server")!
    let server = try await ChapterResolver.resolve(episodeID: "e", origin: origin, database: db, transport: ChapterTransport(offline: false))
    #expect(server.first?.title == "Server chapter")
    let file = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: file) }
    try id3Tag().write(to: file)
    let local = try await ChapterResolver.resolve(episodeID: "e", origin: origin, database: db, stored: file, transport: ChapterTransport(offline: true))
    #expect(local.first?.start == 60)
    #expect(AudioSource.proxy(origin, episodeID: "a/b").absoluteString == "https://server/api/episodes/a%2Fb/audio")
}

private actor PublisherChaptersFixture: PublisherReader {
    var offline = false
    var reads: [String] = []
    var json = #"{"chapters":[{"startTime":60,"title":"Second","img":"https://publisher/art.png"},{"startTime":-1,"title":"First"},{"startTime":20,"toc":false}]}"#
    func setOffline(_ value: Bool) { offline = value }
    func setJSON(_ value: String) { json = value }
    func read(_ url: URL) async throws -> Data {
        reads.append(url.absoluteString)
        if offline { throw URLError(.notConnectedToInternet) }
        return url.path.hasSuffix("json") ? Data(json.utf8) : id3Tag()
    }
    func readPrefix(_ url: URL, bytes: Int) async throws -> Data {
        #expect(bytes == ID3Chapters.initialProbeBytes)
        return try await read(url)
    }
}
private func chapterDatabase() async throws -> LocalDatabase {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.ensureState()
    let sub = Subscription(id: "s", feedUrl: "https://publisher/rss", title: "Podcast", author: nil, description: nil, artwork: nil, subscribedAt: 0, unsubscribedAt: nil, playedThreshold: nil, playbackSettings: .init())
    let ep = Episode(id: "e", subscriptionId: "s", guid: "g", title: "Episode", description: "", published: 0, duration: 100,
                     audioUrl: "https://publisher/audio.mp3", artwork: nil, chapters: [], audioUpdatedAt: nil)
    try await db.upsertLibrary(subscriptions: [sub], episodes: [ep])
    try await db.execute("UPDATE episode SET chapters_url = 'https://publisher/chapters.json' WHERE id = 'e'")
    return db
}
@Test func standalonePublisherJSONChaptersCacheAndWorkOffline() async throws {
    let db = try await chapterDatabase(), publisher = PublisherChaptersFixture()
    let chapters = try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, publisher: publisher)
    #expect(chapters.map(\.start) == [0, 60])
    #expect(chapters.last?.artwork?.url == "https://publisher/art.png")
    #expect(await publisher.reads.count == 1)
    await publisher.setOffline(true)
    #expect(try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, publisher: publisher) == chapters)
    #expect(await publisher.reads.count == 1)
}
@Test func standaloneStreamedID3FallbackAndFailedLookupsRetry() async throws {
    let db = try await chapterDatabase(), publisher = PublisherChaptersFixture()
    await publisher.setOffline(true)
    await #expect(throws: ChapterResolver.ChapterLookupFailure.self) {
        try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, publisher: publisher)
    }
    #expect(try await db.query("SELECT chapters_fetched_at FROM episode").first?["chapters_fetched_at"] == .null)
    await publisher.setOffline(false); await publisher.setJSON(#"{"chapters":[]}"#)
    let chapters = try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, publisher: publisher)
    #expect(chapters.first?.title == "Chapter Two")
    let count = await publisher.reads.count
    #expect(try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, publisher: publisher) == chapters)
    #expect(await publisher.reads.count == count)
}

@Test func catalogueRefreshKeepsChapterCacheUntilAudioIsReplaced() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.ensureState()
    let source = try await chapterDatabase().readCatalogueFixture()
    try await db.upsertLibrary(subscriptions: source.subscriptions, episodes: source.episodes)
    let chapters = try await ChapterResolver.resolve(episodeID: "e", origin: URL(string: "https://server"), database: db, transport: ChapterTransport(offline: false))
    try await db.upsertLibrary(subscriptions: source.subscriptions, episodes: source.episodes)
    #expect(try await db.readCatalogueFixture().episodes.first?.chapters == chapters)
    #expect(try await ChapterResolver.resolve(episodeID: "e", origin: URL(string: "https://server"), database: db, transport: ChapterTransport(offline: true)) == chapters)
    var replaced = source.episodes[0]; replaced.audioUpdatedAt = 100
    try await db.upsertLibrary(subscriptions: [], episodes: [replaced])
    #expect(try await db.readCatalogueFixture().episodes.first?.chapters.isEmpty == true)
    #expect(try await db.query("SELECT chapters_fetched_at FROM episode").first?["chapters_fetched_at"] == .null)
}

@Test func storedFileAnswersWithoutReadingThePublishersAudio() async throws {
    let db = try await chapterDatabase(), publisher = PublisherChaptersFixture()
    await publisher.setJSON(#"{"chapters":[]}"#)
    let file = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: file) }
    // A file without ID3 Chapters is still the Episode's audio: the answer is none, and final.
    try Data(count: 64).write(to: file)
    #expect(try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, stored: file, publisher: publisher).isEmpty)
    #expect(await publisher.reads == ["https://publisher/chapters.json"])
    #expect(try await db.query("SELECT chapters_fetched_at FROM episode").first?["chapters_fetched_at"] != .null)
    #expect(try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, stored: file, publisher: publisher).isEmpty)
    #expect(await publisher.reads.count == 1)
}

private actor CountingChapterTransport: SyncTransport {
    var offline = false
    var requests = 0
    var body = #"[{"start":0,"title":"Server chapter","artwork":null,"url":null}]"#
    func set(offline: Bool = false, body: String) { self.offline = offline; self.body = body }
    func request(method: String, path: String, body: String?) async throws -> String {
        requests += 1
        if offline { throw URLError(.notConnectedToInternet) }
        return self.body
    }
}
private func connectedChapterDatabase() async throws -> LocalDatabase {
    let db = try LocalDatabase(path: ":memory:")
    try await db.ensureState()
    let source = try await chapterDatabase().readCatalogueFixture()
    try await db.upsertLibrary(subscriptions: source.subscriptions, episodes: source.episodes)
    return db
}
private func storedFile(_ data: Data) throws -> URL {
    let file = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try data.write(to: file)
    return file
}
private func fetchedAt(_ db: LocalDatabase) async throws -> SQLValue? {
    try await db.query("SELECT chapters_fetched_at FROM episode").first?["chapters_fetched_at"]
}

@Test func connectedStoredFileWithChaptersAnswersWithoutTheServer() async throws {
    let db = try await connectedChapterDatabase(), server = CountingChapterTransport()
    let file = try storedFile(id3Tag()); defer { try? FileManager.default.removeItem(at: file) }
    let chapters = try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, stored: file, transport: server)
    #expect(chapters.map(\.title) == ["Chapter Two"])
    #expect(await server.requests == 0)
    #expect(try await fetchedAt(db) != .null)
}
@Test func connectedStoredFileWithoutChaptersAsksTheServerOnce() async throws {
    let db = try await connectedChapterDatabase(), server = CountingChapterTransport()
    let file = try storedFile(Data(count: 64)); defer { try? FileManager.default.removeItem(at: file) }
    let chapters = try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, stored: file, transport: server)
    #expect(chapters.map(\.title) == ["Server chapter"])
    #expect(await server.requests == 1)
    #expect(try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, stored: file, transport: server) == chapters)
    #expect(await server.requests == 1)
}
@Test func connectedDefiniteNoneIsSavedAndNotAskedAgain() async throws {
    let db = try await connectedChapterDatabase(), server = CountingChapterTransport()
    await server.set(body: "[]")
    let file = try storedFile(Data(count: 64)); defer { try? FileManager.default.removeItem(at: file) }
    #expect(try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, stored: file, transport: server).isEmpty)
    #expect(try await fetchedAt(db) != .null)
    #expect(try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, stored: file, transport: server).isEmpty)
    #expect(await server.requests == 1)
}
@Test func connectedSavedChaptersAnswerWithoutTheFileOrServer() async throws {
    let db = try await connectedChapterDatabase(), server = CountingChapterTransport()
    let saved = #"[{"start":0,"title":"Saved","artwork":{"url":"https://publisher/art.png"},"url":"https://publisher/link"}]"#
    try await db.execute("UPDATE episode SET chapters = ? WHERE id = 'e'", [.text(saved)])
    let file = try storedFile(id3Tag()); defer { try? FileManager.default.removeItem(at: file) }
    let chapters = try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, stored: file, transport: server)
    #expect(chapters.map(\.title) == ["Saved"])
    #expect(chapters.first?.artwork?.url == "https://publisher/art.png")
    #expect(await server.requests == 0)
    #expect(try await db.query("SELECT chapters FROM episode").first?["chapters"] == .text(saved))
}
@Test func connectedStreamedLookupAsksTheServerOnce() async throws {
    let db = try await connectedChapterDatabase(), server = CountingChapterTransport()
    let chapters = try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, transport: server)
    #expect(chapters.map(\.title) == ["Server chapter"])
    #expect(await server.requests == 1)
    #expect(try await fetchedAt(db) != .null)
}
@Test func connectedUnreadableFileTakesTheServersChapters() async throws {
    let db = try await connectedChapterDatabase(), server = CountingChapterTransport()
    let missing = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    let chapters = try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, stored: missing, transport: server)
    #expect(chapters.map(\.title) == ["Server chapter"])
    #expect(try await fetchedAt(db) != .null)
}
@Test func connectedUnreadableFileAndUnreachableServerRetry() async throws {
    let db = try await connectedChapterDatabase(), server = CountingChapterTransport()
    let missing = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    // The server has none, but the file couldn't be asked: not an answer.
    await server.set(body: "[]")
    await #expect(throws: ChapterResolver.ChapterLookupFailure.self) {
        try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, stored: missing, transport: server)
    }
    #expect(try await fetchedAt(db) == .null)
    await server.set(offline: true, body: "[]")
    await #expect(throws: ChapterResolver.ChapterLookupFailure.self) {
        try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, stored: missing, transport: server)
    }
    #expect(try await fetchedAt(db) == .null)
    // The file read but the server could not be asked: still not an answer.
    let file = try storedFile(Data(count: 64)); defer { try? FileManager.default.removeItem(at: file) }
    await #expect(throws: ChapterResolver.ChapterLookupFailure.self) {
        try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, stored: file, transport: server)
    }
    #expect(try await fetchedAt(db) == .null)
}

private func paddedID3Tag(version: UInt8 = 3, paddingBytes: Int, footer: Bool = false) -> Data {
    func big(_ n: Int) -> [UInt8] { [UInt8((n >> 24) & 255), UInt8((n >> 16) & 255), UInt8((n >> 8) & 255), UInt8(n & 255)] }
    func safe(_ n: Int) -> [UInt8] { [UInt8((n >> 21) & 127), UInt8((n >> 14) & 127), UInt8((n >> 7) & 127), UInt8(n & 127)] }
    func frame(_ name: String, _ body: [UInt8]) -> [UInt8] { Array(name.utf8) + (version == 4 ? safe(body.count) : big(body.count)) + [0, 0] + body }
    let apic = paddingBytes > 0 ? frame("APIC", [UInt8](repeating: 0xAA, count: paddingBytes)) : []
    let title = frame("TIT2", [3] + Array("Late Chapter".utf8))
    let body = Array("late".utf8) + [0] + big(90_000) + big(180_000) + big(0) + big(0) + title
    let chapter = frame("CHAP", body)
    let payload = apic + chapter
    let flags: UInt8 = (version == 4 && footer) ? 0x10 : 0
    let header = Array("ID3".utf8) + [version, 0, flags] + safe(payload.count)
    let footerBytes = (version == 4 && footer) ? Array("3DI".utf8) + [version, 0, flags] + safe(payload.count) : []
    return Data(header + payload + footerBytes)
}

private actor TwoStageProbePublisher: PublisherReader {
    struct Request: Equatable, Sendable { let offset: Int; let length: Int }
    let audio: Data
    var requests: [Request] = []
    init(audio: Data) { self.audio = audio }
    func read(_ url: URL) async throws -> Data {
        if url.path.hasSuffix("json") { return Data(#"{"chapters":[]}"#.utf8) }
        return audio
    }
    func readPrefix(_ url: URL, bytes: Int) async throws -> Data {
        requests.append(Request(offset: 0, length: bytes))
        return Data(audio.prefix(bytes))
    }
    func readRange(_ url: URL, offset: Int, length: Int) async throws -> Data {
        requests.append(Request(offset: offset, length: length))
        guard offset < audio.count else { return Data() }
        return Data(audio.dropFirst(offset).prefix(length))
    }
}

@Test func id3TagSizeParsesV23V24FooterAndRejectsUnsupportedHeaders() {
    #expect(ID3Chapters.tagSize(Data("RIFF0000WAVE".utf8)) == nil)
    #expect(ID3Chapters.tagSize(Data([0x49, 0x44, 0x33, 2, 0, 0, 0, 0, 0, 10])) == nil) // v2.2 unsupported
    #expect(ID3Chapters.tagSize(Data([0x49, 0x44, 0x33, 3, 0, 0x80, 0, 0, 0, 10])) == nil) // unsync flag unsupported
    #expect(ID3Chapters.tagSize(Data([0x49, 0x44, 0x33, 3, 0, 0, 0x80, 0, 0, 10])) == nil) // invalid syncsafe MSB
    let small = id3Tag(version: 3)
    #expect(ID3Chapters.tagSize(small) == small.count)
    let v4Footer = paddedID3Tag(version: 4, paddingBytes: 100, footer: true)
    #expect(ID3Chapters.tagSize(v4Footer) == v4Footer.count)
}

@Test func twoStageID3ProbeStopsAfterStage1ForNonID3AndSmallTags() async throws {
    // Non-ID3 (e.g. M4A/MP4): 16 KiB Stage 1 only, zero Stage 2 requests.
    let db1 = try await chapterDatabase()
    let nonID3 = TwoStageProbePublisher(audio: Data(repeating: 0x00, count: 128 * 1024))
    #expect(try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db1, publisher: nonID3).isEmpty)
    #expect(await nonID3.requests == [.init(offset: 0, length: ID3Chapters.initialProbeBytes)])

    // Small ID3 tag (< 16 KiB): 16 KiB Stage 1 only, zero Stage 2 requests, chapters extracted.
    let db2 = try await chapterDatabase()
    let smallAudio = id3Tag(version: 3) + Data(repeating: 0xFF, count: 64 * 1024)
    let small = TwoStageProbePublisher(audio: smallAudio)
    let chapters = try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db2, publisher: small)
    #expect(chapters.map(\.title) == ["Chapter Two"])
    #expect(await small.requests == [.init(offset: 0, length: ID3Chapters.initialProbeBytes)])
}

@Test func twoStageID3ProbeFetchesExactRemainderForLargeTagAndCapsAtMax() async throws {
    // Large ID3 tag (~40 KiB): Stage 1 (16 KiB) + Stage 2 (exact remaining bytes up to tagSize).
    let db1 = try await chapterDatabase()
    let largeTag = paddedID3Tag(version: 3, paddingBytes: 40_000)
    let largePublisher = TwoStageProbePublisher(audio: largeTag + Data(repeating: 0xFF, count: 100_000))
    let chapters = try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db1, publisher: largePublisher)
    #expect(chapters.map(\.title) == ["Late Chapter"])
    #expect(chapters.first?.start == 90)
    #expect(await largePublisher.requests == [
        .init(offset: 0, length: ID3Chapters.initialProbeBytes),
        .init(offset: ID3Chapters.initialProbeBytes, length: largeTag.count - ID3Chapters.initialProbeBytes)
    ])

    // Huge ID3 tag (> 512 KiB): Stage 2 is capped at ID3Chapters.probeBytes (512 KiB).
    let db2 = try await chapterDatabase()
    let hugeTag = paddedID3Tag(version: 4, paddingBytes: 600_000)
    let hugePublisher = TwoStageProbePublisher(audio: hugeTag)
    _ = try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db2, publisher: hugePublisher)
    #expect(await hugePublisher.requests == [
        .init(offset: 0, length: ID3Chapters.initialProbeBytes),
        .init(offset: ID3Chapters.initialProbeBytes, length: ID3Chapters.probeBytes - ID3Chapters.initialProbeBytes)
    ])
}
