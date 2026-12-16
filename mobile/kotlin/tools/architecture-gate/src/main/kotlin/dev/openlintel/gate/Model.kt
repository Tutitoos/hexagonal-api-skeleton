package dev.openlintel.gate

/** A file the gate reads. [path] is relative to the repository root, with forward slashes. */
data class SourceFile(
    val path: String,
    val text: String,
)

/** One finding: where it is, which rule fired, and what to do instead. */
data class Violation(
    val path: String,
    val line: Int,
    val rule: String,
    val message: String,
)

/** A rule: [applies] selects its files by path; [check] returns the 1-based lines that break it. */
class Rule(
    val id: String,
    val message: String,
    val applies: (String) -> Boolean,
    val check: (SourceFile) -> List<Int>,
)
