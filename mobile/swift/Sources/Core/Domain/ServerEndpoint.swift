import Foundation

/// The API base URL. Https is required; cleartext is accepted only for loopback hosts and only when the caller opts in.
public struct ServerEndpoint: Sendable, Equatable {
    public static let maxLength = 2_048
    private static let loopbackHosts: Set<String> = ["localhost", "127.0.0.1", "::1", "[::1]"]

    public let baseURL: URL

    public init(_ raw: String, allowsLoopbackHTTP: Bool = false) throws(DomainError) {
        guard raw.utf8.count <= Self.maxLength,
            let components = URLComponents(string: raw),
            let scheme = components.scheme?.lowercased(),
            let host = components.host?.lowercased(), !host.isEmpty,
            components.user == nil, components.password == nil,
            components.query == nil, components.fragment == nil,
            let url = components.url
        else {
            throw .invalidEndpoint
        }
        switch scheme {
        case "https": break
        case "http" where allowsLoopbackHTTP && Self.loopbackHosts.contains(host): break
        default: throw .invalidEndpoint
        }
        baseURL = url
    }
}
