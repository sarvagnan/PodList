import Dispatch

/// Threads for what holds one while it waits. Swift's own are as few as the processor's cores, and a test
/// that waits on one for work that needs one can stop every other test on a small machine.
///
/// `#expect(processExitsWith:)` is such a wait: it reads what the process says until the process has ended.
/// A test that has to do something for that process to end must leave it to these.
final class BlockingThreads: TaskExecutor {
    static let shared = BlockingThreads()
    private let queue = DispatchQueue(label: "Blocking test work", attributes: .concurrent)

    func enqueue(_ job: consuming ExecutorJob) {
        let job = UnownedJob(job)
        queue.async { job.runSynchronously(on: self.asUnownedTaskExecutor()) }
    }
}
