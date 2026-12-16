import Core
import Foundation
import TestSupport
import Testing

@Suite struct AddTodoTests {
    @Test func addsAnOpenTodoAndReturnsOnlyItsId() async throws {
        let store = InMemoryTodoStore()
        let useCase = AddTodo(store: store, clock: FixedClock(fixtureEpoch), ids: SequentialIDs())

        let id = try await useCase.execute(title: "  Buy milk ")

        let stored = await store.all()
        #expect(stored.map(\.id) == [id])
        #expect(stored.first?.title == "Buy milk")
        #expect(stored.first?.isCompleted == false)
        #expect(stored.first?.createdAt == fixtureEpoch)
    }

    @Test func invalidTitleFailsAndLeavesTheStoreUntouched() async throws {
        let existing = try makeTodo(1)
        let store = InMemoryTodoStore([existing])
        let useCase = AddTodo(store: store, clock: FixedClock(fixtureEpoch), ids: SequentialIDs())

        await #expect(throws: DomainError.invalidTitle) {
            _ = try await useCase.execute(title: "   ")
        }
        #expect(await store.all() == [existing])
    }

    @Test func refusesToGrowPastTheLimit() async throws {
        let full = try (1...TodoLimits.maxCount).map { try makeTodo($0) }
        let store = InMemoryTodoStore(full)
        let useCase = AddTodo(store: store, clock: FixedClock(fixtureEpoch), ids: SequentialIDs())

        await #expect(throws: DomainError.tooManyTodos) {
            _ = try await useCase.execute(title: "one more")
        }
        #expect(await store.all().count == TodoLimits.maxCount)
    }
}

@Suite struct CompleteTodoTests {
    @Test func marksTheTodoCompleted() async throws {
        let store = InMemoryTodoStore([try makeTodo(1)])
        let useCase = CompleteTodo(store: store, clock: FixedClock(fixtureEpoch))

        try await useCase.execute(id: fixedUUID(1))

        #expect(await store.all().first?.state == .completed(at: fixtureEpoch))
    }

    @Test func completingAgainKeepsTheFirstCompletionTime() async throws {
        let store = InMemoryTodoStore([try makeTodo(1)])
        let first = CompleteTodo(store: store, clock: FixedClock(fixtureEpoch))
        let later = CompleteTodo(
            store: store, clock: FixedClock(fixtureEpoch.addingTimeInterval(3_600)))

        try await first.execute(id: fixedUUID(1))
        try await later.execute(id: fixedUUID(1))

        #expect(await store.all().first?.state == .completed(at: fixtureEpoch))
    }

    @Test func unknownIdFailsAndLeavesTheStoreUntouched() async throws {
        let existing = try makeTodo(1)
        let store = InMemoryTodoStore([existing])
        let useCase = CompleteTodo(store: store, clock: FixedClock(fixtureEpoch))

        await #expect(throws: DomainError.todoNotFound) {
            try await useCase.execute(id: fixedUUID(99))
        }
        #expect(await store.all() == [existing])
    }
}

@Suite struct ListTodosTests {
    @Test func listsOpenTodosFirstThenOldestFirst() async throws {
        let store = InMemoryTodoStore([
            try makeTodo(1, title: "done late", minutes: 5, completed: true),
            try makeTodo(2, title: "open newer", minutes: 3),
            try makeTodo(3, title: "open oldest", minutes: 1),
            try makeTodo(4, title: "done early", minutes: 0, completed: true),
        ])

        let summaries = try await ListTodos(store: store).execute()

        #expect(summaries.map(\.title) == ["open oldest", "open newer", "done early", "done late"])
        #expect(summaries.map(\.isCompleted) == [false, false, true, true])
    }
}

@Suite struct SyncTodosTests {
    @Test func failsClosedWithoutACredential() async throws {
        let existing = try makeTodo(1)
        let store = InMemoryTodoStore([existing])
        let remote = FakeRemote(response: [try makeTodo(2)])
        let useCase = SyncTodos(store: store, remote: remote, credentials: FakeCredentials())

        await #expect(throws: DomainError.notAuthenticated) {
            try await useCase.execute()
        }
        #expect(await remote.requests.isEmpty)
        #expect(await store.all() == [existing])
    }

    @Test func sendsTheLocalSnapshotWithTheTokenAndMergesTheServerView() async throws {
        let secret = "tok-fixture-9f3a1c"
        let local = try makeTodo(1)
        let serverOnly = try makeTodo(2, minutes: 2)
        let store = InMemoryTodoStore([local])
        let remote = FakeRemote(response: [local, serverOnly])
        let useCase = SyncTodos(
            store: store, remote: remote, credentials: FakeCredentials(try AccessToken(secret))
        )

        try await useCase.execute()

        let requests = await remote.requests
        #expect(requests.map(\.token) == [secret])
        #expect(requests.first?.todos == [local])
        #expect(await store.all() == [local, serverOnly])
    }

    @Test func runningTwiceChangesNothingTheSecondTime() async throws {
        let store = InMemoryTodoStore([try makeTodo(1)])
        let remote = FakeRemote(response: [try makeTodo(2, minutes: 2, completed: true)])
        let useCase = SyncTodos(
            store: store, remote: remote,
            credentials: FakeCredentials(try AccessToken("tok-fixture-9f3a1c"))
        )

        try await useCase.execute()
        let afterFirst = await store.all()
        try await useCase.execute()

        #expect(await store.all() == afterFirst)
    }

    @Test func keepsTodosAddedWhileTheRequestWasInFlight() async throws {
        let store = InMemoryTodoStore([try makeTodo(1)])
        let added = try makeTodo(3, minutes: 9)
        let remote = FakeRemote(
            response: [try makeTodo(2, minutes: 2)],
            beforeReturning: { @Sendable () async throws(DomainError) -> Void in
                try await store.update { current in current + [added] }
            }
        )
        let useCase = SyncTodos(
            store: store, remote: remote,
            credentials: FakeCredentials(try AccessToken("tok-fixture-9f3a1c"))
        )

        try await useCase.execute()

        #expect(await store.all().map(\.id) == [fixedUUID(1), fixedUUID(2), fixedUUID(3)])
    }

    @Test func cancellationWhileWaitingForTheServerChangesNothing() async throws {
        let (entered, enter) = AsyncStream<Void>.makeStream()
        let existing = try makeTodo(1)
        let store = InMemoryTodoStore([existing])
        let remote = FakeRemote(
            beforeReturning: { @Sendable () async throws(DomainError) -> Void in
                enter.yield(())
                do {
                    try await Task.sleep(for: .seconds(3_600))
                } catch {
                    throw DomainError.cancelled
                }
            }
        )
        let useCase = SyncTodos(
            store: store, remote: remote,
            credentials: FakeCredentials(try AccessToken("tok-fixture-9f3a1c"))
        )
        let task = Task { try await useCase.execute() }

        var waiting = entered.makeAsyncIterator()
        _ = await waiting.next()
        task.cancel()

        await #expect(throws: DomainError.cancelled) {
            try await task.value
        }
        #expect(await store.all() == [existing])
    }

    @Test func remoteRejectionPropagatesAndChangesNothing() async throws {
        let existing = try makeTodo(1)
        let store = InMemoryTodoStore([existing])
        let remote = FakeRemote(failure: .remoteRejected)
        let useCase = SyncTodos(
            store: store, remote: remote,
            credentials: FakeCredentials(try AccessToken("tok-fixture-9f3a1c"))
        )

        await #expect(throws: DomainError.remoteRejected) {
            try await useCase.execute()
        }
        #expect(await store.all() == [existing])
    }
}

@Suite struct CredentialUseCaseTests {
    @Test func signInStoresAValidToken() async throws {
        let credentials = FakeCredentials()

        try await SignIn(credentials: credentials).execute(token: "tok-fixture-9f3a1c")

        #expect(await credentials.token() == (try AccessToken("tok-fixture-9f3a1c")))
    }

    @Test func signInRejectsAMalformedTokenAndStoresNothing() async throws {
        let credentials = FakeCredentials()

        await #expect(throws: DomainError.invalidToken) {
            try await SignIn(credentials: credentials).execute(token: "bad token")
        }
        #expect(await credentials.token() == nil)
    }

    @Test func signOutForgetsTheToken() async throws {
        let credentials = FakeCredentials(try AccessToken("tok-fixture-9f3a1c"))

        try await SignOut(credentials: credentials).execute()

        #expect(await credentials.token() == nil)
    }
}
