package dev.openlintel.gate

/**
 * Blanks comments, and optionally string contents, so rules only see code. Newlines are kept, so line numbers stay exact.
 * shortcut: a hand-written scanner, not the Kotlin compiler; it understands line and nested block comments, plain strings,
 * raw strings and char literals, and does not parse `${...}` templates that contain quotes. Use the compiler's PSI if a rule needs more.
 */
internal object SourceLexer {
    enum class Mode {
        /** Comments and string contents become spaces. Use for rules that must ignore text inside strings. */
        CODE,

        /** Only comments become spaces. Use for rules that look for literal values such as URLs or annotation arguments. */
        LITERALS,
    }

    fun kotlin(
        text: String,
        mode: Mode,
    ): String {
        val out = StringBuilder(text.length)
        var i = 0
        while (i < text.length) {
            i =
                when {
                    text.startsWith("//", i) -> {
                        blankLineComment(text, i, out)
                    }

                    text.startsWith("/*", i) -> {
                        blankBlockComment(text, i, out)
                    }

                    text.startsWith("\"\"\"", i) -> {
                        copyRawString(text, i, mode, out)
                    }

                    text[i] == '"' || text[i] == '\'' -> {
                        copyQuoted(text, i, mode, out)
                    }

                    else -> {
                        out.append(text[i])
                        i + 1
                    }
                }
        }
        return out.toString()
    }

    /** XML: `<!-- -->` comments become spaces; everything else is kept. */
    fun xml(text: String): String {
        val out = StringBuilder(text.length)
        var i = 0
        while (i < text.length) {
            if (text.startsWith("<!--", i)) {
                val end = text.indexOf("-->", i + 4).let { if (it < 0) text.length else it + 3 }
                for (k in i until end) out.append(blank(text[k]))
                i = end
            } else {
                out.append(text[i])
                i++
            }
        }
        return out.toString()
    }

    private fun blankLineComment(
        text: String,
        start: Int,
        out: StringBuilder,
    ): Int {
        var i = start
        while (i < text.length && text[i] != '\n') {
            out.append(' ')
            i++
        }
        return i
    }

    /** Kotlin block comments nest. Returns the index after the outermost closing marker. */
    private fun blankBlockComment(
        text: String,
        start: Int,
        out: StringBuilder,
    ): Int {
        var i = start
        var depth = 0
        do {
            when {
                text.startsWith("/*", i) -> {
                    depth++
                    out.append("  ")
                    i += 2
                }

                text.startsWith("*/", i) -> {
                    depth--
                    out.append("  ")
                    i += 2
                }

                else -> {
                    out.append(blank(text[i]))
                    i++
                }
            }
        } while (depth > 0 && i < text.length)
        return i
    }

    private fun copyRawString(
        text: String,
        start: Int,
        mode: Mode,
        out: StringBuilder,
    ): Int {
        val end = text.indexOf("\"\"\"", start + 3).let { if (it < 0) text.length else it + 3 }
        for (k in start until end) out.append(if (mode == Mode.LITERALS) text[k] else blank(text[k]))
        return end
    }

    /** Plain strings and char literals: a backslash escape always consumes the character after it. */
    private fun copyQuoted(
        text: String,
        start: Int,
        mode: Mode,
        out: StringBuilder,
    ): Int {
        val quote = text[start]
        var i = start
        out.append(if (mode == Mode.LITERALS) quote else ' ')
        i++
        while (i < text.length && text[i] != quote && text[i] != '\n') {
            val width = if (text[i] == '\\' && i + 1 < text.length) 2 else 1
            for (k in i until i + width) out.append(if (mode == Mode.LITERALS) text[k] else blank(text[k]))
            i += width
        }
        if (i < text.length && text[i] == quote) {
            out.append(if (mode == Mode.LITERALS) quote else ' ')
            i++
        }
        return i
    }

    private fun blank(c: Char): Char = if (c == '\n') '\n' else ' '
}
