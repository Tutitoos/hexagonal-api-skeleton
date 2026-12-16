package dev.openlintel.todos.core.domain

import org.junit.jupiter.api.Test
import org.junit.jupiter.params.ParameterizedTest
import org.junit.jupiter.params.provider.MethodSource
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse

class AccessTokenTest {
    @ParameterizedTest
    @MethodSource("acceptedTokens")
    fun acceptsToken68(raw: String) {
        assertEquals(raw, AccessToken.parse(raw).reveal())
    }

    @ParameterizedTest
    @MethodSource("rejectedTokens")
    fun rejectsBytesThatCouldReachAHeader(raw: String) {
        assertFailsWith<DomainError.InvalidToken> { AccessToken.parse(raw) }
    }

    @Test
    fun printingNeverShowsTheSecret() {
        val secret = "tok-fixture-9f3a1c"
        val token = AccessToken.parse(secret)
        assertFalse("$token".contains(secret))
        assertFalse(token.toString().contains(secret))
    }

    companion object {
        @JvmStatic
        fun acceptedTokens() = listOf("abc", "a.b-c_d~e+f/g=", "t".repeat(4_096))

        @JvmStatic
        fun rejectedTokens() =
            listOf(
                "",
                " ",
                "has space",
                "line\r\nHeader: injected",
                "quote\"",
                "h\u00E9llo",
                "tab\tinside",
                "a,b",
                "t".repeat(4_097),
            )
    }
}
