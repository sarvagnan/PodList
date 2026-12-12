#if os(macOS)
import Testing
@testable import PodListUI

@Test func pullRefreshFiresOnlyOnReleasePastThreshold() {
    var gesture = FeedPullGesture()
    let refreshedOnBegin = gesture.handle(.began(atTop: true, available: true))
    let refreshedWhilePulling = gesture.handle(.changed(x: 0, y: 30))
    #expect(!refreshedOnBegin)
    #expect(!refreshedWhilePulling)
    #expect(gesture.indicator(at: 30) == .pulling)
    #expect(gesture.indicator(at: 80) == .ready)
    let refreshedOnRelease = gesture.handle(.ended(distance: 80, available: true))
    let refreshedAgain = gesture.handle(.ended(distance: 80, available: true))
    #expect(refreshedOnRelease)
    #expect(!refreshedAgain)
}

@Test func pullRefreshCannotBeginBelowTop() {
    var gesture = FeedPullGesture()
    gesture.handle(.began(atTop: false, available: true))
    gesture.handle(.changed(x: 0, y: 100))
    #expect(gesture.indicator(at: 80) == nil)
    let refreshed = gesture.handle(.ended(distance: 80, available: true))
    #expect(!refreshed)
}

@Test func pullRefreshDisarmsWhenPulledBack() {
    var gesture = FeedPullGesture()
    gesture.handle(.began(atTop: true, available: true))
    gesture.handle(.changed(x: 0, y: 100))
    #expect(gesture.indicator(at: 80) == .ready)
    gesture.handle(.changed(x: 0, y: -50))
    #expect(gesture.indicator(at: 35) == .pulling)
    let refreshed = gesture.handle(.ended(distance: 35, available: true))
    #expect(!refreshed)
}

@Test(arguments: [FeedPullGesture.Phase.momentum, .unphased, .cancelled])
func pullRefreshDiscardsNonFingerInput(_ phase: FeedPullGesture.Phase) {
    var gesture = FeedPullGesture()
    gesture.handle(phase)
    let refreshedWithoutBegin = gesture.handle(.ended(distance: 80, available: true))
    #expect(!refreshedWithoutBegin)

    gesture.handle(.began(atTop: true, available: true))
    gesture.handle(.changed(x: 0, y: 100))
    #expect(gesture.indicator(at: 80) == .ready)
    gesture.handle(phase)
    #expect(gesture.indicator(at: 80) == nil)
    let refreshedAfterCancellation = gesture.handle(.ended(distance: 80, available: true))
    #expect(!refreshedAfterCancellation)
}

@Test(arguments: [false, true])
func pullRefreshRequiresAvailabilityAtStartAndRelease(availableAtStart: Bool) {
    var gesture = FeedPullGesture()
    gesture.handle(.began(atTop: true, available: availableAtStart))
    gesture.handle(.changed(x: 0, y: 100))
    let refreshed = gesture.handle(.ended(distance: 80, available: !availableAtStart))
    #expect(!refreshed)
}

@Test func horizontalRowSwipeDoesNotBecomeAPull() {
    var gesture = FeedPullGesture()
    gesture.handle(.began(atTop: true, available: true))
    gesture.handle(.changed(x: -2, y: 1))
    gesture.handle(.changed(x: -3, y: 2))
    gesture.handle(.changed(x: 0, y: 100))
    #expect(gesture.indicator(at: 80) == nil)
    let refreshed = gesture.handle(.ended(distance: 80, available: true))
    #expect(!refreshed)
}
#endif
