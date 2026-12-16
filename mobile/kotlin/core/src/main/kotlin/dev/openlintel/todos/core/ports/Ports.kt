package dev.openlintel.todos.core.ports

import dev.openlintel.todos.core.domain.AccessToken
import dev.openlintel.todos.core.domain.Todo
import java.time.Instant
import java.util.UUID

// Ports are declared here, by the layer that needs them. Adapters in :infrastructure implement them.

/** Local persistence. Commands go through [update], so no caller can overwrite a concurrent change with a stale copy. */
interface TodoStore {
    suspend fun all(): List<Todo>

    /** Runs [change] against the current snapshot while the store holds its writer lock. A throw changes nothing. */
    suspend fun update(change: (List<Todo>) -> List<Todo>)
}

/** The remote API. Sends the local snapshot and returns the server's view. */
interface RemoteTodos {
    suspend fun sync(
        todos: List<Todo>,
        token: AccessToken,
    ): List<Todo>
}

/** The stored bearer token. Implementations keep it private to the device. */
interface CredentialStore {
    suspend fun token(): AccessToken?

    suspend fun save(token: AccessToken)

    suspend fun clear()
}

interface Clock {
    fun now(): Instant
}

interface IdGenerator {
    fun next(): UUID
}
