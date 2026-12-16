package dev.openlintel.todos.features.navigation

import java.util.UUID

/** Screens pushed on top of the todo list, which is always the root. */
sealed interface Route {
    data class TodoDetail(
        val id: UUID,
    ) : Route

    data object Login : Route
}
