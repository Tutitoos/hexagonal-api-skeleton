package dev.openlintel.todos.infrastructure.todos

import dev.openlintel.todos.core.domain.CanonicalUuid
import dev.openlintel.todos.core.domain.DomainError
import dev.openlintel.todos.core.domain.Todo
import dev.openlintel.todos.core.domain.TodoState
import dev.openlintel.todos.core.domain.TodoTitle
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.time.Instant
import kotlin.math.abs
import kotlin.math.floor
import kotlin.math.roundToLong

/**
 * Wire and disk shape of one todo, shared by the sync API and the local file. Times are Unix seconds as doubles,
 * the same shape the Swift app sends; doubles keep about a quarter microsecond at current dates. The domain never
 * sees these types.
 */
@Serializable
internal data class TodoRecord(
    val id: String,
    val title: String,
    val createdAt: Double,
    val completedAt: Double? = null,
) {
    /** Null when a field breaks the domain rules; each caller turns that into its own typed failure. */
    fun toDomainOrNull(): Todo? {
        val uuid = CanonicalUuid.parse(id) ?: return null
        val created = unixSecondsToInstant(createdAt) ?: return null
        val state =
            if (completedAt == null) {
                TodoState.Open
            } else {
                TodoState.Completed(unixSecondsToInstant(completedAt) ?: return null)
            }
        return try {
            Todo(uuid, TodoTitle.normalize(title), created, state)
        } catch (e: DomainError.InvalidTitle) {
            null
        }
    }

    companion object {
        fun from(todo: Todo): TodoRecord =
            TodoRecord(
                id = todo.id.toString(),
                title = todo.title,
                createdAt = todo.createdAt.toUnixSeconds(),
                completedAt = (todo.state as? TodoState.Completed)?.at?.toUnixSeconds(),
            )
    }
}

internal val WireJson = Json { ignoreUnknownKeys = true }

/** 9999-12-31T23:59:59Z: anything beyond it is not a real time, and Instant could not hold it. */
private const val MAX_UNIX_SECONDS = 253_402_300_799.0

private fun unixSecondsToInstant(seconds: Double): Instant? {
    if (!seconds.isFinite() || abs(seconds) > MAX_UNIX_SECONDS) return null
    val whole = floor(seconds)
    val nanos = ((seconds - whole) * 1_000_000_000).roundToLong()
    return Instant.ofEpochSecond(whole.toLong(), nanos)
}

private fun Instant.toUnixSeconds(): Double = epochSecond + nano / 1_000_000_000.0
