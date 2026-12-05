import Darwin
import Foundation
@testable import PodListData
import SQLite3
import SyncBenchmarkSupport

struct SyncBenchmarkMemory: Encodable {
    static func enableSQLiteAccounting() throws {
        let status = enableSQLiteMemoryAccounting()
        guard status == SQLITE_OK else { throw DatabaseFailure(description: "Enabling SQLite memory accounting: \(status)") }
    }

    struct Process: Encodable {
        let rssBytes: UInt64
        let physFootprintBytes: UInt64
        let peakRSSBytes: Int
        let mallocInUseBytes: Int
        let mallocAllocatedBytes: Int

        init() throws {
            var info = task_vm_info_data_t()
            var count = mach_msg_type_number_t(MemoryLayout<task_vm_info_data_t>.size / MemoryLayout<integer_t>.size)
            let status = withUnsafeMutablePointer(to: &info) {
                $0.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
                    task_info(mach_task_self_, task_flavor_t(TASK_VM_INFO), $0, &count)
                }
            }
            guard status == KERN_SUCCESS else { throw DatabaseFailure(description: "task_info: \(status)") }
            var stats = malloc_statistics_t()
            malloc_zone_statistics(nil, &stats)
            rssBytes = info.resident_size
            physFootprintBytes = info.phys_footprint
            peakRSSBytes = PodListData.peakRSSBytes()
            mallocInUseBytes = stats.size_in_use
            mallocAllocatedBytes = stats.size_allocated
        }
    }

    struct Sample: Encodable {
        let phase: String
        let process: Process
        let sqliteBytes: Int64?
        let sqlitePeakBytes: Int64?
        let connections: [String: SQLite.MemoryUsage]
        let walBytes: Int?
        let orderBytes: Int
        let orderCapacityBytes: Int
    }

    private(set) var samples: [Sample] = []

    mutating func sample(_ phase: String, db: LocalDatabase? = nil, path: String,
                         orderRows: Int = 0, orderCapacity: Int = 0) async throws {
        let process = try Process()
        var sqliteBytes: Int64 = 0
        var sqlitePeakBytes: Int64 = 0
        let status = sqlite3_status64(SQLITE_STATUS_MEMORY_USED, &sqliteBytes, &sqlitePeakBytes, 1)
        let connections = try await db?.connectionMemoryUsage() ?? [:]
        let walBytes = try? FileManager.default.attributesOfItem(atPath: path + "-wal")[.size] as? Int
        samples.append(Sample(phase: phase, process: process,
                              sqliteBytes: status == SQLITE_OK ? sqliteBytes : nil,
                              sqlitePeakBytes: status == SQLITE_OK ? sqlitePeakBytes : nil,
                              connections: connections, walBytes: walBytes,
                              orderBytes: orderRows * MemoryLayout<Int64>.stride,
                              orderCapacityBytes: orderCapacity * MemoryLayout<Int64>.stride))
    }
}

private extension LocalDatabase {
    func connectionMemoryUsage() async throws -> [String: SQLite.MemoryUsage] {
        var measurements = ["writer": try storage.memoryUsage()]
        measurements["episodeReader"] = try await reader?.memoryUsage()
        measurements["countReader"] = try await countReader?.memoryUsage()
        measurements["metadataReader"] = try await metadataReader?.memoryUsage()
        #if os(macOS)
        measurements["pasteboardReader"] = try pasteboardLookup?.memoryUsage()
        #endif
        return measurements
    }
}
