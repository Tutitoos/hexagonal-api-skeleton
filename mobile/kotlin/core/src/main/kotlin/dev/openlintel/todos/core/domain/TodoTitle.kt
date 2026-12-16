package dev.openlintel.todos.core.domain

/** Title rules shared by every entry point: trimmed, 1 to 200 code points, no hidden or line-breaking characters. */
object TodoTitle {
    const val MAX_CODE_POINTS = 200

    private val hiddenCategories =
        setOf(
            Character.CONTROL.toInt(),
            Character.FORMAT.toInt(),
            Character.LINE_SEPARATOR.toInt(),
            Character.PARAGRAPH_SEPARATOR.toInt(),
        )

    fun normalize(raw: String): String = raw.trim()

    /** Throws [DomainError.InvalidTitle] unless the title is already normalized and within the rules. */
    fun validate(title: String) {
        val valid =
            title.isNotEmpty() &&
                title == normalize(title) &&
                title.codePointCount(0, title.length) <= MAX_CODE_POINTS &&
                title.codePoints().noneMatch { Character.getType(it) in hiddenCategories }
        if (!valid) throw DomainError.InvalidTitle
    }
}
