package dev.openlintel.todos.core.domain

/** A bearer credential. Its text is never printed; only the remote adapter calls [reveal]. */
class AccessToken private constructor(
    private val value: String,
) {
    /** The raw credential for the Authorization header. Only the remote adapter may call this. */
    fun reveal(): String = value

    override fun equals(other: Any?): Boolean = other is AccessToken && other.value == value

    override fun hashCode(): Int = value.hashCode()

    override fun toString(): String = "AccessToken(redacted)"

    companion object {
        const val MAX_LENGTH = 4_096
        private const val TOKEN68_SYMBOLS = "-._~+/="

        /** Accepts RFC 6750 token68 characters only, so CR, LF, spaces and quotes never reach a header. */
        fun parse(raw: String): AccessToken {
            val valid =
                raw.length in 1..MAX_LENGTH &&
                    raw.all { it.isAsciiLetterOrDigit() || it in TOKEN68_SYMBOLS }
            if (!valid) throw DomainError.InvalidToken
            return AccessToken(raw)
        }

        private fun Char.isAsciiLetterOrDigit(): Boolean = this in 'a'..'z' || this in 'A'..'Z' || this in '0'..'9'
    }
}
