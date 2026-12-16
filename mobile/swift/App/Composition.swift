import Core
import Features
import Foundation
import Infrastructure

/// The composition root: the only file that reads build configuration and builds adapters.
/// It fails closed: a missing or insecure server address shows a configuration screen, never a running app.
enum Composition {
    enum Launch {
        case ready(AppModel)
        case misconfigured(String)
    }

    /// Cleartext is allowed only for a loopback server in Debug builds, for local development.
    #if DEBUG
        private static let loopbackCleartextAllowed = true
    #else
        private static let loopbackCleartextAllowed = false
    #endif

    static func launch(bundle: Bundle = .main) -> Launch {
        let endpoint: ServerEndpoint
        do {
            let configured = bundle.object(forInfoDictionaryKey: "ApiBaseURL") as? String ?? ""
            endpoint = try ServerEndpoint(configured, allowsLoopbackHTTP: loopbackCleartextAllowed)
        } catch {
            return .misconfigured(
                "This build has no secure server address. Set API_BASE_URL to an https address in the build configuration."
            )
        }

        let storeURL: URL
        do {
            let support = try FileManager.default.url(
                for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil,
                create: true
            )
            storeURL = support.appending(path: "tasks/todos.json")
        } catch {
            return .misconfigured("The app could not open its local storage on this device.")
        }

        let store = FileTodoStore(fileURL: storeURL)
        let clock = SystemClock()
        let credentials = KeychainCredentialStore()
        let services = AppServices(
            listTodos: ListTodos(store: store),
            addTodo: AddTodo(store: store, clock: clock, ids: UUIDGenerator()),
            completeTodo: CompleteTodo(store: store, clock: clock),
            syncTodos: SyncTodos(
                store: store,
                remote: URLSessionRemoteTodos(endpoint: endpoint),
                credentials: credentials
            ),
            signIn: SignIn(credentials: credentials),
            signOut: SignOut(credentials: credentials)
        )
        return .ready(AppModel(services: services))
    }
}
