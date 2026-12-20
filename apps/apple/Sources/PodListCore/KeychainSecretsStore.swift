import Foundation
import Security

/// Apple Keychain implementation of `podlist-core-ffi`'s `CoreSecretsStore` callback.
public final class KeychainCoreSecretsStore: CoreSecretsStore, @unchecked Sendable {
    private let service: String

    public init(service: String = (Bundle.main.bundleIdentifier ?? "app.podlist") + ".server") {
        self.service = service
    }

    private func baseQuery(_ account: String) -> [String: Any] {
        [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: account,
        ]
    }

    public func read(account: String) throws -> String? {
        var query = baseQuery(account)
        query[kSecReturnData as String] = true
        var result: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &result)
        if status == errSecItemNotFound { return nil }
        guard status == errSecSuccess, let data = result as? Data,
              let value = String(data: data, encoding: .utf8)
        else {
            throw CoreFfiError.Message(detail: "Keychain read failed (\(status))")
        }
        return value
    }

    public func write(account: String, secret: String) throws {
        guard let data = secret.data(using: .utf8) else {
            throw CoreFfiError.Message(detail: "Invalid UTF-8 secret")
        }
        let query = baseQuery(account)
        let attrs: [String: Any] = [
            kSecValueData as String: data,
            kSecAttrAccessible as String: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
        ]
        let status = SecItemUpdate(query as CFDictionary, attrs as CFDictionary)
        if status == errSecItemNotFound {
            let addStatus = SecItemAdd(query.merging(attrs) { _, new in new } as CFDictionary, nil)
            guard addStatus == errSecSuccess else {
                throw CoreFfiError.Message(detail: "Keychain add failed (\(addStatus))")
            }
        } else if status != errSecSuccess {
            throw CoreFfiError.Message(detail: "Keychain update failed (\(status))")
        }
    }

    public func delete(account: String) throws {
        let status = SecItemDelete(baseQuery(account) as CFDictionary)
        if status != errSecSuccess && status != errSecItemNotFound {
            throw CoreFfiError.Message(detail: "Keychain delete failed (\(status))")
        }
    }
}
