package dev.openlintel.todos.app

import dev.openlintel.todos.core.domain.DomainError
import dev.openlintel.todos.core.domain.ServerEndpoint

/**
 * Build-time server settings, validated once. A bad base URL stops the app at the configuration error screen
 * rather than sending a request to an unknown host.
 */
internal sealed interface AppConfiguration {
    data class Ready(
        val endpoint: ServerEndpoint,
        val allowCleartext: Boolean,
    ) : AppConfiguration

    data object Invalid : AppConfiguration

    companion object {
        /** Cleartext is accepted only in the debug build, and only toward the development hosts. Release is https only. */
        fun load(
            rawBaseUrl: String,
            isDebug: Boolean,
        ): AppConfiguration =
            try {
                Ready(ServerEndpoint.parse(rawBaseUrl, allowCleartextDevHost = isDebug), allowCleartext = isDebug)
            } catch (error: DomainError.InvalidEndpoint) {
                Invalid
            }
    }
}
