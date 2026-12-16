package dev.openlintel.todos.features.ui

import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import dev.openlintel.todos.features.R

/** Shown instead of the app when this build has no valid server address. */
@Composable
fun ConfigurationErrorScreen() {
    Scaffold { padding ->
        Text(
            text = stringResource(R.string.configuration_error),
            modifier = Modifier.padding(padding).padding(16.dp),
        )
    }
}
