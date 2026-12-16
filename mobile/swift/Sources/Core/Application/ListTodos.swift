import Foundation

/// Query: every todo as a read model, open ones first, then oldest first.
public struct ListTodos: Sendable {
    private let store: any TodoStore

    public init(store: any TodoStore) {
        self.store = store
    }

    public func execute() async throws(DomainError) -> [TodoSummary] {
        try await store.all()
            .sorted { lhs, rhs in
                if lhs.isCompleted != rhs.isCompleted { return !lhs.isCompleted }
                if lhs.createdAt != rhs.createdAt { return lhs.createdAt < rhs.createdAt }
                return lhs.id.uuidString < rhs.id.uuidString
            }
            .map {
                TodoSummary(
                    id: $0.id, title: $0.title, isCompleted: $0.isCompleted, createdAt: $0.createdAt
                )
            }
    }
}
