import Core
import Foundation
import Observation

/// Navigation state for the app. Only links the strict parser accepts change it.
@Observable
public final class AppModel {
    public var path: [Route] = []
    public let services: AppServices

    public init(services: AppServices) {
        self.services = services
    }

    public func handle(url: URL) {
        guard let link = DeepLink(url.absoluteString) else { return }
        switch link {
        case .list: path = []
        case .todo(let id): path = [.todo(id)]
        }
    }

    public func showLogin() {
        guard path.last != .login else { return }
        path.append(.login)
    }

    public func finishSignIn() {
        path = []
    }
}
