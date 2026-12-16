import UIKit

// global state, shared by everything
var notesCache: [Note] = []
var pendingDeletes: [String] = []
var lastSyncError = ""
var isSyncing = false
var currentUserName: String?

let SORT_KEY = "sortOrder"
let termsURL = URL(string: "https://example.com/terms")!

func log(_ s: String) {
    print("[LegacyNotes] \(s)")
}

func docsPath() -> String {
    return NSSearchPathForDirectoriesInDomains(.documentDirectory, .userDomainMask, true)[0]
}

func formatDate(_ d: Date) -> String {
    let f = DateFormatter()
    f.dateFormat = "yyyy-MM-dd HH:mm"
    return f.string(from: d)
}

func deepLinkID(_ url: URL) -> String? {
    return URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems?.first(where: {
        $0.name == "id"
    })?.value
}

func fetchTerms(completion: @escaping (String?) -> Void) {
    URLSession.shared.dataTask(with: termsURL) { data, _, _ in
        guard let data = data, let text = String(data: data, encoding: .utf8) else {
            completion(nil)
            return
        }
        completion(text)
    }.resume()
}

class Config {
    static var dict: [String: Any] = {
        let path = Bundle.main.path(forResource: "config", ofType: "plist")!
        return NSDictionary(contentsOfFile: path) as! [String: Any]
    }()

    static var apiKey: String {
        return UserDefaults.standard.string(forKey: "apiKey") ?? (dict["apiKey"] as? String)
            ?? "legacy-api-key-9f3a1c"
    }
    static var baseURL: String {
        return UserDefaults.standard.string(forKey: "baseURL") ?? (dict["baseURL"] as? String)
            ?? "http://localhost:8080/api"
    }
    static var defaultPassword: String {
        return dict["defaultPassword"] as? String ?? "changeme-2018"
    }
    static var fallbackToken: String {
        return dict["fallbackToken"] as? String ?? "legacy-default-token-77"
    }
}

extension UIViewController {
    func showAlert(_ msg: String) {
        let a = UIAlertController(title: nil, message: msg, preferredStyle: .alert)
        a.addAction(UIAlertAction(title: "OK", style: .default, handler: nil))
        present(a, animated: true, completion: nil)
    }
}
