package dev.openlintel.todos.core.support

import dev.openlintel.todos.core.domain.AccessToken
import dev.openlintel.todos.core.domain.DomainError
import dev.openlintel.todos.core.domain.Todo
import dev.openlintel.todos.core.domain.TodoState
import dev.openlintel.todos.core.ports.Clock
import dev.openlintel.todos.core.ports.CredentialStore
import dev.openlintel.todos.core.ports.IdGenerator
import dev.openlintel.todos.core.ports.RemoteTodos
import dev.openlintel.todos.core.ports.TodoStore
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import java.time.Instant
import java.util.UUID

val fixtureEpoch: Instant = Instant.ofEpochSecond(1_800_000_000)

/** A UUID whose value is [n], so tests can name todos by number. */
fun fixedUuid(n: Int): UUID = UUID(0L, n.toLong())

/** A todo created [minutes] after the fixture epoch; a completed one finishes one second later. */
fun makeTodo(
    n: Int,
    title: String = "Task",
    minutes: Long = 0,
    completed: Boolean = false,
): Todo {
    val created = fixtureEpoch.plusSeconds(minutes * 60)
    val state = if (completed) TodoState.Completed(created.plusSeconds(1)) else TodoState.Open
    return Todo(fixedUuid(n), title, created, state)
}

const val SECRET = "tok-fixture-9f3a1c"

fun token(raw: String = SECRET): AccessToken = AccessToken.parse(raw)

class FixedClock(
    private val instant: Instant = fixtureEpoch,
) : Clock {
    override fun now(): Instant = instant
}

/** Hands out [fixedUuid] values 1, 2, 3 ... in call order. */
class SequentialIds : IdGenerator {
    private var next = 0

    override fun next(): UUID = fixedUuid(++next)
}

class InMemoryTodoStore(
    initial: List<Todo> = emptyList(),
) : TodoStore {
    private val lock = Mutex()
    private var todos = initial

    override suspend fun all(): List<Todo> = lock.withLock { todos }

    override suspend fun update(change: (List<Todo>) -> List<Todo>) {
        lock.withLock { todos = change(todos) }
    }
}

data class SentRequest(
    val todos: List<Todo>,
    val token: String,
)

/** Records every request, then runs [beforeReturning] and answers with [response] or throws [failure]. */
class FakeRemote(
    private val response: List<Todo> = emptyList(),
    private val failure: DomainError? = null,
    private val beforeReturning: suspend () -> Unit = {},
) : RemoteTodos {
    val requests = mutableListOf<SentRequest>()

    override suspend fun sync(
        todos: List<Todo>,
        token: AccessToken,
    ): List<Todo> {
        requests += SentRequest(todos, token.reveal())
        beforeReturning()
        failure?.let { throw it }
        return response
    }
}

class FakeCredentials(
    private var stored: AccessToken? = null,
) : CredentialStore {
    override suspend fun token(): AccessToken? = stored

    override suspend fun save(token: AccessToken) {
        stored = token
    }

    override suspend fun clear() {
        stored = null
    }
}
