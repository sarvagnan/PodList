import Foundation

public struct ListeningAmount: Codable, Equatable, Sendable {
    public var day: String
    public var subscriptionId: String
    public var seconds: Double

    public init(day: String, subscriptionId: String, seconds: Double) {
        self.day = day
        self.subscriptionId = subscriptionId
        self.seconds = seconds
    }
}

public enum Listening {
    public struct Sample: Equatable, Sendable {
        public var at: Double
        public var position: Double
        public init(at: Double, position: Double) { self.at = at; self.position = position }
    }
    public struct Measured: Equatable, Sendable {
        public var day: String
        public var seconds: Double
    }

    public static func sample(before: Sample?, after: Sample, speed: Double, offsetMinutes: Int) -> [Measured] {
        guard let before, speed > 0 else { return [] }
        let elapsed = (after.at - before.at) / 1000
        let progress = (after.position - before.position) / speed
        guard elapsed > 0, elapsed <= 30, progress > 0, progress <= elapsed + 1 else { return [] }
        let seconds = min(elapsed, progress)
        return split(seconds: seconds, endingAt: after.at, offsetMinutes: offsetMinutes)
    }

    /// Divides listening that ends at `end` between the local days it falls on.
    public static func split(seconds: Double, endingAt end: Double, offsetMinutes: Int) -> [Measured] {
        guard seconds.isFinite, seconds > 0 else { return [] }
        let offset = Double(offsetMinutes) * 60_000
        let start = end - seconds * 1000
        let midnight = (floor((start - offset) / 86_400_000) + 1) * 86_400_000 + offset
        func day(_ at: Double) -> String {
            let date = Date(timeIntervalSince1970: floor(at - offset) / 1000)
            let calendar = Calendar(identifier: .gregorian)
            var utc = calendar; utc.timeZone = TimeZone(secondsFromGMT: 0)!
            let c = utc.dateComponents([.year, .month, .day], from: date)
            return String(format: "%04d-%02d-%02d", c.year!, c.month!, c.day!)
        }
        if midnight >= end { return [Measured(day: day(start), seconds: seconds)] }
        return [Measured(day: day(start), seconds: (midnight - start) / 1000),
                Measured(day: day(end), seconds: (end - midnight) / 1000)]
    }

    public static func add(_ log: ListeningLog, amounts: [ListeningAmount]) -> ListeningLog {
        var next = log
        for amount in amounts { next[amount.day, default: [:]][amount.subscriptionId, default: 0] += amount.seconds }
        return next
    }

    /// Coalesces entries sharing the same `(day, subscriptionId)` by summing their `seconds`,
    /// preserving first-seen order.
    public static func coalesce(_ amounts: [ListeningAmount]) -> [ListeningAmount] {
        var result: [ListeningAmount] = []
        result.reserveCapacity(min(amounts.count, 4))
        for amount in amounts {
            if let index = result.firstIndex(where: { $0.day == amount.day && $0.subscriptionId == amount.subscriptionId }) {
                result[index].seconds += amount.seconds
            } else {
                result.append(amount)
            }
        }
        return result
    }
}
