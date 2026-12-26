import Foundation
import PodListDomain
import Synchronization
import zlib

public struct ServerAddress: Sendable, Equatable {
    public let origin: URL
    public init(_ input: String, allowInsecureLocalhost: Bool = false) throws {
        guard var parts = URLComponents(string: input.trimmingCharacters(in: .whitespacesAndNewlines)),
              let host = parts.host, !host.isEmpty, parts.user == nil, parts.password == nil,
              parts.query == nil, parts.fragment == nil, parts.path.isEmpty || parts.path == "/",
              parts.port == nil || (1...65535).contains(parts.port!),
              parts.scheme?.lowercased() == "https" || (allowInsecureLocalhost && parts.scheme?.lowercased() == "http" && ["localhost", "127.0.0.1", "[::1]"].contains(host.lowercased()))
        else { throw SyncResponseFailure("Invalid server origin") }
        parts.scheme = parts.scheme?.lowercased(); parts.host = host.lowercased(); parts.path = ""
        guard let url = parts.url else { throw SyncResponseFailure("Invalid server origin") }
        origin = url
    }
}
public struct HttpFailure: Error, Sendable { public let status: Int }
package final class NoRedirects: NSObject, URLSessionTaskDelegate {
    package func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
                    newRequest request: URLRequest, completionHandler: @escaping @Sendable (URLRequest?) -> Void) {
        completionHandler(nil)
    }
}

enum GzipCodec {
    /// Standard RFC 1952 gzip framing (`windowBits = 15 + 16`) via system `zlib`.
    static func compress(_ input: Data) -> Data? {
        var stream = z_stream()
        let initStatus = deflateInit2_(
            &stream,
            Z_DEFAULT_COMPRESSION,
            Z_DEFLATED,
            MAX_WBITS + 16,
            8,
            Z_DEFAULT_STRATEGY,
            ZLIB_VERSION,
            Int32(MemoryLayout<z_stream>.size)
        )
        guard initStatus == Z_OK else { return nil }
        defer { deflateEnd(&stream) }

        let bound = Int(deflateBound(&stream, uLong(input.count))) + 32
        var output = Data(count: max(64, bound))
        var produced = 0

        let status: Int32 = input.withUnsafeBytes { rawIn in
            stream.next_in = UnsafeMutablePointer(mutating: rawIn.bindMemory(to: Bytef.self).baseAddress)
            stream.avail_in = uInt(input.count)
            var code: Int32 = Z_OK
            repeat {
                if produced >= output.count {
                    output.count += max(1024, output.count / 2)
                }
                let remaining = output.count - produced
                code = output.withUnsafeMutableBytes { rawOut in
                    let base = rawOut.bindMemory(to: Bytef.self).baseAddress!
                    stream.next_out = base.advanced(by: produced)
                    stream.avail_out = uInt(remaining)
                    return deflate(&stream, Z_FINISH)
                }
                produced = Int(stream.total_out)
            } while code == Z_OK
            return code
        }

        guard status == Z_STREAM_END else { return nil }
        output.count = produced
        return output
    }
}

public struct HttpTransport: SyncTransport {
    static let memoryCacheCapacity = 16 * 1024 * 1024
    static let gzipThresholdBytes = 1024

    // Private API responses can be cached for ETag revalidation within this process.
    // Artwork uses its own disk store outside this JSON transport.
    private static let apiCache = URLCache(memoryCapacity: memoryCacheCapacity, diskCapacity: 0)

    // Static initialization schedules the migration once per process, even with multiple scenes.
    private static let legacyCacheCleanup: Void = {
        DispatchQueue.global(qos: .utility).async {
            guard let caches = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask).first else { return }
            removeLegacyDiskCache(in: caches)
        }
    }()

    package static func scheduleLegacyCacheCleanup() {
        _ = legacyCacheCleanup
    }

    static func removeLegacyDiskCache(in caches: URL) {
        let legacyCache = caches.appendingPathComponent("PodList/HTTP", isDirectory: true)
        let files = FileManager.default
        guard files.fileExists(atPath: legacyCache.path) else { return }
        try? files.removeItem(at: legacyCache)
    }

    private final class State: Sendable {
        let session: URLSession
        let cache: URLCache
        let acceptsGzip = Mutex(false)
        init(cache: URLCache) {
            self.cache = cache
            let configuration = URLSessionConfiguration.ephemeral
            configuration.httpCookieStorage = nil
            configuration.httpShouldSetCookies = false
            configuration.urlCredentialStorage = nil
            configuration.urlCache = cache
            configuration.requestCachePolicy = .useProtocolCachePolicy
            session = URLSession(configuration: configuration, delegate: NoRedirects(), delegateQueue: nil)
        }
        deinit {
            session.finishTasksAndInvalidate()
        }
    }

    let address: ServerAddress
    private let state: State

    public init(address: ServerAddress) {
        self.address = address
        self.state = State(cache: Self.apiCache)
    }

    var urlCache: URLCache { state.cache }
    var serverAcceptsGzip: Bool { state.acceptsGzip.withLock { $0 } }

    static func advertisesGzip(_ headerValue: String?) -> Bool {
        guard let headerValue else { return false }
        for token in headerValue.split(separator: ",") {
            let parts = token.split(separator: ";").map { $0.trimmingCharacters(in: .whitespaces).lowercased() }
            guard parts.first == "gzip" else { continue }
            let disabled = parts.dropFirst().contains { part in
                part.hasPrefix("q=") && Double(part.dropFirst(2)) == 0
            }
            if !disabled { return true }
        }
        return false
    }

    public func request(method: String, path: String, body: String?) async throws -> String {
        guard path.hasPrefix("/api/"), let url = URL(string: address.origin.absoluteString + path),
              url.host == address.origin.host, url.scheme == address.origin.scheme, url.port == address.origin.port
        else { throw SyncResponseFailure("Invalid API path") }
        var request = URLRequest(url: url, cachePolicy: path == "/api/health" ? .reloadIgnoringLocalCacheData : .useProtocolCachePolicy)
        ServerAccess.authorize(&request, origin: address.origin.absoluteString)
        request.httpMethod = method
        request.timeoutInterval = Self.timeout(method: method, path: path)
        request.setValue("PodList Apple", forHTTPHeaderField: "User-Agent")
        request.setValue("application/json", forHTTPHeaderField: "Accept")
        request.setValue(String(SyncProtocol.version), forHTTPHeaderField: SyncProtocol.header)
        if let body {
            let rawBody = Data(body.utf8)
            if method.uppercased() == "POST",
               rawBody.count >= Self.gzipThresholdBytes,
               state.acceptsGzip.withLock({ $0 }),
               let compressed = GzipCodec.compress(rawBody),
               compressed.count < rawBody.count {
                request.httpBody = compressed
                request.setValue("gzip", forHTTPHeaderField: "Content-Encoding")
            } else {
                request.httpBody = rawBody
            }
            request.setValue("application/json; charset=utf-8", forHTTPHeaderField: "Content-Type")
        }
        let (data, response) = try await state.session.data(for: request)
        guard let http = response as? HTTPURLResponse else { throw SyncResponseFailure() }
        if http.value(forHTTPHeaderField: "X-PodList-Pairing") == "required" { throw HttpFailure(status: 401) }
        if let acceptEncoding = http.value(forHTTPHeaderField: "Accept-Encoding") {
            let supportsGzip = Self.advertisesGzip(acceptEncoding)
            state.acceptsGzip.withLock { $0 = supportsGzip }
        }
        if [426, 422].contains(http.statusCode), let failure = try? JSONDecoder().decode(SyncCompatibilityFailure.self, from: data), failure.isCompatibilityError { throw failure }
        if http.statusCode == 304 {
            if let cached = state.cache.cachedResponse(for: request),
               let text = String(data: cached.data, encoding: .utf8) {
                return text
            }
            if !data.isEmpty, let text = String(data: data, encoding: .utf8) {
                return text
            }
            throw HttpFailure(status: 304)
        }
        guard (200...299).contains(http.statusCode) else { throw HttpFailure(status: http.statusCode) }
        guard let text = String(data: data, encoding: .utf8) else { throw SyncResponseFailure("Response is not UTF-8") }
        return text
    }

    static func timeout(method: String, path: String) -> TimeInterval {
        let route = path.prefix { $0 != "?" }
        switch route {
        case "/api/access":
            // A cold Serve connection can outlast the quick health-check budget.
            // Never automatically retry a single-use pairing invitation.
            return 15
        case "/api/subscriptions/import", "/api/subscriptions/bring-over":
            // Bulk transfers can resolve or copy several subscriptions in one request.
            return 120
        case "/api/directory/search", "/api/subscriptions", "/api/podcasts/read", "/api/podcasts/episodes":
            // Allow for a slow publisher or a directory lookup that falls back to a second upstream.
            return 30
        case "/api/sync/pull", "/api/sync/push", "/api/library/changes", "/api/devices":
            // Give cold servers time to serve the first catalogue page, snapshot or write.
            return 10
        case _ where route.hasPrefix("/api/episodes/") && route.hasSuffix("/chapters"):
            // The first lookup of an Episode reads its audio at the publisher.
            return 40
        case _ where method == "POST" && route.hasPrefix("/api/subscriptions/") && route.hasSuffix("/refresh"):
            // A single-feed refresh waits for its publisher.
            return 30
        default:
            // Keep lightweight requests such as connection checks quick to fail.
            return 2
        }
    }
}
