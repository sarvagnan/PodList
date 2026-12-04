import Foundation
import Synchronization

/// A disconnect or a delegate request can arrive before a Library database is open.
package final class SpotlightJournal: Sendable {
    package enum Work: String, Sendable { case deletion, repair }

    private let directory: URL
    private let lock = Mutex(())

    package init(directory: URL) { self.directory = directory }

    private func file(_ work: Work) -> URL { directory.appendingPathComponent("spotlight-\(work.rawValue)-pending") }

    @discardableResult
    package func enqueue(_ work: Work) throws -> Data {
        try lock.withLock { _ in
            let token = Data(UUID().uuidString.utf8)
            try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
            try token.write(to: file(work), options: .atomic)
            return token
        }
    }

    package func pending(_ work: Work) throws -> Data? {
        try lock.withLock { _ in try read(work) }
    }

    package func acknowledge(_ work: Work, token: Data) throws {
        try lock.withLock { _ in
            if try read(work) == token { try FileManager.default.removeItem(at: file(work)) }
        }
    }

    private func read(_ work: Work) throws -> Data? {
        do { return try Data(contentsOf: file(work)) }
        catch let error as CocoaError where error.code == .fileReadNoSuchFile { return nil }
    }
}


package enum SpotlightRetry {
    package static func delay(after failures: Int) -> Duration {
        .seconds(min(60, 1 << min(6, max(0, failures))))
    }
}
