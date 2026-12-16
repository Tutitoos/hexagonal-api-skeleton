package dev.openlintel.todos.infrastructure.credentials

import java.security.GeneralSecurityException
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * AES-256-GCM sealing for the stored token. Layout: one version byte, a 12-byte nonce, then the ciphertext with its tag.
 * The key comes from the caller, so this runs on the JVM under test; on a device the key lives in Android Keystore.
 */
internal object TokenCipher {
    private const val TRANSFORMATION = "AES/GCM/NoPadding"
    private const val NONCE_BYTES = 12
    private const val TAG_BITS = 128
    private const val FORMAT_VERSION: Byte = 1
    private val associatedData = "dev.openlintel.todos.token.v1".toByteArray(Charsets.UTF_8)
    private val random = SecureRandom()

    fun seal(
        key: SecretKey,
        plaintext: ByteArray,
    ): ByteArray {
        val nonce = ByteArray(NONCE_BYTES).also(random::nextBytes)
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, key, GCMParameterSpec(TAG_BITS, nonce))
        cipher.updateAAD(associatedData)
        return byteArrayOf(FORMAT_VERSION) + nonce + cipher.doFinal(plaintext)
    }

    /** Throws [GeneralSecurityException] when the bytes are not in this format, were altered, or were sealed with another key. */
    fun open(
        key: SecretKey,
        sealed: ByteArray,
    ): ByteArray {
        if (sealed.size <= 1 + NONCE_BYTES || sealed[0] != FORMAT_VERSION) {
            throw GeneralSecurityException("unknown token format")
        }
        val nonce = sealed.copyOfRange(1, 1 + NONCE_BYTES)
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(TAG_BITS, nonce))
        cipher.updateAAD(associatedData)
        return cipher.doFinal(sealed, 1 + NONCE_BYTES, sealed.size - 1 - NONCE_BYTES)
    }
}
