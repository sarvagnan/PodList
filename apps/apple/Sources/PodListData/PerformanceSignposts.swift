import Darwin
import OSLog

/// Interval names are listed in apps/apple/README.md for cross-stage comparisons.
package enum PerformanceSignposts {
    private static let signposter = OSSignposter(subsystem: "app.podlist", category: "Performance")

    package static var isEnabled: Bool { signposter.isEnabled }

    package static func syncResources(stallSeconds: Double, rssBytes: Int) {
        signposter.emitEvent("SyncResources", "Main actor delay: \(stallSeconds) s, peak RSS: \(rssBytes) bytes")
    }

    package static func begin(_ name: StaticString) -> OSSignpostIntervalState? {
        guard signposter.isEnabled else { return nil }
        return signposter.beginInterval(name, id: signposter.makeSignpostID())
    }

    package static func end(_ name: StaticString, _ state: OSSignpostIntervalState?) {
        if let state { signposter.endInterval(name, state) }
    }

    package static func measure<T>(_ name: StaticString, _ work: () throws -> T) rethrows -> T {
        let interval = begin(name)
        defer { end(name, interval) }
        return try work()
    }
}

/// Samples queueing delay by dispatching a heartbeat from outside the main actor.
package func monitorSyncResponsiveness() -> Task<Double, Never> {
    Task.detached {
        var longest = 0.0
        while !Task.isCancelled {
            let queued = ContinuousClock.now
            let executed = await MainActor.run { ContinuousClock.now }
            let delay = queued.duration(to: executed).components
            longest = max(longest, Double(delay.seconds) + Double(delay.attoseconds) / 1e18)
            try? await Task.sleep(for: .milliseconds(5))
        }
        return longest
    }
}

package func peakRSSBytes() -> Int {
    var usage = rusage()
    return getrusage(RUSAGE_SELF, &usage) == 0 ? usage.ru_maxrss : 0
}
