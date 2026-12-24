import Foundation
import PodListData
@testable import PodListUI
import Testing

@MainActor @Suite("Background time for opening a Library")
struct BackgroundTimeTests {
    @MainActor private final class Log {
        var begun = 0, ended: [Int] = [], expire: (@MainActor @Sendable () -> Void)?
        func time(refusing: Bool = false, expiringAtOnce: Bool = false) -> BackgroundTime {
            BackgroundTime(begin: { [self] expired in
                begun += 1; expire = expired
                if expiringAtOnce { expired() }
                return refusing ? nil : begun
            }, end: { [self] in ended.append($0) })
        }
    }

    @Test("A task is given back once, whether the work ends, fails or takes too long")
    func once() async throws {
        let log = Log()
        let answer = await log.time().during { log.ended.isEmpty ? 5 : 0 }
        #expect(answer == 5 && log.ended == [1])
        log.expire?()
        #expect(log.ended == [1])
        do {
            try await log.time().during { throw URLError(.badURL) }
            Issue.record("The failure was lost")
        } catch { #expect(error is URLError && log.ended == [1, 2]) }
        await log.time().during {
            log.expire?()
            // At once, or the system ends the app. The work goes on.
            #expect(log.ended == [1, 2, 3])
            log.expire?()
        }
        #expect(log.ended == [1, 2, 3])
        await log.time(expiringAtOnce: true).during { #expect(log.ended == [1, 2, 3, 4]) }
        await log.time(refusing: true).during {}
        #expect(log.ended == [1, 2, 3, 4])
    }

    @Test("Opening a Library holds one until it is open, also when that fails")
    func opening() async throws {
        let log = Log()
        let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in
            await MainActor.run { #expect(log.begun == log.ended.count + 1) }
            return try LocalDatabase(path: ":memory:", standalone: true)
        })
        app.backgroundTime = log.time()
        await app.startStandalone()
        #expect(app.library != nil && log.begun == 1 && log.ended == [1])

        let failing = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in throw URLError(.badURL) })
        failing.backgroundTime = log.time()
        await failing.startStandalone()
        #expect(failing.library == nil && log.ended == [1, 2])
    }
}
