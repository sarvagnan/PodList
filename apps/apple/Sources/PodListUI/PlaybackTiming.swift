#if os(macOS)
import Foundation
import PodListAudio
import PodListDomain
import Synchronization

extension TrimSilence {
    var level: Int32 {
        switch self { case .off: 0; case .gentle: 1; case .balanced: 2; case .aggressive: 3 }
    }
}

// AVFoundation may decode well ahead of the audible playhead. Only accelerate
// inside a confirmed source-time interval. The tap never calls into AVPlayer,
// allocates storage, waits for the main actor, or posts a task per render quantum.
final class PauseTimeline: Sendable {
    #if DEBUG
    private let decodedEnd = Atomic<UInt64>(0)
    var decodedThrough: Double { Double(bitPattern: decodedEnd.load(ordering: .relaxed)) }
    #endif
    private final class Slot: Sendable { let value = Atomic<UInt64>(0) }
    private let ranges = (0..<64).map { _ in Slot() }
    private let speech = (0..<64).map { _ in Slot() }
    let strength: Int32
    init(_ strength: Int32) { self.strength = strength }

    func record(since: Double, through: Double, onset: Double) {
        #if DEBUG
        if through.isFinite { decodedEnd.store(through.bitPattern, ordering: .relaxed) }
        #endif
        if onset >= 0, onset.isFinite {
            speech[Int(onset * 5) % speech.count].value.store((onset + 1).bitPattern, ordering: .relaxed)
        }
        guard since >= 0, through.isFinite, through < 4_294_967, through > since else { return }
        let start = UInt64(since * 1000)
        let end = UInt64(through * 1000)
        ranges[Int(start / 200) % ranges.count].value.store(start << 32 | end, ordering: .relaxed)
    }

    func rate(at seconds: Double, preferred: Double) -> Double {
        guard strength != 0 else { return preferred }
        let time = seconds * 1000
        for range in ranges {
            let packed = range.value.load(ordering: .relaxed)
            if time >= Double(packed >> 32), time + 60 < Double(packed & 0xffff_ffff) {
                let multiplier = strength == 1 ? 1.5 : strength == 2 ? 2.0 : 3.0
                return max(preferred, min(preferred * multiplier, 3))
            }
        }
        return preferred
    }

    var boundaries: [Double] {
        speech.compactMap { slot in
            let bits = slot.value.load(ordering: .relaxed)
            return bits == 0 ? nil : Double(bitPattern: bits) - 1
        }
    }
}
#endif

struct ContextReplay {
    static let preference = "resumeWithContext"
    static var enabled: Bool {
        #if os(macOS)
        UserDefaults.standard.bool(forKey: preference)
        #else
        false
        #endif
    }
    private var pause: (time: Double, position: Double)?
    private var replayUntil = 0.0

    mutating func remember(time: Double, position: Double) {
        if pause == nil, position > replayUntil { pause = (time, position) }
    }

    mutating func consume(time: Double, position: Double, floor: Double, boundaries: [Double]) -> Double? {
        #if os(macOS)
        guard let pause else { return nil }
        self.pause = nil
        let target = pl_resume(time - pause.time, pause.position, position, floor, boundaries, Int32(boundaries.count))
        guard target >= 0 else { return nil }
        replayUntil = position
        return target
        #else
        nil
        #endif
    }
}
