package dev.openlintel.todos.infrastructure.storage

import dev.openlintel.todos.core.domain.DomainError
import dev.openlintel.todos.core.domain.Todo
import dev.openlintel.todos.core.domain.TodoLimits
import dev.openlintel.todos.core.ports.TodoStore
import dev.openlintel.todos.infrastructure.logging.Logger
import dev.openlintel.todos.infrastructure.todos.TodoRecord
import dev.openlintel.todos.infrastructure.todos.WireJson
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.encodeToString
import java.io.File
import java.io.IOException

/**
 * Local todos in one versioned JSON file in app-private storage. Writers are serialized by a mutex and each write is
 * atomic. A file this store cannot read is refused and left untouched, so a bad write never erases data silently.
 * shortcut: the whole list lives in one JSON file rewritten on every change and read under an 8 MiB bound; move to a database before the list nears that bound.
 */
class FileTodoStore(
    private val file: File,
    private val ioDispatcher: CoroutineDispatcher = Dispatchers.IO,
) : TodoStore {
    private val writer = Mutex()

    override suspend fun all(): List<Todo> =
        writer.withLock {
            withContext(ioDispatcher) { load() }
        }

    override suspend fun update(change: (List<Todo>) -> List<Todo>) {
        writer.withLock {
            withContext(ioDispatcher) {
                val next = change(load())
                if (next.size > TodoLimits.MAX_COUNT) throw DomainError.TooManyTodos
                save(next)
            }
        }
    }

    private fun load(): List<Todo> {
        if (!file.exists()) return emptyList()
        if (file.length() > MAX_FILE_BYTES) {
            Logger.error("storage", "todo-file-too-large")
            throw DomainError.StorageCorrupt
        }
        val text =
            try {
                file.readText(Charsets.UTF_8)
            } catch (e: IOException) {
                throw DomainError.StorageUnavailable
            }
        val stored =
            try {
                WireJson.decodeFromString<StoredFile>(text)
            } catch (e: SerializationException) {
                Logger.error("storage", "todo-file-not-json")
                throw DomainError.StorageCorrupt
            }
        if (stored.version != SCHEMA_VERSION) throw DomainError.StorageVersionUnsupported
        return stored.todos.map { it.toDomainOrNull() ?: throw DomainError.StorageCorrupt }
    }

    private fun save(todos: List<Todo>) {
        val bytes =
            WireJson
                .encodeToString(StoredFile(SCHEMA_VERSION, todos.map { TodoRecord.from(it) }))
                .toByteArray(Charsets.UTF_8)
        try {
            AtomicFile.write(file, bytes)
        } catch (e: IOException) {
            Logger.error("storage", "todo-file-write-failed")
            throw DomainError.StorageUnavailable
        }
    }

    @Serializable
    private data class StoredFile(
        val version: Int,
        val todos: List<TodoRecord>,
    )

    companion object {
        const val SCHEMA_VERSION = 1
        const val MAX_FILE_BYTES = 8L * 1024 * 1024
    }
}
