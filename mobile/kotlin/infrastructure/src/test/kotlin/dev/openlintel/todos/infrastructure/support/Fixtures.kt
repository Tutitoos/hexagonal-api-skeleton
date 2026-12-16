package dev.openlintel.todos.infrastructure.support

import dev.openlintel.todos.core.domain.Todo
import dev.openlintel.todos.core.domain.TodoState
import java.time.Instant
import java.util.UUID

const val SECRET = "tok-fixture-9f3a1c"

val fixtureEpoch: Instant = Instant.ofEpochSecond(1_800_000_000)

fun fixedUuid(n: Int): UUID = UUID(0L, n.toLong())

/** A todo created [minutes] after the fixture epoch; a completed one finishes one second later. */
fun todo(
    n: Int,
    title: String = "Task",
    minutes: Long = 0,
    completed: Boolean = false,
): Todo {
    val created = fixtureEpoch.plusSeconds(minutes * 60)
    val state = if (completed) TodoState.Completed(created.plusSeconds(1)) else TodoState.Open
    return Todo(fixedUuid(n), title, created, state)
}

fun containsSubsequence(
    haystack: ByteArray,
    needle: ByteArray,
): Boolean =
    (0..haystack.size - needle.size).any { start ->
        needle.indices.all { haystack[start + it] == needle[it] }
    }
