/// Command: exchanges snapshots with the remote API and merges the result locally.
/// Fails closed: without a stored credential it makes no remote call and changes nothing.
public struct SyncTodos: Sendable {
    private let store: any TodoStore
    private let remote: any RemoteTodos
    private let credentials: any CredentialStore

    public init(store: any TodoStore, remote: any RemoteTodos, credentials: any CredentialStore) {
        self.store = store
        self.remote = remote
        self.credentials = credentials
    }

    public func execute() async throws(DomainError) {
        guard let token = try await credentials.token() else { throw .notAuthenticated }
        if Task.isCancelled { throw .cancelled }
        let local = try await store.all()
        let remoteTodos = try await remote.sync(local, token: token)
        if Task.isCancelled { throw .cancelled }
        // Merge into the current snapshot, not `local`, so todos added while the request was in flight survive.
        try await store.update { current in TodoMerge.merge(local: current, remote: remoteTodos) }
    }
}
