import Core
import Foundation
import Security

/// Seam over the keychain so the token mapping is testable without a real keychain.
public protocol KeychainBackend: Sendable {
    func read(account: String) throws(DomainError) -> Data?
    func write(_ data: Data, account: String) throws(DomainError)
    func delete(account: String) throws(DomainError)
}

/// Stores the bearer token. The value never leaves the device: it is readable only after the first unlock
/// and is not included in backups or migrated to another device.
public struct KeychainCredentialStore: CredentialStore {
    private let backend: any KeychainBackend
    private let account: String

    public init(backend: any KeychainBackend = SystemKeychain(), account: String = "api-token") {
        self.backend = backend
        self.account = account
    }

    public func token() throws(DomainError) -> AccessToken? {
        guard let data = try backend.read(account: account) else { return nil }
        guard let raw = String(data: data, encoding: .utf8), let token = try? AccessToken(raw)
        else {
            throw .storageCorrupt
        }
        return token
    }

    public func save(_ token: AccessToken) throws(DomainError) {
        try backend.write(Data(token.bearerValue.utf8), account: account)
    }

    public func clear() throws(DomainError) {
        try backend.delete(account: account)
    }
}

/// Security.framework generic-password items in the data-protection keychain. Failures are logged by
/// OSStatus only; the item is never logged.
public struct SystemKeychain: KeychainBackend {
    private let service: String

    public init(service: String = "com.example.tasks.credentials") {
        self.service = service
    }

    public func read(account: String) throws(DomainError) -> Data? {
        var query = baseQuery(account: account)
        query[kSecReturnData as String] = true
        query[kSecMatchLimit as String] = kSecMatchLimitOne
        var result: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &result)
        switch status {
        case errSecSuccess: return result as? Data
        case errSecItemNotFound: return nil
        default: throw Self.failure(status, operation: "read")
        }
    }

    public func write(_ data: Data, account: String) throws(DomainError) {
        let query = baseQuery(account: account)
        let attributes: [String: Any] = [
            kSecValueData as String: data,
            kSecAttrAccessible as String: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
        ]
        let updated = SecItemUpdate(query as CFDictionary, attributes as CFDictionary)
        if updated == errSecItemNotFound {
            let added = SecItemAdd(query.merging(attributes) { _, new in new } as CFDictionary, nil)
            guard added == errSecSuccess else { throw Self.failure(added, operation: "add") }
            return
        }
        guard updated == errSecSuccess else { throw Self.failure(updated, operation: "update") }
    }

    public func delete(account: String) throws(DomainError) {
        let status = SecItemDelete(baseQuery(account: account) as CFDictionary)
        guard status == errSecSuccess || status == errSecItemNotFound else {
            throw Self.failure(status, operation: "delete")
        }
    }

    private func baseQuery(account: String) -> [String: Any] {
        [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: account,
            kSecUseDataProtectionKeychain as String: true,
        ]
    }

    private static func failure(_ status: OSStatus, operation: String) -> DomainError {
        AppLog.storage.error(
            "keychain \(operation, privacy: .public) failed: \(status, privacy: .public)")
        return .storageUnavailable
    }
}
