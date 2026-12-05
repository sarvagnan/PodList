#if os(macOS)
import Testing
@testable import PodListUI

final class StoreTestSignal: Sendable {
    private let events = AsyncStream<Void>.makeStream()

    func send() { events.continuation.yield(()) }

    func wait(_ milestone: String, sourceLocation: SourceLocation = #_sourceLocation) async throws {
        let stream = events.stream
        let received = await withTaskGroup(of: Bool.self) { group in
            group.addTask {
                var iterator = stream.makeAsyncIterator()
                return await iterator.next() != nil
            }
            // Fail a broken test without repeatedly waking the main actor.
            group.addTask {
                try? await Task.sleep(for: .seconds(20))
                return false
            }
            defer { group.cancelAll() }
            return await group.next() == true
        }
        try #require(received, "Timed out waiting for \(milestone)", sourceLocation: sourceLocation)
    }
}

@MainActor func waitForInitialStoreOrder(_ rows: StoreEpisodeRows,
                                         sourceLocation: SourceLocation = #_sourceLocation) async throws {
    if rows.totalCount != nil { return }
    let publication = StoreTestSignal()
    let observer = rows.observe { update in
        if case .order = update, rows.totalCount != nil { publication.send() }
    }
    defer { rows.stopObserving(observer) }
    try await publication.wait("the initial Store Episode order", sourceLocation: sourceLocation)
}

#if DEBUG
@MainActor final class StoreReadBarrier {
    private let arrivals = StoreTestSignal()
    private var entries = 0
    private var opened = false
    private var waiters: [CheckedContinuation<Void, Never>] = []

    var isHolding: Bool { !waiters.isEmpty }

    func hold() async {
        guard !opened else { return }
        await withCheckedContinuation { continuation in
            waiters.append(continuation)
            entries += 1
            arrivals.send()
        }
    }

    func waitForEntries(_ count: Int = 1, sourceLocation: SourceLocation = #_sourceLocation) async throws {
        for _ in 0..<count {
            try await arrivals.wait("a read to reach its barrier", sourceLocation: sourceLocation)
        }
        try #require(entries == count, sourceLocation: sourceLocation)
    }

    func release() {
        opened = true
        let waiting = waiters
        waiters.removeAll()
        for continuation in waiting { continuation.resume() }
    }
}

@MainActor func waitForStoreOrder(_ rows: StoreEpisodeRows, sourceLocation: SourceLocation = #_sourceLocation,
                                  matching matches: @escaping () -> Bool) async throws {
    if matches() { return }
    let publication = StoreTestSignal()
    rows.didPublishOrder = { if matches() { publication.send() } }
    defer { rows.didPublishOrder = nil }
    try await publication.wait("the Store Episode order publication", sourceLocation: sourceLocation)
}
#endif
#endif
