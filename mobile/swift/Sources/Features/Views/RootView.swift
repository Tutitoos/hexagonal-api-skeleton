import SwiftUI

/// The navigation shell. The list is the root; detail and sign-in are pushed from `AppModel.path`.
public struct RootView: View {
    @Bindable private var model: AppModel

    public init(model: AppModel) {
        self.model = model
    }

    public var body: some View {
        NavigationStack(path: $model.path) {
            TodoListView(services: model.services, onSignIn: model.showLogin)
                .navigationDestination(for: Route.self) { route in
                    switch route {
                    case .todo(let id):
                        TodoDetailView(id: id, services: model.services)
                    case .login:
                        LoginView(services: model.services, onSignedIn: model.finishSignIn)
                    }
                }
        }
        .onOpenURL { url in model.handle(url: url) }
    }
}
