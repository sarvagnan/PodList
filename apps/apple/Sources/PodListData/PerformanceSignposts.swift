import OSLog

/// Interval names are listed in apps/apple/README.md for cross-stage comparisons.
package enum PerformanceSignposts {
    private static let signposter = OSSignposter(subsystem: "app.podlist", category: "Performance")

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
