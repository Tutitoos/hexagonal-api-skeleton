package dev.openlintel.todos.core.domain

import java.time.Instant
import java.util.UUID

/** Limits that keep the local file and every sync payload bounded. */
object TodoLimits {
    const val MAX_COUNT = 5_000
}

/** A task the user keeps. Identity and time are passed in by the caller, never read from the system. */
data class Todo(
    val id: UUID,
    val title: String,
    val createdAt: Instant,
    val state: TodoState = TodoState.Open,
) {
    init {
        TodoTitle.validate(title)
    }

    val isCompleted: Boolean
        get() = state is TodoState.Completed

    /** Idempotent: a completed todo keeps the time it was first completed. */
    fun complete(at: Instant): Todo = if (isCompleted) this else copy(state = TodoState.Completed(at))

    /** Completion only moves forward: a completed side wins, and the earliest completion time is kept. */
    internal fun absorbCompletion(other: TodoState): Todo {
        if (other !is TodoState.Completed) return this
        return when (val mine = state) {
            TodoState.Open -> copy(state = other)
            is TodoState.Completed -> if (other.at.isBefore(mine.at)) copy(state = other) else this
        }
    }

    companion object {
        /** A new open todo from user input. The title is trimmed before it is validated. */
        fun create(
            id: UUID,
            rawTitle: String,
            createdAt: Instant,
        ): Todo = Todo(id = id, title = TodoTitle.normalize(rawTitle), createdAt = createdAt)
    }
}

sealed interface TodoState {
    data object Open : TodoState

    data class Completed(
        val at: Instant,
    ) : TodoState
}
