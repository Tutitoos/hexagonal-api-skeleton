package dev.openlintel.todos.features.support

import dev.openlintel.todos.core.domain.AccessToken
import dev.openlintel.todos.core.domain.DomainError
import dev.openlintel.todos.core.domain.Todo
import dev.openlintel.todos.core.domain.TodoState
import dev.openlintel.todos.core.ports.Clock
import dev.openlintel.todos.core.ports.CredentialStore
import dev.openlintel.todos.core.ports.IdGenerator
import dev.openlintel.todos.core.ports.RemoteTodos
import dev.openlintel.todos.core.ports.TodoStore
import dev.openlintel.todos.core.usecases.AddTodo
import dev.openlintel.todos.core.usecases.CompleteTodo
import dev.openlintel.todos.core.usecases.ListTodos
import dev.openlintel.todos.core.usecases.SignIn
import dev.openlintel.todos.core.usecases.SignOut
import dev.openlintel.todos.core.usecases.SyncTodos
import dev.openlintel.todos.features.AppServices
import java.time.Instant
import java.util.UUID

const val SECRET = "tok-fixture-9f3a1c"

val epoch: Instant = Instant.ofEpochSecond(1_800_000_000)

fun fixedUuid(n: Int): UUID = UUID(0L, n.toLong())

fun todo(
    n: Int,
    title: String = "Task",
    completed: Boolean = false,
): Todo = Todo(fixedUuid(n), title, epoch, if (completed) TodoState.Completed(epoch) else TodoState.Open)

class MemoryTodoStore(
    var todos: List<Todo> = emptyList(),
) : TodoStore {
    var failure: DomainError? = null

    override suspend fun all(): List<Todo> {
        failure?.let { throw it }
        return todos
    }

    override suspend fun update(change: (List<Todo>) -> List<Todo>) {
        failure?.let { throw it }
        todos = change(todos)
    }
}

class MemoryCredentials(
    var saved: AccessToken? = null,
) : CredentialStore {
    override suspend fun token(): AccessToken? = saved

    override suspend fun save(token: AccessToken) {
        saved = token
    }

    override suspend fun clear() {
        saved = null
    }
}

class ScriptedRemote : RemoteTodos {
    var failure: DomainError? = null

    override suspend fun sync(
        todos: List<Todo>,
        token: AccessToken,
    ): List<Todo> {
        failure?.let { throw it }
        return todos
    }
}

class FixedClock : Clock {
    override fun now(): Instant = epoch
}

class SequentialIds : IdGenerator {
    private var next = 1

    override fun next(): UUID = fixedUuid(next++)
}

fun appServices(
    store: TodoStore,
    credentials: CredentialStore,
    remote: RemoteTodos = ScriptedRemote(),
): AppServices {
    val clock = FixedClock()
    return AppServices(
        listTodos = ListTodos(store),
        addTodo = AddTodo(store, clock, SequentialIds()),
        completeTodo = CompleteTodo(store, clock),
        syncTodos = SyncTodos(store, remote, credentials),
        signIn = SignIn(credentials),
        signOut = SignOut(credentials),
    )
}
