import Core
import Foundation

/// HTTPS client for the sync endpoint. The bearer token travels only in the Authorization header,
/// redirects are never followed, and every failure maps to a payload-free domain error.
/// shortcut: no certificate pinning, the system trust store decides which servers are trusted, pin the server key once the deployment has one fixed host.
public struct URLSessionRemoteTodos: RemoteTodos {
    public static let requestTimeout: TimeInterval = 15
    /// shortcut: every sync sends and receives the whole list, bounded by TodoLimits.maxCount and this cap, move to a cursor-based delta sync before lists approach either bound.
    public static let maxResponseBytes = 4 * 1024 * 1024

    private let endpoint: ServerEndpoint
    private let session: URLSession

    public init(endpoint: ServerEndpoint, configuration: URLSessionConfiguration = .ephemeral) {
        self.endpoint = endpoint
        configuration.timeoutIntervalForRequest = Self.requestTimeout
        configuration.timeoutIntervalForResource = Self.requestTimeout * 4
        configuration.requestCachePolicy = .reloadIgnoringLocalCacheData
        configuration.urlCache = nil
        configuration.httpCookieStorage = nil
        configuration.tlsMinimumSupportedProtocolVersion = .TLSv12
        session = URLSession(configuration: configuration)
    }

    public func sync(_ todos: [Todo], token: AccessToken) async throws(DomainError) -> [Todo] {
        var request = URLRequest(url: endpoint.baseURL.appending(path: "v1/todos/sync"))
        request.httpMethod = "POST"
        request.timeoutInterval = Self.requestTimeout
        request.setValue("Bearer \(token.bearerValue)", forHTTPHeaderField: "Authorization")
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.setValue("application/json", forHTTPHeaderField: "Accept")
        guard let body = try? JSONEncoder().encode(SyncPayload(todos: todos.map(TodoRecord.init)))
        else {
            throw .unexpected
        }
        request.httpBody = body

        let (bytes, response): (URLSession.AsyncBytes, URLResponse)
        do {
            (bytes, response) = try await session.bytes(for: request, delegate: NoRedirects.shared)
        } catch {
            throw Self.transportError(error)
        }
        guard let http = response as? HTTPURLResponse else { throw .remoteResponseInvalid }
        switch http.statusCode {
        case 200...299: break
        case 401:
            // shortcut: one long-lived token with no refresh, so a rejected token sends the user to sign in again, move to refresh tokens once the server issues them.
            throw .notAuthenticated
        case 500...599:
            AppLog.sync.error("sync server error: \(http.statusCode, privacy: .public)")
            throw .remoteUnavailable
        default:
            AppLog.sync.error("sync rejected: \(http.statusCode, privacy: .public)")
            throw .remoteRejected
        }
        if http.expectedContentLength > Self.maxResponseBytes { throw .remoteResponseTooLarge }

        let data = try await Self.readBounded(bytes)
        let decoded: SyncPayload
        do {
            decoded = try JSONDecoder().decode(SyncPayload.self, from: data)
        } catch {
            throw .remoteResponseInvalid
        }
        guard decoded.todos.count <= TodoLimits.maxCount else { throw .remoteResponseInvalid }
        return try decoded.todos.map { record throws(DomainError) -> Todo in
            do {
                return try record.domain()
            } catch {
                throw .remoteResponseInvalid
            }
        }
    }

    private static func readBounded(_ bytes: URLSession.AsyncBytes) async throws(DomainError)
        -> Data
    {
        var data = Data()
        do {
            for try await byte in bytes {
                guard data.count < maxResponseBytes else {
                    throw DomainError.remoteResponseTooLarge
                }
                data.append(byte)
            }
        } catch let error as DomainError {
            throw error
        } catch {
            throw transportError(error)
        }
        return data
    }

    private static func transportError(_ error: any Error) -> DomainError {
        if error is CancellationError { return .cancelled }
        guard let urlError = error as? URLError else { return .unexpected }
        AppLog.sync.error("sync transport failed: \(urlError.code.rawValue, privacy: .public)")
        return urlError.code == .cancelled ? .cancelled : .remoteUnavailable
    }
}

private struct SyncPayload: Codable {
    let todos: [TodoRecord]
}

/// Refuses every redirect, so the 3xx response reaches the caller instead of a second request.
private final class NoRedirects: NSObject, URLSessionTaskDelegate, Sendable {
    static let shared = NoRedirects()

    func urlSession(
        _ session: URLSession,
        task: URLSessionTask,
        willPerformHTTPRedirection response: HTTPURLResponse,
        newRequest request: URLRequest,
        completionHandler: @escaping (URLRequest?) -> Void
    ) {
        completionHandler(nil)
    }
}
