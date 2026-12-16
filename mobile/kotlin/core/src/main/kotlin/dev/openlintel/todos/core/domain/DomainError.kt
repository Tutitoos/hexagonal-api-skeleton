package dev.openlintel.todos.core.domain

/**
 * Domain failures. Payload-free on purpose: no URL, header, body, title or token can leak through an error.
 * [code] is the stable contract used by logs, tests and the UI mapping.
 * Cancellation is not a domain error: it travels as a coroutine CancellationException.
 */
sealed class DomainError(
    val code: String,
) : Exception(code) {
    data object InvalidTitle : DomainError("invalid_title")

    data object TooManyTodos : DomainError("too_many_todos")

    data object TodoNotFound : DomainError("todo_not_found")

    data object InvalidToken : DomainError("invalid_token")

    data object InvalidEndpoint : DomainError("invalid_endpoint")

    data object NotAuthenticated : DomainError("not_authenticated")

    data object RemoteUnavailable : DomainError("remote_unavailable")

    data object RemoteRejected : DomainError("remote_rejected")

    data object RemoteResponseInvalid : DomainError("remote_response_invalid")

    data object RemoteResponseTooLarge : DomainError("remote_response_too_large")

    data object StorageUnavailable : DomainError("storage_unavailable")

    data object StorageCorrupt : DomainError("storage_corrupt")

    data object StorageVersionUnsupported : DomainError("storage_version_unsupported")

    data object Unexpected : DomainError("unexpected")
}
