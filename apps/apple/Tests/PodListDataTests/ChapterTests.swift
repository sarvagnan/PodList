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
    // A tag that ends early isn't read at all: its Chapters wouldn't be all of them.
    if vector["name"].string == "truncated CHAP" {
        #expect(throws: (any Error).self) { try ID3Chapters.parse(data, audioURL: "https://publisher/audio.mp3") }
        return
    }
    #expect(try ID3Chapters.parse(data, audioURL: "https://publisher/audio.mp3").chapters == vector["chapters"].decode([Chapter].self))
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
    // The feed has no picture for it, so the audio was asked for its cover too.
    #expect(await publisher.reads == ["https://publisher/chapters.json", "https://publisher/audio.mp3"])
    await publisher.setOffline(true)
    #expect(try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, publisher: publisher) == chapters)
    #expect(await publisher.reads.count == 2)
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
@Test func aLaterDownloadCanSupplyChaptersAfterTheServerHadNone() async throws {
    let db = try await connectedChapterDatabase(), server = CountingChapterTransport()
    await server.set(body: "[]")
    #expect(try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, transport: server).isEmpty)
    let file = try storedFile(id3Tag()); defer { try? FileManager.default.removeItem(at: file) }
    #expect(try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, stored: file, transport: server).map(\.title) == ["Chapter Two"])
    #expect(try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, transport: server).map(\.title) == ["Chapter Two"])
    #expect(await server.requests == 1)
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

@Test func id3TagSizeParsesV23V24FooterAndRejectsUnsupportedHeaders() throws {
    #expect(try ID3Chapters.tagSize(Data("RIFF0000WAVE".utf8)) == nil)
    #expect(try ID3Chapters.tagSize(Data([0x49, 0x44, 0x33, 2, 0, 0, 0, 0, 0, 10])) == nil) // v2.2 unsupported
    #expect(try ID3Chapters.tagSize(Data([0x49, 0x44, 0x33, 3, 0, 0x80, 0, 0, 0, 10])) == nil) // unsync flag unsupported
    #expect(try ID3Chapters.tagSize(Data([0x49, 0x44, 0x33, 3, 0, 0, 0x80, 0, 0, 10])) == nil) // invalid syncsafe MSB
    let small = id3Tag(version: 3)
    #expect(try ID3Chapters.tagSize(small) == small.count)
    let v4Footer = paddedID3Tag(version: 4, paddingBytes: 100, footer: true)
    #expect(try ID3Chapters.tagSize(v4Footer) == v4Footer.count)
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

    // Pictures make a tag of megabytes. All of it is read.
    let db2 = try await chapterDatabase()
    let hugeTag = paddedID3Tag(version: 4, paddingBytes: 1_800_000)
    let hugePublisher = TwoStageProbePublisher(audio: hugeTag)
    #expect(try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db2, publisher: hugePublisher).map(\.title) == ["Late Chapter"])
    #expect(await hugePublisher.requests == [
        .init(offset: 0, length: ID3Chapters.initialProbeBytes),
        .init(offset: ID3Chapters.initialProbeBytes, length: hugeTag.count - ID3Chapters.initialProbeBytes)
    ])

    // Audio that ends inside its tag may have more Chapters than those before the end.
    let db3 = try await chapterDatabase()
    let cut = TwoStageProbePublisher(audio: hugeTag.prefix(900_000))
    await #expect(throws: ChapterResolver.ChapterLookupFailure.self) {
        try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db3, publisher: cut)
    }
    #expect(try await fetchedAt(db3) == .null)
}

/// A JPEG's start with this many pixels a side: enough to be taken for a picture.
private func jpeg(side: Int, fill: UInt8) -> [UInt8] {
    let size = [UInt8(side >> 8), UInt8(side & 255)]
    return [0xFF, 0xD8, 0xFF, 0xC0, 0, 11, 8] + size + size + [1, 0, 0] + [UInt8](repeating: fill, count: 700_000)
}
private func picturedTag() -> (audio: Data, cover: [UInt8], chapter: [UInt8]) {
    func big(_ n: Int) -> [UInt8] { [UInt8((n >> 24) & 255), UInt8((n >> 16) & 255), UInt8((n >> 8) & 255), UInt8(n & 255)] }
    func frame(_ name: String, _ body: [UInt8]) -> [UInt8] { Array(name.utf8) + big(body.count) + [0, 0] + body }
    func picture(_ kind: UInt8, _ image: [UInt8]) -> [UInt8] { frame("APIC", [0] + Array("image/jpeg".utf8) + [0, kind, 0] + image) }
    func chapter(_ n: Int, _ more: [UInt8]) -> [UInt8] {
        frame("CHAP", [99, 0] + big(n * 60_000) + [UInt8](repeating: 255, count: 12) + frame("TIT2", [3] + Array("Part \(n)".utf8)) + more)
    }
    let own = jpeg(side: 800, fill: 1), cover = jpeg(side: 1400, fill: 2)
    let body = chapter(0, picture(0, own)) + chapter(1, []) + chapter(2, []) + picture(3, cover)
    let size = [UInt8((body.count >> 21) & 127), UInt8((body.count >> 14) & 127), UInt8((body.count >> 7) & 127), UInt8(body.count & 127)]
    return (Data(Array("ID3".utf8) + [3, 0, 0] + size + body), cover, own)
}
private func savedArtwork(_ db: LocalDatabase) async throws -> String? {
    try await db.query("SELECT artwork_url FROM episode").first?["artwork_url"]?.string
}

@Test func playingFindsTheEpisodesAndChaptersPicturesInTheAudio() async throws {
    let db = try await chapterDatabase(), tag = picturedTag(), publisher = TwoStageProbePublisher(audio: tag.audio)
    // Part of the same tag, as the last version saved it.
    try await db.execute("UPDATE episode SET chapters = '[{\"start\":0,\"title\":\"Part 0\",\"artwork\":null,\"url\":null}]', chapters_fetched_at = 1798300000000")
    let chapters = try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, publisher: publisher)
    #expect(chapters.map(\.title) == ["Part 0", "Part 1", "Part 2"])
    let cover = try #require(try await savedArtwork(db).flatMap(URL.init(string:)))
    let own = try #require(chapters[0].artwork.flatMap { URL(string: $0.url) })
    #expect(try await PictureInAudio(cover)?.read(from: publisher) == Data(tag.cover))
    #expect(try await PictureInAudio(own)?.read(from: publisher) == Data(tag.chapter))
    #expect(PictureInAudio(URL(string: "https://publisher/art.png")!) == nil)
    let asked = await publisher.requests.count
    _ = try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, publisher: publisher)
    #expect(await publisher.requests.count == asked)
}

@Test func coversInDownloadsOutliveTheCatalogueUntilTheFeedHasItsOwn() async throws {
    let db = try await connectedChapterDatabase(), server = CountingChapterTransport(), tag = picturedTag()
    let file = try storedFile(tag.audio); defer { try? FileManager.default.removeItem(at: file) }
    #expect(try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, stored: file, transport: server).count == 3)
    #expect(await server.requests == 0)
    let cover = try #require(try await savedArtwork(db))
    #expect(try PictureInAudio(#require(URL(string: cover)))?.read(file) == Data(tag.cover))
    // The server doesn't know of it.
    let source = try await chapterDatabase().readCatalogueFixture()
    try await db.upsertLibrary(subscriptions: source.subscriptions, episodes: source.episodes)
    #expect(try await savedArtwork(db) == cover)
    var fed = source.episodes[0]; fed.artwork = Artwork(url: "https://publisher/own.png")
    try await db.upsertLibrary(subscriptions: [], episodes: [fed])
    #expect(try await savedArtwork(db) == "https://publisher/own.png")
    try await db.saveChapters([], artwork: Artwork(url: cover), episodeID: "e", fetchedAt: nil, chaptersURL: nil, audioURL: fed.audioUrl)
    #expect(try await savedArtwork(db) == "https://publisher/own.png")
}

@Test func aConnectedDeviceAsksOnceForChaptersThatCameWithTheCatalogue() async throws {
    let db = try await connectedChapterDatabase(), server = CountingChapterTransport()
    try await db.execute("UPDATE episode SET chapters = '[{\"start\":0,\"title\":\"Part\",\"artwork\":null,\"url\":null}]'")
    // They may be those that an earlier server read from part of a tag. Without an answer they stay.
    await server.set(offline: true, body: "")
    #expect(try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, transport: server).map(\.title) == ["Part"])
    #expect(try await fetchedAt(db) == .null)
    await server.set(body: #"[{"start":0,"title":"Whole","artwork":null,"url":null}]"#)
    for _ in 0..<2 {
        #expect(try await ChapterResolver.resolve(episodeID: "e", origin: nil, database: db, transport: server).map(\.title) == ["Whole"])
    }
    #expect(await server.requests == 2)
}

@Test func theFirstChapterLookupMayTakeAsLongAsItsPublisher() {
    #expect(HttpTransport.timeout(method: "GET", path: "/api/episodes/a%2Fb/chapters") == 40)
}
