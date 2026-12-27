import Foundation
import PodListData

/// One timeout after each pass. The first trigger starts a fixed two-second settling window.
/// Triggers during a pass request one more pass, so edits made after its push are not lost.
struct SyncSchedule {
    enum Phase { case waiting, backingOff, settling, running }
    private(set) var phase = Phase.waiting
    private var pending = false
    private var urgent = false
    private var retryIndex = 0
    private static let retryDelays = [2, 4, 8, 16, 32].map { Duration.seconds($0) }
    static let timeout = Duration.seconds(60)
    static let settle = Duration.seconds(2)

    /// A normal poll takes 62 seconds plus network time. Allow two missed
    /// polls before offering manual recovery, including after Mac sleep.
    static func isOverdue(lastSync: Date, now: Date) -> Bool {
        let elapsed = now.timeIntervalSince(lastSync)
        return elapsed < 0 || Duration.seconds(elapsed) >= (timeout + settle) * 2
    }

    /// `urgent` doesn't wait for more changes: another Device made this one, and is done with it.
    mutating func trigger(urgent: Bool = false) -> Bool {
        switch phase {
        case .waiting, .backingOff: phase = .settling; return true
        case .settling: return urgent
        case .running: pending = true; self.urgent = self.urgent || urgent; return false
        }
    }
    mutating func timeoutReached() { phase = .settling }
    mutating func begin() { phase = .running; pending = false; urgent = false }
    mutating func finish(after error: (any Error)? = nil) -> Duration {
        let retryDelay: Duration?
        if let error, SyncClient.isTransientNetworkFailure(error) {
            retryDelay = Self.retryDelays.indices.contains(retryIndex) ? Self.retryDelays[retryIndex] : nil
            if retryDelay != nil { retryIndex += 1 }
        } else {
            retryIndex = 0
            retryDelay = nil
        }
        if pending {
            pending = false
            phase = .settling
            return urgent ? .zero : Self.settle
        }
        phase = retryDelay == nil ? .waiting : .backingOff
        return retryDelay ?? Self.timeout
    }
}
