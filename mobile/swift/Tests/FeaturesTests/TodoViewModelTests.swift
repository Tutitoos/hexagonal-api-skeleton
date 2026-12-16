import Core
import Foundation
import TestSupport
import Testing

@testable import Features

@Suite struct TodoListViewModelTests {
    @Test func reloadShowsOpenTodosFirstThenOldestFirst() async throws {
        let store = InMemoryTodoStore([
            try makeTodo(1, title: "Later", minutes: 5),
            try makeTodo(2, title: "Done", minutes: 0, completed: true),
            try makeTodo(3, title: "First", minutes: 1),
        ])
        let model = TodoListViewModel(services: makeServices(store: store))

        await model.reload()

        #expect(model.items.map(\.title) == ["First", "Later", "Done"])
    }

    @Test func addingTrimsTheDraftClearsItAndShowsTheTodo() async throws {
        let model = TodoListViewModel(services: makeServices())
        model.draftTitle = "  Buy milk  "

        await model.addDraft()

        #expect(model.draftTitle.isEmpty)
        #expect(model.items.map(\.title) == ["Buy milk"])
        #expect(model.phase == .idle)
    }

    @Test func anInvalidDraftFailsAndKeepsWhatWasTyped() async throws {
        let model = TodoListViewModel(services: makeServices())
        model.draftTitle = "   "

        await model.addDraft()

        #expect(model.phase == .failed(.invalidTitle))
        #expect(model.draftTitle == "   ")
        #expect(model.items.isEmpty)
    }

    @Test func completingMarksTheTodoDone() async throws {
        let model = TodoListViewModel(
            services: makeServices(store: InMemoryTodoStore([try makeTodo(1)])))
        await model.reload()

        await model.complete(fixedUUID(1))

        #expect(model.items.map(\.isCompleted) == [true])
    }

    @Test func syncWithoutACredentialAsksForSignInAndSendsNothing() async throws {
        let remote = FakeRemote(response: [try makeTodo(2)])
        let model = TodoListViewModel(services: makeServices(remote: remote))

        await model.sync()

        #expect(model.phase == .needsSignIn)
        #expect(await remote.requests.isEmpty)
    }

    @Test func syncShowsTheServerViewWhenSignedIn() async throws {
        let server = try makeTodo(2, title: "From server", minutes: 2)
        let model = TodoListViewModel(
            services: makeServices(
                remote: FakeRemote(response: [server]),
                credentials: FakeCredentials(try AccessToken("tok-fixture-9f3a1c"))
            ))

        await model.sync()

        #expect(model.phase == .idle)
        #expect(model.items.map(\.title) == ["From server"])
    }

    @Test func aCancelledSyncLeavesNoErrorBehind() async throws {
        let model = TodoListViewModel(
            services: makeServices(
                remote: FakeRemote(failure: .cancelled),
                credentials: FakeCredentials(try AccessToken("tok-fixture-9f3a1c"))
            ))

        await model.sync()

        #expect(model.phase == .idle)
    }

    @Test func signingOutClearsTheCredentialAndAsksForSignInAgain() async throws {
        let credentials = FakeCredentials(try AccessToken("tok-fixture-9f3a1c"))
        let model = TodoListViewModel(services: makeServices(credentials: credentials))

        await model.signOut()

        #expect(await credentials.token() == nil)
        #expect(model.phase == .needsSignIn)
    }

    @Test func aFailedSyncIsReported() async throws {
        let model = TodoListViewModel(
            services: makeServices(
                remote: FakeRemote(failure: .remoteUnavailable),
                credentials: FakeCredentials(try AccessToken("tok-fixture-9f3a1c"))
            ))

        await model.sync()

        #expect(model.phase == .failed(.remoteUnavailable))
    }
}

@Suite struct TodoDetailViewModelTests {
    private let expected = TodoSummary(
        id: fixedUUID(1), title: "Read", isCompleted: false, createdAt: fixtureEpoch)

    @Test func loadsTheMatchingTodo() async throws {
        let store = InMemoryTodoStore([try makeTodo(1, title: "Read"), try makeTodo(2)])
        let model = TodoDetailViewModel(id: fixedUUID(1), services: makeServices(store: store))

        await model.load()

        #expect(model.state == .loaded(expected))
    }

    @Test func aMissingIdReportsNotFound() async throws {
        let model = TodoDetailViewModel(id: fixedUUID(9), services: makeServices())

        await model.load()

        #expect(model.state == .notFound)
    }

    @Test func completingUpdatesTheLoadedState() async throws {
        let store = InMemoryTodoStore([try makeTodo(1, title: "Read")])
        let model = TodoDetailViewModel(id: fixedUUID(1), services: makeServices(store: store))
        await model.load()

        await model.complete()

        #expect(
            model.state
                == .loaded(
                    TodoSummary(
                        id: fixedUUID(1), title: "Read", isCompleted: true, createdAt: fixtureEpoch
                    )))
    }

    @Test func completingAMissingTodoReportsFailure() async throws {
        let model = TodoDetailViewModel(id: fixedUUID(9), services: makeServices())

        await model.complete()

        #expect(model.state == .failed(.todoNotFound))
    }
}
