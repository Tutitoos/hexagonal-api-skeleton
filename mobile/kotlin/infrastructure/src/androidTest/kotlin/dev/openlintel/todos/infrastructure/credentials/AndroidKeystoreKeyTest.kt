package dev.openlintel.todos.infrastructure.credentials

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.test.assertEquals

/**
 * Runs the real Android Keystore on a device or emulator. CI compiles it (`assembleDebugAndroidTest`) but cannot run it:
 * the runner has no emulator. shortcut: run this on a device before every release; it is the only check of the hardware-backed key.
 */
@RunWith(AndroidJUnit4::class)
class AndroidKeystoreKeyTest {
    @Test
    fun aKeystoreKeySealsAndOpensTheSameKeyAgain() {
        val sealed = TokenCipher.seal(AndroidKeystoreKey.load(), "tok-fixture-9f3a1c".toByteArray())

        assertEquals("tok-fixture-9f3a1c", TokenCipher.open(AndroidKeystoreKey.load(), sealed).decodeToString())
    }
}
