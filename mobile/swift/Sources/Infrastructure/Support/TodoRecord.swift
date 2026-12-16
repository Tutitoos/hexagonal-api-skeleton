import Core
import Foundation

/// Wire and disk shape of one todo, shared by the sync API and the local file. Times are Unix seconds, so
/// sub-second precision survives a round trip. The domain never sees these types.
struct TodoRecord: Codable {
    let id: UUID
    let title: String
    let createdAt: Double
    let completedAt: Double?

    init(_ todo: Todo) {
        id = todo.id
        title = todo.title
        createdAt = todo.createdAt.timeIntervalSince1970
        switch todo.state {
        case .open: completedAt = nil
        case .completed(let date): completedAt = date.timeIntervalSince1970
        }
    }

    func domain() throws(DomainError) -> Todo {
        let state: Todo.State =
            completedAt.map { .completed(at: Date(timeIntervalSince1970: $0)) } ?? .open
        return try Todo(
            id: id, title: title, createdAt: Date(timeIntervalSince1970: createdAt), state: state)
    }
}
