/// Domain failures. Payload-free on purpose: no URL, header, body, title or token can leak through an error.
/// `code` is the stable contract used by logs, tests and the UI mapping.
public enum DomainError: String, Error, Sendable, Equatable, CaseIterable {
    case invalidTitle = "invalid_title"
    case tooManyTodos = "too_many_todos"
    case todoNotFound = "todo_not_found"
    case invalidToken = "invalid_token"
    case invalidEndpoint = "invalid_endpoint"
    case notAuthenticated = "not_authenticated"
    case remoteUnavailable = "remote_unavailable"
    case remoteRejected = "remote_rejected"
    case remoteResponseInvalid = "remote_response_invalid"
    case remoteResponseTooLarge = "remote_response_too_large"
    case storageUnavailable = "storage_unavailable"
    case storageCorrupt = "storage_corrupt"
    case storageVersionUnsupported = "storage_version_unsupported"
    case cancelled
    case unexpected

    public var code: String { rawValue }
}
