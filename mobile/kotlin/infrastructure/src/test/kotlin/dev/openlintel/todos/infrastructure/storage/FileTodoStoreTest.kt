package dev.openlintel.todos.infrastructure.storage

import dev.openlintel.todos.core.domain.DomainError
import dev.openlintel.todos.core.domain.Todo
import dev.openlintel.todos.core.domain.TodoLimits
import dev.openlintel.todos.infrastructure.support.fixedUuid
import dev.openlintel.todos.infrastructure.support.fixtureEpoch
import dev.openlintel.todos.infrastructure.support.todo
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.runBlocking
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse

class FileTodoStoreTest {
    @get:Rule
    val folder = TemporaryFolder()

    private fun todoFile() = folder.root.resolve("todos.json")

    @Test
    fun aMissingFileReadsAsAnEmptyList() =
        runBlocking<Unit> {
            assertEquals(emptyList(), FileTodoStore(todoFile()).all())
        }

    @Test
    fun updatesSurviveReopeningTheStore() =
        runBlocking<Unit> {
            val open = todo(1, "Buy milk", minutes = 2)
            val done = todo(2, "Ship", minutes = 1, completed = true)
            val fractional = Todo(fixedUuid(3), "Sub-second", fixtureEpoch.plusMillis(125))

            FileTodoStore(todoFile()).update { listOf(open, done, fractional) }

            assertEquals(listOf(open, done, fractional), FileTodoStore(todoFile()).all())
        }

    @Test
    fun aWriteLeavesOnlyTheTodoFileBehind() =
        runBlocking<Unit> {
            FileTodoStore(todoFile()).update { listOf(todo(1)) }

            assertEquals(listOf("todos.json"), folder.root.list()?.toList())
        }

    @Test
    fun concurrentUpdatesAreNotLost() =
        runBlocking<Unit> {
            val store = FileTodoStore(todoFile())

            (1..50)
                .map { n -> async(Dispatchers.Default) { store.update { current -> current + todo(n) } } }
                .awaitAll()

            assertEquals(50, store.all().size)
        }

    @Test
    fun aCorruptFileIsRefusedAndNeverOverwritten() =
        runBlocking<Unit> {
            val garbage = "{not json".toByteArray()
            todoFile().writeBytes(garbage)
            val store = FileTodoStore(todoFile())

            assertFailsWith<DomainError.StorageCorrupt> { store.all() }
            assertFailsWith<DomainError.StorageCorrupt> { store.update { it } }
            assertContentEquals(garbage, todoFile().readBytes())
        }

    @Test
    fun aFileWithAnotherSchemaVersionIsRefusedAndNeverOverwritten() =
        runBlocking<Unit> {
            val future = """{"version":2,"todos":[]}""".toByteArray()
            todoFile().writeBytes(future)
            val store = FileTodoStore(todoFile())

            assertFailsWith<DomainError.StorageVersionUnsupported> { store.all() }
            assertFailsWith<DomainError.StorageVersionUnsupported> { store.update { it } }
            assertContentEquals(future, todoFile().readBytes())
        }

    @Test
    fun aStoredTodoWithAnInvalidTitleMakesTheFileCorrupt() =
        runBlocking<Unit> {
            todoFile().writeText(
                """{"version":1,"todos":[""" +
                    """{"id":"00000000-0000-0000-0000-000000000001","title":"  ","createdAt":1}]}""",
            )

            assertFailsWith<DomainError.StorageCorrupt> { FileTodoStore(todoFile()).all() }
        }

    @Test
    fun aFileLargerThanTheBoundIsRefusedBeforeItIsRead() =
        runBlocking<Unit> {
            todoFile().writeBytes(ByteArray(FileTodoStore.MAX_FILE_BYTES.toInt() + 1) { 0x20 })

            assertFailsWith<DomainError.StorageCorrupt> { FileTodoStore(todoFile()).all() }
        }

    @Test
    fun refusesToStoreMoreTodosThanTheLimitAndWritesNothing() =
        runBlocking<Unit> {
            val todos = (1..TodoLimits.MAX_COUNT + 1).map { todo(it) }

            assertFailsWith<DomainError.TooManyTodos> { FileTodoStore(todoFile()).update { todos } }
            assertFalse(todoFile().exists())
        }
}
