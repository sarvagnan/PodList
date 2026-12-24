import Foundation
import PodListCore
import Security
import Synchronization

/// The pairing secret never enters the connection draft, SQLite or sync.
public enum ServerAccess {
    struct Session: Codable, Sendable { let token, serverId: String }
    static let cache = Mutex<[String: Session]>([:])
    private static func query(_ origin: String) -> [String: Any] {
        [kSecClass as String: kSecClassGenericPassword,
         kSecAttrService as String: (Bundle.main.bundleIdentifier ?? "app.podlist") + ".server",
         kSecAttrAccount as String: origin]
    }
    private static func lookup(_ origin: String) -> Session? {
        if let cached = cache.withLock({ $0[origin] }) { return cached }
        var q = query(origin)
        q[kSecReturnData as String] = true
        var result: CFTypeRef?
        guard SecItemCopyMatching(q as CFDictionary, &result) == errSecSuccess, let data = result as? Data,
              let session = try? JSONDecoder().decode(Session.self, from: data) else { return nil }
        cache.withLock { $0[origin] = session }
        return session
    }
    private static func save(_ session: Session, _ origin: String) throws {
        let data = try JSONEncoder().encode(session)
        let q = query(origin)
        let attributes: [String:Any] = [kSecValueData as String:data,
                                      kSecAttrAccessible as String:kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly]
        let status = SecItemUpdate(q as CFDictionary, attributes as CFDictionary)
        if status == errSecItemNotFound {
            guard SecItemAdd(q.merging(attributes) { _, new in new } as CFDictionary, nil) == errSecSuccess else { throw Failure.storage }
        } else if status != errSecSuccess { throw Failure.storage }
        cache.withLock { $0[origin] = session }
    }
    public enum Failure: Error, LocalizedError {
        case link, storage, server, code
        public var errorDescription: String? {
            switch self {
            case .link: "Use the pairing link from this server."
            case .storage: "Could not save this device to Keychain. Check access and create a new link."
            case .server: "This address now belongs to another server. Your Library has not been sent."
            case .code: "Pairing failed. Create a new code under Settings → Devices."
            }
        }
    }
    public static func link(_ input: String) -> (origin: String, code: String, id: String)? {
        struct RustPairingLink: Decodable { let origin, code, serverId: String }
        guard let raw = coreParsePairingLinkJson(input: input),
              let parsed = try? JSONDecoder().decode(RustPairingLink.self, from: Data(raw.utf8)) else {
            return nil
        }
        return (parsed.origin, parsed.code, parsed.serverId)
    }
    package static func authorize(_ request: inout URLRequest, origin: String) {
        request.httpShouldHandleCookies = false
        if let session = lookup(origin) { request.setValue("Bearer " + session.token, forHTTPHeaderField: "Authorization") }
    }
    @concurrent public static func pair(_ address: ServerAddress, input: String, name: String) async throws {
        let origin = address.origin.absoluteString
        let link = link(input)
        guard !input.contains("://") || link?.origin == origin else { throw Failure.link }
        let previous = lookup(origin)
        if let previous, let link, previous.serverId != link.id { throw Failure.server }
        struct Pair: Encodable { let action = "pair", native = true; let code, name: String; let serverId: String? }
        let payload = Pair(code: link?.code ?? input, name: name, serverId: previous?.serverId ?? link?.id)
        let transport = HttpTransport(address: address), result: String
        do {
            result = try await transport.request(method: "POST", path: "/api/access", body: String(decoding: JSONEncoder().encode(payload), as: UTF8.self))
        } catch let failure as HttpFailure where failure.status == 409 && previous != nil {
            // Deleting the app can keep its Keychain item, and the server refuses to pair a device that it
            // knows. The stored session is then all that pairing would give.
            struct Status: Decodable { struct Device: Decodable {}; let serverId: String; let device: Device? }
            let data = try await transport.request(method: "POST", path: "/api/access", body: #"{"action":"status"}"#)
            let status = try JSONDecoder().decode(Status.self, from: Data(data.utf8))
            guard status.serverId == previous?.serverId else { throw Failure.server }
            guard status.device != nil else { throw failure }
            return
        }
        guard let session = try? JSONDecoder().decode(Session.self, from: Data(result.utf8)),
              !session.token.isEmpty, payload.serverId == nil || session.serverId == payload.serverId else { throw Failure.code }
        try save(session, origin)
    }
    public static func panel(_ address: ServerAddress) async throws -> URL {
        struct Panel: Decodable { let ticket: String }
        let data = try await HttpTransport(address: address).request(method: "POST", path: "/api/access", body: #"{"action":"panel"}"#)
        let ticket = try JSONDecoder().decode(Panel.self, from: Data(data.utf8)).ticket
        guard var parts = URLComponents(url: address.origin, resolvingAgainstBaseURL: false) else { throw Failure.link }
        parts.path = "/devices"; parts.fragment = "manage=" + ticket
        guard let url = parts.url else { throw Failure.link }
        return url
    }
}
