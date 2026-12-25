import Foundation
import PodListDomain
import struct PodListDomain.Operation
import ProtocolTestSupport
import Synchronization
@testable import PodListData

/// A local HTTP server that both clients can sync with. Its cursors continue from the fixture's.
final class RustUpgradeServer: Sendable {
    private final class Log: Sendable {
        /// The fixture's State cursor counts everything before this.
        let operations: Mutex<[Operation]>
        let pushed = Mutex<[Operation]>([])
        init(_ operations: [Operation]) { self.operations = Mutex(operations) }
    }
    static let base = RustUpgradeProfile.deltaCursor
    private let log: Log
    let api: LoopbackAPI
    var origin: String { "http://127.0.0.1:\(api.port)" }
    /// Every Operation in every push, so a second attempt shows.
    var pushed: [Operation] { log.pushed.withLock { $0 } }
    var cursor: Int64 { log.operations.withLock { Self.base + Int64($0.count) } }
    /// Requests that carry a cursor or an edit.
    var paths: [String] { api.requests.map { String($0.head.split(separator: " ")[1]) }.filter { $0 != "/api/health" } }

    init(library: LibraryPage, remote: [Operation], feeds: [String: (etag: String, xml: String)] = [:]) throws {
        let log = Log(remote)
        self.log = log
        let page = try ProtocolJSON.encode(library)
        let empty = try ProtocolJSON.encode(LibraryPage(cursor: library.cursor, subscriptions: [], episodes: [], more: false))
        struct Push: Codable { let operations: [Operation] }
        api = try LoopbackAPI { request in
            func json(_ text: String) -> LoopbackAPI.Answer { (200, ["Content-Type": "application/json"], Data(text.utf8)) }
            let path = String(request.head.split(separator: " ")[1])
            let since = path.split(separator: "=").last.flatMap { Int64($0) } ?? 0
            if let feed = feeds[path] { return (200, ["Content-Type": "application/rss+xml", "ETag": feed.etag], Data(feed.xml.utf8)) }
            if path == "/api/health" { return json(#"{"status":"ok","protocolVersion":12,"release":null}"#) }
            if path == "/api/sync/push", let push = try? ProtocolJSON.decode(Push.self, from: String(decoding: request.body, as: UTF8.self)) {
                log.pushed.withLock { $0 += push.operations }
                let cursor = log.operations.withLock { operations in
                    let known = Set(operations.map(\.id))
                    operations += push.operations.filter { !known.contains($0.id) }
                    return Self.base + Int64(operations.count)
                }
                return json(#"{"cursor":\#(cursor),"accepted":\#(push.operations.count)}"#)
            }
            if path.hasPrefix("/api/sync/pull") {
                let operations = log.operations.withLock { $0 }
                let answer = PullPage(cursor: Self.base + Int64(operations.count), snapshot: nil,
                                      operations: Array(operations.dropFirst(Int(max(0, since - Self.base)))))
                if let text = try? ProtocolJSON.encode(answer) { return json(text) }
            }
            if path.hasPrefix("/api/library/changes") { return json(since < library.cursor ? page : empty) }
            return (404, [:], Data())
        }
    }
}
