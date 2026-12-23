import Foundation
import Synchronization

/// Holds the reservation until the owning SQLite connection closes.
final class LibraryWriter: Sendable {
    private static let paths = Mutex(Set<String>())
    private let path: String

    static func canonicalPath(_ path: String) -> String? {
        guard path != ":memory:", !path.isEmpty else { return nil }
        return URL(fileURLWithPath: path).resolvingSymlinksInPath().standardizedFileURL.path
    }

    init(path: String) throws {
        guard Self.paths.withLock({ $0.insert(path).inserted }) else {
            throw DatabaseFailure(description: "This Library already has an open writer.")
        }
        self.path = path
    }

    deinit { _ = Self.paths.withLock { $0.remove(path) } }
}

private final class CachedLibraryWriter: Sendable {
    private let reference: Mutex<WeakReference>
    private struct WeakReference: Sendable { weak var database: LocalDatabase? }

    init(_ database: LocalDatabase) { reference = Mutex(WeakReference(database: database)) }
    var database: LocalDatabase? { reference.withLock { $0.database } }
}

private let libraryWriters = Mutex([String: CachedLibraryWriter]())

extension LocalDatabase {
    /// Multiple application clients of the same file share its actor and change history.
    package static func open(path: String, standalone: Bool = false) throws -> LocalDatabase {
        guard let canonical = LibraryWriter.canonicalPath(path) else { return try LocalDatabase(path: path, standalone: standalone) }
        return try libraryWriters.withLock { writers in
            if let database = writers[canonical]?.database {
                guard database.standalone == standalone else {
                    throw DatabaseFailure(description: "This Library is already open in a different mode.")
                }
                return database
            }
            writers = writers.filter { $0.value.database != nil }
            let database = try LocalDatabase(path: canonical, standalone: standalone)
            writers[canonical] = CachedLibraryWriter(database)
            return database
        }
    }
    /// The database that some client in this process still has open.
    static func cached(_ path: String) -> LocalDatabase? { libraryWriters.withLock { $0[path]?.database } }

    /// Another client may have opened it in the meantime.
    static func caching(_ path: String, _ open: () throws -> LocalDatabase) throws -> LocalDatabase {
        try libraryWriters.withLock { writers in
            if let database = writers[path]?.database { return database }
            let database = try open()
            writers[path] = CachedLibraryWriter(database)
            return database
        }
    }

    static func forget(_ database: LocalDatabase) {
        libraryWriters.withLock { writers in writers = writers.filter { $0.value.database.map { $0 !== database } ?? false } }
    }
}
