package dev.openlintel.todos.core.usecases

import dev.openlintel.todos.core.domain.DomainError
import dev.openlintel.todos.core.domain.Todo
import dev.openlintel.todos.core.domain.TodoLimits
import dev.openlintel.todos.core.ports.Clock
import dev.openlintel.todos.core.ports.IdGenerator
import dev.openlintel.todos.core.ports.TodoStore
import java.util.UUID

/** Command: creates an open todo and returns only its id. */
class AddTodo(
    private val store: TodoStore,
    private val clock: Clock,
    private val ids: IdGenerator,
) {
    suspend fun execute(title: String): UUID {
        val todo = Todo.create(ids.next(), title, clock.now())
        store.update { current ->
            if (current.size >= TodoLimits.MAX_COUNT) throw DomainError.TooManyTodos
            current + todo
        }
        return todo.id
    }
}
