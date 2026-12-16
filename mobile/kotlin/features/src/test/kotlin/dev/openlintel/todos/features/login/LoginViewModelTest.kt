package dev.openlintel.todos.features.login

import dev.openlintel.todos.core.domain.DomainError
import dev.openlintel.todos.core.usecases.SignIn
import dev.openlintel.todos.features.support.MainDispatcherRule
import dev.openlintel.todos.features.support.MemoryCredentials
import dev.openlintel.todos.features.support.SECRET
import org.junit.Rule
import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class LoginViewModelTest {
    @get:Rule
    val mainDispatcher = MainDispatcherRule()

    @Test
    fun aValidTokenIsStoredClearedFromTheFieldAndSignsIn() {
        val credentials = MemoryCredentials()
        val model = LoginViewModel(SignIn(credentials))
        var signedIn = false

        model.token.edit { replace(0, length, SECRET) }
        model.submit { signedIn = true }

        assertEquals(SECRET, credentials.saved?.reveal())
        assertEquals("", model.token.text.toString())
        assertEquals(LoginPhase.Idle, model.phase.value)
        assertTrue(signedIn)
    }

    @Test
    fun anInvalidTokenIsClearedNotStoredAndDoesNotSignIn() {
        val credentials = MemoryCredentials()
        val model = LoginViewModel(SignIn(credentials))
        var signedIn = false

        model.token.edit { replace(0, length, "not a token") }
        model.submit { signedIn = true }

        assertNull(credentials.saved)
        assertEquals("", model.token.text.toString())
        assertEquals(LoginPhase.Failed(DomainError.InvalidToken), model.phase.value)
        assertFalse(signedIn)
    }
}
