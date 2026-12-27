import Foundation
import Testing
@testable import PodListData
@testable import PodListUI

@Test func syncFreshnessExpiresAfterTwoMissedPollsAndRecovers() {
    let saved = Date(timeIntervalSince1970: 10_000)
    #expect(!SyncSchedule.isOverdue(lastSync: saved, now: saved.addingTimeInterval(123)))
    let woke = saved.addingTimeInterval(124)
    #expect(SyncSchedule.isOverdue(lastSync: saved, now: woke))
    #expect(!SyncSchedule.isOverdue(lastSync: woke, now: woke))
    #expect(SyncSchedule.isOverdue(lastSync: woke, now: saved))
}

@Test func transientSyncFailuresBackOffThenReturnToRegularPolling() {
    var schedule = SyncSchedule()
    for seconds in [2, 4, 8, 16, 32, 60, 60] {
        schedule.begin()
        #expect(schedule.finish(after: URLError(.timedOut)) == .seconds(seconds))
        #expect(schedule.phase == (seconds < 60 ? .backingOff : .waiting))
    }

    schedule.begin()
    #expect(schedule.finish(after: nil) == .seconds(60))
    schedule.begin()
    #expect(schedule.finish(after: URLError(.notConnectedToInternet)) == .seconds(2))
}

@Test(arguments: [
    SyncCompatibilityFailure("UpdateRequired") as any Error,
    HttpFailure(status: 426),
    HttpFailure(status: 422),
    SyncResponseFailure(),
    DecodingError.dataCorrupted(.init(codingPath: [], debugDescription: "Invalid response")),
    URLError(.serverCertificateUntrusted),
    URLError(.cancelled),
    CancellationError()
])
func nonTransientSyncFailuresKeepRegularPolling(error: any Error) {
    var schedule = SyncSchedule()
    schedule.begin()
    #expect(schedule.finish(after: URLError(.cannotConnectToHost)) == .seconds(2))
    schedule.begin()
    #expect(schedule.finish(after: error) == .seconds(60))
    #expect(schedule.phase == .waiting)
}

@Test func syncTriggersStillSettleAndCoalesceDuringBackoff() {
    var schedule = SyncSchedule()
    schedule.begin()
    #expect(schedule.finish(after: URLError(.networkConnectionLost)) == .seconds(2))
    let settledEarly = schedule.trigger()
    #expect(settledEarly)
    #expect(schedule.phase == .settling)
    let rescheduledSettling = schedule.trigger()
    #expect(!rescheduledSettling)

    schedule.begin()
    let rescheduledRunning = schedule.trigger()
    let rescheduledAgain = schedule.trigger()
    #expect(!rescheduledRunning)
    #expect(!rescheduledAgain)
    #expect(schedule.finish(after: URLError(.timedOut)) == .seconds(2))
    #expect(schedule.phase == .settling)

    schedule.begin()
    #expect(schedule.finish(after: nil) == .seconds(60))
    schedule.timeoutReached()
    #expect(schedule.phase == .settling)
}

@Test func whatAnotherDeviceDidIsFetchedAtOnce() {
    var schedule = SyncSchedule()
    schedule.begin()
    // It comes during a sync, which may have asked too early.
    let running = schedule.trigger(urgent: true)
    #expect(!running)
    #expect(schedule.finish(after: nil) == .zero)
    #expect(schedule.phase == .settling)
    schedule.begin()
    #expect(schedule.finish(after: nil) == .seconds(60))
    let waiting = schedule.trigger()
    #expect(waiting)
    // It doesn't wait for the edits that settle.
    let settling = schedule.trigger(urgent: true)
    #expect(settling)
}
