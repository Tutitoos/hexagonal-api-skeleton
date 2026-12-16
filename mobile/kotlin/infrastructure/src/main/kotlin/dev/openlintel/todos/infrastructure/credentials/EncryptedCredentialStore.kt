package dev.openlintel.todos.infrastructure.credentials

import dev.openlintel.todos.core.domain.AccessToken
import dev.openlintel.todos.core.domain.DomainError
import dev.openlintel.todos.core.ports.CredentialStore
import dev.openlintel.todos.infrastructure.logging.Logger
import dev.openlintel.todos.infrastructure.storage.AtomicFile
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.io.IOException
import java.security.GeneralSecurityException
import javax.crypto.SecretKey

/**
 * Keeps the bearer token in app-private storage, sealed with a key that never leaves the keystore.
 * [key] runs on the I/O dispatcher because a hardware-backed key may block.
 * shortcut: a wiped or invalidated key makes the stored token unreadable; the user signs in again and no todo is lost.
 */
class EncryptedCredentialStore(
    private val file: File,
    private val key: () -> SecretKey,
    private val ioDispatcher: CoroutineDispatcher = Dispatchers.IO,
) : CredentialStore {
    override suspend fun token(): AccessToken? =
        withContext(ioDispatcher) {
            if (!file.exists()) return@withContext null
            val sealed =
                try {
                    file.readBytes()
                } catch (e: IOException) {
                    throw DomainError.StorageUnavailable
                }
            val text =
                try {
                    TokenCipher.open(key(), sealed).toString(Charsets.UTF_8)
                } catch (e: GeneralSecurityException) {
                    Logger.error("credentials", "token-unreadable")
                    throw DomainError.StorageCorrupt
                }
            try {
                AccessToken.parse(text)
            } catch (e: DomainError.InvalidToken) {
                Logger.error("credentials", "token-invalid")
                throw DomainError.StorageCorrupt
            }
        }

    override suspend fun save(token: AccessToken) =
        withContext(ioDispatcher) {
            try {
                AtomicFile.write(file, TokenCipher.seal(key(), token.reveal().toByteArray(Charsets.UTF_8)))
            } catch (e: IOException) {
                throw DomainError.StorageUnavailable
            } catch (e: GeneralSecurityException) {
                Logger.error("credentials", "key-unavailable")
                throw DomainError.StorageUnavailable
            }
        }

    override suspend fun clear() =
        withContext(ioDispatcher) {
            if (file.exists() && !file.delete()) throw DomainError.StorageUnavailable
        }
}
