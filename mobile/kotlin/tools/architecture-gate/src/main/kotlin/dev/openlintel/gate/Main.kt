package dev.openlintel.gate

import java.io.File
import kotlin.system.exitProcess

/** Usage: `architecture-gate <repository-root>`. Exit codes: 0 clean, 1 violations, 2 the tree is incomplete. */
fun main(args: Array<String>) {
    val root = File(args.firstOrNull() ?: ".")
    val files =
        try {
            SourceTree.load(root)
        } catch (e: IllegalArgumentException) {
            println("architecture gate: ${e.message}")
            exitProcess(2)
        }
    val violations = ArchitectureRules.scan(files)
    violations.forEach { println("${it.path}:${it.line} [${it.rule}] ${it.message}") }
    if (violations.isEmpty()) {
        println("architecture gate: ${files.size} files, no violations")
        return
    }
    println("architecture gate: ${violations.size} violation(s) in ${files.size} files")
    exitProcess(1)
}
