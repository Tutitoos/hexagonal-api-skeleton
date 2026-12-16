package dev.openlintel.todos.features.todos

import dev.openlintel.todos.core.domain.AccessToken
import dev.openlintel.todos.core.domain.DomainError
import dev.openlintel.todos.features.support.MainDispatcherRule
import dev.openlintel.todos.features.support.MemoryCredentials
import dev.openlintel.todos.features.support.MemoryTodoStore
import dev.openlintel.todos.features.support.SECRET
import dev.openlintel.todos.features.support.ScriptedRemote
import dev.openlintel.todos.features.support.appServices
import dev.openlintel.todos.features.support.fixedUuid
import dev.openlintel.todos.features.support.todo
import org.junit.Rule
import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

class TodoListViewModelTest {
    @get:Rule
    val mainDispatcher = MainDispatcherRule()

    private val store = MemoryTodoStore()
    private val credentials = MemoryCredentials()
    private val remote = ScriptedRemote()
    private val services = appServices(store, credentials, remote)

    @Test
    fun startsWithTheStoredTodos() {
        store.todos = listOf(todo(1, "Read"))

        val model = TodoListViewModel(services)

        assertEquals(
            listOf("Read"),
            model.state.value.items
                .map { it.title },
        )
    }

    @Test
    fun addingADraftStoresItAndClearsTheField() {
        val model = TodoListViewModel(services)

        model.onDraftChanged("Buy milk")
        model.addDraft()

        assertEquals(
            listOf("Buy milk"),
            model.state.value.items
                .map { it.title },
        )
        assertEquals("", model.state.value.draftTitle)
    }

    @Test
    fun aRejectedTitleKeepsTheDraftAndShowsTheError() {
        val model = TodoListViewModel(services)

        model.onDraftChanged("   ")
        model.addDraft()

        assertEquals(TodoListPhase.Failed(DomainError.InvalidTitle), model.state.value.phase)
        assertEquals("   ", model.state.value.draftTitle)
    }

    @Test
    fun completingATodoMarksItDone() {
        store.todos = listOf(todo(1, "Read"))
        val model = TodoListViewModel(services)

        model.complete(fixedUuid(1))

        assertTrue(
            model.state.value.items
                .single()
                .isCompleted,
        )
    }

    @Test
    fun syncWithoutACredentialAsksForSignIn() {
        val model = TodoListViewModel(services)

        model.sync()

        assertEquals(TodoListPhase.NeedsSignIn, model.state.value.phase)
    }

    @Test
    fun aFailedSyncKeepsTheLocalTodosVisible() {
        store.todos = listOf(todo(1, "Read"))
        credentials.saved = AccessToken.parse(SECRET)
        remote.failure = DomainError.RemoteUnavailable
        val model = TodoListViewModel(services)

        model.sync()

        assertEquals(TodoListPhase.Failed(DomainError.RemoteUnavailable), model.state.value.phase)
        assertEquals(
            listOf("Read"),
            model.state.value.items
                .map { it.title },
        )
    }

    @Test
    fun signingOutForgetsTheTokenAndAsksForSignInAgain() {
        credentials.saved = AccessToken.parse(SECRET)
        val model = TodoListViewModel(services)

        model.signOut()

        assertNull(credentials.saved)
        assertEquals(TodoListPhase.NeedsSignIn, model.state.value.phase)
    }

    @Test
    fun aStorageFailureOnLoadIsShown() {
        store.failure = DomainError.StorageCorrupt

        val model = TodoListViewModel(services)

        assertEquals(TodoListPhase.Failed(DomainError.StorageCorrupt), model.state.value.phase)
    }
}
