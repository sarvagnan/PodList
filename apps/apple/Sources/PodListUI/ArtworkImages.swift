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
import Synchronization
import UniformTypeIdentifiers

/// Podcast, Episode and Chapter artwork, stored as 256 px for rows and detail or 512 px for large
/// views and system Now Playing. Rows can downsample the stored 512 px image. With a
/// server, `/api/artwork` resizes and remembers failures. Standalone downloads a missing original,
/// downscales it to JPEG (PNG when transparent), and remembers publisher failures for ``failureRetry``.
@MainActor final class ArtworkImages {
    static let shared = ArtworkImages()

    enum Size: Int, Sendable {
        /// Rows, the player bar, and detail and Inspector views.
        case standard = 256
        /// Large artwork views and the system's Now Playing image.
        case large = 512
    }
    /// How long an image the publisher failed to serve is not asked for again, as on the server.
    nonisolated static let failureRetry: TimeInterval = 24 * 60 * 60

    /// The server that resizes artwork, or nil for standalone.
    var origin: URL? {
        didSet { if origin != oldValue { memory.removeAllObjects() } }
    }
    /// The download of the audio at an address: pictures inside it are read from there, also offline.
    var storedAudio: (@Sendable (String) async -> URL?)?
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
    private final class InFlightLoad {
        let task: Task<Outcome, Never>
        var waiters = 0
        init(_ task: Task<Outcome, Never>) { self.task = task }
    }

    private let storing: @Sendable (URL, Size) async -> Void
    private var running: [String: InFlightLoad] = [:]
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

    nonisolated private static let unreservedQueryCharacters = CharacterSet(charactersIn: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~")
    nonisolated private static let hexDigits: [UInt8] = Array("0123456789abcdef".utf8)

    func cachedImage(_ url: URL, size: Size, direct: Bool = false) -> PlatformImage? {
        if direct {
            return memory.object(forKey: Self.memoryKey(url, size: size, direct: true))
                ?? memory.object(forKey: Self.memoryKey(url, size: size, direct: false))
        }
        return memory.object(forKey: Self.memoryKey(url, size: size, direct: false))
    }

    private func awaitLoad(key: String, makeTask: () -> Task<Outcome, Never>) async -> Outcome {
        if Task.isCancelled { return .unavailable }
        let entry: InFlightLoad
        if let existing = running[key] {
            entry = existing
        } else {
            entry = InFlightLoad(makeTask())
            running[key] = entry
        }
        entry.waiters += 1
        let released = Mutex(false)
        let leave: @MainActor () -> Void = { [weak self] in
            guard released.withLock({
                if $0 { return false }
                $0 = true
                return true
            }) else { return }
            entry.waiters -= 1
            if entry.waiters == 0 {
                entry.task.cancel()
                if self?.running[key] === entry { self?.running[key] = nil }
            }
        }
        return await withTaskCancellationHandler {
            let outcome = await entry.task.value
            leave()
            return outcome
        } onCancel: {
            Task { @MainActor in leave() }
        }
    }

    func image(_ url: URL, size: Size) async -> PlatformImage? {
        let key = Self.memoryKey(url, size: size, direct: false)
        if let image = memory.object(forKey: key) { return image }
        let origin = origin
        let loadKey = Self.loadKey(url, size: size, origin: origin)
        let outcome = await awaitLoad(key: loadKey) {
            Task.detached(priority: .utility) { await self.load(url, size: size, origin: origin) }
        }
        switch outcome {
        case .image(let cgImage):
            let image = Self.platformImage(from: cgImage)
            memory.setObject(image, forKey: key, cost: cgImage.width * cgImage.height * 4)
            return image
        case .standIn(let cgImage):
            return Self.platformImage(from: cgImage)
        case .unavailable:
            // Not remembered here: the server remembers a publisher's failure, and standalone keeps
            // it on disk. A view asks once while it shows.
            return nil
        }
    }

    /// Downsampled, memory-cached loader for images outside the Library (e.g. search results,
    /// unsubscribed podcast previews). Decodes off the main actor without writing to disk.
    func directImage(_ url: URL, size: Size) async -> PlatformImage? {
        if let image = cachedImage(url, size: size, direct: true) { return image }
        let key = Self.memoryKey(url, size: size, direct: true)
        let loadKey = "direct \(size.rawValue) \(url.absoluteString)"
        let publisher = publisher, directory = directory
        let outcome = await awaitLoad(key: loadKey) {
            Task.detached(priority: .utility) {
                if let cgImage = Self.storedImage(in: directory, url: url, size: size) { return .image(cgImage) }
                guard !Task.isCancelled,
                      let data = try? await publisher.read(url),
                      !Task.isCancelled,
                      let cgImage = Self.decodeImage(data, maxShortSide: size.rawValue) else {
                    return .unavailable
                }
                return .image(cgImage)
            }
        }
        if case let .image(cgImage) = outcome {
            let image = Self.platformImage(from: cgImage)
            memory.setObject(image, forKey: key, cost: cgImage.width * cgImage.height * 4)
            return image
        }
        return nil
    }

    nonisolated private static func memoryKey(_ url: URL, size: Size, direct: Bool = false) -> NSString {
        "\(direct ? "d" : "l") \(size.rawValue) \(url.absoluteString)" as NSString
    }

    private static func platformImage(from cgImage: CGImage) -> PlatformImage {
        #if os(macOS)
        let rep = NSBitmapImageRep(cgImage: cgImage)
        let image = NSImage(size: NSSize(width: cgImage.width, height: cgImage.height))
        image.addRepresentation(rep)
        return image
        #else
        return UIImage(cgImage: cgImage)
        #endif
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
        case image(CGImage)
        /// A stored 256 px image shown if a standalone 512 px load fails.
        case standIn(CGImage)
        /// Refused, offline or interrupted: asked for again when a view next appears.
        case unavailable
    }

    nonisolated static func serverURL(_ origin: URL, image: URL, size: Size) -> URL? {
        var components = URLComponents(url: origin.appendingPathComponent("api/artwork"), resolvingAgainstBaseURL: false)
        // Strictly encoded: an image URL's own query, or a "+", must survive the server's decoding.
        guard let encoded = image.absoluteString.addingPercentEncoding(withAllowedCharacters: unreservedQueryCharacters) else { return nil }
        components?.percentEncodedQueryItems = [URLQueryItem(name: "url", value: encoded), URLQueryItem(name: "size", value: String(size.rawValue))]
        return components?.url
    }

    nonisolated static func file(_ directory: URL, image: URL, suffix: String) -> URL {
        let digest = SHA256.hash(data: Data(image.absoluteString.utf8))
        var hex = [UInt8]()
        hex.reserveCapacity(32)
        for byte in digest.prefix(16) {
            hex.append(hexDigits[Int(byte >> 4)])
            hex.append(hexDigits[Int(byte & 0x0F)])
        }
        return directory.appendingPathComponent("\(String(decoding: hex, as: UTF8.self))-\(suffix)")
    }

    nonisolated private static func storedImage(in directory: URL?, url: URL, size: Size) -> CGImage? {
        guard let directory else { return nil }
        let storedSizes: [Size] = size == .standard ? [.standard, .large] : [.large]
        for storedSize in storedSizes {
            if let stored = try? Data(contentsOf: file(directory, image: url, suffix: "\(storedSize.rawValue)")),
               let decoded = decodeImage(stored, maxShortSide: size.rawValue) {
                return decoded
            }
        }
        return nil
    }

    /// Reuses stored artwork at the requested resolution or larger before going to the network.
    nonisolated private func load(_ url: URL, size: Size, origin: URL?) async -> Outcome {
        if Task.isCancelled { return .unavailable }
        if let decoded = Self.storedImage(in: directory, url: url, size: size) {
            return .image(decoded)
        }
        guard !Task.isCancelled else { return .unavailable }
        if let picture = PictureInAudio(url), let file = await storedAudio?(picture.audioURL),
           let result = (try? picture.read(file)).flatMap({ Self.downscaleWithImage($0, to: size.rawValue) }) {
            await store([size: result.data], for: url)
            return .image(result.image)
        }
        guard let origin else { return await standalone(url, size: size) }
        guard let address = Self.serverURL(origin, image: url, size: size),
              let data = try? await server(address),
              !Task.isCancelled,
              let decoded = Self.decodeImage(data, maxShortSide: size.rawValue) else { return .unavailable }
        await store([size: data], for: url)
        return .image(decoded)
    }

    /// Standalone stores only the size asked for, and the 256 px version with a 512 px one when it is
    /// missing and no load is making it. A download is shared until its first load has stored its files,
    /// so a second size asked for meanwhile reuses the original instead of downloading it again.
    nonisolated private func standalone(_ url: URL, size: Size) async -> Outcome {
        if Task.isCancelled { return .unavailable }
        let (download, owned) = await download(url)
        var encoded: [Size: Data] = [:]
        var decodedRequested: CGImage?
        if let original = await download.value {
            if Task.isCancelled {
                if owned { await release(url, download) }
                return .unavailable
            }
            var sizes = [size]
            if size == .large, await !loading(url, size: .standard), let directory,
               !FileManager.default.fileExists(atPath: Self.file(directory, image: url, suffix: "\(Size.standard.rawValue)").path) {
                sizes.append(.standard)
            }
            for targetSize in sizes {
                if Task.isCancelled {
                    if owned { await release(url, download) }
                    return .unavailable
                }
                if let result = Self.downscaleWithImage(original, to: targetSize.rawValue) {
                    encoded[targetSize] = result.data
                    if targetSize == size { decodedRequested = result.image }
                }
            }
            if encoded.count == sizes.count { await store(encoded, for: url) } else {
                encoded = [:]
                decodedRequested = nil
                if let directory { Self.markFailed(directory, image: url) }
            }
        }
        if owned { await release(url, download) }
        if Task.isCancelled { return .unavailable }
        if let image = decodedRequested { return .image(image) }
        if size == .large, let small = Self.storedImage(in: directory, url: url, size: .standard) {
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
        do {
            if let picture = PictureInAudio(url) { return try await picture.read(from: publisher) }
            return try await publisher.read(url)
        }
        catch is CancellationError { return nil }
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

    /// Decodes and downsamples image bytes off the main actor into an eagerly decoded CGImage
    /// capped to `maxShortSide` pixels on the shorter edge (preserving cover-fit aspect ratio).
    nonisolated static func decodeImage(_ data: Data, maxShortSide: Int) -> CGImage? {
        let sourceOptions: [CFString: Any] = [kCGImageSourceShouldCache: false]
        if let source = CGImageSourceCreateWithData(data as CFData, sourceOptions as CFDictionary) {
            let count = CGImageSourceGetCount(source)
            if count > 0 {
                let primary = CGImageSourceGetPrimaryImageIndex(source)
                let index = primary < count ? primary : 0
                if let properties = CGImageSourceCopyPropertiesAtIndex(source, index, nil) as? [CFString: Any],
                   let width = properties[kCGImagePropertyPixelWidth] as? Int,
                   let height = properties[kCGImagePropertyPixelHeight] as? Int,
                   width > 0, height > 0 {
                    let longest = max(width, height), shortest = min(width, height)
                    if shortest <= maxShortSide {
                        let decodeOptions: [CFString: Any] = [
                            kCGImageSourceShouldCacheImmediately: true,
                            kCGImageSourceShouldCache: true
                        ]
                        if let orientation = properties[kCGImagePropertyOrientation] as? UInt32, orientation != 1 {
                            let options: [CFString: Any] = [
                                kCGImageSourceCreateThumbnailFromImageAlways: true,
                                kCGImageSourceCreateThumbnailWithTransform: true,
                                kCGImageSourceShouldCacheImmediately: true,
                                kCGImageSourceThumbnailMaxPixelSize: longest
                            ]
                            if let image = CGImageSourceCreateThumbnailAtIndex(source, index, options as CFDictionary) {
                                return image
                            }
                        }
                        if let image = CGImageSourceCreateImageAtIndex(source, index, decodeOptions as CFDictionary) {
                            return image
                        }
                    } else {
                        let maxPixel = min(longest, (maxShortSide * longest + shortest - 1) / shortest)
                        let options: [CFString: Any] = [
                            kCGImageSourceCreateThumbnailFromImageAlways: true,
                            kCGImageSourceCreateThumbnailWithTransform: true,
                            kCGImageSourceShouldCacheImmediately: true,
                            kCGImageSourceThumbnailMaxPixelSize: maxPixel
                        ]
                        if let image = CGImageSourceCreateThumbnailAtIndex(source, index, options as CFDictionary) {
                            return image
                        }
                    }
                }
            }
        }
        #if os(macOS)
        return rasterizeVectorImage(data, maxShortSide: maxShortSide)
        #else
        return nil
        #endif
    }

    #if os(macOS)
    /// Size-bounded rasterization fallback for vector covers (e.g. SVG/PDF) where ImageIO lacks pixel dimensions.
    nonisolated private static func rasterizeVectorImage(_ data: Data, maxShortSide: Int) -> CGImage? {
        guard maxShortSide > 0, let image = NSImage(data: data), !image.representations.isEmpty else { return nil }
        var intrinsic = image.size
        if intrinsic.width <= 0 || intrinsic.height <= 0, let rep = image.representations.first {
            intrinsic = rep.size
        }
        guard intrinsic.width > 0, intrinsic.height > 0,
              intrinsic.width.isFinite, intrinsic.height.isFinite else { return nil }
        let shortSide = min(intrinsic.width, intrinsic.height)
        let longSide = max(intrinsic.width, intrinsic.height)
        let maxLongSide = CGFloat(maxShortSide * 4)
        let scale = min(CGFloat(maxShortSide) / shortSide, maxLongSide / longSide)
        let pixelWidth = max(1, min(Int(maxLongSide), Int((intrinsic.width * scale).rounded())))
        let pixelHeight = max(1, min(Int(maxLongSide), Int((intrinsic.height * scale).rounded())))
        guard let context = CGContext(
            data: nil, width: pixelWidth, height: pixelHeight, bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ) else { return nil }
        NSGraphicsContext.saveGraphicsState()
        defer { NSGraphicsContext.restoreGraphicsState() }
        NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: false)
        image.draw(
            in: NSRect(x: 0, y: 0, width: pixelWidth, height: pixelHeight),
            from: .zero, operation: .copy, fraction: 1
        )
        return context.makeImage()
    }
    #endif

    /// A square-filling version no larger than `size` pixels on its short side, as the server's cover fit:
    /// JPEG at quality 0.8, or PNG when the image has transparent pixels. Files stored as PNG before
    /// keep working, since a stored file is read whatever its format.
    nonisolated static func downscale(_ data: Data, to size: Int) -> Data? {
        downscaleWithImage(data, to: size)?.data
    }

    nonisolated private static func downscaleWithImage(_ data: Data, to size: Int) -> (data: Data, image: CGImage)? {
        guard let image = decodeImage(data, maxShortSide: size) else { return nil }
        let transparent = isTransparent(image)
        let output = NSMutableData()
        guard let destination = CGImageDestinationCreateWithData(output, (transparent ? UTType.png : UTType.jpeg).identifier as CFString, 1, nil)
        else { return nil }
        CGImageDestinationAddImage(destination, image, transparent ? nil : [kCGImageDestinationLossyCompressionQuality: 0.8] as CFDictionary)
        guard CGImageDestinationFinalize(destination) else { return nil }
        return (output as Data, image)
    }

    /// Whether any pixel is less than opaque, not only whether the image has an alpha channel.
    nonisolated static func isTransparent(_ image: CGImage) -> Bool {
        switch image.alphaInfo {
        case .none, .noneSkipFirst, .noneSkipLast: return false
        default: break
        }
        let width = image.width, height = image.height
        let byteCount = width * height * 4
        var pixels = [UInt8](repeating: 0, count: byteCount)
        let drawn = pixels.withUnsafeMutableBytes { buffer in
            guard let context = CGContext(data: buffer.baseAddress, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                                          space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
            else { return false }
            context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
            return true
        }
        guard drawn else { return true }
        return pixels.withUnsafeBufferPointer { buf in
            var i = 3
            while i < byteCount {
                if buf[i] < 255 { return true }
                i &+= 4
            }
            return false
        }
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
        var request = makeRequest(for: url)
        guard var origin = URLComponents(url: url, resolvingAgainstBaseURL: false), origin.path == "/api/artwork" else { throw ArtworkFailure() }
        origin.path = ""; origin.query = nil
        guard let address = origin.string else { throw ArtworkFailure() }
        ServerAccess.authorize(&request, origin: address)
        let (data, response) = try await URLSession.shared.data(for: request, delegate: NoRedirects())
        guard (response as? HTTPURLResponse)?.statusCode == 200, data.count <= 8 * 1024 * 1024 else { throw ArtworkFailure() }
        return data
    }
}
