package dev.openlintel.todos.core.domain

import dev.openlintel.todos.core.support.fixedUuid
import org.junit.jupiter.api.Test
import org.junit.jupiter.params.ParameterizedTest
import org.junit.jupiter.params.provider.ValueSource
import kotlin.test.assertEquals
import kotlin.test.assertNull

class DeepLinkTest {
    @Test
    fun parsesTheTwoAllowedRoutes() {
        assertEquals(DeepLink.ListRoute, DeepLink.parse("todos://list"))
        assertEquals(
            DeepLink.TodoRoute(fixedUuid(7)),
            DeepLink.parse("todos://todo/00000000-0000-0000-0000-000000000007"),
        )
    }

    @ParameterizedTest
    @ValueSource(
        strings = [
            "todos://list/",
            "todos://LIST",
            "todos://todo/",
            "todos://todo/not-a-uuid",
            "todos://todo/00000000-0000-0000-0000-000000000007/extra",
            "todos://todo/00000000-0000-0000-0000-000000000007?x=1",
            "todos://list?next=https://evil.example",
            "todos://list#fragment",
            "todos://user@list",
            "todos://list:443",
            "todos://evil.example/list",
            "todos://todo%2F00000000-0000-0000-0000-000000000007",
            "todos://todo/%30000000-0000-0000-0000-000000000007",
            "todos://todo//00000000-0000-0000-0000-000000000007",
            "todos://todo/../list",
            "todos:list",
            "todos:///list",
            "https://list",
            "todos://",
            "todos://list\n",
            "todos://list\u0000",
            "todos://l\u0130st",
            " todos://list",
            "todos://todo/00000000000000000000000000000007",
        ],
    )
    fun rejectsEverythingElse(raw: String) {
        assertNull(DeepLink.parse(raw))
    }

    @Test
    fun rejectsLinksLongerThanTheLimit() {
        assertNull(DeepLink.parse("todos://todo/" + "0".repeat(DeepLink.MAX_LENGTH)))
    }
}
