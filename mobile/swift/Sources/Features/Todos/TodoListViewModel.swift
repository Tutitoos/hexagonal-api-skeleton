import Core
import Foundation
import Observation

@Observable
public final class TodoListViewModel {
    public enum Phase: Equatable, Sendable {
        case idle
        case syncing
        case needsSignIn
        case failed(DomainError)
    }

    public private(set) var items: [TodoSummary] = []
    public private(set) var phase: Phase = .idle
    public var draftTitle = ""

    private let services: AppServices

    public init(services: AppServices) {
        self.services = services
    }

    public func reload() async {
        do {
            items = try await services.listTodos.execute()
        } catch {
            phase = .failed(error)
        }
    }

    public func addDraft() async {
        do {
            _ = try await services.addTodo.execute(title: draftTitle)
        } catch {
            phase = .failed(error)
            return
        }
        draftTitle = ""
        phase = .idle
        await reload()
    }

    public func complete(_ id: UUID) async {
        do {
            try await services.completeTodo.execute(id: id)
        } catch {
            phase = .failed(error)
            return
        }
        await reload()
    }

    /// shortcut: sync runs only when the user asks (toolbar or pull to refresh), with no background task or retry, move to BGTaskScheduler once users expect changes while the app is closed.
    public func sync() async {
        phase = .syncing
        do {
            try await services.syncTodos.execute()
        } catch {
            switch error {
            case .cancelled: phase = .idle
            case .notAuthenticated: phase = .needsSignIn
            default: phase = .failed(error)
            }
            return
        }
        phase = .idle
        await reload()
    }

    public func signOut() async {
        do {
            try await services.signOut.execute()
        } catch {
            phase = .failed(error)
            return
        }
        phase = .needsSignIn
    }
}
