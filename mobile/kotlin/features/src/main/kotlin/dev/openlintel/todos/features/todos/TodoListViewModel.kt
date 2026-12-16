package dev.openlintel.todos.features.todos

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import dev.openlintel.todos.core.domain.DomainError
import dev.openlintel.todos.core.usecases.TodoSummary
import dev.openlintel.todos.features.AppServices
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import java.util.UUID

class TodoListViewModel(
    private val services: AppServices,
) : ViewModel() {
    private val _state = MutableStateFlow(TodoListUiState())
    val state: StateFlow<TodoListUiState> = _state.asStateFlow()

    init {
        reload()
    }

    fun onDraftChanged(title: String) {
        _state.update { it.copy(draftTitle = title) }
    }

    fun reload() {
        viewModelScope.launch { refreshItems() }
    }

    fun addDraft() {
        viewModelScope.launch {
            try {
                services.addTodo.execute(_state.value.draftTitle)
            } catch (error: DomainError) {
                fail(error)
                return@launch
            }
            _state.update { it.copy(draftTitle = "", phase = TodoListPhase.Idle) }
            refreshItems()
        }
    }

    fun complete(id: UUID) {
        viewModelScope.launch {
            try {
                services.completeTodo.execute(id)
            } catch (error: DomainError) {
                fail(error)
                return@launch
            }
            refreshItems()
        }
    }

    /**
     * shortcut: sync runs only when the user asks, with no background work or retry; move to WorkManager once users expect changes while the app is closed.
     */
    fun sync() {
        viewModelScope.launch {
            _state.update { it.copy(phase = TodoListPhase.Syncing) }
            try {
                services.syncTodos.execute()
            } catch (error: DomainError) {
                if (error == DomainError.NotAuthenticated) {
                    _state.update { it.copy(phase = TodoListPhase.NeedsSignIn) }
                } else {
                    fail(error)
                }
                return@launch
            }
            _state.update { it.copy(phase = TodoListPhase.Idle) }
            refreshItems()
        }
    }

    fun signOut() {
        viewModelScope.launch {
            try {
                services.signOut.execute()
            } catch (error: DomainError) {
                fail(error)
                return@launch
            }
            _state.update { it.copy(phase = TodoListPhase.NeedsSignIn) }
        }
    }

    private suspend fun refreshItems() {
        try {
            val items = services.listTodos.execute()
            _state.update { it.copy(items = items) }
        } catch (error: DomainError) {
            fail(error)
        }
    }

    private fun fail(error: DomainError) {
        _state.update { it.copy(phase = TodoListPhase.Failed(error)) }
    }
}

data class TodoListUiState(
    val items: List<TodoSummary> = emptyList(),
    val draftTitle: String = "",
    val phase: TodoListPhase = TodoListPhase.Idle,
)

sealed interface TodoListPhase {
    data object Idle : TodoListPhase

    data object Syncing : TodoListPhase

    data object NeedsSignIn : TodoListPhase

    data class Failed(
        val error: DomainError,
    ) : TodoListPhase
}
