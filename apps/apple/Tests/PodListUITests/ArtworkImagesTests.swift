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

private struct Publisher: PublisherReader {
    let requests = Requests()
    var broken = false
    var opaque = false
    func readFeed(_ url: URL, etag: String?, lastModified: String?) async throws -> PublisherResponse { throw URLError(.badURL) }
    func read(_ url: URL) async throws -> Data {
        requests.record(url)
        // Long enough for concurrent first requests to overlap.
        try await Task.sleep(for: .milliseconds(20))
        if broken { throw SyncResponseFailure("Could not read the feed. Try again") }
        return opaque ? opaquePNG(width: 1500, height: 1000) : png(width: 1500, height: 1000)
    }
    func readPrefix(_ url: URL, bytes: Int) async throws -> Data { try await read(url) }
}

private func temporaryDirectory() -> URL {
    FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
}

private let art = URL(string: "https://publisher.example/art.png")!

@MainActor @Test func standaloneDownloadsEachOriginalOnceForEverySize() async throws {
    let directory = temporaryDirectory()
    defer { try? FileManager.default.removeItem(at: directory) }
    let publisher = Publisher()
    let images = ArtworkImages(directory: directory, publisher: publisher, server: { _ in Issue.record("No server"); return Data() })
    async let first = images.image(art, size: .standard)
    async let second = images.image(art, size: .large)
    let (small, large) = await (first, second)
    #expect(small != nil && large != nil)
    #expect(publisher.requests.count == 1)

    // Stored downscaled, filling a square at each size, and read from disk by a later launch.
    let stored = try Data(contentsOf: ArtworkImages.file(directory, image: art, suffix: "256"))
    let source = try #require(CGImageSourceCreateWithData(stored as CFData, nil))
    let properties = try #require(CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any])
    #expect(properties[kCGImagePropertyPixelHeight] as? Int == 256)
    let relaunched = ArtworkImages(directory: directory, publisher: publisher, server: { _ in Data() })
    #expect(await relaunched.image(art, size: .large) != nil)
    #expect(publisher.requests.count == 1)
}

@MainActor @Test func standaloneStoresTheLargeSizeOnlyWhenNowPlayingAsks() async throws {
    let directory = temporaryDirectory()
    defer { try? FileManager.default.removeItem(at: directory) }
    var publisher = Publisher(); publisher.opaque = true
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

@MainActor @Test func standaloneLargeRequestAlsoStoresAMissingSmallSize() async throws {
    let directory = temporaryDirectory()
    defer { try? FileManager.default.removeItem(at: directory) }
    var publisher = Publisher(); publisher.opaque = true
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
    var publisher = Publisher(); publisher.broken = true
    #expect(await ArtworkImages(directory: directory, publisher: publisher).image(art, size: .standard) == nil)
    #expect(await ArtworkImages(directory: directory, publisher: publisher).image(art, size: .large) == nil)
    #expect(publisher.requests.count == 1)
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
#endif
