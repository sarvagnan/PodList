import Foundation

/// Bound to 127.0.0.1 only. Stands in for a server.
public final class LoopbackAPI: Sendable {
    public struct Received: Sendable {
        public let head: String
        public let body: Data
        public func header(_ name: String) -> String? {
            head.components(separatedBy: "\r\n").dropFirst()
                .first { $0.lowercased().hasPrefix(name.lowercased() + ":") }
                .map { String($0.dropFirst(name.count + 1)).trimmingCharacters(in: .whitespaces) }
        }
    }
    public typealias Answer = (status: Int, headers: [String: String], body: Data)
    private final class Log: @unchecked Sendable { let lock = NSLock(); var items: [Received] = [] }
    private let listening: Int32
    private let log = Log()
    public let port: UInt16

    public init(_ respond: @escaping @Sendable (Received) -> Answer) throws {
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
    public var requests: [Received] { log.lock.withLock { log.items } }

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
