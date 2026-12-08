#if os(macOS)
import AppKit
import CryptoKit
import Foundation
import ImageIO
import PodListData
import UniformTypeIdentifiers

/// Podcast, Episode and Chapter artwork, as one 256 px version of each image (512 px for the large
/// Now Playing artwork), kept on disk and reused at every size. Library views never fetch a feed's
/// original image. With a server, its `/api/artwork` resizes and remembers failures; without one, an
/// original is downloaded when a size it needs is not on disk, downscaled here and stored as JPEG (PNG
/// when it is transparent), and a publisher's failure is remembered for ``failureRetry``, as the server does.
@MainActor final class ArtworkImages {
    static let shared = ArtworkImages()

    enum Size: Int, Sendable, CaseIterable {
        /// Every size the app draws, the Inspector's included.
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
    let memory: NSCache<NSString, NSImage> = {
        let memory = NSCache<NSString, NSImage>(); memory.totalCostLimit = memoryLimit; return memory
    }()
    private var running: [String: Task<Outcome, Never>] = [:]
    /// Standalone originals being downloaded, shared by every size that needs one.
    private var downloads: [String: Task<Data?, Never>] = [:]

    init(directory: URL? = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask).first?
            .appendingPathComponent("PodList/Artwork", isDirectory: true),
         publisher: any PublisherReader = PublisherHTTP(),
         server: @escaping @Sendable (URL) async throws -> Data = ArtworkImages.read) {
        self.directory = directory
        self.publisher = publisher
        self.server = server
    }

    func image(_ url: URL, size: Size) async -> NSImage? {
        let key = "\(size.rawValue) \(url.absoluteString)"
        if let image = memory.object(forKey: key as NSString) { return image }
        let origin = origin
        // A load started before the server changed is not shared with one after it.
        let loadKey = "\(origin?.absoluteString ?? "standalone") \(key)"
        let task: Task<Outcome, Never>
        if let existing = running[loadKey] { task = existing } else {
            let directory = directory, server = server
            task = Task.detached(priority: .utility) {
                await Self.load(url, size: size, origin: origin, directory: directory, server: server,
                                original: { await self.original(url) })
            }
            running[loadKey] = task
        }
        let outcome = await task.value
        if running[loadKey] == task { running[loadKey] = nil }
        switch outcome {
        case .image(let data):
            guard let image = NSImage(data: data), let pixels = image.representations.first else { return nil }
            memory.setObject(image, forKey: key as NSString, cost: pixels.pixelsWide * pixels.pixelsHigh * 4)
            return image
        case .unavailable:
            // Not remembered here: the server remembers a publisher's failure, and standalone keeps
            // it on disk. A view asks once while it shows.
            return nil
        }
    }

    /// Standalone, one download of the original serves every size asked for while it runs.
    private func original(_ url: URL) async -> Data? {
        let key = url.absoluteString
        let task: Task<Data?, Never>
        if let existing = downloads[key] { task = existing } else {
            let directory = directory, publisher = publisher
            task = Task.detached(priority: .utility) { await Self.download(url, directory: directory, publisher: publisher) }
            downloads[key] = task
        }
        let data = await task.value
        if downloads[key] == task { downloads[key] = nil }
        return data
    }

    enum Outcome: Sendable {
        case image(Data)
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
    /// Standalone stores only the size asked for, and the 256 px version with a 512 px one when it is missing.
    nonisolated private static func load(_ url: URL, size: Size, origin: URL?, directory: URL?,
                                         server: @Sendable (URL) async throws -> Data,
                                         original: @Sendable () async -> Data?) async -> Outcome {
        if let directory, let stored = try? Data(contentsOf: file(directory, image: url, suffix: "\(size.rawValue)")) {
            return .image(stored)
        }
        var images: [Size: Data] = [:]
        if let origin {
            guard let address = serverURL(origin, image: url, size: size) else { return .unavailable }
            do { images[size] = try await server(address) }
            catch { return .unavailable }
        } else {
            guard let original = await original() else { return .unavailable }
            var sizes = [size]
            if size == .large, let directory,
               !FileManager.default.fileExists(atPath: file(directory, image: url, suffix: "\(Size.standard.rawValue)").path) {
                sizes.append(.standard)
            }
            for size in sizes {
                guard let resized = downscale(original, to: size.rawValue) else {
                    if let directory { markFailed(directory, image: url) }
                    return .unavailable
                }
                images[size] = resized
            }
        }
        if let directory {
            try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
            for (size, data) in images { try? data.write(to: file(directory, image: url, suffix: "\(size.rawValue)"), options: .atomic) }
        }
        return images[size].map(Outcome.image) ?? .unavailable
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

    /// The server's resized image. Its own cache headers are not relied on: the file is kept here.
    @Sendable nonisolated static func read(_ url: URL) async throws -> Data {
        var request = URLRequest(url: url); request.timeoutInterval = 30
        request.setValue("PodList Apple", forHTTPHeaderField: "User-Agent")
        let (data, response) = try await URLSession.shared.data(for: request)
        guard (response as? HTTPURLResponse)?.statusCode == 200, data.count <= 8 * 1024 * 1024 else { throw ArtworkFailure() }
        return data
    }
}
#endif
