package dev.openlintel.todos.core.usecases

import dev.openlintel.todos.core.domain.AccessToken
import dev.openlintel.todos.core.ports.CredentialStore

/** Command: validates a bearer token and stores it. A rejected token never reaches the store. */
class SignIn(
    private val credentials: CredentialStore,
) {
    suspend fun execute(rawToken: String) {
        credentials.save(AccessToken.parse(rawToken))
    }
}

/** Command: forgets the bearer token. Local todos stay on the device. */
class SignOut(
    private val credentials: CredentialStore,
) {
    suspend fun execute() {
        credentials.clear()
    }
}
