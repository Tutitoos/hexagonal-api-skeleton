import Foundation

/// Command: marks one todo completed. Completing an already completed todo succeeds and changes nothing.
public struct CompleteTodo: Sendable {
    private let store: any TodoStore
    private let clock: any Clock

    public init(store: any TodoStore, clock: any Clock) {
        self.store = store
        self.clock = clock
    }

    public func execute(id: UUID) async throws(DomainError) {
        let completedAt = clock.now()
        try await store.update { (current: [Todo]) throws(DomainError) -> [Todo] in
            var updated = current
            guard let index = updated.firstIndex(where: { $0.id == id }) else {
                throw .todoNotFound
            }
            updated[index].complete(at: completedAt)
            return updated
        }
    }
}
