import CryptoKit
import Darwin
import Foundation
import Synchronization
@testable import PodListData

/// What one step of the benchmark cost this process. On a busy Mac compare `instructions` and `writtenMB`,
/// which other processes don't change. A `RustUpgradeProbe` does, as its work counts too. `cpu` depends on
/// which cores it got, and `seconds` on everything.
struct RustUpgradeCost: Codable {
    let step: String
    /// Billions of instructions.
    let instructions: Double
    /// `waitedForCPU` is how long its threads were ready while others ran.
    let seconds, cpu, waitedForCPU: Double
    /// Written to files, whether or not it reached the disk yet, and read from the disk.
    let writtenMB, readMB: Double
    /// The highest footprint this process has reached, which is what iOS limits. A rise belongs to this step.
    let peakMB: Double
    let load: Double
}

final class RustUpgradeMeter: Sendable {
    private struct Usage {
        var at = ContinuousClock.now
        var instructions = 0.0, cpu = 0.0, waited = 0.0, read = 0.0, written = 0.0, peak = 0.0
    }
    private let state = Mutex((last: usage(), costs: [RustUpgradeCost]()))

    private static func usage() -> Usage {
        var info = rusage_info_v4()
        let status = withUnsafeMutablePointer(to: &info) { pointer in
            pointer.withMemoryRebound(to: rusage_info_t?.self, capacity: 1) { proc_pid_rusage(getpid(), RUSAGE_INFO_V4, $0) }
        }
        guard status == 0 else { return Usage() }
        var base = mach_timebase_info()
        mach_timebase_info(&base)
        let seconds = { (ticks: UInt64) in Double(ticks) * Double(base.numer) / Double(base.denom) / 1e9 }
        return Usage(instructions: Double(info.ri_instructions) / 1e9, cpu: seconds(info.ri_user_time + info.ri_system_time), waited: seconds(info.ri_runnable_time),
                     read: Double(info.ri_diskio_bytesread) / 1_048_576, written: Double(info.ri_logical_writes) / 1_048_576,
                     peak: Double(info.ri_lifetime_max_phys_footprint) / 1_048_576)
    }

    /// Ends a step, and starts the next.
    func lap(_ step: String) {
        state.withLock { state in
            let now = Self.usage(), last = state.last
            let round = { (value: Double) in (value * 1_000).rounded() / 1_000 }
            var load = 0.0
            getloadavg(&load, 1)
            state.costs.append(.init(step: step, instructions: round(now.instructions - last.instructions),
                                     seconds: round((now.at - last.at) / .seconds(1)), cpu: round(now.cpu - last.cpu),
                                     waitedForCPU: round(now.waited - last.waited), writtenMB: round(now.written - last.written),
                                     readMB: round(now.read - last.read), peakMB: round(now.peak), load: round(load)))
            state.last = now
        }
    }
    var costs: [RustUpgradeCost] { state.withLock { $0.costs } }
}

/// Does a few things over and over while something else works on the same files, and times each. It also
/// keeps the largest size of the files that grow meanwhile.
final class RustUpgradeProbe: Sendable {
    typealias Action = (name: String, run: () throws -> Void)
    struct Times: Codable { let runs: Int; let medianMS, p95MS, maxMS: Double }
    struct Report: Codable {
        let times: [String: Times]
        let largestMB: [String: Double]
        let lowestFreeGB: Double
    }
    private struct Samples {
        var times = [String: [Double]]()
        var sizes = [String: Double]()
        var free = Double.infinity
    }
    private final class Box: Sendable { let samples = Mutex(Samples()) }
    private let box = Box()
    private let task: Task<Void, any Error>

    /// `growing` names the files to watch, in `directory`.
    init(directory: URL, growing: [String: String] = [:], actions: @escaping @Sendable () throws -> [Action]) {
        task = Task.detached(priority: .userInitiated) { [box] in
            let actions = try actions()
            while !Task.isCancelled {
                for action in actions {
                    let start = ContinuousClock.now
                    try action.run()
                    let time = (ContinuousClock.now - start) / .milliseconds(1)
                    box.samples.withLock { $0.times[action.name, default: []].append(time) }
                }
                let sizes = growing.mapValues { rustUpgradeMegabytes($0) }
                let free = try Double(rustUpgradeFreeBytes(directory.path)) / 1_073_741_824
                box.samples.withLock { samples in
                    samples.sizes.merge(sizes, uniquingKeysWith: max)
                    samples.free = min(samples.free, free)
                }
                try await Task.sleep(for: .milliseconds(50))
            }
        }
    }

    /// Browses Swift's Library as its Episode lists do, on a read-only connection of its own.
    static func browsing(_ profile: RustUpgradeProfile, growing: [String: String]) -> RustUpgradeProbe {
        RustUpgradeProbe(directory: profile.directory, growing: growing) {
            let storage = try SQLite(path: profile.path, readOnly: true)
            // As the viewport reader in LocalDatabase.
            try storage.execute("PRAGMA cache_size = -16384")
            let list = ViewQuery.compile(filter: .init(), sort: .publishedDesc, limit: 40, now: RustUpgradeProfile.now, mode: .ids)
            let found = ViewQuery.searchScreen("ka", size: 40)
            let last = try storage.read("SELECT max(search_id) FROM episode_notes") { $0.int(0) ?? 1 }.first!
            var random: Int64 = 1
            return [
                ("list", { _ = try storage.read(list.sql, list.params) { $0.int(0)! } }),
                ("search", { _ = try storage.read(found.sql, found.params) { $0.int(0)! } }),
                ("notes", {
                    // Somewhere else each time, so the pages are rarely cached.
                    random = (random * 48_271) % 2_147_483_647
                    _ = try storage.read("SELECT description FROM episode_notes WHERE search_id >= ? LIMIT 1", [.integer(random % last)]) { $0.text(0) }
                }),
            ]
        }
    }

    /// Throws what an action threw. Being refused or locked out is a failure.
    func stop() async throws -> Report {
        task.cancel()
        do { try await task.value } catch is CancellationError {}
        return box.samples.withLock { samples in
            Report(times: samples.times.mapValues(Self.times), largestMB: samples.sizes, lowestFreeGB: (samples.free * 10).rounded() / 10)
        }
    }

    private static func times(_ values: [Double]) -> Times {
        let sorted = values.sorted()
        let at = { (share: Double) in (sorted[Int(Double(sorted.count - 1) * share)] * 1_000).rounded() / 1_000 }
        return .init(runs: sorted.count, medianMS: at(0.5), p95MS: at(0.95), maxMS: at(1))
    }
}

func rustUpgradeMegabytes(_ paths: String...) -> Double {
    let bytes = paths.reduce(0) { $0 + ((try? FileManager.default.attributesOfItem(atPath: $1)[.size] as? Int) ?? 0) }
    return (Double(bytes) / 10_485.76).rounded() / 100
}

func rustUpgradeFreeBytes(_ path: String) throws -> Int64 {
    var info = statfs()
    guard statfs(path, &info) == 0 else { throw POSIXError(.EIO) }
    return Int64(info.f_bavail) * Int64(info.f_bsize)
}

extension SQLite {
    /// A digest of every value the query returns, one row at a time, so a large Library needn't fit in memory.
    func digest(_ sql: String, _ params: [SQLValue] = [], columns: Int32) throws -> String {
        var hash = SHA256()
        try scan(sql, params) { row in
            autoreleasepool {
                for column in 0..<columns {
                    let (kind, bytes): (UInt8, Data) = switch row.value(column) {
                    case .null: (0, Data())
                    case let .integer(value): (1, withUnsafeBytes(of: value) { Data($0) })
                    case let .real(value): (2, withUnsafeBytes(of: value) { Data($0) })
                    case let .text(value): (3, Data(value.utf8))
                    case let .blob(value): (4, value)
                    }
                    // The type and length first, so that neighbouring values can't be confused.
                    withUnsafeBytes(of: Int64(bytes.count) << 8 | Int64(kind)) { hash.update(bufferPointer: $0) }
                    hash.update(data: bytes)
                }
            }
        }
        return hash.finalize().map { String(format: "%02x", $0) }.joined()
    }
}
