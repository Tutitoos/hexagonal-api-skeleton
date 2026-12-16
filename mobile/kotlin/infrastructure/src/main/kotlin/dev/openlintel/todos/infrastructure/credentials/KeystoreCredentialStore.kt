package dev.openlintel.todos.infrastructure.credentials

import dev.openlintel.todos.core.ports.CredentialStore
import java.io.File

/** The device's token store: the token is sealed with a key that never leaves Android Keystore. */
fun keystoreCredentialStore(file: File): CredentialStore {
    val key = AndroidKeystoreKey::load
    return EncryptedCredentialStore(file, key = key)
}
