#if os(macOS)
import AppKit
import CryptoKit
import Foundation
import ImageIO
import PodListData
import UniformTypeIdentifiers

/// Podcast, Episode and Chapter artwork, as one 256 px version of each image (512 px for the large
/// Now Playing artwork), kept on disk and reused at every size. Views never fetch a feed's original
/// image. With a server, its `/api/artwork` resizes and remembers failures; without one, each
/// original is downloaded once and downscaled here, and a publisher's failure is remembered for
/// ``failureRetry``, as the server does.
@MainActor final class ArtworkImages {
    static let shared = ArtworkImages()

    enum Size: Int, Sendable, CaseIterable {
        case standard = 256, large = 512
        /// The large version only for artwork drawn above 128 points.
        init(points: CGFloat) { self = points > 128 ? .large : .standard }
    }
    /// How long an image the publisher failed to serve is not asked for again, as on the server.
    nonisolated static let failureRetry: TimeInterval = 24 * 60 * 60

    /// The server that resizes artwork, or nil for standalone.
    var origin: URL? {
        didSet { if origin != oldValue { memory.removeAllObjects(); refused = [] } }
    }
    private let directory: URL?
    private let publisher: any PublisherReader
    private let server: @Sendable (URL) async throws -> Data
    private let memory = NSCache<NSString, NSImage>()
    private var running: [String: Task<Outcome, Never>] = [:]
    /// Images the server could not supply this session; it remembers the publisher's failure.
    private var refused: Set<String> = []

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
        // Standalone, one download makes both sizes; a server is asked for each size.
        let fetchKey = origin == nil ? url.absoluteString : key
        guard !refused.contains(fetchKey) else { return nil }
        let task: Task<Outcome, Never>
        if let existing = running[fetchKey] { task = existing } else {
            let directory = directory, publisher = publisher, server = server
            task = Task.detached(priority: .utility) {
                await Self.load(url, size: size, origin: origin, directory: directory, publisher: publisher, server: server)
            }
            running[fetchKey] = task
        }
        let outcome = await task.value
        if running[fetchKey] == task { running[fetchKey] = nil }
        switch outcome {
        case .images(let images):
            guard let data = images[size.rawValue], let image = NSImage(data: data) else { return nil }
            memory.setObject(image, forKey: key as NSString)
            return image
        case .refused:
            refused.insert(fetchKey)
            return nil
        case .unavailable:
            return nil
        }
    }

    enum Outcome: Sendable {
        case images([Int: Data])
        /// Not to be asked for again this session.
        case refused
        /// Offline or interrupted: asked for again when a view next appears.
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

    nonisolated private static func load(_ url: URL, size: Size, origin: URL?, directory: URL?, publisher: any PublisherReader,
                                         server: @Sendable (URL) async throws -> Data) async -> Outcome {
        let wanted: [Size] = origin == nil ? Size.allCases : [size]
        if let directory {
            let stored = wanted.compactMap { size in
                (try? Data(contentsOf: file(directory, image: url, suffix: "\(size.rawValue)"))).map { (size.rawValue, $0) }
            }
            if stored.count == wanted.count { return .images(Dictionary(uniqueKeysWithValues: stored)) }
        }
        var images: [Int: Data] = [:]
        if let origin {
            guard let address = serverURL(origin, image: url, size: size) else { return .refused }
            do { images[size.rawValue] = try await server(address) }
            catch is URLError { return .unavailable }
            catch { return .refused }
        } else {
            let failed = directory.map { file($0, image: url, suffix: "failed") }
            if let failed, let modified = try? failed.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate,
               Date().timeIntervalSince(modified) < failureRetry { return .refused }
            do {
                let original = try await publisher.read(url)
                for size in Size.allCases {
                    guard let resized = downscale(original, to: size.rawValue) else { throw ArtworkFailure() }
                    images[size.rawValue] = resized
                }
            } catch is URLError {
                return .unavailable
            } catch {
                if let failed { try? FileManager.default.createDirectory(at: failed.deletingLastPathComponent(), withIntermediateDirectories: true)
                    try? Data().write(to: failed) }
                return .refused
            }
        }
        if let directory {
            try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
            for (size, data) in images { try? data.write(to: file(directory, image: url, suffix: "\(size)"), options: .atomic) }
        }
        return .images(images)
    }

    private struct ArtworkFailure: Error {}

    /// A square-filling version no larger than `size` pixels on its short side, as the server's cover fit.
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
        let output = NSMutableData()
        guard let destination = CGImageDestinationCreateWithData(output, UTType.png.identifier as CFString, 1, nil) else { return nil }
        CGImageDestinationAddImage(destination, image, nil)
        return CGImageDestinationFinalize(destination) ? output as Data : nil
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
