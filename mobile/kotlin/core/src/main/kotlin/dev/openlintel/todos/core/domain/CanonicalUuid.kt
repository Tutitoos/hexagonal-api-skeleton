package dev.openlintel.todos.core.domain

import java.util.UUID

/** Parses only the canonical 8-4-4-4-12 hexadecimal form, so lenient UUID spellings never pass as identifiers. */
object CanonicalUuid {
    private val canonical = Regex("[0-9A-Fa-f]{8}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{12}")

    fun parse(raw: String): UUID? = if (canonical.matches(raw)) UUID.fromString(raw) else null
}
