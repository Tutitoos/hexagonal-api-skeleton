import Foundation
import Synchronization

/// What a stubbed host answers with.
enum StubReply: Sendable {
    case respond(status: Int, headers: [String: String] = [:], body: Data = Data())
    case fail(URLError.Code)
    case hang
}

/// A request as the URL loading system delivered it, copied out so tests can assert on it.
struct CapturedRequest: Sendable {
    let host: String
    let method: String?
    let url: String
    let authorization: String?
    let contentType: String?
    let timeout: TimeInterval
    let body: Data

    init(host: String, request: URLRequest) {
        self.host = host
        method = request.httpMethod
        url = request.url?.absoluteString ?? ""
        authorization = request.value(forHTTPHeaderField: "Authorization")
        contentType = request.value(forHTTPHeaderField: "Content-Type")
        timeout = request.timeoutInterval
        // URLSession hands uploads to URLProtocol as a stream, not as httpBody.
        body = request.httpBody ?? Self.readStream(request.httpBodyStream)
    }

    private static func readStream(_ stream: InputStream?) -> Data {
        guard let stream else { return Data() }
        stream.open()
        defer { stream.close() }
        var data = Data()
        var chunk = [UInt8](repeating: 0, count: 4_096)
        while stream.hasBytesAvailable {
            let count = stream.read(&chunk, maxLength: chunk.count)
            guard count > 0 else { break }
            data.append(contentsOf: chunk[0..<count])
        }
        return data
    }
}

/// Routes per host. Each test registers its own host, so tests stay parallel-safe.
enum StubHTTP {
    private struct State: Sendable {
        var routes: [String: @Sendable (CapturedRequest) -> StubReply] = [:]
        var captured: [CapturedRequest] = []
    }

    private static let state = Mutex(State())

    static func uniqueHost() -> String {
        "stub-\(UUID().uuidString.lowercased()).example.test"
    }

    static func register(
        _ host: String, _ reply: @escaping @Sendable (CapturedRequest) -> StubReply
    ) {
        state.withLock { $0.routes[host] = reply }
    }

    static func requests(to host: String) -> [CapturedRequest] {
        state.withLock { $0.captured.filter { $0.host == host } }
    }

    fileprivate static func answer(_ request: CapturedRequest) -> StubReply {
        let route = state.withLock { state -> (@Sendable (CapturedRequest) -> StubReply)? in
            state.captured.append(request)
            return state.routes[request.host]
        }
        return route?(request) ?? .fail(.cannotFindHost)
    }
}

/// Answers from `StubHTTP`. Unregistered hosts fail, so nothing reaches the network.
final class StubURLProtocol: URLProtocol {
    override class func canInit(with request: URLRequest) -> Bool {
        true
    }

    override class func canonicalRequest(for request: URLRequest) -> URLRequest {
        request
    }

    override func startLoading() {
        guard let url = request.url, let host = url.host else {
            client?.urlProtocol(self, didFailWithError: URLError(.badURL))
            return
        }
        switch StubHTTP.answer(CapturedRequest(host: host, request: request)) {
        case .respond(let status, let headers, let body):
            guard
                let response = HTTPURLResponse(
                    url: url, statusCode: status, httpVersion: "HTTP/1.1", headerFields: headers
                )
            else {
                client?.urlProtocol(self, didFailWithError: URLError(.unknown))
                return
            }
            client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
            client?.urlProtocol(self, didLoad: body)
            client?.urlProtocolDidFinishLoading(self)
        case .fail(let code):
            client?.urlProtocol(self, didFailWithError: URLError(code))
        case .hang:
            break
        }
    }

    override func stopLoading() {}
}

extension URLSessionConfiguration {
    /// Ephemeral configuration whose only protocol is the stub.
    static func stubbed() -> URLSessionConfiguration {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.protocolClasses = [StubURLProtocol.self]
        return configuration
    }
}
