import PodListDomain

enum PlayerControlPolicy {
    static func cycleSpeed(_ speed: Double) -> Double {
        [1, 1.25, 1.5, 2].first { $0 > speed } ?? 1
    }

    static func stepSpeed(_ speed: Double, up: Bool) -> Double {
        min(3, max(0.5, speed + (up ? 0.25 : -0.25)))
    }

    enum SleepChoice: Equatable {
        case off, minutes(Double), chapter, episode

        var next: Self {
            switch self {
            case .off: .minutes(15)
            case .minutes(15): .minutes(30)
            case .minutes(30): .minutes(45)
            case .minutes(45): .minutes(60)
            case .minutes(60): .chapter
            case .minutes: .off
            case .chapter: .episode
            case .episode: .off
            }
        }
    }

    static func stepSleep(_ timer: SleepTimer?, uptime: Double, up: Bool) -> SleepTimer? {
        let timeLeft = if case let .until(deadline) = timer { max(0, deadline - uptime) } else { 0.0 }
        let adjusted = timeLeft + (up ? 300 : -300)
        return adjusted > 0 ? .until(uptime: uptime + adjusted) : nil
    }

    static func chapterTarget(_ chapters: [Chapter], index: Int?, position: Double, next: Bool) -> Int? {
        if index == nil { return next && !chapters.isEmpty ? 0 : nil }
        guard let index else { return nil }
        let target = next ? index + 1 : (position - chapters[index].start > 3 ? index : index - 1)
        return chapters.indices.contains(target) ? target : nil
    }
}
