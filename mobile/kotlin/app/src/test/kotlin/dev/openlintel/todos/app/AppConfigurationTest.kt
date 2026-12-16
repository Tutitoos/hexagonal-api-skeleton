package dev.openlintel.todos.app

import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertTrue

class AppConfigurationTest {
    @Test
    fun releaseAcceptsAnHttpsServerWithoutCleartext() {
        val ready =
            assertIs<AppConfiguration.Ready>(AppConfiguration.load("https://api.example.com", isDebug = false))

        assertFalse(ready.allowCleartext)
    }

    @Test
    fun releaseRefusesCleartextEvenToTheEmulatorHost() {
        assertEquals(AppConfiguration.Invalid, AppConfiguration.load("http://10.0.2.2:8080", isDebug = false))
    }

    @Test
    fun debugAllowsCleartextToTheEmulatorHost() {
        val ready = assertIs<AppConfiguration.Ready>(AppConfiguration.load("http://10.0.2.2:8080", isDebug = true))

        assertTrue(ready.allowCleartext)
    }

    @Test
    fun debugRefusesCleartextToAnyOtherHost() {
        assertEquals(AppConfiguration.Invalid, AppConfiguration.load("http://api.example.com", isDebug = true))
    }

    @Test
    fun aMissingOrMalformedAddressIsInvalid() {
        assertEquals(AppConfiguration.Invalid, AppConfiguration.load("", isDebug = false))
        assertEquals(AppConfiguration.Invalid, AppConfiguration.load("api example com", isDebug = false))
    }
}
