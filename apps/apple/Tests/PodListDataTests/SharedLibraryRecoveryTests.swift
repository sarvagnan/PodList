import Foundation
import Testing
@testable import PodListData

/// Which failures the user is offered a way past. Each test has a temporary directory.
@Suite("Telling a lost or damaged copy from one that only has to wait")
struct SharedLibraryRecoveryTests {
    private typealias Loss = SharedCopyLost.Loss

    private static func lent(standalone: Bool = false) async throws -> RustUpgradeProfile {
        let profile = try RustUpgradeProfile(standalone: standalone)
        try await profile.populate()
        _ = try profile.openSwift()
        try profile.handoff.lend()
        return profile
    }

    private static func loss(_ handoff: SharedLibraryHandoff) async throws -> SharedCopyLost {
        try #require(await failure(handoff) as? SharedCopyLost)
    }

    private static func failure(_ handoff: SharedLibraryHandoff) async -> (any Error)? {
        do { try await handoff.settleOrReportLoss() } catch { return error }
        return nil
    }

    @Test("A copy that can't be read is damaged, however little of it is", arguments: [
        "DROP TABLE sync_meta",
        "DELETE FROM sync_meta WHERE key = 'appleHandoff'",
        "UPDATE sync_meta SET value = '{' WHERE key = 'appleHandoff'",
        "UPDATE playlist SET doc = '{'",
        "DELETE FROM setting",
    ])
    func damaged(_ damage: String) async throws {
        let profile = try await Self.lent()
        try SQLite(path: profile.handoff.copy).execute(damage)
        let lost = try await Self.loss(profile.handoff)
        // Without its loan a file is one that was never lent.
        #expect(damage.hasPrefix("DELETE FROM sync_meta") ? lost.loss == .mismatched : lost.loss == .damaged)
        #expect(throws: LibraryLent.self) { try profile.openSwift() }
        try await lost.openWithoutCopy()
        let kept = try await profile.openSwift().keptSharedCopies()
        #expect(kept == lost.keptFiles() && !kept.isEmpty)
        #expect(!SharedLibraryHandoff.exists(profile.handoff.copy))
    }

    @Test("A copy cut short is damaged")
    func truncated() async throws {
        let profile = try await Self.lent(standalone: true)
        do { try SQLite(path: profile.handoff.copy).execute("PRAGMA wal_checkpoint(TRUNCATE)") }
        let file = try #require(FileHandle(forWritingAtPath: profile.handoff.copy))
        try file.truncate(atOffset: file.seekToEnd() / 2)
        try file.close()
        let lost = try await Self.loss(profile.handoff)
        #expect(lost.loss == .damaged && lost.standalone)
        try await lost.openWithoutCopy()
        _ = try profile.openSwift()
    }

    @Test("A healthy copy that can't come back yet isn't lost")
    func waiting() async throws {
        let profile = try await Self.lent()
        var full = profile.handoff
        full.freeSpace = { _ in 0 }
        #expect(await (Self.failure(full) as? SharedLibraryHandoff.Refused)?.reason == .space)
        do {
            // Not a refusal: it only says that something has this Library open.
            let writer = try LibraryWriter(path: profile.handoff.library)
            defer { withExtendedLifetime(writer) {} }
            #expect(await Self.failure(profile.handoff) is DatabaseFailure)
        }
        #expect(SharedLibraryHandoff.exists(profile.handoff.copy))
        #expect(await Self.failure(profile.handoff) == nil)
        #expect(try await profile.openSwift().keptSharedCopies() == [])
    }
}
