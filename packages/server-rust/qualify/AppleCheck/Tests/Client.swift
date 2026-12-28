import PodListData
import PodListDomain
import Security
import XCTest

final class Client: XCTestCase {
  func testPairAndSync() async throws {
    let file = try XCTUnwrap(
      Bundle(for: Client.self).url(forResource: "invitation", withExtension: "txt"))
    let invitation = try String(contentsOf: file, encoding: .utf8)
    let link = try XCTUnwrap(ServerAccess.link(invitation))
    let address = try ServerAddress(link.origin, allowInsecureLocalhost: true)
    guard
      address.origin.host == "127.0.0.1"
        || address.origin.host?.hasPrefix("podlist-rust-test.") == true
    else { throw CancellationError() }
    #if os(macOS)
      let name = "Mac"
    #else
      let name = await UIDevice.current.userInterfaceIdiom == .pad ? "iPad" : "iPhone"
    #endif
    let query =
      [
        kSecClass as String: kSecClassGenericPassword,
        kSecAttrService as String: (Bundle.main.bundleIdentifier ?? "app.podlist") + ".server",
        kSecAttrAccount as String: link.origin,
      ] as [String: Any]
    guard SecItemCopyMatching(query as CFDictionary, nil) == errSecItemNotFound else {
      XCTFail("Refusing to replace prior credentials")
      return
    }
    try await ServerAccess.pair(address, input: invitation, name: name)
    defer { XCTAssertEqual(SecItemDelete(query as CFDictionary), errSecSuccess) }
    let db = try LocalDatabase(path: ":memory:")
    _ = try await db.ensureState()
    let transport = HttpTransport(address: address)
    let sync = SyncClient(db: db, transport: transport)
    let health: Health
    do {
      health = try await sync.health()
    } catch let e as URLError where e.code == .timedOut {
      print("Cold health check timed out. Retrying only this idempotent GET.")
      health = try await sync.health()
    }
    XCTAssertEqual(health.protocolVersion, SyncProtocol.version)
    try await sync.sync()
    let initial = try await db.initialCatalogueComplete()
    XCTAssertTrue(initial)
    let state = try await db.loadState()
    XCTAssertTrue(state.playlists.contains { $0.name == "Qualification seed" })
    let label = name + " qualification"
    _ = try await db.record(
      .createPlaylist(playlistId: UUID().uuidString, name: label, clearOnPlayed: false),
      at: Int64(Date.now.timeIntervalSince1970 * 1000))
    try await sync.sync()
    let outbox = try await db.outbox()
    XCTAssertTrue(outbox.isEmpty)
    let remote = try await transport.request(
      method: "GET", path: "/api/sync/pull?since=0", body: nil)
    XCTAssertTrue(remote.contains(label))
    let logout = try await transport.request(
      method: "POST", path: "/api/access", body: #"{"action":"logout"}"#)
    XCTAssertTrue(logout.contains("ok"))
    do {
      _ = try await transport.request(method: "GET", path: "/api/live/cursors", body: nil)
      XCTFail("still authorized")
    } catch let e as HttpFailure { XCTAssertEqual(e.status, 401) }
  }
}
