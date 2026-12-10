import Foundation
import Testing
import zlib
@testable import PodListData
import ProtocolTestSupport

@Test func pullPageRequiresAndPreservesNullSnapshot() throws {
    let wire = #"{"cursor":12,"snapshot":null,"operations":[]}"#
    let page = try ProtocolJSON.decode(PullPage.self, from: wire)
    #expect(page.cursor == 12)
    #expect(page.snapshot == nil)
    #expect(try JSON.encoded(page) == ProtocolJSON.decode(JSON.self, from: wire))
    #expect(throws: DecodingError.self) { try ProtocolJSON.decode(PullPage.self, from: #"{"cursor":12,"operations":[]}"#) }
}

@Test func serverAddressStoresOnlyOrigins() throws {
    #expect(try ServerAddress(" https://EXAMPLE.test:8443/ ").origin.absoluteString == "https://example.test:8443")
    #expect(try ServerAddress("http://localhost:8080", allowInsecureLocalhost: true).origin.scheme == "http")
    for input in ["https://test/api", "https://user:pass@test", "https://test?secret=x", "https://test#part", "file:///tmp/a", "http://test", "https://test:0", "https://test:65536"] {
        #expect(throws: SyncResponseFailure.self) { try ServerAddress(input) }
    }
    #expect(throws: SyncResponseFailure.self) { try ServerAddress("http://example.test", allowInsecureLocalhost: true) }
}

private func gunzip(_ data: Data) -> Data? {
    var stream = z_stream()
    guard inflateInit2_(&stream, MAX_WBITS + 16, ZLIB_VERSION, Int32(MemoryLayout<z_stream>.size)) == Z_OK else { return nil }
    defer { inflateEnd(&stream) }
    var output = Data(count: max(64, data.count * 4))
    var produced = 0
    let status: Int32 = data.withUnsafeBytes { rawIn in
        stream.next_in = UnsafeMutablePointer(mutating: rawIn.bindMemory(to: Bytef.self).baseAddress)
        stream.avail_in = uInt(data.count)
        var code: Int32 = Z_OK
        repeat {
            if produced >= output.count { output.count *= 2 }
            let remaining = output.count - produced
            code = output.withUnsafeMutableBytes { rawOut in
                let base = rawOut.bindMemory(to: Bytef.self).baseAddress!
                stream.next_out = base.advanced(by: produced)
                stream.avail_out = uInt(remaining)
                return inflate(&stream, Z_NO_FLUSH)
            }
            produced = Int(stream.total_out)
        } while code == Z_OK
        return code
    }
    guard status == Z_STREAM_END else { return nil }
    output.count = produced
    return output
}

@Test func gzipCodecUsesStandardGzipFramingAndRoundTrips() throws {
    let payload = Data(String(repeating: #"{"_tag":"ReportPosition","playlistId":"default","episodeId":"ep-1","position":120},"#, count: 32).utf8)
    let compressed = try #require(GzipCodec.compress(payload))
    // RFC 1952 gzip magic header: 0x1f 0x8b 0x08 (deflate)
    #expect(compressed.starts(with: [0x1f, 0x8b, 0x08]))
    #expect(compressed.count < payload.count / 4)
    #expect(gunzip(compressed) == payload)
}

@Test func httpTransportAdvertisesGzipParserHandlesRFC9110Values() {
    #expect(HttpTransport.advertisesGzip("gzip"))
    #expect(HttpTransport.advertisesGzip("gzip, deflate"))
    #expect(HttpTransport.advertisesGzip("br, gzip;q=0.8"))
    #expect(!HttpTransport.advertisesGzip("gzip;q=0"))
    #expect(!HttpTransport.advertisesGzip("identity"))
    #expect(!HttpTransport.advertisesGzip(nil))
}

@Test func httpTransportConfiguresProperURLCacheSize() throws {
    let transport = HttpTransport(address: try ServerAddress("https://example.test"))
    #expect(transport.urlCache.memoryCapacity >= 16 * 1024 * 1024)
}

private final class LoopbackAPI: Sendable {
    struct Received: Sendable {
        let head: String
        let body: Data
        func header(_ name: String) -> String? {
            head.components(separatedBy: "\r\n").dropFirst()
                .first { $0.lowercased().hasPrefix(name.lowercased() + ":") }
                .map { String($0.dropFirst(name.count + 1)).trimmingCharacters(in: .whitespaces) }
        }
    }
    typealias Answer = (status: Int, headers: [String: String], body: Data)
    private final class Log: @unchecked Sendable { let lock = NSLock(); var items: [Received] = [] }
    private let listening: Int32
    private let log = Log()
    let port: UInt16

    init(_ respond: @escaping @Sendable (Received) -> Answer) throws {
        let listening = socket(AF_INET, SOCK_STREAM, 0)
        guard listening >= 0 else { throw POSIXError(.EMFILE) }
        var address = sockaddr_in()
        address.sin_len = UInt8(MemoryLayout<sockaddr_in>.size); address.sin_family = sa_family_t(AF_INET)
        address.sin_addr.s_addr = inet_addr("127.0.0.1"); address.sin_port = 0
        var length = socklen_t(MemoryLayout<sockaddr_in>.size)
        let bound = withUnsafeMutablePointer(to: &address) { pointer in
            pointer.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                bind(listening, $0, length) == 0 && listen(listening, 8) == 0 && getsockname(listening, $0, &length) == 0
            }
        }
        guard bound else { close(listening); throw POSIXError(.EADDRNOTAVAIL) }
        self.listening = listening
        port = UInt16(bigEndian: address.sin_port)
        let log = log
        Thread.detachNewThread {
            while case let client = accept(listening, nil, nil), client >= 0 {
                Thread.detachNewThread { Self.serve(client, log: log, respond) }
            }
        }
    }
    deinit { shutdown(listening, SHUT_RDWR); close(listening) }
    var address: ServerAddress { try! ServerAddress("http://127.0.0.1:\(port)", allowInsecureLocalhost: true) }
    var requests: [Received] { log.lock.withLock { log.items } }

    private static func serve(_ client: Int32, log: Log, _ respond: @Sendable (Received) -> Answer) {
        defer { close(client) }
        var on: Int32 = 1
        setsockopt(client, SOL_SOCKET, SO_NOSIGPIPE, &on, socklen_t(MemoryLayout<Int32>.size))
        var raw = Data(), buffer = [UInt8](repeating: 0, count: 65_536)
        let sep = Data("\r\n\r\n".utf8)
        while raw.range(of: sep) == nil {
            let count = recv(client, &buffer, buffer.count, 0)
            guard count > 0 else { return }
            raw.append(contentsOf: buffer[..<count])
        }
        let headerEnd = raw.range(of: sep)!
        let head = String(decoding: raw[..<headerEnd.lowerBound], as: UTF8.self)
        var body = Data(raw[headerEnd.upperBound...])
        let contentLength = head.components(separatedBy: "\r\n").dropFirst()
            .first { $0.lowercased().hasPrefix("content-length:") }
            .flatMap { Int($0.dropFirst("content-length:".count).trimmingCharacters(in: .whitespaces)) } ?? 0
        while body.count < contentLength {
            let count = recv(client, &buffer, buffer.count, 0)
            guard count > 0 else { break }
            body.append(contentsOf: buffer[..<count])
        }
        let received = Received(head: head, body: Data(body.prefix(contentLength)))
        log.lock.withLock { log.items.append(received) }
        let answer = respond(received)
        var text = "HTTP/1.1 \(answer.status) Answer\r\nContent-Length: \(answer.body.count)\r\nConnection: close\r\n"
        for (name, value) in answer.headers { text += "\(name): \(value)\r\n" }
        let response = Data((text + "\r\n").utf8) + answer.body
        response.withUnsafeBytes { ptr in
            var sent = 0
            while sent < ptr.count {
                let count = send(client, ptr.baseAddress! + sent, ptr.count - sent, 0)
                guard count > 0 else { return }
                sent += count
            }
        }
    }
}

@Test func httpTransportCachesETagResponsesAndHandles304NotModified() async throws {
    let payload = #"{"status":"ok","protocolVersion":8}"#
    let api = try LoopbackAPI { received in
        if received.header("If-None-Match") == "\"v8\"" {
            return (304, ["ETag": "\"v8\"", "Cache-Control": "private, no-cache"], Data())
        }
        return (200, ["ETag": "\"v8\"", "Cache-Control": "private, no-cache", "Content-Type": "application/json"], Data(payload.utf8))
    }
    defer { withExtendedLifetime(api) {} }
    let cache = URLCache(memoryCapacity: 16 * 1024 * 1024, diskCapacity: 0)
    let transport = HttpTransport(address: api.address, cache: cache)
    let first = try await transport.request(method: "GET", path: "/api/health", body: nil)
    #expect(first == payload)
    let second = try await transport.request(method: "GET", path: "/api/health", body: nil)
    #expect(second == payload)
    #expect(api.requests.count == 2)
    #expect(api.requests[1].header("If-None-Match") == "\"v8\"")
}

@Test func httpTransportGzipCompressesLargePostsOnlyAfterServerAdvertisesGzip() async throws {
    let api = try LoopbackAPI { received in
        if received.head.hasPrefix("GET /api/health ") {
            return (200, ["Accept-Encoding": "gzip, deflate", "Content-Type": "application/json"], Data(#"{"status":"ok","protocolVersion":8}"#.utf8))
        }
        return (200, ["Content-Type": "application/json"], Data(#"{"cursor":1,"accepted":1}"#.utf8))
    }
    defer { withExtendedLifetime(api) {} }
    let cache = URLCache(memoryCapacity: 16 * 1024 * 1024, diskCapacity: 0)
    let transport = HttpTransport(address: api.address, cache: cache)
    let largeBody = #"{"operations":["# + Array(repeating: #"{"id":"op","text":"repeated-sync-payload-data"}"#, count: 40).joined(separator: ",") + "]}"
    let smallBody = #"{"operations":[]}"#
    #expect(largeBody.utf8.count >= HttpTransport.gzipThresholdBytes)
    #expect(smallBody.utf8.count < HttpTransport.gzipThresholdBytes)

    // 1. Before server advertises Accept-Encoding: gzip -> sent uncompressed (safe for older servers).
    _ = try await transport.request(method: "POST", path: "/api/sync/push", body: largeBody)
    #expect(!transport.serverAcceptsGzip)
    #expect(api.requests[0].header("Content-Encoding") == nil)
    #expect(api.requests[0].body == Data(largeBody.utf8))

    // 2. Server responds with Accept-Encoding: gzip, deflate on /api/health.
    _ = try await transport.request(method: "GET", path: "/api/health", body: nil)
    #expect(transport.serverAcceptsGzip)

    // 3. Small POST (< 1024 B) remains uncompressed.
    _ = try await transport.request(method: "POST", path: "/api/sync/push", body: smallBody)
    #expect(api.requests[2].header("Content-Encoding") == nil)
    #expect(api.requests[2].body == Data(smallBody.utf8))

    // 4. Large POST (>= 1024 B) is gzip-compressed with standard framing.
    _ = try await transport.request(method: "POST", path: "/api/sync/push", body: largeBody)
    #expect(api.requests[3].header("Content-Encoding") == "gzip")
    #expect(api.requests[3].body.starts(with: [0x1f, 0x8b, 0x08]))
    #expect(api.requests[3].body.count < largeBody.utf8.count / 3)
    #expect(gunzip(api.requests[3].body) == Data(largeBody.utf8))
}
