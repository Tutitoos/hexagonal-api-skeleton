package dev.openlintel.todos.core.domain

import java.util.UUID

/**
 * The only links the app acts on. Parsing is strict and yields a fixed route: the URL itself is never forwarded.
 * shortcut: custom scheme with two routes and no app links; move to verified app links before links are shared outside the app.
 */
sealed interface DeepLink {
    data object ListRoute : DeepLink

    data class TodoRoute(
        val id: UUID,
    ) : DeepLink

    companion object {
        const val MAX_LENGTH = 128
        private const val PREFIX = "todos://"
        private val allowedCharacters = Regex("[a-z0-9A-F:/-]+")

        /**
         * Accepts `todos://list` and `todos://todo/<uuid>` only: lowercase route words, ASCII, no percent-encoding,
         * query, fragment, port, user info or trailing segments.
         */
        fun parse(raw: String): DeepLink? {
            if (raw.length > MAX_LENGTH || !raw.startsWith(PREFIX) || !allowedCharacters.matches(raw)) return null
            val segments = raw.substring(PREFIX.length).split('/')
            return when {
                segments == listOf("list") -> ListRoute
                segments.size == 2 && segments[0] == "todo" -> CanonicalUuid.parse(segments[1])?.let(::TodoRoute)
                else -> null
            }
        }
    }
}
