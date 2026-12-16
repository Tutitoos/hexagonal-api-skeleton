import Foundation

// Ports are declared here, by the layer that needs them. Adapters in Infrastructure implement them.

/// Local persistence. Queries read a snapshot; commands go through `update`, which runs against the
/// current snapshot inside the store, so no caller can overwrite a concurrent change with a stale copy.
public protocol TodoStore: Sendable {
    func all() async throws(DomainError) -> [Todo]
    func update(_ change: @Sendable ([Todo]) throws(DomainError) -> [Todo])
        async throws(DomainError)
}

/// The remote API. Sends the local snapshot and returns the server's view.
public protocol RemoteTodos: Sendable {
    func sync(_ todos: [Todo], token: AccessToken) async throws(DomainError) -> [Todo]
}

public protocol CredentialStore: Sendable {
    func token() async throws(DomainError) -> AccessToken?
    func save(_ token: AccessToken) async throws(DomainError)
    func clear() async throws(DomainError)
}

public protocol Clock: Sendable {
    func now() -> Date
}

public protocol IDGenerator: Sendable {
    func next() -> UUID
}
