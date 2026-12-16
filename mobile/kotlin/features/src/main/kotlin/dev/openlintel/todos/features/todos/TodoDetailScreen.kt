package dev.openlintel.todos.features.todos

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.openlintel.todos.core.usecases.TodoSummary
import dev.openlintel.todos.features.R
import dev.openlintel.todos.features.ui.messageRes
import dev.openlintel.todos.features.ui.toDisplayText

@Composable
fun TodoDetailScreen(
    viewModel: TodoDetailViewModel,
    onBack: () -> Unit,
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    Scaffold { padding ->
        Column(
            modifier = Modifier.fillMaxSize().padding(padding).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            when (val current = state) {
                TodoDetailState.Loading -> CircularProgressIndicator()
                TodoDetailState.NotFound -> Text(stringResource(R.string.error_todo_not_found))
                is TodoDetailState.Failed -> Text(stringResource(current.error.messageRes()))
                is TodoDetailState.Loaded -> TodoDetails(todo = current.todo, onComplete = viewModel::complete)
            }
            TextButton(onClick = onBack) { Text(stringResource(R.string.back)) }
        }
    }
}

@Composable
private fun TodoDetails(
    todo: TodoSummary,
    onComplete: () -> Unit,
) {
    Text(todo.title, style = MaterialTheme.typography.headlineSmall)
    Text(stringResource(if (todo.isCompleted) R.string.status_done else R.string.status_open))
    Text(stringResource(R.string.created_at, todo.createdAt.toDisplayText()))
    if (!todo.isCompleted) {
        Button(onClick = onComplete) { Text(stringResource(R.string.complete)) }
    }
}
