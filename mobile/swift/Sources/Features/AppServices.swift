import Core

/// Every use case the features need, built once by the composition root.
public struct AppServices: Sendable {
    public let listTodos: ListTodos
    public let addTodo: AddTodo
    public let completeTodo: CompleteTodo
    public let syncTodos: SyncTodos
    public let signIn: SignIn
    public let signOut: SignOut

    public init(
        listTodos: ListTodos,
        addTodo: AddTodo,
        completeTodo: CompleteTodo,
        syncTodos: SyncTodos,
        signIn: SignIn,
        signOut: SignOut
    ) {
        self.listTodos = listTodos
        self.addTodo = addTodo
        self.completeTodo = completeTodo
        self.syncTodos = syncTodos
        self.signIn = signIn
        self.signOut = signOut
    }
}
