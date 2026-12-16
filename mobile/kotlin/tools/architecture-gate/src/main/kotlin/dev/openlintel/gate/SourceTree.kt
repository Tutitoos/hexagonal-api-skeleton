package dev.openlintel.gate

import java.io.File

/**
 * Reads the module sources the gate checks: each module's build file and its Kotlin and XML under `src/`.
 * shortcut: the module list is fixed in code, so a new module is unchecked until it is added here; derive it from settings.gradle.kts once a second app module appears.
 */
object SourceTree {
    val modules: List<String> = listOf("core", "infrastructure", "features", "app")

    fun load(root: File): List<SourceFile> {
        val base = root.canonicalFile
        val missing = modules.filterNot { File(base, "$it/build.gradle.kts").isFile }
        require(missing.isEmpty()) {
            "modules without a build file: ${missing.joinToString()}; the gate refuses to pass an incomplete tree"
        }
        return modules
            .flatMap { module ->
                val build = sequenceOf(File(base, "$module/build.gradle.kts"))
                val sources =
                    File(base, "$module/src")
                        .walkTopDown()
                        .filter { it.isFile && (it.extension == "kt" || it.extension == "xml") }
                (build + sources).map { SourceFile(it.relativeTo(base).invariantSeparatorsPath, it.readText()) }
            }.sortedBy { it.path }
    }
}
