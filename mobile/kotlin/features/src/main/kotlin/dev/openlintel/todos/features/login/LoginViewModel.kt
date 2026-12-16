package dev.openlintel.todos.features.login

import androidx.compose.foundation.text.input.TextFieldState
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import dev.openlintel.todos.core.domain.DomainError
import dev.openlintel.todos.core.usecases.SignIn
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

/**
 * Sign-in with a pasted bearer token.
 * shortcut: sign-in takes a pasted token, not an OAuth or OIDC flow; move to an authorization-code flow once the server issues one.
 */
class LoginViewModel(
    private val signIn: SignIn,
) : ViewModel() {
    /** The typed secret. It is cleared as soon as a save is attempted, whether or not that succeeds. */
    val token = TextFieldState()

    private val _phase = MutableStateFlow<LoginPhase>(LoginPhase.Idle)
    val phase: StateFlow<LoginPhase> = _phase.asStateFlow()

    fun submit(onSignedIn: () -> Unit) {
        val candidate = token.text.toString()
        token.edit { replace(0, length, "") }
        _phase.value = LoginPhase.Saving
        viewModelScope.launch {
            try {
                signIn.execute(candidate)
            } catch (error: DomainError) {
                _phase.value = LoginPhase.Failed(error)
                return@launch
            }
            _phase.value = LoginPhase.Idle
            onSignedIn()
        }
    }
}

sealed interface LoginPhase {
    data object Idle : LoginPhase

    data object Saving : LoginPhase

    data class Failed(
        val error: DomainError,
    ) : LoginPhase
}
