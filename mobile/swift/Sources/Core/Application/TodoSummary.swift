import Foundation

/// Read model returned by queries. Carries no entity behaviour, so views cannot mutate domain state.
public struct TodoSummary: Sendable, Equatable, Identifiable {
    public let id: UUID
    public let title: String
    public let isCompleted: Bool
    public let createdAt: Date

    public init(id: UUID, title: String, isCompleted: Bool, createdAt: Date) {
        self.id = id
        self.title = title
        self.isCompleted = isCompleted
        self.createdAt = createdAt
    }
}
