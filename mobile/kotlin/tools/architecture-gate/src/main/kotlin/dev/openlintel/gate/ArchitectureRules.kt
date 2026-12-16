package dev.openlintel.gate

import dev.openlintel.gate.SourceLexer.Mode.CODE
import dev.openlintel.gate.SourceLexer.Mode.LITERALS
import org.w3c.dom.Element
import org.xml.sax.InputSource
import java.io.StringReader
import javax.xml.parsers.DocumentBuilderFactory

/**
 * The rules, each enforced on code with comments removed. Every rule has a planted violation in ArchitectureGateTest
 * that must trip that rule and no other, and a meta-test fails if a rule has none.
 * shortcut: rules are regular expressions over one lexed view per file, so they catch the spelling in this repository, not every
 * equivalent construct (for example a trust manager written across several lines). Add a planted case when a new spelling appears.
 */
internal object ArchitectureRules {
    const val COMPOSITION_ROOT = "app/src/main/kotlin/dev/openlintel/todos/app/Composition.kt"
    const val LOGGER = "infrastructure/src/main/kotlin/dev/openlintel/todos/infrastructure/logging/Logger.kt"
    private const val JUSTIFIED = "// justified:"
    private val coreImportPrefixes =
        listOf(
            "kotlin.",
            "kotlinx.coroutines.",
            "java.time.",
            "java.util.",
            "dev.openlintel.todos.core.",
        )
    private val modules = listOf("core", "infrastructure", "features", "app")

    val all: List<Rule> =
        listOf(
            Rule(
                id = "core-build-android-free",
                message = "core is pure JVM: remove the Android plugin from core/build.gradle.kts",
                applies = { it == "core/build.gradle.kts" },
                check =
                    lineMatches(
                        LITERALS to Regex("com\\.android|libs\\.plugins\\.android|\\bandroid\\s*\\{"),
                    ),
            ),
            Rule(
                id = "core-build-no-project-deps",
                message = "core depends on no other project; ports live in core and adapters implement them",
                applies = { it == "core/build.gradle.kts" },
                check = lineMatches(LITERALS to Regex("\\bproject\\s*\\(")),
            ),
            Rule(
                id = "features-no-infrastructure",
                message = "features depends on core only; the composition root wires adapters in",
                applies = { it.startsWith("features/") },
                check =
                    lineMatches(
                        LITERALS to Regex("\\bproject\\s*\\(\\s*\":infrastructure\"\\s*\\)"),
                        CODE to Regex("\\bdev\\.openlintel\\.todos\\.infrastructure\\b"),
                    ),
            ),
            Rule(
                id = "infrastructure-no-features",
                message = "infrastructure implements core ports and never reaches into presentation",
                applies = { it.startsWith("infrastructure/") },
                check =
                    lineMatches(
                        LITERALS to Regex("\\bproject\\s*\\(\\s*\":features\"\\s*\\)"),
                        CODE to Regex("\\bdev\\.openlintel\\.todos\\.features\\b"),
                    ),
            ),
            Rule(
                id = "core-no-ambient-inputs",
                message =
                    "core reads no clock, random source or dispatcher; " +
                        "pass Clock, IdGenerator and dispatchers in",
                applies = mainKotlinOf("core"),
                check =
                    lineMatches(
                        CODE to
                            Regex(
                                "\\bInstant\\.now\\(|\\bSystem\\.(currentTimeMillis|nanoTime)\\b|" +
                                    "\\bUUID\\.randomUUID\\b|" +
                                    "\\b(Secure)?Random\\b|\\bThreadLocalRandom\\b|\\bDispatchers\\.",
                            ),
                    ),
            ),
            Rule(
                id = "core-import-allow-list",
                message =
                    "core imports only kotlin, kotlinx.coroutines, java.time, java.util " +
                        "and its own package",
                applies = mainKotlinOf("core"),
                check = { file ->
                    val importLine = Regex("^\\s*import\\s+([A-Za-z0-9_.]+)")
                    file.lines(CODE).mapIndexedNotNull { index, line ->
                        val imported = importLine.find(line)?.groupValues?.get(1)
                        (index + 1).takeIf {
                            imported != null && coreImportPrefixes.none { imported.startsWith(it) }
                        }
                    }
                },
            ),
            Rule(
                id = "banned-concurrency",
                message = "no GlobalScope, AsyncTask or raw threads: launch in a scope the caller owns",
                applies = mainKotlinOf(),
                check =
                    lineMatches(
                        CODE to Regex("\\bGlobalScope\\b|\\bAsyncTask\\b|\\b(Thread|thread)\\s*[({]"),
                    ),
            ),
            Rule(
                id = "no-run-blocking",
                message = "runBlocking stalls a thread; suspend instead (runBlocking belongs in tests)",
                applies = mainKotlinOf(),
                check = lineMatches(CODE to Regex("\\brunBlocking\\b")),
            ),
            Rule(
                id = "no-double-bang",
                message = "replace !! with a checked value; a forced unwrap crashes on the unexpected",
                applies = mainKotlinOf(),
                check = lineMatches(CODE to Regex("!!")),
            ),
            Rule(
                id = "logging-only-in-logger",
                message =
                    "log only through infrastructure's Logger, with static event names " +
                        "and never tokens, titles or bodies",
                applies = { mainKotlinOf()(it) && it != LOGGER },
                check =
                    lineMatches(
                        CODE to
                            Regex(
                                "\\bLog\\.|\\bprintln\\s*\\(|\\bprint\\s*\\(|" +
                                    "\\bprintStackTrace\\s*\\(|\\bSystem\\.(out|err)\\.",
                            ),
                    ),
            ),
            Rule(
                id = "shared-preferences-justified",
                message =
                    "SharedPreferences is plaintext: keep secrets in the encrypted store, " +
                        "or justify with `// justified:`",
                applies = mainKotlinOf(),
                check =
                    lineMatches(
                        CODE to Regex("\\bSharedPreferences\\b|\\bgetSharedPreferences\\s*\\("),
                        justifiedBy = JUSTIFIED,
                    ),
            ),
            Rule(
                id = "webview-js-justified",
                message =
                    "JavaScript bridges and enabled JavaScript widen the attack surface: " +
                        "remove or justify with `// justified:`",
                applies = mainKotlinOf(),
                check =
                    lineMatches(
                        CODE to Regex("\\baddJavascriptInterface\\b|\\bsetJavaScriptEnabled\\s*\\(\\s*true\\s*\\)"),
                        justifiedBy = JUSTIFIED,
                    ),
            ),
            Rule(
                id = "no-world-accessible-files",
                message =
                    "MODE_WORLD_READABLE and MODE_WORLD_WRITEABLE expose app files to every app: " +
                        "use MODE_PRIVATE",
                applies = mainKotlinOf(),
                check = lineMatches(CODE to Regex("\\bMODE_WORLD_(READABLE|WRITEABLE)\\b")),
            ),
            Rule(
                id = "no-java-serialization",
                message = "Java object streams deserialize untrusted bytes: persist with kotlinx.serialization",
                applies = mainKotlinOf(),
                check = lineMatches(CODE to Regex("\\bObject(Input|Output)Stream\\b")),
            ),
            Rule(
                id = "unchecked-cast-justified",
                message = "UNCHECKED_CAST hides a type error: justify with `// justified:` on the line above",
                applies = mainKotlinOf(),
                check =
                    lineMatches(
                        LITERALS to Regex("@Suppress\\(\\s*\"UNCHECKED_CAST\"\\s*\\)"),
                        justifiedBy = JUSTIFIED,
                    ),
            ),
            Rule(
                id = "no-cleartext-literal",
                message =
                    "cleartext URLs are not allowed in main sources: " +
                        "the base URL comes from build configuration",
                applies = mainKotlinOf(),
                check = lineMatches(LITERALS to Regex("http://")),
            ),
            Rule(
                id = "no-trust-all",
                message =
                    "a trust manager or hostname verifier that accepts everything " +
                        "disables TLS: use the system trust store",
                applies = mainKotlinOf(),
                check =
                    lineMatches(
                        CODE to
                            Regex(
                                "HostnameVerifier\\s*\\{\\s*_\\s*,\\s*_\\s*->\\s*true\\s*\\}|" +
                                    "checkServerTrusted\\([^)]*\\)\\s*\\{\\s*\\}",
                            ),
                    ),
            ),
            Rule(
                id = "no-vague-names",
                message =
                    "name files and types after what they do: Utils, Helper, Manager and Common " +
                        "hide responsibilities",
                applies = mainKotlinOf(),
                check = { file ->
                    val fileNamed = Regex("(?i)(utils|helpers?|managers?|common)\\.kt")
                    val typeNamed =
                        lineMatches(
                            CODE to Regex("\\b(class|object|interface)\\s+(Utils|Helpers?|Managers?|Common)\\b"),
                        )
                    val fileName = file.path.substringAfterLast('/')
                    (if (fileNamed.matches(fileName)) listOf(1) else emptyList()) + typeNamed(file)
                },
            ),
            Rule(
                id = "build-config-only-in-composition",
                message =
                    "read BuildConfig only in Composition.kt, " +
                        "the one place that turns configuration into adapters",
                applies = { mainKotlinOf("app")(it) && it != COMPOSITION_ROOT },
                check = lineMatches(CODE to Regex("\\bBuildConfig\\b")),
            ),
            Rule(
                id = "composition-root-only",
                message = "only Composition.kt imports infrastructure: other app files take ready-made services",
                applies = { mainKotlinOf("app")(it) && it != COMPOSITION_ROOT },
                check =
                    lineMatches(
                        CODE to Regex("^\\s*import\\s+dev\\.openlintel\\.todos\\.infrastructure\\b"),
                    ),
            ),
            Rule(
                id = "manifest-hardening",
                message =
                    "main manifests and resources forbid backups and cleartext: " +
                        "debug overlays may allow the dev host",
                applies = {
                    Regex("(app|infrastructure|features)/src/main/(AndroidManifest\\.xml|res/.*\\.xml)")
                        .matches(it)
                },
                check =
                    lineMatches(
                        LITERALS to
                            Regex(
                                "android:allowBackup=\"true\"|usesCleartextTraffic=\"true\"|" +
                                    "cleartextTrafficPermitted=\"true\"",
                            ),
                    ),
            ),
            Rule(
                id = "manifest-exported-main-activity-only",
                message = "only MainActivity may be exported: other components stay private to the app",
                applies = { Regex("(app|infrastructure|features)/src/main/AndroidManifest\\.xml").matches(it) },
                check = ::exportedComponentLines,
            ),
            Rule(
                id = "only-app-depends-on-every-module",
                message = "only :app may depend on the other modules; they never depend on :app",
                applies = { it.endsWith("/build.gradle.kts") && it != "app/build.gradle.kts" },
                check = lineMatches(LITERALS to Regex("\\bproject\\s*\\(\\s*\":app\"\\s*\\)")),
            ),
        )

    fun scan(files: List<SourceFile>): List<Violation> =
        all
            .flatMap { rule ->
                files.filter { rule.applies(it.path) }.flatMap { file ->
                    rule.check(file).map { Violation(file.path, it, rule.id, rule.message) }
                }
            }.sortedWith(compareBy<Violation>({ it.path }, { it.line }, { it.rule }))

    /** Kotlin sources in main source sets of [onlyModules], or of every module when none is named. */
    private fun mainKotlinOf(vararg onlyModules: String): (String) -> Boolean {
        val scoped = onlyModules.toList().ifEmpty { modules }
        return { path -> path.endsWith(".kt") && scoped.any { path.startsWith("$it/src/main/kotlin/") } }
    }

    /** Lines that match any of [matchers] in their lexed view, unless [justifiedBy] appears on the line or the one above. */
    private fun lineMatches(
        vararg matchers: Pair<SourceLexer.Mode, Regex>,
        justifiedBy: String? = null,
    ): (SourceFile) -> List<Int> =
        { file ->
            val raw = file.text.split('\n')
            matchers
                .flatMap { (mode, regex) ->
                    file.lines(mode).mapIndexedNotNull { index, line ->
                        (index + 1).takeIf { regex.containsMatchIn(line) && !isJustified(raw, index, justifiedBy) }
                    }
                }.distinct()
                .sorted()
        }

    private fun isJustified(
        raw: List<String>,
        index: Int,
        marker: String?,
    ): Boolean = marker != null && (raw[index].contains(marker) || (index > 0 && raw[index - 1].contains(marker)))

    /** Exported activities, services, receivers and providers in a manifest, other than MainActivity. */
    private fun exportedComponentLines(file: SourceFile): List<Int> {
        val factory = DocumentBuilderFactory.newInstance()
        factory.isNamespaceAware = true
        factory.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true)
        val document = factory.newDocumentBuilder().parse(InputSource(StringReader(file.text)))
        val lines = file.text.split('\n')
        val found = mutableListOf<Int>()
        for (tag in listOf("activity", "activity-alias", "service", "receiver", "provider")) {
            val nodes = document.getElementsByTagName(tag)
            for (index in 0 until nodes.length) {
                val element = nodes.item(index) as Element
                val name = element.getAttributeNS(ANDROID_NAMESPACE, "name")
                val exported = element.getAttributeNS(ANDROID_NAMESPACE, "exported") == "true"
                if (exported && !name.endsWith(".MainActivity")) {
                    found += (lines.indexOfFirst { it.contains("\"$name\"") } + 1).coerceAtLeast(1)
                }
            }
        }
        return found.sorted()
    }

    private const val ANDROID_NAMESPACE = "http://schemas.android.com/apk/res/android"

    private fun SourceFile.lines(mode: SourceLexer.Mode): List<String> =
        (if (path.endsWith(".xml")) SourceLexer.xml(text) else SourceLexer.kotlin(text, mode)).split('\n')
}
