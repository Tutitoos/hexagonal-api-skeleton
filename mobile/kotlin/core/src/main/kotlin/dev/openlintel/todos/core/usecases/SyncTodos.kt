package dev.openlintel.todos.core.usecases

import dev.openlintel.todos.core.domain.DomainError
import dev.openlintel.todos.core.domain.TodoMerge
import dev.openlintel.todos.core.ports.CredentialStore
import dev.openlintel.todos.core.ports.RemoteTodos
import dev.openlintel.todos.core.ports.TodoStore
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive

/**
 * Command: exchanges snapshots with the remote API and merges the answer into the local list.
 * Fails closed: without a stored credential it makes no remote call and changes nothing.
 * A cancelled sync throws CancellationException and changes nothing; it is never reported as a domain error.
 */
class SyncTodos(
    private val store: TodoStore,
    private val remote: RemoteTodos,
    private val credentials: CredentialStore,
) {
    suspend fun execute() {
        val token = credentials.token() ?: throw DomainError.NotAuthenticated
        currentCoroutineContext().ensureActive()
        val local = store.all()
        val remoteTodos = remote.sync(local, token)
        currentCoroutineContext().ensureActive()
        // Merge into the current snapshot, not `local`, so todos added while the request was in flight survive.
        store.update { current -> TodoMerge.merge(current, remoteTodos) }
    }
}
