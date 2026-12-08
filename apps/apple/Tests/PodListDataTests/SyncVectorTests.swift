import Foundation
import Testing
import PodListData
import PodListDomain
import struct PodListDomain.Operation
import ProtocolTestSupport

private struct LostResponse: Error {}
private actor VectorTransport: SyncTransport {
    let db: LocalDatabase
    var requests: [JSON] = []
    init(_ db: LocalDatabase) { self.db = db }
    func prepare(_ requests: [JSON]) { #expect(self.requests.isEmpty); self.requests = requests }
    func finish() { #expect(requests.isEmpty) }
    func request(method: String, path: String, body: String?) async throws -> String {
        let request = try #require(requests.first)
        requests.removeFirst()
        #expect(path == request["path"].string)
        if let sent = request.object["sent"] {
            let json = try JSONDecoder().decode(JSON.self, from: Data(try #require(body).utf8))
            #expect(json["operations"] == sent)
        }
        if let edit = request.object["during"] {
            let op = try edit.decode(Operation.self)
            try await db.record(op.change, at: op.recordedAt, id: op.id)
        }
        if let failure = request.object["failure"] {
            if failure.string == "offline" { throw LostResponse() }
            throw SyncCompatibilityFailure(failure.string)
        }
        return try ProtocolJSON.encode(request["response"])
    }
}

@Test func sharedSyncEngineSteps() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.ensureState()
    try await db.setMeta("deviceId", "device")
    try await db.setMeta("registered", "true")
    let transport = VectorTransport(db)
    let client = SyncClient(db: db, transport: transport)
    for step in try Fixtures.document("sync-engine.json")["steps"].array {
        if step["action"].string == "edit" {
            let op = try step["operation"].decode(Operation.self)
            try await db.setMeta("serverProtocolVersion", String(step["version"].int))
            if step["refused"].bool {
                await #expect(throws: ServerVersionRequired.self) { try await db.record(op.change, at: op.recordedAt, id: op.id) }
            } else { try await db.record(op.change, at: op.recordedAt, id: op.id) }
        } else {
            await transport.prepare(step["requests"].array)
            if step["action"].string == "retry" { await client.retry() }
            do { try await client.sync(); #expect(step["failure"] == .null) }
            catch let failure as SyncCompatibilityFailure { #expect(step["failure"].nullableString == failure._tag) }
            catch is LostResponse { #expect(step["failure"].nullableString == "offline") }
            await transport.finish()
        }
        let expected = step["expected"]
        #expect(try await (db.confirmedState() ?? .initial()) == expected["confirmed"].decode(State.self))
        #expect(try await db.loadState() == expected["local"].decode(State.self))
        #expect(try await db.outbox() == expected["outbox"].decode([Operation].self))
        #expect(try await db.getMeta("userCursor").flatMap(Int64.init) ?? 0 == expected["user"].int)
        #expect(try await db.getMeta("catalogueCursor").flatMap(Int64.init) ?? 0 == expected["library"].int)
    }
}
