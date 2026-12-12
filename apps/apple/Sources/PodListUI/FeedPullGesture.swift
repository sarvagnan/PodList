#if os(macOS)
/// Decides whether the finger-down part of a scroll requests a refresh.
/// Distances are points of actual elastic overscroll, not cumulative deltas.
struct FeedPullGesture {
    enum Phase: Sendable {
        case began(atTop: Bool, available: Bool)
        case changed(x: Double, y: Double)
        case ended(distance: Double, available: Bool)
        case cancelled, momentum, unphased
    }

    enum Indicator: Equatable { case pulling, ready }

    private enum State { case idle, undecided(x: Double, y: Double), vertical }
    private static let directionSlop = 4.0
    private static let indicatorThreshold = 28.0
    private static let releaseThreshold = 54.0
    private var state = State.idle

    var isTracking: Bool {
        if case .idle = state { return false }
        return true
    }

    func indicator(at distance: Double) -> Indicator? {
        guard case .vertical = state, distance >= Self.indicatorThreshold else { return nil }
        return distance >= Self.releaseThreshold ? .ready : .pulling
    }

    @discardableResult
    mutating func handle(_ phase: Phase) -> Bool {
        switch phase {
        case let .began(atTop, available):
            state = atTop && available ? .undecided(x: 0, y: 0) : .idle
        case let .changed(x, y):
            guard case let .undecided(previousX, previousY) = state else { return false }
            let dx = previousX + x
            let dy = previousY + y
            if max(abs(dx), abs(dy)) >= Self.directionSlop {
                state = abs(dy) > abs(dx) ? .vertical : .idle
            } else {
                state = .undecided(x: dx, y: dy)
            }
        case let .ended(distance, available):
            let refresh = available && indicator(at: distance) == .ready
            state = .idle
            return refresh
        case .cancelled, .momentum, .unphased:
            state = .idle
        }
        return false
    }
}
#endif
