import Core
import TestSupport

@testable import Features

/// Wires the real use cases to in-memory fakes, the same way the composition root wires adapters.
func makeServices(
    store: InMemoryTodoStore = InMemoryTodoStore(),
    remote: FakeRemote = FakeRemote(),
    credentials: FakeCredentials = FakeCredentials()
) -> AppServices {
    let clock = FixedClock(fixtureEpoch)
    return AppServices(
        listTodos: ListTodos(store: store),
        addTodo: AddTodo(store: store, clock: clock, ids: SequentialIDs()),
        completeTodo: CompleteTodo(store: store, clock: clock),
        syncTodos: SyncTodos(store: store, remote: remote, credentials: credentials),
        signIn: SignIn(credentials: credentials),
        signOut: SignOut(credentials: credentials)
    )
}
