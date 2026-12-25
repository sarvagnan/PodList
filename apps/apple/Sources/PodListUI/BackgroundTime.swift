#if canImport(UIKit)
import UIKit
#endif

/// iOS and tvOS suspend an app about two seconds after someone leaves it, and lending a Library or taking it back
/// can need longer. This asks for the time to finish. If that runs out too, the app is suspended in the
/// middle, as it would have been, and goes on from there or at the next launch.
@MainActor struct BackgroundTime {
    /// Nil if the system gives no time. It calls `expired` when the time is up, and ends an app that
    /// doesn't give the task back before that returns.
    var begin: (_ expired: @escaping @MainActor @Sendable () -> Void) -> Int?
    var end: (Int) -> Void

    static let system: Self = {
        #if canImport(UIKit)
        Self(begin: { expired in
            let task = UIApplication.shared.beginBackgroundTask(withName: "Open Library", expirationHandler: expired)
            return task == .invalid ? nil : task.rawValue
        }, end: { UIApplication.shared.endBackgroundTask(UIBackgroundTaskIdentifier(rawValue: $0)) })
        #else
        // Mac apps aren't suspended for this.
        Self(begin: { _ in nil }, end: { _ in })
        #endif
    }()

    private final class Held {
        var task: Int?
        var expired = false
    }

    func during<T>(_ work: () async throws -> T) async rethrows -> T {
        let held = Held(), end = end
        func finish() {
            guard let task = held.task else { return }
            held.task = nil
            end(task)
        }
        held.task = begin {
            held.expired = true
            finish()
        }
        // The time was up before there was a task to give back.
        if held.expired { finish() }
        defer { finish() }
        return try await work()
    }
}
