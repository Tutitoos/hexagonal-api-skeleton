package dev.openlintel.todos.core.domain

import org.junit.jupiter.api.Test
import org.junit.jupiter.params.ParameterizedTest
import org.junit.jupiter.params.provider.MethodSource
import org.junit.jupiter.params.provider.ValueSource
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

class ServerEndpointTest {
    @ParameterizedTest
    @ValueSource(
        strings = [
            "https://api.example.com",
            "https://api.example.com:8443/v1",
            "HTTPS://API.EXAMPLE.COM",
        ],
    )
    fun acceptsHttps(raw: String) {
        ServerEndpoint.parse(raw, allowCleartextDevHost = false)
    }

    @Test
    fun normalizesSchemeAndHostCase() {
        assertEquals("https://api.example.com/v1", ServerEndpoint.parse("HTTPS://API.Example.com/v1", false).baseUrl)
    }

    @ParameterizedTest
    @MethodSource("unsafeEndpoints")
    fun rejectsUnsafeEndpoints(raw: String) {
        assertFailsWith<DomainError.InvalidEndpoint> { ServerEndpoint.parse(raw, allowCleartextDevHost = true) }
    }

    @ParameterizedTest
    @ValueSource(strings = ["http://api.example.com", "http://localhost.evil.example:8080", "http://192.168.1.10"])
    fun cleartextIsRefusedForEveryHostWhenNotOptedIn(raw: String) {
        assertFailsWith<DomainError.InvalidEndpoint> { ServerEndpoint.parse(raw, allowCleartextDevHost = false) }
    }

    @ParameterizedTest
    @ValueSource(strings = ["http://localhost:8080", "http://127.0.0.1:8080", "http://10.0.2.2:8080"])
    fun cleartextIsAcceptedOnlyForADevelopmentHostWhenOptedIn(raw: String) {
        assertEquals(raw, ServerEndpoint.parse(raw, allowCleartextDevHost = true).baseUrl)
    }

    companion object {
        @JvmStatic
        fun unsafeEndpoints() =
            listOf(
                "ftp://api.example.com",
                "file:///etc/passwd",
                "javascript:alert(1)",
                "https://",
                "https:/\$()/api",
                "\$(API_BASE_URL)",
                "https://user:secret@api.example.com",
                "https://api.example.com?next=https://evil.example",
                "https://api.example.com#fragment",
                "https://api.example.com\n",
                "https://api.example.com:0",
                "https://api.example.com:70000",
                "",
                "https://" + "a".repeat(2_100) + ".example",
            )
    }
}
