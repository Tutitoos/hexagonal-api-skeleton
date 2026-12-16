package dev.openlintel.todos.core.domain

/**
 * The API base URL. Https is required. Cleartext is accepted only for a development host, and only when the build
 * explicitly opts in, so a release build can never talk to a server without TLS.
 */
class ServerEndpoint private constructor(
    val baseUrl: String,
) {
    companion object {
        const val MAX_LENGTH = 2_048
        private val developmentHosts = setOf("localhost", "127.0.0.1", "10.0.2.2")
        private val shape =
            Regex(
                "(https|http)://([a-z0-9.-]+|\\[[0-9a-f:.]+\\])(:[0-9]{1,5})?(/[a-z0-9._~/-]*)?",
                RegexOption.IGNORE_CASE,
            )

        fun parse(
            raw: String,
            allowCleartextDevHost: Boolean,
        ): ServerEndpoint {
            if (raw.length > MAX_LENGTH) throw DomainError.InvalidEndpoint
            val match = shape.matchEntire(raw) ?: throw DomainError.InvalidEndpoint
            val scheme = match.groupValues[1].lowercase()
            val host = match.groupValues[2].lowercase()
            val port = match.groupValues[3]
            if (port.isNotEmpty() && port.drop(1).toInt() !in 1..65_535) throw DomainError.InvalidEndpoint
            val normalized = "$scheme://$host$port${match.groupValues[4]}"
            return when {
                scheme == "https" -> ServerEndpoint(normalized)
                allowCleartextDevHost && host in developmentHosts -> ServerEndpoint(normalized)
                else -> throw DomainError.InvalidEndpoint
            }
        }
    }
}
