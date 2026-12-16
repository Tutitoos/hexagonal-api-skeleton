import Core
import Foundation
import Observation

@Observable
public final class TodoDetailViewModel {
    public enum State: Equatable, Sendable {
        case loading
        case loaded(TodoSummary)
        case notFound
        case failed(DomainError)
    }

    public private(set) var state: State = .loading

    private let id: UUID
    private let services: AppServices

    public init(id: UUID, services: AppServices) {
        self.id = id
        self.services = services
    }

    public func load() async {
        do {
            let todos = try await services.listTodos.execute()
            state = todos.first { $0.id == id }.map(State.loaded) ?? .notFound
        } catch {
            state = .failed(error)
        }
    }

    public func complete() async {
        do {
            try await services.completeTodo.execute(id: id)
        } catch {
            state = .failed(error)
            return
        }
        await load()
    }
}
