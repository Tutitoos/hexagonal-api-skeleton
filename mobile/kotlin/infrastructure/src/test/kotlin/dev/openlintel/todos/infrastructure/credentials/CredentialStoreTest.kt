package dev.openlintel.todos.infrastructure.credentials

import dev.openlintel.todos.core.domain.AccessToken
import dev.openlintel.todos.core.domain.DomainError
import dev.openlintel.todos.infrastructure.support.SECRET
import dev.openlintel.todos.infrastructure.support.containsSubsequence
import kotlinx.coroutines.runBlocking
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.security.GeneralSecurityException
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNull

class TokenCipherTest {
    private val key: SecretKey = KeyGenerator.getInstance("AES").apply { init(256) }.generateKey()

    @Test
    fun aSealedTokenOpensToTheSameText() {
        val sealed = TokenCipher.seal(key, SECRET.toByteArray())

        assertEquals(SECRET, TokenCipher.open(key, sealed).decodeToString())
    }

    @Test
    fun theSealedBytesDoNotContainThePlaintext() {
        val sealed = TokenCipher.seal(key, SECRET.toByteArray())

        assertFalse(containsSubsequence(sealed, SECRET.toByteArray()))
    }

    @Test
    fun everySealIsFresh() {
        val first = TokenCipher.seal(key, SECRET.toByteArray())
        val second = TokenCipher.seal(key, SECRET.toByteArray())
        assertFalse(first.contentEquals(second))
    }

    @Test
    fun alteredCiphertextIsRejected() {
        val sealed = TokenCipher.seal(key, SECRET.toByteArray())
        sealed[sealed.size - 1] = (sealed.last().toInt() xor 1).toByte()

        assertFailsWith<GeneralSecurityException> { TokenCipher.open(key, sealed) }
    }

    @Test
    fun aDifferentKeyCannotOpenTheToken() {
        val sealed = TokenCipher.seal(key, SECRET.toByteArray())
        val other = KeyGenerator.getInstance("AES").apply { init(256) }.generateKey()

        assertFailsWith<GeneralSecurityException> { TokenCipher.open(other, sealed) }
    }

    @Test
    fun unknownFormatsAreRejected() {
        assertFailsWith<GeneralSecurityException> { TokenCipher.open(key, byteArrayOf(9, 1, 2)) }
    }
}

class EncryptedCredentialStoreTest {
    @get:Rule
    val folder = TemporaryFolder()

    private val key: SecretKey = KeyGenerator.getInstance("AES").apply { init(256) }.generateKey()

    private fun store(file: File) = EncryptedCredentialStore(file, key = { key })

    @Test
    fun savesReadsAndClearsTheToken() =
        runBlocking<Unit> {
            val file = folder.root.resolve("token.bin")
            val credentials = store(file)
            assertNull(credentials.token())

            credentials.save(AccessToken.parse(SECRET))
            assertEquals(SECRET, credentials.token()?.reveal())

            credentials.clear()
            assertNull(credentials.token())
            assertFalse(file.exists())
        }

    @Test
    fun theTokenIsNeverWrittenAsPlaintext() =
        runBlocking<Unit> {
            val file = folder.root.resolve("token.bin")

            store(file).save(AccessToken.parse(SECRET))

            assertFalse(containsSubsequence(file.readBytes(), SECRET.toByteArray()))
        }

    @Test
    fun aTamperedFileIsRefusedAndLeftInPlace() =
        runBlocking<Unit> {
            val file = folder.root.resolve("token.bin")
            store(file).save(AccessToken.parse(SECRET))
            val bytes = file.readBytes()
            bytes[bytes.size - 1] = (bytes.last().toInt() xor 1).toByte()
            file.writeBytes(bytes)

            assertFailsWith<DomainError.StorageCorrupt> { store(file).token() }
            assertContentEquals(bytes, file.readBytes())
        }

    @Test
    fun aKeyTheDeviceWillNotProvideWritesNothing() =
        runBlocking<Unit> {
            val file = folder.root.resolve("token.bin")
            val locked = { throw GeneralSecurityException("keystore locked") }
            val credentials = EncryptedCredentialStore(file, key = locked)

            assertFailsWith<DomainError.StorageUnavailable> { credentials.save(AccessToken.parse(SECRET)) }
            assertFalse(file.exists())
        }
}
