import Foundation

/// Command: creates an open todo and returns only its id.
public struct AddTodo: Sendable {
    private let store: any TodoStore
    private let clock: any Clock
    private let ids: any IDGenerator

    public init(store: any TodoStore, clock: any Clock, ids: any IDGenerator) {
        self.store = store
        self.clock = clock
        self.ids = ids
    }

    public func execute(title: String) async throws(DomainError) -> UUID {
        let todo = try Todo(id: ids.next(), title: title, createdAt: clock.now())
        try await store.update { (current: [Todo]) throws(DomainError) -> [Todo] in
            guard current.count < TodoLimits.maxCount else { throw .tooManyTodos }
            return current + [todo]
        }
        return todo.id
    }
}
