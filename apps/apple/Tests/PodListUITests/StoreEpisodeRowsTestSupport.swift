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
            // Fail a broken test without repeatedly waking the main actor. Most
            // milestones are main-actor publications, so charge each second only
            // as far as the main actor was free to deliver one; see `waitForMainActor`.
            group.addTask {
                var charged = Duration.zero
                while charged < .seconds(20) {
                    let start = ContinuousClock.now
                    do { try await Task.sleep(for: .seconds(1)) } catch { return false }
                    await MainActor.run {}
                    charged += min(start.duration(to: .now), .seconds(1) + mainActorTurn)
                }
                return false
            }
            defer { group.cancelAll() }
            return await group.next() == true
        }
        try #require(received, "Timed out waiting for \(milestone)", sourceLocation: sourceLocation)
    }
}

/// The longest pause a wait charges between two of its main-actor turns.
let mainActorTurn = Duration.milliseconds(100)

/// Polls a main-actor condition within a budget of time this test could run.
/// Parallel tests share the main actor, and one can lay out a full SwiftUI window
/// for seconds at a time. The refresh a condition waits for is queued behind that
/// work as well, so a wall-clock deadline can expire a few turns before the
/// condition holds. A longer gap between polls is charged as one turn.
@MainActor func waitForMainActor(budget: Duration, poll: Duration, _ condition: () -> Bool,
                                 beforeEachCheck: () -> Void = {}) async throws -> Bool {
    var charged = Duration.zero
    var last = ContinuousClock.now
    while true {
        beforeEachCheck()
        if condition() { return true }
        if charged >= budget { return false }
        try await Task.sleep(for: poll)
        let now = ContinuousClock.now
        charged += min(last.duration(to: now), poll + mainActorTurn)
        last = now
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
