import UIKit

class SceneDelegate: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?

    func scene(
        _ scene: UIScene, willConnectTo session: UISceneSession,
        options connectionOptions: UIScene.ConnectionOptions
    ) {
        guard let windowScene = scene as? UIWindowScene else { return }
        window = UIWindow(windowScene: windowScene)
        let token = UserDefaults.standard.string(forKey: "authToken")
        print("launch, token = \(token ?? "nil")")
        let first: UIViewController = token == nil ? LoginViewController() : NotesViewController()
        window?.rootViewController = UINavigationController(rootViewController: first)
        window?.makeKeyAndVisible()
        connectionOptions.urlContexts.forEach { handleDeepLink($0.url) }
    }

    func scene(_ scene: UIScene, openURLContexts URLContexts: Set<UIOpenURLContext>) {
        URLContexts.forEach { handleDeepLink($0.url) }
    }

    func handleDeepLink(_ url: URL) {
        guard url.scheme == "legacynotes", let id = deepLinkID(url) else { return }
        let nav = window?.rootViewController as! UINavigationController
        if url.host == "delete" {
            DataManager.shared.deleteNote(id: id)
            log("deleted \(id) via \(url)")
        } else if url.host == "edit" {
            let e = EditViewController()
            e.noteID = id
            e.delegate = nav.viewControllers.first as? NotesViewController
            nav.pushViewController(e, animated: true)
        }
    }
}
