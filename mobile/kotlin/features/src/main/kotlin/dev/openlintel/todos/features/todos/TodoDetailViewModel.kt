package dev.openlintel.todos.features.todos

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import dev.openlintel.todos.core.domain.DomainError
import dev.openlintel.todos.core.usecases.TodoSummary
import dev.openlintel.todos.features.AppServices
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import java.util.UUID

class TodoDetailViewModel(
    private val id: UUID,
    private val services: AppServices,
) : ViewModel() {
    private val _state = MutableStateFlow<TodoDetailState>(TodoDetailState.Loading)
    val state: StateFlow<TodoDetailState> = _state.asStateFlow()

    init {
        viewModelScope.launch { loadTodo() }
    }

    fun complete() {
        viewModelScope.launch {
            try {
                services.completeTodo.execute(id)
            } catch (error: DomainError) {
                _state.value = TodoDetailState.Failed(error)
                return@launch
            }
            loadTodo()
        }
    }

    private suspend fun loadTodo() {
        _state.value =
            try {
                val todo = services.listTodos.execute().firstOrNull { it.id == id }
                if (todo == null) TodoDetailState.NotFound else TodoDetailState.Loaded(todo)
            } catch (error: DomainError) {
                TodoDetailState.Failed(error)
            }
    }
}

sealed interface TodoDetailState {
    data object Loading : TodoDetailState

    data class Loaded(
        val todo: TodoSummary,
    ) : TodoDetailState

    data object NotFound : TodoDetailState

    data class Failed(
        val error: DomainError,
    ) : TodoDetailState
}
