import Foundation
import PodListDomain
import struct PodListDomain.Operation

/// This Library is whole, but the shared engine's copy of it is lost or damaged, so opening it means going
/// on without the changes that only the copy had. Only the user can decide that.
package struct SharedCopyLost: Error {
    package enum Loss: Sendable {
        case missing
        case damaged
        /// Both files can be read, but they don't belong together, or one was changed out of turn.
        case mismatched
    }
    package let loss: Loss
    let handoff: SharedLibraryHandoff
    package var standalone: Bool { handoff.standalone }

    /// Files can come back between the warning and the answer, for example from a backup, so this tries
    /// them once more, and gives up the copy only if it is still lost. What is left of it is kept.
    @concurrent package func openWithoutCopy() async throws {
        do { try await handoff.settle() } catch {
            guard handoff.loss(behind: error) != nil else { throw error }
            try handoff.abandonCopy()
        }
    }

    /// What `openWithoutCopy` kept, now or earlier.
    package func keptFiles() -> [URL] { SharedLibraryHandoff.keptFiles(beside: handoff.library) }
}

extension SharedLibraryHandoff {
    /// `settle`, which throws `SharedCopyLost` if this Library can open without the copy.
    @concurrent package func settleOrReportLoss() async throws {
        do { try await settle() } catch {
            guard let loss = loss(behind: error) else { throw error }
            throw SharedCopyLost(loss: loss, handoff: self)
        }
    }

    /// Nil if waiting, more space or another try can help, or if giving up the copy would not.
    fileprivate func loss(behind error: any Error) -> SharedCopyLost.Loss? {
        // Without this Library's own file, the copy may be all there is.
        guard Self.exists(library) else { return nil }
        do { _ = try LibraryFence.read(SQLite(path: library, readOnly: true)) } catch { return nil }
        if let refusal = error as? Refused {
            switch refusal.reason {
            case .busy, .inUse, .space: return nil
            case .missing: return .missing
            case .changed: return .mismatched
            }
        }
        // The rest don't say which file they are about.
        guard Self.exists(copy) else { return nil }
        do { try readCopy() } catch { return Self.isDamage(error) ? .damaged : nil }
        return nil
    }

    /// Everything that a return needs to be readable.
    private func readCopy() throws {
        let storage = try SQLite(path: copy, readOnly: true)
        _ = try Self.loan(in: storage)
        if let problem = try storage.text("PRAGMA quick_check(1)"), problem != "ok" { throw Refused(.changed, problem) }
        var rows: StateRows = [:]
        for table in Self.stateTables { rows[table] = try storage.query("SELECT * FROM \(table) ORDER BY rowid") }
        do { _ = try StateIndex.rowsToState(rows) } catch { throw Refused(.changed, "The copy's State can't be read: \(error)") }
        for operation in try storage.read("SELECT operation FROM local_operation UNION ALL SELECT operation FROM outbox", map: { $0.text(0) ?? "" }) {
            _ = try ProtocolJSON.decode(Operation.self, from: operation)
        }
    }

    /// Not a file that is locked, or a drive that can't be read right now.
    private static func isDamage(_ error: any Error) -> Bool {
        guard let failure = error as? DatabaseFailure else { return true }
        return ["not a database", "malformed", "no such table", "no such column"].contains { failure.description.contains($0) }
    }

    fileprivate static func keptFiles(beside library: String) -> [URL] {
        let library = URL(fileURLWithPath: library)
        let files = try? FileManager.default.contentsOfDirectory(at: library.deletingLastPathComponent(), includingPropertiesForKeys: nil)
        return (files ?? []).filter { $0.lastPathComponent.hasPrefix(library.lastPathComponent + ".abandoned-") }.sorted { $0.path < $1.path }
    }
}

extension LocalDatabase {
    /// Damaged copies that the user gave up to open this Library. The app never reads or deletes them.
    package func keptSharedCopies() throws -> [URL] {
        if let shared { return SharedLibraryHandoff.keptFiles(beside: shared.library.handoff.library) }
        guard let path = try storage.text("SELECT file FROM pragma_database_list WHERE name = 'main'"), !path.isEmpty else { return [] }
        return SharedLibraryHandoff.keptFiles(beside: path)
    }
}
