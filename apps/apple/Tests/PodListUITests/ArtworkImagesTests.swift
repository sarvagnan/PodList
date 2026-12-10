#if os(macOS)
import AppKit
import Foundation
import ImageIO
import Synchronization
import Testing
import PodListData
@testable import PodListUI

private func png(width: Int, height: Int) -> Data {
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: width, pixelsHigh: height, bitsPerSample: 8,
                               samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
                               bytesPerRow: 0, bitsPerPixel: 0)!
    return rep.representation(using: .png, properties: [:])!
}

/// An opaque image that still has an alpha channel, as many publishers' PNGs do.
private func opaquePNG(width: Int, height: Int) -> Data {
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: width, pixelsHigh: height, bitsPerSample: 8,
                               samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
                               bytesPerRow: 0, bitsPerPixel: 0)!
    memset(rep.bitmapData!, 255, rep.bytesPerRow * height)
    return rep.representation(using: .png, properties: [:])!
}

private func isJPEG(_ data: Data) -> Bool { data.starts(with: [0xFF, 0xD8, 0xFF]) }
private func isPNG(_ data: Data) -> Bool { data.starts(with: [0x89, 0x50, 0x4E, 0x47]) }

private final class Requests: Sendable {
    let urls = Mutex<[URL]>([])
    func record(_ url: URL) { urls.withLock { $0.append(url) } }
    var count: Int { urls.withLock { $0.count } }
}

/// Holds whoever waits until it is opened, and tells `reached` when someone is held.
private final class Gate: Sendable {
    private struct State {
        var open = false, held = 0
        var waiting: [CheckedContinuation<Void, Never>] = [], watching: [CheckedContinuation<Void, Never>] = []
    }
    private let state = Mutex(State())
    init(open: Bool = false) { state.withLock { $0.open = open } }
    func wait() async {
        await withCheckedContinuation { continuation in
            let (open, watching) = state.withLock { state in
                guard !state.open else { return (true, [CheckedContinuation<Void, Never>]()) }
                state.waiting.append(continuation); state.held += 1
                defer { state.watching = [] }
                return (false, state.watching)
            }
            watching.forEach { $0.resume() }
            if open { continuation.resume() }
        }
    }
    func reached() async {
        await withCheckedContinuation { continuation in
            let held = state.withLock { state in
                if state.held == 0 { state.watching.append(continuation) }
                return state.held > 0
            }
            if held { continuation.resume() }
        }
    }
    func open() { state.withLock { $0.open = true; defer { $0.waiting = [] }; return $0.waiting }.forEach { $0.resume() } }
}

private enum Answer: Sendable { case transparent, opaque, broken, offline, notAnImage }

private final class Publisher: PublisherReader, Sendable {
    let requests = Requests()
    let answer: Mutex<Answer>
    let gate: Gate
    init(_ answer: Answer = .transparent, gate: Gate = Gate(open: true)) { self.answer = Mutex(answer); self.gate = gate }
    func readFeed(_ url: URL, etag: String?, lastModified: String?) async throws -> PublisherResponse { throw URLError(.badURL) }
    func read(_ url: URL) async throws -> Data {
        requests.record(url)
        await gate.wait()
        switch answer.withLock({ $0 }) {
        case .transparent: return png(width: 1500, height: 1000)
        case .opaque: return opaquePNG(width: 1500, height: 1000)
        case .broken: throw SyncResponseFailure("Could not read the feed. Try again")
        case .offline: throw URLError(.notConnectedToInternet)
        case .notAnImage: return Data("<html>Not found</html>".utf8)
        }
    }
    func readPrefix(_ url: URL, bytes: Int) async throws -> Data { try await read(url) }
}

/// Each size a load stores, in order, holding the first 256 px one at `gate`. A second one would be
/// a duplicate write, and is let through so the test fails instead of waiting.
private final class Stores: Sendable {
    let sizes = Mutex<[ArtworkImages.Size]>([])
    let gate: Gate
    init(gate: Gate = Gate(open: true)) { self.gate = gate }
    func storing(_ size: ArtworkImages.Size) async {
        let first = sizes.withLock { $0.append(size); return size == .standard && $0.filter { $0 == .standard }.count == 1 }
        if first { await gate.wait() }
    }
    var all: [ArtworkImages.Size] { sizes.withLock { $0 } }
}

private func temporaryDirectory() -> URL {
    FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
}

private let art = URL(string: "https://publisher.example/art.png")!

@MainActor @Test func standaloneDownloadsEachOriginalOnceForEverySize() async throws {
    let directory = temporaryDirectory()
    defer { try? FileManager.default.removeItem(at: directory) }
    let download = Gate(), publisher = Publisher(gate: download), stores = Stores(gate: Gate())
    let images = ArtworkImages(directory: directory, publisher: publisher, server: { _ in Issue.record("No server"); return Data() },
                               storing: { await stores.storing($1) })
    // Rows ask for 256 px; Now Playing asks for 512 px while the original downloads.
    let small = Task { await images.image(art, size: .standard) }
    await download.reached()
    let large = Task { await images.image(art, size: .large) }
    download.open()
    #expect(await large.value != nil)
    stores.gate.open()
    #expect(await small.value != nil)
    #expect(publisher.requests.count == 1)
    // Only the 256 px load writes the 256 px file.
    #expect(stores.all.sorted { $0.rawValue < $1.rawValue } == [.standard, .large])

    // Stored downscaled, filling a square at each size, and read from disk by a later launch.
    let stored = try Data(contentsOf: ArtworkImages.file(directory, image: art, suffix: "256"))
    let source = try #require(CGImageSourceCreateWithData(stored as CFData, nil))
    let properties = try #require(CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any])
    #expect(properties[kCGImagePropertyPixelHeight] as? Int == 256)
    let relaunched = ArtworkImages(directory: directory, publisher: publisher, server: { _ in Data() })
    #expect(await relaunched.image(art, size: .large) != nil)
    #expect(publisher.requests.count == 1)
}

/// Now Playing asks once the original is downloaded, while the 256 px load is still storing.
@MainActor @Test func standaloneReusesAnOriginalUntilItsFirstLoadHasStored() async throws {
    let directory = temporaryDirectory()
    defer { try? FileManager.default.removeItem(at: directory) }
    let publisher = Publisher(.opaque), stores = Stores(gate: Gate())
    let images = ArtworkImages(directory: directory, publisher: publisher, storing: { await stores.storing($1) })
    let small = Task { await images.image(art, size: .standard) }
    await stores.gate.reached()
    #expect(await images.image(art, size: .large)?.representations.first?.pixelsHigh == 512)
    stores.gate.open()
    #expect(await small.value != nil)
    #expect(publisher.requests.count == 1)
    #expect(stores.all == [.standard, .large])
}

@MainActor @Test func standaloneStoresTheLargeSizeOnlyWhenNowPlayingAsks() async throws {
    let directory = temporaryDirectory()
    defer { try? FileManager.default.removeItem(at: directory) }
    let publisher = Publisher(.opaque)
    let small = ArtworkImages.file(directory, image: art, suffix: "256"), large = ArtworkImages.file(directory, image: art, suffix: "512")
    #expect(await ArtworkImages(directory: directory, publisher: publisher).image(art, size: .standard) != nil)
    #expect(publisher.requests.count == 1)
    #expect(isJPEG(try Data(contentsOf: small)))
    #expect(!FileManager.default.fileExists(atPath: large.path))

    // Now Playing downloads the original again for its 512 px version, once, and keeps it.
    let smallWritten = try small.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate
    #expect(await ArtworkImages(directory: directory, publisher: publisher).image(art, size: .large)?.representations.first?.pixelsHigh == 512)
    #expect(publisher.requests.count == 2)
    #expect(isJPEG(try Data(contentsOf: large)))
    #expect(try small.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate == smallWritten)
    #expect(await ArtworkImages(directory: directory, publisher: publisher).image(art, size: .large) != nil)
    #expect(publisher.requests.count == 2)
}

/// Offline, or the publisher has dropped the original: Now Playing shows the 256 px version it has.
@MainActor @Test func standaloneNowPlayingFallsBackToTheStoredSmallSize() async throws {
    let directory = temporaryDirectory()
    defer { try? FileManager.default.removeItem(at: directory) }
    let publisher = Publisher(.opaque)
    let images = ArtworkImages(directory: directory, publisher: publisher)
    #expect(await images.image(art, size: .standard) != nil)
    publisher.answer.withLock { $0 = .offline }
    #expect(await images.image(art, size: .large)?.representations.first?.pixelsHigh == 256)
    let large = ArtworkImages.file(directory, image: art, suffix: "512")
    #expect(!FileManager.default.fileExists(atPath: large.path))
    publisher.answer.withLock { $0 = .opaque }
    #expect(await images.image(art, size: .large)?.representations.first?.pixelsHigh == 512)
    #expect(FileManager.default.fileExists(atPath: large.path))
    #expect(publisher.requests.count == 3)
}

@MainActor @Test func standaloneLargeRequestAlsoStoresAMissingSmallSize() async throws {
    let directory = temporaryDirectory()
    defer { try? FileManager.default.removeItem(at: directory) }
    let publisher = Publisher(.opaque)
    #expect(await ArtworkImages(directory: directory, publisher: publisher).image(art, size: .large) != nil)
    #expect(await ArtworkImages(directory: directory, publisher: publisher).image(art, size: .standard) != nil)
    #expect(publisher.requests.count == 1)
}

@Test func storedArtworkIsJPEGUnlessItIsTransparent() throws {
    let opaque = try #require(ArtworkImages.downscale(opaquePNG(width: 600, height: 600), to: 256))
    #expect(isJPEG(opaque))
    let transparent = try #require(ArtworkImages.downscale(png(width: 600, height: 600), to: 256))
    #expect(isPNG(transparent))
}

@MainActor @Test func decodedArtworkInMemoryIsCapped() {
    let images = ArtworkImages(directory: nil)
    #expect(images.memory.totalCostLimit == 48 * 1024 * 1024)
    #expect(ArtworkImages.memoryLimit / (256 * 256 * 4) == 192)
}

@MainActor @Test func standaloneRemembersAPublishersFailure() async throws {
    let directory = temporaryDirectory()
    defer { try? FileManager.default.removeItem(at: directory) }
    let publisher = Publisher(.broken)
    #expect(await ArtworkImages(directory: directory, publisher: publisher).image(art, size: .standard) == nil)
    #expect(await ArtworkImages(directory: directory, publisher: publisher).image(art, size: .large) == nil)
    #expect(publisher.requests.count == 1)
}

@MainActor @Test func standaloneDoesNotRememberANetworkFailure() async throws {
    let directory = temporaryDirectory()
    defer { try? FileManager.default.removeItem(at: directory) }
    let publisher = Publisher(.offline)
    #expect(await ArtworkImages(directory: directory, publisher: publisher).image(art, size: .standard) == nil)
    #expect(!FileManager.default.fileExists(atPath: ArtworkImages.file(directory, image: art, suffix: "failed").path))
    publisher.answer.withLock { $0 = .opaque }
    #expect(await ArtworkImages(directory: directory, publisher: publisher).image(art, size: .standard) != nil)
    #expect(publisher.requests.count == 2)
}

@MainActor @Test func standaloneRemembersAnOriginalThatIsNotAnImage() async throws {
    let directory = temporaryDirectory()
    defer { try? FileManager.default.removeItem(at: directory) }
    let publisher = Publisher(.notAnImage)
    #expect(await ArtworkImages(directory: directory, publisher: publisher).image(art, size: .standard) == nil)
    #expect(FileManager.default.fileExists(atPath: ArtworkImages.file(directory, image: art, suffix: "failed").path))
    #expect(await ArtworkImages(directory: directory, publisher: publisher).image(art, size: .standard) == nil)
    #expect(publisher.requests.count == 1)
}

/// Files stored before JPEG, as PNG, are read as they are.
@MainActor @Test func standaloneReadsAStoredPNG() async throws {
    let directory = temporaryDirectory()
    defer { try? FileManager.default.removeItem(at: directory) }
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
    try opaquePNG(width: 256, height: 256).write(to: ArtworkImages.file(directory, image: art, suffix: "256"))
    let publisher = Publisher()
    #expect(await ArtworkImages(directory: directory, publisher: publisher).image(art, size: .standard)?.representations.first?.pixelsHigh == 256)
    #expect(publisher.requests.count == 0)
}

@MainActor @Test func connectedAsksTheServerForEachSizeAndKeepsIt() async throws {
    let directory = temporaryDirectory()
    defer { try? FileManager.default.removeItem(at: directory) }
    let publisher = Publisher(), server = Requests()
    let reply = png(width: 256, height: 256)
    let make = { ArtworkImages(directory: directory, publisher: publisher, server: { server.record($0); return reply }) }
    let images = make()
    images.origin = URL(string: "https://podlist.example")!
    #expect(await images.image(art, size: .standard) != nil)
    #expect(await images.image(art, size: .standard) != nil)
    #expect(await images.image(art, size: .large) != nil)
    let asked = server.urls.withLock { $0.map(\.absoluteString) }
    #expect(asked == [
        "https://podlist.example/api/artwork?url=https%3A%2F%2Fpublisher.example%2Fart.png&size=256",
        "https://podlist.example/api/artwork?url=https%3A%2F%2Fpublisher.example%2Fart.png&size=512"
    ])
    #expect(publisher.requests.count == 0)
    let query = try #require(ArtworkImages.serverURL(URL(string: "https://podlist.example")!,
        image: URL(string: "https://cdn.example/a+b.png?w=3000&h=3000")!, size: .standard)?.query)
    #expect(query == "url=https%3A%2F%2Fcdn.example%2Fa%2Bb.png%3Fw%3D3000%26h%3D3000&size=256")
    let relaunched = make()
    relaunched.origin = URL(string: "https://podlist.example")!
    #expect(await relaunched.image(art, size: .standard) != nil)
    #expect(server.count == 2)
}
/// An unsubscribed podcast's image is refused by the server until it is in the catalogue: after
/// Subscribe, the same URL must load.
@MainActor @Test func aServerRefusalIsNotRememberedForTheSession() async throws {
    let directory = temporaryDirectory()
    defer { try? FileManager.default.removeItem(at: directory) }
    let subscribed = Mutex(false), server = Requests()
    let reply = png(width: 256, height: 256)
    let images = ArtworkImages(directory: directory, publisher: Publisher(), server: { url in
        server.record(url)
        guard subscribed.withLock({ $0 }) else { throw URLError(.badServerResponse) }
        return reply
    })
    images.origin = URL(string: "https://podlist.example")!
    #expect(await images.image(art, size: .standard) == nil)
    subscribed.withLock { $0 = true }
    #expect(await images.image(art, size: .standard) != nil)
    #expect(server.count == 2)
}
#endif

#if os(macOS)
/// The Library's Inspector draws the 256 px version; 512 px is only for artwork inside Now Playing.
@MainActor @Test func inspectorArtworkUsesTheSmallVersionOutsideNowPlaying() async throws {
    let db = try await fixtureDatabase()
    let library = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "test", now: 0)
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false)
    let row = library.row("a", detail: nil)
    #expect(InspectorArtwork(row: row, app: app, loadsArtwork: true).resolution == .standard)
    #expect(InspectorArtwork(row: row, app: app, loadsArtwork: true, inNowPlaying: true).resolution == .large)
}

@MainActor @Test func thumbnailBucketRequests128pxAndNegotiatesAVIFAndWebP() async throws {
    let directory = temporaryDirectory()
    defer { try? FileManager.default.removeItem(at: directory) }
    let server = Requests()
    let reply = png(width: 128, height: 128)
    let images = ArtworkImages(directory: directory, publisher: Publisher(), server: { server.record($0); return reply })
    images.origin = URL(string: "https://podlist.example")!
    #expect(await images.image(art, size: .thumbnail) != nil)
    let asked = server.urls.withLock { $0.map(\.absoluteString) }
    #expect(asked == ["https://podlist.example/api/artwork?url=https%3A%2F%2Fpublisher.example%2Fart.png&size=128"])
    let request = ArtworkImages.makeRequest(for: try #require(ArtworkImages.serverURL(URL(string: "https://podlist.example")!, image: art, size: .thumbnail)))
    #expect(request.value(forHTTPHeaderField: "Accept") == "image/avif, image/webp, image/*;q=0.8")
    #expect(ArtworkView(url: art, title: "Show", size: 44).effectiveResolution == .thumbnail)
    #expect(ArtworkView(url: art, title: "Show", size: 96).effectiveResolution == .standard)
}
#endif
