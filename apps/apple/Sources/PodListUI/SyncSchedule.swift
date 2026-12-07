import Foundation
import PodListData

/// One timeout after each pass. The first trigger starts a fixed two-second settling window.
/// Triggers during a pass request one more pass, so edits made after its push are not lost.
struct SyncSchedule {
    enum Phase { case waiting, backingOff, settling, running }
    private(set) var phase = Phase.waiting
    private var pending = false
    private var retryIndex = 0
    private static let retryDelays = [2, 4, 8, 16, 32].map { Duration.seconds($0) }
    static let timeout = Duration.seconds(60)
    static let settle = Duration.seconds(2)

    mutating func trigger() -> Bool {
        switch phase {
        case .waiting, .backingOff: phase = .settling; return true
        case .settling: return false
        case .running: pending = true; return false
        }
    }
    mutating func timeoutReached() { phase = .settling }
    mutating func begin() { phase = .running; pending = false }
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
            return Self.settle
        }
        phase = retryDelay == nil ? .waiting : .backingOff
        return retryDelay ?? Self.timeout
    }
}
