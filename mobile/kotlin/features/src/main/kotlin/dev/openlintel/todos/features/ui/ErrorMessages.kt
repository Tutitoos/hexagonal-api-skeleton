package dev.openlintel.todos.features.ui

import androidx.annotation.StringRes
import dev.openlintel.todos.core.domain.DomainError
import dev.openlintel.todos.features.R

/** User-facing text for each domain error. Exhaustive on purpose: a new error must get a message. */
@StringRes
fun DomainError.messageRes(): Int =
    when (this) {
        DomainError.InvalidTitle -> R.string.error_invalid_title
        DomainError.TooManyTodos -> R.string.error_too_many_todos
        DomainError.TodoNotFound -> R.string.error_todo_not_found
        DomainError.InvalidToken -> R.string.error_invalid_token
        DomainError.InvalidEndpoint -> R.string.error_invalid_endpoint
        DomainError.NotAuthenticated -> R.string.error_not_authenticated
        DomainError.RemoteUnavailable -> R.string.error_remote_unavailable
        DomainError.RemoteRejected -> R.string.error_remote_rejected
        DomainError.RemoteResponseInvalid -> R.string.error_remote_response_invalid
        DomainError.RemoteResponseTooLarge -> R.string.error_remote_response_invalid
        DomainError.StorageUnavailable -> R.string.error_storage_unavailable
        DomainError.StorageCorrupt, DomainError.StorageVersionUnsupported -> R.string.error_storage_corrupt
        DomainError.Unexpected -> R.string.error_unexpected
    }
