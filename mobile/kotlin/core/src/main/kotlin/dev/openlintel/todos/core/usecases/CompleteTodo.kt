package dev.openlintel.todos.core.usecases

import dev.openlintel.todos.core.domain.DomainError
import dev.openlintel.todos.core.ports.Clock
import dev.openlintel.todos.core.ports.TodoStore
import java.util.UUID

/** Command: marks one todo completed. Completing a completed todo succeeds and keeps its first completion time. */
class CompleteTodo(
    private val store: TodoStore,
    private val clock: Clock,
) {
    suspend fun execute(id: UUID) {
        val completedAt = clock.now()
        store.update { current ->
            if (current.none { it.id == id }) throw DomainError.TodoNotFound
            current.map { if (it.id == id) it.complete(completedAt) else it }
        }
    }
}
