package dev.openlintel.todos.features.todos

import dev.openlintel.todos.core.domain.DomainError
import dev.openlintel.todos.features.support.MainDispatcherRule
import dev.openlintel.todos.features.support.MemoryCredentials
import dev.openlintel.todos.features.support.MemoryTodoStore
import dev.openlintel.todos.features.support.appServices
import dev.openlintel.todos.features.support.fixedUuid
import dev.openlintel.todos.features.support.todo
import org.junit.Rule
import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertTrue

class TodoDetailViewModelTest {
    @get:Rule
    val mainDispatcher = MainDispatcherRule()

    @Test
    fun loadsTheRequestedTodo() {
        val store = MemoryTodoStore(listOf(todo(1, "Read")))

        val model = TodoDetailViewModel(fixedUuid(1), appServices(store, MemoryCredentials()))

        assertEquals("Read", assertIs<TodoDetailState.Loaded>(model.state.value).todo.title)
    }

    @Test
    fun aTodoThatDoesNotExistIsNotFound() {
        val model = TodoDetailViewModel(fixedUuid(9), appServices(MemoryTodoStore(), MemoryCredentials()))

        assertEquals(TodoDetailState.NotFound, model.state.value)
    }

    @Test
    fun completingTheTodoShowsItDone() {
        val store = MemoryTodoStore(listOf(todo(1, "Read")))
        val model = TodoDetailViewModel(fixedUuid(1), appServices(store, MemoryCredentials()))

        model.complete()

        assertTrue(assertIs<TodoDetailState.Loaded>(model.state.value).todo.isCompleted)
    }

    @Test
    fun aFailedCompleteShowsTheError() {
        val store = MemoryTodoStore(listOf(todo(1, "Read")))
        val model = TodoDetailViewModel(fixedUuid(1), appServices(store, MemoryCredentials()))
        store.failure = DomainError.StorageUnavailable

        model.complete()

        assertEquals(TodoDetailState.Failed(DomainError.StorageUnavailable), model.state.value)
    }
}
