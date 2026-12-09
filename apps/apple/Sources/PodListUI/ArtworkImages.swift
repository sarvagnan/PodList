#if os(macOS)
import AppKit
/// The image type the platform's views draw.
typealias PlatformImage = NSImage
#else
import UIKit
typealias PlatformImage = UIImage
#endif
import CryptoKit
import Foundation
import ImageIO
import PodListData
import UniformTypeIdentifiers

/// Podcast, Episode and Chapter artwork, as 128 px thumbnails for compact rows, 256 px for detail
/// and Inspector views, and 512 px for large Now Playing artwork, kept on disk and reused. Library
/// views never fetch a feed's original image. With a server, its `/api/artwork` resizes and remembers
/// failures; without one, an original is downloaded when a size it needs is not on disk, downscaled
/// here and stored as JPEG (PNG when it is transparent), and a publisher's failure is remembered for
/// ``failureRetry``, as the server does.
@MainActor final class ArtworkImages {
    static let shared = ArtworkImages()

    enum Size: Int, Sendable, CaseIterable {
        /// Compact list rows, player bar, queue, and chapter rows (<= 64 pt; 2x Retina = 128 px).
        case thumbnail = 128
        /// Larger detail and Inspector views.
        case standard = 256
        /// The large Now Playing artwork and the system's Now Playing image only.
        case large = 512
    }
    /// How long an image the publisher failed to serve is not asked for again, as on the server.
    nonisolated static let failureRetry: TimeInterval = 24 * 60 * 60

    /// The server that resizes artwork, or nil for standalone.
    var origin: URL? {
        didSet { if origin != oldValue { memory.removeAllObjects() } }
    }
    private let directory: URL?
    private let publisher: any PublisherReader
    private let server: @Sendable (URL) async throws -> Data
    /// Decoded images, costed at 4 bytes a pixel. 48 MiB holds 192 of the 256 px images: about two
    /// screens of the busiest Mac layout (a tall sidebar of 44 pt rows beside a queue of 28 pt rows, plus
    /// the player, Inspector and Chapters), where Android's 8 MiB holds 32 for one phone screen.
    nonisolated static let memoryLimit = 48 * 1024 * 1024
    let memory: NSCache<NSString, PlatformImage> = {
        let memory = NSCache<NSString, PlatformImage>(); memory.totalCostLimit = memoryLimit; return memory
    }()
    private let storing: @Sendable (URL, Size) async -> Void
    private var running: [String: Task<Outcome, Never>] = [:]
    /// Standalone originals, shared by every size asked for until the load that started the download
    /// has stored its files.
    private var downloads: [String: Task<Data?, Never>] = [:]

    /// `storing` is told each size just before a load writes it, so tests can hold a load there.
    init(directory: URL? = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask).first?
            .appendingPathComponent("PodList/Artwork", isDirectory: true),
         publisher: any PublisherReader = PublisherHTTP(),
         server: @escaping @Sendable (URL) async throws -> Data = ArtworkImages.read,
         storing: @escaping @Sendable (URL, Size) async -> Void = { _, _ in }) {
        self.directory = directory
        self.publisher = publisher
        self.server = server
        self.storing = storing
    }

    func image(_ url: URL, size: Size) async -> PlatformImage? {
        let key = "\(size.rawValue) \(url.absoluteString)"
        if let image = memory.object(forKey: key as NSString) { return image }
        let origin = origin
        let loadKey = Self.loadKey(url, size: size, origin: origin)
        let task: Task<Outcome, Never>
        if let existing = running[loadKey] { task = existing } else {
            task = Task.detached(priority: .utility) { await self.load(url, size: size, origin: origin) }
            running[loadKey] = task
        }
        let outcome = await task.value
        if running[loadKey] == task { running[loadKey] = nil }
        switch outcome {
        case .image(let data):
            #if os(macOS)
            guard let image = NSImage(data: data), let pixels = image.representations.first else { return nil }
            memory.setObject(image, forKey: key as NSString, cost: pixels.pixelsWide * pixels.pixelsHigh * 4)
            #else
            guard let image = UIImage(data: data), let pixels = image.cgImage else { return nil }
            memory.setObject(image, forKey: key as NSString, cost: pixels.width * pixels.height * 4)
            #endif
            return image
        case .standIn(let data):
            // Not kept as the 512 px image, so a later request still makes it.
            return PlatformImage(data: data)
        case .unavailable:
            // Not remembered here: the server remembers a publisher's failure, and standalone keeps
            // it on disk. A view asks once while it shows.
            return nil
        }
    }

    /// A load started before the server changed is not shared with one after it.
    private static func loadKey(_ url: URL, size: Size, origin: URL?) -> String {
        "\(origin?.absoluteString ?? "standalone") \(size.rawValue) \(url.absoluteString)"
    }

    /// The download of a standalone original, and whether this load started it and so releases it.
    private func download(_ url: URL) -> (task: Task<Data?, Never>, owned: Bool) {
        if let existing = downloads[url.absoluteString] { return (existing, false) }
        let directory = directory, publisher = publisher
        let task = Task.detached(priority: .utility) { await Self.download(url, directory: directory, publisher: publisher) }
        downloads[url.absoluteString] = task
        return (task, true)
    }
    private func release(_ url: URL, _ task: Task<Data?, Never>) {
        if downloads[url.absoluteString] == task { downloads[url.absoluteString] = nil }
    }
    private func loading(_ url: URL, size: Size) -> Bool { running[Self.loadKey(url, size: size, origin: nil)] != nil }

    enum Outcome: Sendable {
        case image(Data)
        /// The stored 256 px version, shown by Now Playing while its 512 px one can't be made.
        case standIn(Data)
        /// Refused, offline or interrupted: asked for again when a view next appears.
        case unavailable
    }

    nonisolated static func serverURL(_ origin: URL, image: URL, size: Size) -> URL? {
        var components = URLComponents(url: origin.appendingPathComponent("api/artwork"), resolvingAgainstBaseURL: false)
        // Strictly encoded: an image URL's own query, or a "+", must survive the server's decoding.
        let unreserved = CharacterSet(charactersIn: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~")
        guard let encoded = image.absoluteString.addingPercentEncoding(withAllowedCharacters: unreserved) else { return nil }
        components?.percentEncodedQueryItems = [URLQueryItem(name: "url", value: encoded), URLQueryItem(name: "size", value: String(size.rawValue))]
        return components?.url
    }

    nonisolated static func file(_ directory: URL, image: URL, suffix: String) -> URL {
        let digest = SHA256.hash(data: Data(image.absoluteString.utf8)).map { String(format: "%02x", $0) }.joined()
        return directory.appendingPathComponent("\(digest.prefix(32))-\(suffix)")
    }

    /// The stored file for `size`, else the server's, else one downscaled from the publisher's original.
    nonisolated private func load(_ url: URL, size: Size, origin: URL?) async -> Outcome {
        if let directory, let stored = try? Data(contentsOf: Self.file(directory, image: url, suffix: "\(size.rawValue)")) {
            return .image(stored)
        }
        guard let origin else { return await standalone(url, size: size) }
        guard let address = Self.serverURL(origin, image: url, size: size), let image = try? await server(address) else { return .unavailable }
        await store([size: image], for: url)
        return .image(image)
    }

    /// Standalone stores only the size asked for, and the 256 px version with a 512 px one when it is
    /// missing and no load is making it. A download is shared until its first load has stored its files,
    /// so a second size asked for meanwhile reuses the original instead of downloading it again.
    nonisolated private func standalone(_ url: URL, size: Size) async -> Outcome {
        let (download, owned) = await download(url)
        var images: [Size: Data] = [:]
        if let original = await download.value {
            var sizes = [size]
            if size == .large, await !loading(url, size: .standard), let directory,
               !FileManager.default.fileExists(atPath: Self.file(directory, image: url, suffix: "\(Size.standard.rawValue)").path) {
                sizes.append(.standard)
            }
            for size in sizes { images[size] = Self.downscale(original, to: size.rawValue) }
            if images.count == sizes.count { await store(images, for: url) } else {
                images = [:]
                if let directory { Self.markFailed(directory, image: url) }
            }
        }
        if owned { await release(url, download) }
        if let image = images[size] { return .image(image) }
        if size == .large, let directory, let small = try? Data(contentsOf: Self.file(directory, image: url, suffix: "\(Size.standard.rawValue)")) {
            return .standIn(small)
        }
        return .unavailable
    }

    nonisolated private func store(_ images: [Size: Data], for url: URL) async {
        guard let directory else { return }
        try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        for (size, data) in images {
            await storing(url, size)
            try? data.write(to: Self.file(directory, image: url, suffix: "\(size.rawValue)"), options: .atomic)
        }
    }

    /// The publisher's original, or nil while its last failure is remembered. A network failure is not
    /// remembered: offline or interrupted, it is asked for again when a view next appears.
    nonisolated private static func download(_ url: URL, directory: URL?, publisher: any PublisherReader) async -> Data? {
        if let directory, let modified = try? file(directory, image: url, suffix: "failed")
            .resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate,
           Date().timeIntervalSince(modified) < failureRetry { return nil }
        do { return try await publisher.read(url) }
        catch is URLError { return nil }
        catch {
            if let directory { markFailed(directory, image: url) }
            return nil
        }
    }

    nonisolated private static func markFailed(_ directory: URL, image: URL) {
        try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        try? Data().write(to: file(directory, image: image, suffix: "failed"))
    }

    private struct ArtworkFailure: Error {}

    /// A square-filling version no larger than `size` pixels on its short side, as the server's cover fit:
    /// JPEG at quality 0.8, or PNG when the image has transparent pixels. Files stored as PNG before
    /// keep working, since a stored file is read whatever its format.
    nonisolated static func downscale(_ data: Data, to size: Int) -> Data? {
        guard let source = CGImageSourceCreateWithData(data as CFData, nil),
              let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
              let width = properties[kCGImagePropertyPixelWidth] as? Int, let height = properties[kCGImagePropertyPixelHeight] as? Int,
              width > 0, height > 0 else { return nil }
        let longest = max(width, height), shortest = min(width, height)
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: min(longest, (size * longest + shortest - 1) / shortest)
        ]
        guard let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary) else { return nil }
        let transparent = isTransparent(image)
        let output = NSMutableData()
        guard let destination = CGImageDestinationCreateWithData(output, (transparent ? UTType.png : UTType.jpeg).identifier as CFString, 1, nil)
        else { return nil }
        CGImageDestinationAddImage(destination, image, transparent ? nil : [kCGImageDestinationLossyCompressionQuality: 0.8] as CFDictionary)
        return CGImageDestinationFinalize(destination) ? output as Data : nil
    }

    /// Whether any pixel is less than opaque, not only whether the image has an alpha channel.
    nonisolated static func isTransparent(_ image: CGImage) -> Bool {
        switch image.alphaInfo {
        case .none, .noneSkipFirst, .noneSkipLast: return false
        default: break
        }
        let width = image.width, height = image.height
        var pixels = [UInt8](repeating: 0, count: width * height * 4)
        let drawn = pixels.withUnsafeMutableBytes { buffer in
            guard let context = CGContext(data: buffer.baseAddress, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                                          space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
            else { return false }
            context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
            return true
        }
        return !drawn || stride(from: 3, to: pixels.count, by: 4).contains { pixels[$0] < 255 }
    }

    nonisolated static let acceptHeader = "image/avif, image/webp, image/*;q=0.8"

    nonisolated static func makeRequest(for url: URL) -> URLRequest {
        var request = URLRequest(url: url)
        request.timeoutInterval = 30
        request.setValue("PodList Apple", forHTTPHeaderField: "User-Agent")
        request.setValue(acceptHeader, forHTTPHeaderField: "Accept")
        return request
    }

    /// The server's resized image. Its own cache headers are not relied on: the file is kept here.
    @Sendable nonisolated static func read(_ url: URL) async throws -> Data {
        let request = makeRequest(for: url)
        let (data, response) = try await URLSession.shared.data(for: request)
        guard (response as? HTTPURLResponse)?.statusCode == 200, data.count <= 8 * 1024 * 1024 else { throw ArtworkFailure() }
        return data
    }
}
