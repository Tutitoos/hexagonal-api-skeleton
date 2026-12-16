/// Command: validates a bearer token and stores it. Rejected tokens never reach the store.
public struct SignIn: Sendable {
    private let credentials: any CredentialStore

    public init(credentials: any CredentialStore) {
        self.credentials = credentials
    }

    public func execute(token raw: String) async throws(DomainError) {
        try await credentials.save(try AccessToken(raw))
    }
}

/// Command: forgets the bearer token. Local todos stay on the device.
public struct SignOut: Sendable {
    private let credentials: any CredentialStore

    public init(credentials: any CredentialStore) {
        self.credentials = credentials
    }

    public func execute() async throws(DomainError) {
        try await credentials.clear()
    }
}
