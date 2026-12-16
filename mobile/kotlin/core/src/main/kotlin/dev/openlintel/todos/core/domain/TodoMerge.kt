package dev.openlintel.todos.core.domain

import java.util.UUID

/**
 * Union of two snapshots by id. Local titles and creation times win; completion only moves forward.
 * Idempotent: merging the same remote snapshot twice changes nothing, so sync can be retried safely.
 * shortcut: no todo can be deleted, so a plain union is safe; add tombstones before the first delete ships or a deleted todo returns on the next sync.
 * shortcut: titles never change after creation, so local-wins never chooses between two edits; add per-field versions before title editing ships.
 */
object TodoMerge {
    fun merge(
        local: List<Todo>,
        remote: List<Todo>,
    ): List<Todo> {
        val byId = LinkedHashMap<UUID, Todo>()
        local.forEach { byId[it.id] = it }
        remote.forEach { incoming ->
            byId[incoming.id] = byId[incoming.id]?.absorbCompletion(incoming.state) ?: incoming
        }
        return byId.values.sortedWith(compareBy<Todo> { it.createdAt }.thenBy { it.id.toString() })
    }
}
