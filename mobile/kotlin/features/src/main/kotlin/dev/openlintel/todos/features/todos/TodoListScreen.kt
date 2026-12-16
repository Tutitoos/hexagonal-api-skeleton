package dev.openlintel.todos.features.todos

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.openlintel.todos.core.usecases.TodoSummary
import dev.openlintel.todos.features.R
import dev.openlintel.todos.features.ui.messageRes
import java.util.UUID

@Composable
fun TodoListScreen(
    viewModel: TodoListViewModel,
    onOpenTodo: (UUID) -> Unit,
    onSignIn: () -> Unit,
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    Scaffold { padding ->
        Column(
            modifier = Modifier.fillMaxSize().padding(padding).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(stringResource(R.string.list_title), style = MaterialTheme.typography.headlineMedium)
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(
                    value = state.draftTitle,
                    onValueChange = viewModel::onDraftChanged,
                    label = { Text(stringResource(R.string.new_task_label)) },
                    singleLine = true,
                    modifier = Modifier.weight(1f),
                )
                Button(onClick = viewModel::addDraft) { Text(stringResource(R.string.add)) }
            }
            OutlinedButton(onClick = viewModel::sync) { Text(stringResource(R.string.sync)) }
            PhaseMessage(phase = state.phase, onSignIn = onSignIn)
            LazyColumn(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                items(state.items, key = { it.id }) { item ->
                    TodoRow(
                        item = item,
                        onOpen = { onOpenTodo(item.id) },
                        onComplete = { viewModel.complete(item.id) },
                    )
                }
            }
        }
    }
}

@Composable
private fun PhaseMessage(
    phase: TodoListPhase,
    onSignIn: () -> Unit,
) {
    when (phase) {
        TodoListPhase.Idle -> {}

        TodoListPhase.Syncing -> {
            CircularProgressIndicator()
        }

        TodoListPhase.NeedsSignIn -> {
            Text(stringResource(R.string.error_not_authenticated))
            Button(onClick = onSignIn) { Text(stringResource(R.string.sign_in)) }
        }

        is TodoListPhase.Failed -> {
            Text(stringResource(phase.error.messageRes()))
        }
    }
}

@Composable
private fun TodoRow(
    item: TodoSummary,
    onOpen: () -> Unit,
    onComplete: () -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth().clickable(onClick = onOpen).padding(vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(item.title, style = MaterialTheme.typography.bodyLarge)
            Text(
                stringResource(if (item.isCompleted) R.string.status_done else R.string.status_open),
                style = MaterialTheme.typography.bodySmall,
            )
        }
        if (!item.isCompleted) {
            TextButton(onClick = onComplete) { Text(stringResource(R.string.complete)) }
        }
    }
}
