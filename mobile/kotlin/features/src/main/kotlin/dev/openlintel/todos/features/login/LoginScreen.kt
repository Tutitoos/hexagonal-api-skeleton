package dev.openlintel.todos.features.login

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.OutlinedSecureTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.openlintel.todos.features.R
import dev.openlintel.todos.features.ui.messageRes

@Composable
fun LoginScreen(
    viewModel: LoginViewModel,
    onSignedIn: () -> Unit,
) {
    val phase by viewModel.phase.collectAsStateWithLifecycle()
    Scaffold { padding ->
        Column(
            modifier = Modifier.fillMaxSize().padding(padding).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(stringResource(R.string.sign_in_title))
            OutlinedSecureTextField(
                state = viewModel.token,
                label = { Text(stringResource(R.string.token_label)) },
                modifier = Modifier.fillMaxWidth(),
            )
            Button(
                onClick = { viewModel.submit(onSignedIn) },
                enabled = phase != LoginPhase.Saving,
            ) {
                Text(stringResource(R.string.sign_in))
            }
            val current = phase
            if (current is LoginPhase.Failed) {
                Text(stringResource(current.error.messageRes()))
            }
        }
    }
}
