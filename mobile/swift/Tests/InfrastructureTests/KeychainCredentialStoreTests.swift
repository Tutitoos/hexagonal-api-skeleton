import Core
import Foundation
import Synchronization
import TestSupport
import Testing

@testable import Infrastructure

/// Keychain fake: one dictionary behind a lock, no Security framework involved.
final class MemoryKeychain: KeychainBackend {
    private let items = Mutex<[String: Data]>([:])

    func read(account: String) -> Data? {
        items.withLock { $0[account] }
    }

    func write(_ data: Data, account: String) {
        items.withLock { $0[account] = data }
    }

    func delete(account: String) {
        items.withLock { $0[account] = nil }
    }
}

struct BrokenKeychain: KeychainBackend {
    func read(account: String) throws(DomainError) -> Data? {
        throw .storageUnavailable
    }

    func write(_ data: Data, account: String) throws(DomainError) {
        throw .storageUnavailable
    }

    func delete(account: String) throws(DomainError) {
        throw .storageUnavailable
    }
}

/// Probes the real keychain once. Unsigned test hosts usually lack the entitlement, so the test skips there.
enum SystemKeychainProbe {
    static let isAvailable: Bool = {
        let keychain = SystemKeychain(service: "com.example.tasks.tests.probe")
        do {
            try keychain.write(Data("probe".utf8), account: "probe")
            try keychain.delete(account: "probe")
            return true
        } catch {
            return false
        }
    }()
}

@Suite struct KeychainCredentialStoreTests {
    @Test func savesReadsAndClearsTheToken() throws {
        let store = KeychainCredentialStore(backend: MemoryKeychain())

        #expect(try store.token() == nil)
        try store.save(AccessToken("tok-fixture-9f3a1c"))
        #expect(try store.token()?.bearerValue == "tok-fixture-9f3a1c")
        try store.clear()
        #expect(try store.token() == nil)
    }

    @Test func aStoredValueThatIsNotAValidTokenIsCorrupt() throws {
        let backend = MemoryKeychain()
        backend.write(Data("bad token".utf8), account: "api-token")

        #expect(throws: DomainError.storageCorrupt) {
            _ = try KeychainCredentialStore(backend: backend).token()
        }
    }

    @Test func backendFailuresSurfaceAsStorageUnavailable() {
        #expect(throws: DomainError.storageUnavailable) {
            _ = try KeychainCredentialStore(backend: BrokenKeychain()).token()
        }
    }

    // shortcut: the real keychain round trip is skipped on unsigned hosts, so make verify never proves the entitlement, run it on a signed build before release.
    @Test(.enabled(if: SystemKeychainProbe.isAvailable))
    func theSystemKeychainRoundTripsTheToken() throws {
        let store = KeychainCredentialStore(
            backend: SystemKeychain(service: "com.example.tasks.tests.\(UUID().uuidString)")
        )
        defer { try? store.clear() }

        try store.save(AccessToken("tok-fixture-9f3a1c"))

        #expect(try store.token()?.bearerValue == "tok-fixture-9f3a1c")
    }
}
