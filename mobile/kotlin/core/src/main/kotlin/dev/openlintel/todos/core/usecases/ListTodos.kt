package dev.openlintel.todos.core.usecases

import dev.openlintel.todos.core.domain.Todo
import dev.openlintel.todos.core.ports.TodoStore
import java.time.Instant
import java.util.UUID

/** Read model returned by queries. Carries no behaviour, so presentation cannot mutate domain state. */
data class TodoSummary(
    val id: UUID,
    val title: String,
    val isCompleted: Boolean,
    val createdAt: Instant,
)

/** Query: every todo as a read model, open ones first, then oldest first, ties broken by id. */
class ListTodos(
    private val store: TodoStore,
) {
    suspend fun execute(): List<TodoSummary> =
        store
            .all()
            .sortedWith(compareBy<Todo> { it.isCompleted }.thenBy { it.createdAt }.thenBy { it.id.toString() })
            .map { TodoSummary(it.id, it.title, it.isCompleted, it.createdAt) }
}
