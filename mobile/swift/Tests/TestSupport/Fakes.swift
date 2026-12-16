import Core
import Foundation
import Synchronization

/// Deterministic clock: every call returns the same instant.
public struct FixedClock: Clock {
    private let instant: Date

    public init(_ instant: Date) {
        self.instant = instant
    }

    public func now() -> Date {
        instant
    }
}

/// Hands out `fixedUUID(1)`, `fixedUUID(2)`, ... in call order.
public final class SequentialIDs: IDGenerator, Sendable {
    private let counter = Mutex(0)

    public init() {}

    public func next() -> UUID {
        let value = counter.withLock { (current: inout Int) -> Int in
            current += 1
            return current
        }
        return fixedUUID(value)
    }
}

public actor InMemoryTodoStore: TodoStore {
    private var todos: [Todo]

    public init(_ todos: [Todo] = []) {
        self.todos = todos
    }

    public func all() -> [Todo] {
        todos
    }

    public func update(_ change: @Sendable ([Todo]) throws(DomainError) -> [Todo])
        throws(DomainError)
    {
        todos = try change(todos)
    }
}

/// Records every request. Answers with `response`, or throws `failure`, after running `beforeReturning`.
public actor FakeRemote: RemoteTodos {
    public struct Request: Sendable {
        public let todos: [Todo]
        public let token: String
    }

    public private(set) var requests: [Request] = []
    private let response: [Todo]
    private let failure: DomainError?
    private let beforeReturning: (@Sendable () async throws(DomainError) -> Void)?

    public init(
        response: [Todo] = [],
        failure: DomainError? = nil,
        beforeReturning: (@Sendable () async throws(DomainError) -> Void)? = nil
    ) {
        self.response = response
        self.failure = failure
        self.beforeReturning = beforeReturning
    }

    public func sync(_ todos: [Todo], token: AccessToken) async throws(DomainError) -> [Todo] {
        requests.append(Request(todos: todos, token: token.bearerValue))
        try await beforeReturning?()
        if let failure { throw failure }
        return response
    }
}

public actor FakeCredentials: CredentialStore {
    private var stored: AccessToken?

    public init(_ token: AccessToken? = nil) {
        stored = token
    }

    public func token() -> AccessToken? {
        stored
    }

    public func save(_ token: AccessToken) {
        stored = token
    }

    public func clear() {
        stored = nil
    }
}
