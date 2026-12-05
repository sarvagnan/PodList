#if PODLIST_STATE_BENCH
import Synchronization

/// Used only by the opt-in release benchmark. No probe is installed in shipping builds.
package final class StateBenchmarkTrace: Sendable {
    @TaskLocal package static var current: StateBenchmarkTrace?

    package struct Sample: Sendable {
        package var phases: [String: Duration] = [:]
        package var committed: ContinuousClock.Instant?
        package var visible: ContinuousClock.Instant?
        package var recordCalls = 0
        package var timedOut = false
    }

    private let values = Mutex(Sample())
    private let deadline: ContinuousClock.Instant?

    package init(budget: Duration?) {
        deadline = budget.map { ContinuousClock.now.advanced(by: $0) }
    }

    package var sample: Sample { values.withLock { $0 } }

    package func add(_ phase: String, since start: ContinuousClock.Instant) {
        values.withLock {
            $0.phases[phase, default: .zero] += start.duration(to: .now)
            if phase == "recordAll" { $0.recordCalls += 1 }
        }
    }

    package func commit() {
        values.withLock {
            if $0.recordCalls > 0 { $0.committed = .now }
        }
    }

    package func visible() {
        values.withLock { if $0.visible == nil { $0.visible = .now } }
    }

    func checkBudget() throws {
        if let deadline, ContinuousClock.now >= deadline {
            values.withLock { $0.timedOut = true }
            throw DatabaseFailure(description: "State benchmark exceeded its time budget")
        }
    }
}
#endif
