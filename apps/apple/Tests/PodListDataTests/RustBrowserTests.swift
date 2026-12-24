import Foundation
import PodListCore
import Testing

/// A protocol 12 server on 127.0.0.1. Searches for `held` wait until `release`.
private final class LibraryServer: @unchecked Sendable {
    static let count = 700, pageSize = 500
    private let listening: Int32
    private let port: UInt16
    private let state = NSCondition()
    private var stateHeld: String?
    private var stateStatus = 200
    private var reads: [(text: String?, authorization: String?)] = []
    private var pagesAsked: [Int] = []

    var origin: String { "http://127.0.0.1:\(port)" }
    var searches: [String?] { state.withLock { reads.map(\.text) } }
    /// Where each catalogue page was asked for.
    var pages: [Int] { state.withLock { pagesAsked } }
    var credentials: Set<String?> { state.withLock { Set(reads.map(\.authorization)) } }
    func hold(_ text: String?) { state.withLock { stateHeld = text; state.broadcast() } }
    func answer(_ status: Int) { state.withLock { stateStatus = status } }

    init() throws {
        let listening = socket(AF_INET, SOCK_STREAM, 0)
        var address = sockaddr_in()
        address.sin_len = UInt8(MemoryLayout<sockaddr_in>.size); address.sin_family = sa_family_t(AF_INET)
        address.sin_addr.s_addr = inet_addr("127.0.0.1")
        var length = socklen_t(MemoryLayout<sockaddr_in>.size)
        let bound = withUnsafeMutablePointer(to: &address) { pointer in
            pointer.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                bind(listening, $0, length) == 0 && listen(listening, 16) == 0 && getsockname(listening, $0, &length) == 0
            }
        }
        guard bound else { close(listening); throw POSIXError(.EADDRNOTAVAIL) }
        self.listening = listening
        port = UInt16(bigEndian: address.sin_port)
        Thread.detachNewThread { [weak self] in
            while case let client = accept(listening, nil, nil), client >= 0 {
                guard let server = self else { close(client); return }
                Thread.detachNewThread { server.serve(client) }
            }
        }
    }
    func stop() { hold(nil); shutdown(listening, SHUT_RDWR); close(listening) }

    private func serve(_ client: Int32) {
        defer { close(client) }
        var on: Int32 = 1
        setsockopt(client, SOL_SOCKET, SO_NOSIGPIPE, &on, socklen_t(MemoryLayout<Int32>.size))
        var request = Data(), buffer = [UInt8](repeating: 0, count: 65_536)
        let end = Data("\r\n\r\n".utf8)
        func more() -> Bool {
            let count = recv(client, &buffer, buffer.count, 0)
            if count > 0 { request.append(contentsOf: buffer[..<count]) }
            return count > 0
        }
        while request.range(of: end) == nil { guard more() else { return } }
        let split = request.range(of: end)!
        let head = String(decoding: request[..<split.lowerBound], as: UTF8.self).components(separatedBy: "\r\n")
        func header(_ name: String) -> String? {
            head.first { $0.lowercased().hasPrefix(name + ":") }.map { $0.dropFirst(name.count + 1).trimmingCharacters(in: .whitespaces) }
        }
        let size = Int(header("content-length") ?? "0")!
        while request.count - split.upperBound < size { guard more() else { return } }
        let path = head[0].components(separatedBy: " ")[1]
        let (status, body) = reply(path, Data(request[split.upperBound...]), header("authorization"))
        let answer = Data("HTTP/1.1 \(status) Answer\r\nContent-Length: \(body.count)\r\nConnection: close\r\n\r\n".utf8) + body
        answer.withUnsafeBytes { raw in
            var sent = 0
            while sent < raw.count {
                let count = send(client, raw.baseAddress! + sent, raw.count - sent, 0)
                guard count > 0 else { return }
                sent += count
            }
        }
    }

    private func reply(_ path: String, _ body: Data, _ authorization: String?) -> (Int, Data) {
        func json(_ value: Any) -> (Int, Data) { (200, try! JSONSerialization.data(withJSONObject: value, options: .fragmentsAllowed)) }
        let count = Self.count
        switch path.components(separatedBy: "?")[0] {
        case "/api/devices": return (200, body)
        case "/api/sync/push": return json(["cursor": 2, "accepted": 1])
        case "/api/sync/pull": return json(["cursor": 2, "snapshot": NSNull(), "operations": []])
        case "/api/library/changes":
            let since = Int(path.components(separatedBy: "since=")[1])!, end = min(count, since + Self.pageSize)
            state.withLock { pagesAsked.append(since) }
            return json(["cursor": end, "more": end < count,
                "subscriptions": [["id": "pod", "feedUrl": "https://example.test/feed", "websiteUrl": nil, "title": "Podcast", "author": nil,
                    "description": nil, "artwork": nil, "subscribedAt": 1, "unsubscribedAt": nil, "playedThreshold": nil,
                    "playbackSettings": [:]] as [String: Any?]],
                "episodes": (since..<end).map { ["id": "ep-\($0)", "subscriptionId": "pod", "guid": "\($0)", "title": "Episode \($0)",
                    "description": "", "published": 1_000_000 - $0, "duration": nil, "audioUrl": "https://example.test/a.mp3",
                    "websiteUrl": nil, "artwork": nil, "chapters": [], "audioUpdatedAt": nil] as [String: Any?] }])
        case "/api/reads/filter":
            let asked = try! JSONSerialization.jsonObject(with: body) as! [String: Any]
            let text = (asked["filter"] as? [String: Any])?["text"] as? String
            let status = state.withLock {
                reads.append((text, authorization))
                state.broadcast()
                while let stateHeld, stateHeld == text { state.wait() }
                return stateStatus
            }
            guard status == 200 else { return (status, Data()) }
            let offset = asked["offset"] as! Int, end = min(count, offset + (asked["pageSize"] as! Int))
            return json(["total": count, "offset": offset, "continuation": nil, "cursors": ["state": 1, "library": count],
                "items": (offset..<end).map { ["id": "ep-\($0)", "subscriptionId": "pod", "title": "Episode \($0)", "podcast": "Podcast",
                    "published": 1_000_000 - $0, "duration": nil, "artworkUrl": nil, "played": $0 == 1, "starred": false] as [String: Any?] }] as [String: Any?])
        default: return (404, Data())
        }
    }

    func waitForSearch(_ text: String) async throws -> Bool {
        for _ in 0..<4_000 {
            if state.withLock({ reads.contains { $0.text == text } }) { return true }
            try await Task.sleep(for: .milliseconds(5))
        }
        return false
    }
}

/// Only what the test put there. Browsing may read it and nothing else.
private final class Secrets: CoreSecretsStore {
    let sessions: [String: String]
    init(_ sessions: [String: String]) { self.sessions = sessions }
    func read(account: String) throws -> String? { sessions[account] }
    func write(account: String, secret: String) throws { throw CoreFfiError.Message(detail: "read only") }
    func delete(account: String) throws { throw CoreFfiError.Message(detail: "read only") }
}

private final class Phone {
    let directory = FileManager.default.temporaryDirectory.appendingPathComponent("PodListRustBrowser-" + UUID().uuidString)
    let server: LibraryServer
    private let secrets: Secrets
    private let address: CoreBrowserServer
    private(set) var library: CoreLibrary
    private(set) var browser: CoreLibraryBrowser

    init(token: String? = nil) throws {
        let server = try LibraryServer()
        self.server = server
        let session = token.map { [server.origin: #"{"token":"\#($0)","serverId":"test"}"#] } ?? [:]
        secrets = Secrets(session)
        address = CoreBrowserServer(origin: server.origin, userAgent: "PodList test", allowInsecureLocalhost: true)
        library = try CoreLibrary.open(dbPath: directory.appendingPathComponent("podlist.sqlite").path, secrets: secrets)
        browser = try library.browser(server: address)
    }
    /// As a new process would find it.
    func restart() throws {
        library = try CoreLibrary.open(dbPath: directory.appendingPathComponent("podlist.sqlite").path, secrets: secrets)
        browser = try library.browser(server: address)
    }
    deinit { server.stop(); try? FileManager.default.removeItem(at: directory) }

    func open(_ query: String) throws -> CoreListUpdate {
        try browser.open(list: .search(query: query), near: 0, source: .automatic)
    }

    /// Send every request, and return the updates in order.
    func settle(_ first: CoreListUpdate) throws -> [CoreListUpdate] {
        var updates = [first], requests = first.requests
        while let request = requests.popLast() {
            let next = try browser.apply(answer: browser.load(request: request), keep: 0)
            updates.append(next)
            requests += next.requests
        }
        return updates
    }

    func star(_ id: String) throws {
        _ = try library.recordEditJson(deviceId: "mac", changeJson: #"{"_tag":"SetStar","episodeId":"\#(id)","starred":true}"#, at: 5, standalone: false)
    }
    func sync() throws {
        _ = try library.syncServerAs(origin: server.origin, deviceName: "Mac", deviceKind: "desktop", userAgent: "PodList test", allowInsecureLocalhost: true)
    }
    func syncInPages(_ listener: Pages = Pages()) throws -> CoreSyncEnd {
        try library.syncInPages(server: address, deviceName: "Mac", deviceKind: "desktop", cancel: listener.cancel, listener: listener)
    }
}

/// `onPage` runs inside the sync, after each page is saved.
private final class Pages: CoreSyncListener, @unchecked Sendable {
    let cancel = CoreCancelToken()
    private let onPage: (CoreSyncProgress, CoreCancelToken) -> Void
    init(onPage: @escaping (CoreSyncProgress, CoreCancelToken) -> Void = { _, _ in }) { self.onPage = onPage }
    func progressed(progress: CoreSyncProgress) {
        if progress.step == .catalogue { onPage(progress, cancel) }
    }
}

private final class Steps: CoreSearchIndexListener, @unchecked Sendable {
    let cancel = CoreCancelToken()
    let stopAfter: Int
    private(set) var waiting: [UInt64] = []
    init(stopAfter: Int = .max) { self.stopAfter = stopAfter }
    func progressed(progress: CoreSearchIndexProgress) {
        waiting.append(progress.waiting)
        if waiting.count == stopAfter { cancel.cancel() }
    }
}

@Suite("Rust Library browser", .timeLimit(.minutes(1)))
struct RustBrowserTests {
    @Test("The server's list hands over to this Device's own without moving")
    func handover() throws {
        let phone = try Phone(token: "secret-a")
        let shown = try #require(phone.settle(phone.open("")).last)
        #expect(shown.list.stage == .server && shown.list.total == UInt64(LibraryServer.count) && shown.list.importing)
        #expect(shown.change == .replaced && shown.blocks.first?.rows.first?.id == "ep-0")
        try phone.star("ep-1")
        let edited = try #require(phone.browser.want(row: 1).blocks.first?.rows[1])
        #expect(edited.played && edited.starred)

        let owed = try phone.browser.want(row: 400)
        #expect(owed.blocks.isEmpty && owed.requests.count == 1)
        try phone.sync()
        let done = try #require(phone.settle(phone.browser.refresh()).last)
        #expect(done.list.stage == .complete && done.change == .kept)
        #expect(done.list.generation == shown.list.generation)
        #expect(done.blocks.map(\.offset) == [400 / coreListBlockSize() * coreListBlockSize()])
        guard case let .ready(ids) = try phone.browser.select(generation: done.list.generation, ranges: [.init(start: 600, end: 602)]) else {
            Issue.record("The complete order has every row"); return
        }
        #expect(ids == ["ep-600", "ep-601"])
        #expect(phone.server.credentials == ["Bearer secret-a"])

        let stranger = try Phone()
        _ = try stranger.settle(stranger.open(""))
        #expect(stranger.server.credentials == [nil])
    }

    @Test("Typing cancels the search before, and its late answer changes nothing")
    func rapidSearches() async throws {
        let phone = try Phone()
        phone.server.hold("p")
        let first = try #require(phone.open("p").requests.first)
        let browser = phone.browser
        let slow = Task.detached(executorPreference: BlockingThreads.shared) { try browser.load(request: first) }
        #expect(try await phone.server.waitForSearch("p"))
        try phone.star("ep-2")
        let shown = try #require(phone.settle(phone.open("po")).last)
        #expect(first.isCancelled())
        // Free although the server still hasn't answered.
        let late = try await phone.browser.apply(answer: slow.value, keep: 0)
        #expect(late.change == .stale && late.list == shown.list)
        #expect(shown.blocks.first?.rows[2].starred == true)

        let old = try phone.browser.load(request: #require(phone.open("a").requests.first))
        let new = try phone.browser.load(request: #require(phone.open("ab").requests.first))
        #expect(try phone.browser.apply(answer: new, keep: 0).change == .replaced)
        #expect(try phone.browser.apply(answer: old, keep: 0).change == .stale)
    }

    @Test("A failure keeps the rows and can be retried")
    func failures() throws {
        let phone = try Phone()
        let shown = try #require(phone.settle(phone.open("")).last)
        for (status, failure) in [(401, CoreReadFailure.pairingRequired), (503, .refused(status: 503))] {
            phone.server.answer(status)
            let failed = try #require(phone.settle(phone.browser.want(row: 300)).last)
            #expect(failed.failure == failure && failed.list == shown.list)
        }
        phone.server.answer(200)
        #expect(try phone.settle(phone.browser.want(row: 300)).last?.blocks.first?.rows.first?.id == "ep-256")
        let page = try #require(phone.browser.want(row: 600).requests.first)
        phone.browser.unwant(row: 600)
        #expect(page.isCancelled())
    }

    @Test("An import can be searched from its first page, stopped, and continued after a restart")
    func interruptedImport() throws {
        let phone = try Phone()
        let page = UInt64(LibraryServer.pageSize)
        var saved: [CoreSyncProgress] = [], here: UInt64?, elsewhere: CoreListStage?
        let stopped = try phone.syncInPages(Pages { progress, cancel in
            saved.append(progress)
            let open = try? phone.browser.open(list: .search(query: "episode 499"), near: 0, source: .device)
            here = open.flatMap { try? phone.settle($0).last?.list.total }
            // The rest is found on the server, whose rows are shown until this Device has them all.
            elsewhere = try? phone.settle(phone.open("episode 699")).last?.list.stage
            cancel.cancel()
        })
        #expect(stopped == .cancelled)
        #expect(saved == [.init(step: .catalogue, received: page, episodes: page)])
        #expect(here == 1 && elsewhere == .server)

        try phone.restart()
        #expect(try phone.library.searchIndexProgress() == .init(episodes: page, waiting: page, catalogueComplete: false))
        let shown = try #require(phone.settle(phone.open("")).last)
        #expect(shown.list.stage == .server)
        #expect(try phone.syncInPages() == .complete)
        // It goes on after the page it has. The next one was also read ahead before it stopped.
        #expect(phone.server.pages.first == 0 && Set(phone.server.pages.dropFirst()) == [LibraryServer.pageSize])
        let done = try #require(phone.settle(phone.browser.refresh()).last)
        #expect(done.list.stage == .complete && done.change == .kept)
        #expect(done.list.generation == shown.list.generation)
    }

    @Test("Indexing reports progress, stops when asked and goes on after a restart")
    func indexing() throws {
        let phone = try Phone()
        #expect(try phone.syncInPages() == .complete)
        let all = UInt64(LibraryServer.count)
        #expect(try phone.library.searchIndexProgress() == .init(episodes: all, waiting: all, catalogueComplete: true))
        let some = Steps(stopAfter: 1)
        let left = try phone.library.indexSearch(cancel: some.cancel, listener: some).waiting
        #expect(some.waiting == [left] && left > 0 && left < all)
        try phone.restart()
        #expect(try phone.library.searchIndexProgress().waiting == left)
        #expect(try phone.settle(phone.open("episode 699")).last?.list.total == 1)
        let rest = Steps()
        #expect(try phone.library.indexSearch(cancel: rest.cancel, listener: rest).waiting == 0)
        #expect(rest.waiting.last == 0 && rest.waiting == rest.waiting.sorted(by: >))
    }
}
