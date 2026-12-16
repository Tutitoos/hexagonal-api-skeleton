import Foundation

class NetworkManager: NSObject, URLSessionDelegate {
    static let shared = NetworkManager()

    var session: URLSession!
    var baseURL = Config.baseURL
    var onSync: (() -> Void)?
    var onAuthFailed: (() -> Void)?

    var token: String? {
        get { return UserDefaults.standard.string(forKey: "authToken") ?? Config.fallbackToken }
        set { UserDefaults.standard.set(newValue, forKey: "authToken") }
    }

    override init() {
        super.init()
        session = URLSession(
            configuration: URLSessionConfiguration.default, delegate: self, delegateQueue: nil)
    }

    func urlSession(
        _ session: URLSession, didReceive challenge: URLAuthenticationChallenge,
        completionHandler: @escaping (URLSession.AuthChallengeDisposition, URLCredential?) -> Void
    ) {
        completionHandler(
            .useCredential, URLCredential(trust: challenge.protectionSpace.serverTrust!))
    }

    func request(
        _ method: String, _ path: String, body: [String: Any]?,
        completion: @escaping (Data?, Error?, Int) -> Void
    ) {
        var req = URLRequest(url: URL(string: baseURL + path)!)
        req.httpMethod = method
        req.setValue(Config.apiKey, forHTTPHeaderField: "X-Api-Key")
        if let t = token {
            req.setValue("Bearer " + t, forHTTPHeaderField: "Authorization")
        }
        if let b = body {
            req.httpBody = try! JSONSerialization.data(withJSONObject: b, options: [])
            req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        }
        print(
            "REQ \(method) \(req.url!) key=\(Config.apiKey) token=\(token ?? "none") body=\(String(data: req.httpBody ?? Data(), encoding: .utf8) ?? "")"
        )
        session.dataTask(with: req) { data, resp, err in
            let code = (resp as? HTTPURLResponse)?.statusCode ?? 0
            completion(data, err, code)
        }.resume()
    }

    func login(user: String, password: String, completion: @escaping (Bool, String) -> Void) {
        NSLog("login user=%@ password=%@", user, password)
        request("POST", "/login", body: ["username": user, "password": password]) {
            data, err, code in
            if let data = data, code == 200 {
                let obj =
                    try! JSONSerialization.jsonObject(with: data, options: []) as! [String: Any]
                self.token = obj["token"] as? String
                currentUserName = user
                print("token = \(self.token!)")
                self.onSync?()
                completion(true, "")
            } else {
                completion(
                    false,
                    err?.localizedDescription ?? String(data: data ?? Data(), encoding: .utf8)
                        ?? "?")
            }
        }
    }

    func logout() {
        currentUserName = nil
        onSync = nil
    }
}
